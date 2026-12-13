use crate::vertex::Vertex;
use fontdue::{Font, FontSettings};
use splash2d_core::gfx::color::Color;
use splash2d_core::{
    engine::geometry::text::{Text, TextAlign},
    gfx::font_cache::get_font_cache,
};
use std::collections::HashMap;

// Embedded fallback font used when a requested font (such as generic "sans-serif")
// has not been preloaded into the runtime FontCache.
pub const DEFAULT_FALLBACK_FONT: &[u8] = include_bytes!("../../../../assets/Roboto-Regular.ttf");

// Texture atlas size
// Texture atlas size increased for more headroom
const ATLAS_WIDTH: u32 = 2048;
const ATLAS_HEIGHT: u32 = 2048;

#[derive(Debug)]
pub struct GlyphInfo {
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub size: [f32; 2],
    pub bearing: [f32; 2],
    pub advance: f32,
}

#[derive(Debug)]
pub struct TextRenderer {
    pub font: Font,
    pub atlas_texture: wgpu::Texture,
    pub atlas_view: wgpu::TextureView,
    pub atlas_sampler: wgpu::Sampler,
    pub bind_group: wgpu::BindGroup,

    // Atlas management
    pub glyph_cache: HashMap<(char, u32), GlyphInfo>, // (char, size_px) -> Info
    current_x: u32,
    current_y: u32,
    row_height: u32,
}

