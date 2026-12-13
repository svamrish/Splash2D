use crate::{
    shadow::ShadowRenderer,
    shape::ShapeUniform,
    wgpu_bind_group::BindGroup,
    wgpu_geometry::GpuGeometryManager,
    wgpu_pipeline::{create_pipelines, Pipelines},
    wgpu_text::TextRenderer,
    wgpu_transform::{GpuTransformManager, GpuTransformSegment},
    Tessellator,
};
use splash2d_core::{
    engine::{
        geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive},
        render::render_trait::TransformStrategy,
    },
    math::n32,
};

pub use crate::uniforms::{ElementUniform, MaterialUniform, SceneUniforms, TransformUniform};
pub use crate::wgpu_transform::{GpuTransformContext, MAX_SHAPES};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wgpu::util::DeviceExt;

pub const MSAA_SAMPLE_COUNT: u32 = 4;

#[derive(Clone, Debug)]
pub struct CachedDrawBatch {
    pub start: u32,
    pub end: u32,
    pub is_untextured: bool,
    pub has_material: bool,
    pub has_elements: bool,
    pub has_shadow: bool,
    pub is_sharp_shadow: bool,
    pub shadow_spread: f32,
    pub bind_group: wgpu::BindGroup,
    pub layer: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WgpuShapeDescriptor {
    pub is_text: bool,
    pub is_group: bool,
    pub has_texture: f32,
    pub has_fill_gradient: bool,
    pub uv_offset: [f32; 2],
    pub has_uniform: bool,
    pub corner_radius: f32,
    pub aspect_ratio: f32,
    pub size_px: [f32; 2],
    pub material: splash2d_core::engine::material::PrincipledBsdf,
    pub has_elements: bool,
    pub layer: u16,
}

pub(crate) struct WgpuFrame {
    pub output: wgpu::SurfaceTexture,
    pub view: wgpu::TextureView,
    pub encoder: wgpu::CommandEncoder,
}

pub struct WgpuContext {
    pub(crate) surface: wgpu::Surface<'static>,
    pub(crate) device: wgpu::Device,

    pub(crate) queue: wgpu::Queue,
    pub(crate) config: wgpu::SurfaceConfiguration,
    pub(crate) pipelines: Pipelines,
    pub geometry_manager: GpuGeometryManager,
    pub transform_manager: GpuTransformManager,
    pub(crate) scene_buffer: wgpu::Buffer,
    pub(crate) scene_bind_group: wgpu::BindGroup,
    pub(crate) bind_group: BindGroup,
    pub(crate) msaa_view: Option<wgpu::TextureView>,
    pub(crate) text_renderers: HashMap<String, RefCell<TextRenderer>>,
    pub(crate) texture_cache: HashMap<u64, (wgpu::Texture, wgpu::BindGroup)>,
    pub(crate) shape_uniforms: Vec<Option<ShapeUniform>>,
    pub(crate) shapes: Vec<Option<Rc<RefCell<ShapePrimitive>>>>,
    pub(crate) shape_meta: Vec<WgpuShapeDescriptor>,
    pub(crate) group_ids: Vec<ShapeId>,
    pub(crate) current_frame: Option<WgpuFrame>,
    pub(crate) cached_batches: Vec<CachedDrawBatch>,
    pub(crate) batches_dirty: bool,
    pub(crate) has_shadows: bool,
    pub(crate) max_shadow_spread: f32,
    pub(crate) shadow_renderer: ShadowRenderer,
    pub(crate) backdrop_renderer: crate::backdrop::BackdropRenderer,
    pub(crate) tessellator: Tessellator,
    pub(crate) last_time_ms: u64,
    pub(crate) active_waves_until: u64,
    pub(crate) background_color: [f32; 4],
}

impl WgpuContext {
    pub async fn init(
        surface: wgpu::Surface<'static>,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        width: u32,
        height: u32,
    ) -> anyhow::Result<WgpuContext> {
        let surface_caps = surface.get_capabilities(&adapter);

        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoNoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let bind_group = BindGroup::new(&device, &queue);
        let pipelines = create_pipelines(&device, &config, &bind_group);

        let geometry_manager = GpuGeometryManager::new(&device);
        let transform_manager =
            GpuTransformManager::new(&device, &bind_group.transform_bind_group_layout);

        let msaa_view = if MSAA_SAMPLE_COUNT > 1 {
            let msaa_texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("MSAA Texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: MSAA_SAMPLE_COUNT,
                dimension: wgpu::TextureDimension::D2,
                format: config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            Some(msaa_texture.create_view(&wgpu::TextureViewDescriptor::default()))
        } else {
            None
        };

        let initial_scene = SceneUniforms {
            current_time: 0.0,
            screen_width: width as f32,
            screen_height: height as f32,
            _pad: 0.0,
            background_color: [15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0, 1.0],
        };
        let scene_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene Uniform Buffer"),
            contents: bytemuck::cast_slice(&[initial_scene]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &bind_group.scene_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: scene_buffer.as_entire_binding(),
            }],
            label: Some("Scene Bind Group"),
        });