impl TextRenderer {
    pub fn new(
        device: &wgpu::Device,
        texture_bind_group_layout: &wgpu::BindGroupLayout,
        font_name: String,
    ) -> Self {
        let font = {
            let binding = get_font_cache().lock().unwrap();
            let font_bytes = binding
                .get_font_buffer(&font_name)
                .map(|b| b.as_slice())
                .unwrap_or(DEFAULT_FALLBACK_FONT);
            Font::from_bytes(font_bytes, FontSettings::default()).unwrap_or_else(|_| {
                Font::from_bytes(DEFAULT_FALLBACK_FONT, FontSettings::default())
                    .expect("Failed to load embedded fallback font")
            })
        };

        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // REVISING TEXTURE CREATION TO RGBA8
        let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Text Atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_WIDTH,
                height: ATLAS_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let atlas_view = atlas_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
            ],
            label: Some("Text Atlas Bind Group"),
        });

        Self {
            font,
            atlas_texture,
            atlas_view,
            atlas_sampler,
            bind_group,
            glyph_cache: HashMap::new(),
            current_x: 0,
            current_y: 0,
            row_height: 0,
        }
    }

    pub fn ensure_glyph(
        &mut self,
        ch: char,
        size_px: u32,
        queue: &wgpu::Queue,
    ) -> Option<&GlyphInfo> {
        if self.glyph_cache.contains_key(&(ch, size_px)) {
            return self.glyph_cache.get(&(ch, size_px));
        }

        let (metrics, bitmap) = self.font.rasterize(ch, size_px as f32);

        let width = metrics.width as u32;
        let height = metrics.height as u32;

        if width == 0 || height == 0 {
            // Space or invisible char
            let info = GlyphInfo {
                uv_min: [0.0, 0.0],
                uv_max: [0.0, 0.0],
                size: [0.0, 0.0],
                bearing: [metrics.advance_width, 0.0], // Use bearing to store advance for empty glyphs
                advance: metrics.advance_width,
            };
            self.glyph_cache.insert((ch, size_px), info);
            return self.glyph_cache.get(&(ch, size_px));
        }

        // Padding
        let padding = 1;

        if self.current_x + width + padding >= ATLAS_WIDTH {
            self.current_x = 0;
            self.current_y += self.row_height + padding;
            self.row_height = 0;
        }

        if self.current_y + height + padding >= ATLAS_HEIGHT {
            // Atlas full: Clear cache and reset pointers to overwrite
            self.glyph_cache.clear();
            self.current_x = 0;
            self.current_y = 0;
            self.row_height = 0;
        }

        let x = self.current_x;
        let y = self.current_y;

        // Update row height
        if height > self.row_height {
            self.row_height = height;
        }

        // Expand R8 bitmap to RGBA8 (White with Alpha)
        let mut rgba = Vec::with_capacity(bitmap.len() * 4);
        for alpha in bitmap {
            rgba.push(255);
            rgba.push(255);
            rgba.push(255);
            rgba.push(alpha);
        }

        // Upload
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas_texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        let u_min = x as f32 / ATLAS_WIDTH as f32;
        let v_min = y as f32 / ATLAS_HEIGHT as f32;
        let u_max = (x + width) as f32 / ATLAS_WIDTH as f32;
        let v_max = (y + height) as f32 / ATLAS_HEIGHT as f32;

        let info = GlyphInfo {
            uv_min: [u_min, v_min],
            uv_max: [u_max, v_max],
            size: [width as f32, height as f32],
            bearing: [metrics.xmin as f32, metrics.ymin as f32], // Correct bearing usage
            advance: metrics.advance_width,
        };

        self.glyph_cache.insert((ch, size_px), info);
        self.current_x += width + padding;

        self.glyph_cache.get(&(ch, size_px))
    }

    pub fn generate_vertices(
        &mut self,
        text_obj: &Text,
        queue: &wgpu::Queue,
        width: f32,
        height: f32,
    ) -> Vec<Vertex> {
        let mut vertices = Vec::new();
        // Quantize size_px to reduce unique glyph variants during scaling animations
        let raw_size = text_obj.size as f32;
        let size_px = (raw_size / 2.0).round() as u32 * 2;
        let size_px = size_px.max(4); // Minimum readable size

        let color = Color::default();
        let color_vals = color.to_float_array();

        let mut cursor_x = 0.0;

        // Ensure character cache
        let chars: Vec<char> = text_obj.content.chars().collect();
        for ch in chars {
            if let Some(info) = self.ensure_glyph(ch, size_px, queue) {
                if info.size[0] == 0.0 {
                    cursor_x += info.advance;
                    continue;
                }

                let w = info.size[0];
                let h = info.size[1];
                let bx = info.bearing[0];
                let by = info.bearing[1];

                let left = cursor_x + bx;

                // Y-coordinate logic:
                // We treat (0,0) as the baseline start.
                let top = -(by + h);
                let bottom = -by;
                let right = left + w;

                // Scale to NDC relative to origin (0,0)
                let ndc_l = (left / width) * 2.0;
                let ndc_r = (right / width) * 2.0;
                let ndc_t = -(top / height) * 2.0;
                let ndc_b = -(bottom / height) * 2.0;

                let u_min = info.uv_min;
                let u_max = info.uv_max;

                // TL
                vertices.push(Vertex::new(
                    [ndc_l, ndc_t, 0.0],
                    color_vals,
                    [u_min[0], u_min[1]],
                ));
                // TR
                vertices.push(Vertex::new(
                    [ndc_r, ndc_t, 0.0],
                    color_vals,
                    [u_max[0], u_min[1]],
                ));
                // BL
                vertices.push(Vertex::new(
                    [ndc_l, ndc_b, 0.0],
                    color_vals,
                    [u_min[0], u_max[1]],
                ));

                // TR
                vertices.push(Vertex::new(
                    [ndc_r, ndc_t, 0.0],
                    color_vals,
                    [u_max[0], u_min[1]],
                ));
                // BR
                vertices.push(Vertex::new(
                    [ndc_r, ndc_b, 0.0],
                    color_vals,
                    [u_max[0], u_max[1]],
                ));
                // BL
                vertices.push(Vertex::new(
                    [ndc_l, ndc_b, 0.0],
                    color_vals,
                    [u_min[0], u_max[1]],
                ));

                cursor_x += info.advance;
            }
        }

        if vertices.is_empty() {
            return vertices;
        }

        let shift_x_px = match text_obj.alignment {
            TextAlign::Left => 0.0,
            TextAlign::Center => cursor_x / 2.0,
            TextAlign::Right => cursor_x,
        };

        // Approximate the middle of the EM square relative to the baseline.
        // Ascenders are typically ~80% of font size, so the middle is roughly at 30% to 35% of the font size above the baseline.
        let shift_y_px = size_px as f32 * 0.35;

        let shift_x = (shift_x_px / width) * 2.0;
        let shift_y = (shift_y_px / height) * 2.0;

        for v in &mut vertices {
            v.position[0] -= shift_x;
            v.position[1] -= shift_y;
        }

        vertices
    }
}