        let shadow_renderer = crate::shadow::ShadowRenderer::new(
            &device,
            surface_format,
            MSAA_SAMPLE_COUNT,
            width,
            height,
        );

        let backdrop_renderer = crate::backdrop::BackdropRenderer::new(
            &device,
            surface_format,
            MSAA_SAMPLE_COUNT,
            width,
            height,
        );

        let ref_size = 1.0 / (width as f32).max(height as f32);

        Ok(WgpuContext {
            surface,
            device,
            queue,
            config,
            pipelines,
            geometry_manager,
            transform_manager,
            scene_buffer,
            scene_bind_group,
            bind_group,
            msaa_view,
            text_renderers: HashMap::new(),
            texture_cache: HashMap::new(),
            shape_uniforms: Vec::new(),
            shapes: Vec::new(),
            shape_meta: Vec::new(),
            group_ids: Vec::new(),
            current_frame: None,
            cached_batches: Vec::new(),
            batches_dirty: true,
            has_shadows: false,
            max_shadow_spread: 0.0,
            shadow_renderer,
            backdrop_renderer,
            tessellator: Tessellator::new(n32::from(ref_size)),
            last_time_ms: 0,
            active_waves_until: 0,
            background_color: [15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0, 1.0],
        })
    }
    pub fn get_gpu_transform_segment(
        &self,
        registry: &splash2d_core::engine::geometry::entity_store::EntityRegistry,
        id: ShapeId,
    ) -> Option<GpuTransformSegment> {
        self.transform_manager
            .context()
            .get_transform_segment(registry, id)
    }

    pub fn transform_strategy(&self) -> TransformStrategy {
        self.transform_manager.strategy()
    }

    pub fn set_transform_strategy(&mut self, strategy: TransformStrategy) {
        self.transform_manager.set_strategy(strategy);
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        let mode = if enabled {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn is_vsync(&self) -> bool {
        matches!(
            self.config.present_mode,
            wgpu::PresentMode::AutoVsync | wgpu::PresentMode::Fifo
        )
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.config.width == width && self.config.height == height {
            return;
        }

        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);

        let scene_data = SceneUniforms {
            current_time: self.last_time_ms as f32,
            screen_width: width as f32,
            screen_height: height as f32,
            _pad: 0.0,
            background_color: self.background_color,
        };
        self.queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::cast_slice(&[scene_data]));

        self.shadow_renderer.resize(&self.device, width, height);
        self.backdrop_renderer.resize(&self.device, width, height);

        if MSAA_SAMPLE_COUNT > 1 {
            let msaa_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("MSAA Texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: MSAA_SAMPLE_COUNT,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.msaa_view =
                Some(msaa_texture.create_view(&wgpu::TextureViewDescriptor::default()));
        }
    }

    pub fn init_text_renderer(&mut self, font_name: &str) {
        if self.text_renderers.contains_key(font_name) {
            return;
        }

        self.text_renderers.insert(
            font_name.to_string(),
            RefCell::new(TextRenderer::new(
                &self.device,
                &self.bind_group.texture_bind_group_layout,
                font_name.to_string(),
            )),
        );
    }

    pub fn set_adaptive_tessellation(&mut self, enabled: bool) {
        self.tessellator.adaptive = enabled;
    }

    pub fn is_adaptive_tessellation(&self) -> bool {
        self.tessellator.adaptive
    }

    pub fn reserve_shapes(&mut self, count: usize) {
        if count > self.shapes.capacity() {
            let additional = count - self.shapes.len();
            self.shapes.reserve(additional);
        }
        if count > self.shape_meta.capacity() {
            let additional = count - self.shape_meta.len();
            self.shape_meta.reserve(additional);
        }
        if count > self.shape_uniforms.capacity() {
            let additional = count - self.shape_uniforms.len();
            self.shape_uniforms.reserve(additional);
        }
        self.transform_manager.reserve(count);
        // Average shape has 6 (rect) to 16 (adaptive circle) vertices.
        // 12 vertices per shape avoids allocating an excessive 160MB-320MB buffer upfront
        // on memory-constrained mobile devices, while ensure_vertex_capacity dynamically
        // grows if complex geometries demand more.
        let target_vertices = (count.saturating_mul(12)).min(16_000_000);
        self.geometry_manager.reserve(target_vertices);
    }

    pub fn build_batches_for_shapes(&self, shape_ids: &[ShapeId]) -> Vec<CachedDrawBatch> {
        let mut batches = Vec::new();
        let mut batch_start: Option<u32> = None;
        let mut batch_end: u32 = 0;
        let mut batch_bind_group: Option<wgpu::BindGroup> = None;
        let mut batch_texture_id: Option<u64> = None;
        let mut batch_is_untextured = true;
        let mut batch_has_material = false;
        let mut batch_has_elements = false;
        let mut batch_has_shadow = false;
        let mut batch_is_sharp_shadow = false;
        let mut batch_shadow_spread = 0.0f32;
        let mut batch_is_subtle = false;
        let mut batch_layer: u16 = 0;

        for &shape_id in shape_ids {
            if let Some(Some(shape_uniform)) = self.shape_uniforms.get(shape_id) {
                let start = shape_uniform.shape_range.start;
                let mut end = shape_uniform.shape_range.end;
                let has_material = shape_uniform.has_material;
                let has_elements = shape_uniform.has_elements;
                let shape_layer = self.shape_meta.get(shape_id).map(|m| m.layer).unwrap_or(0);
                let (has_shadow, shadow_spread) = self
                    .transform_manager
                    .transforms()
                    .get(shape_id)
                    .map(|u| {
                        let has = (u.start_shadow_spread > 0.0
                            || u.end_shadow_spread > 0.0
                            || u.start_shadow_offset != [0.0, 0.0]
                            || u.end_shadow_offset != [0.0, 0.0])
                            && (u.start_shadow_color[3] > 0.0 || u.end_shadow_color[3] > 0.0);
                        let spread = u.start_shadow_spread.max(u.end_shadow_spread);
                        (has, spread)
                    })
                    .unwrap_or((false, 0.0));
                let is_sharp_shadow = has_shadow && shadow_spread <= 0.0001;
                let is_subtle = has_shadow && !is_sharp_shadow && shadow_spread <= 0.022;
                // Shapes with physical materials or elemental effects do not render outline strokes
                if !has_material && !has_elements && shape_uniform.stroke_range.end > end {
                    end = shape_uniform.stroke_range.end;
                }

                if end <= start {
                    continue;
                }

                let is_untextured = shape_uniform.texture.is_none();
                let texture_id = shape_uniform.texture_id;

                let can_batch = batch_start.is_some()
                    && start == batch_end
                    && has_material == batch_has_material
                    && has_elements == batch_has_elements
                    && has_shadow == batch_has_shadow
                    && is_sharp_shadow == batch_is_sharp_shadow
                    && is_subtle == batch_is_subtle
                    && shape_layer == batch_layer
                    && if is_untextured {
                        batch_is_untextured
                    } else {
                        !batch_is_untextured
                            && texture_id.is_some()
                            && batch_texture_id == texture_id
                    };

                if can_batch {
                    batch_end = end;
                    batch_shadow_spread = batch_shadow_spread.max(shadow_spread);
                } else {
                    if let Some(b_start) = batch_start {
                        let bind_group = if batch_is_untextured {
                            self.bind_group.default_texture_bind_group.clone()
                        } else {
                            batch_bind_group.take().unwrap()
                        };
                        batches.push(CachedDrawBatch {
                            start: b_start,
                            end: batch_end,
                            is_untextured: batch_is_untextured,
                            has_material: batch_has_material,
                            has_elements: batch_has_elements,
                            has_shadow: batch_has_shadow,
                            is_sharp_shadow: batch_is_sharp_shadow,
                            shadow_spread: batch_shadow_spread,
                            bind_group,
                            layer: batch_layer,
                        });
                    }
                    batch_start = Some(start);
                    batch_end = end;
                    batch_bind_group = shape_uniform.texture_bind_group.clone();
                    batch_texture_id = texture_id;
                    batch_is_untextured = is_untextured;
                    batch_has_material = has_material;
                    batch_has_elements = has_elements;
                    batch_has_shadow = has_shadow;
                    batch_is_sharp_shadow = is_sharp_shadow;
                    batch_shadow_spread = shadow_spread;
                    batch_is_subtle = is_subtle;
                    batch_layer = shape_layer;
                }
            }
        }

        if let Some(b_start) = batch_start {
            let bind_group = if batch_is_untextured {
                self.bind_group.default_texture_bind_group.clone()
            } else {
                batch_bind_group.unwrap()
            };
            batches.push(CachedDrawBatch {
                start: b_start,
                end: batch_end,
                is_untextured: batch_is_untextured,
                has_material: batch_has_material,
                has_elements: batch_has_elements,
                has_shadow: batch_has_shadow,
                is_sharp_shadow: batch_is_sharp_shadow,
                shadow_spread: batch_shadow_spread,
                bind_group,
                layer: batch_layer,
            });
        }

        batches
    }
}
