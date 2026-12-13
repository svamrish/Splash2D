use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::{geometry::shapes::image::Image, sys::constants};
use wgpu::util::DeviceExt;

impl GpuShapeTrait for Image {
    fn get_texture_id(&self) -> Option<u64> {
        if self.get_data().is_empty() {
            None
        } else {
            Some(self.get_hash())
        }
    }

    fn get_texture(
        &self,
        wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        if self.get_data().is_empty() {
            return (None, None);
        }

        let hash = self.get_hash();
        if let Some((texture, bind_group)) = wgpu_context.texture_cache.get(&hash) {
            return (Some(texture.clone()), Some(bind_group.clone()));
        }

        let device = &wgpu_context.device;
        let queue = &wgpu_context.queue;

        let width = self
            .size
            .width
            .scale(wgpu_context.config.width as f32)
            .round() as u32;
        let mut height = self
            .size
            .height
            .scale(wgpu_context.config.height as f32)
            .round() as u32;

        let natural_len = self.get_data().len();
        if (width * height * 4) as usize != natural_len && width > 0 {
            let total_pixels = natural_len / 4;
            if total_pixels.is_multiple_of(width as usize) {
                height = (total_pixels / (width as usize)) as u32;
            }
        }

        let texture_size = wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        };

        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Image Texture"),
                size: texture_size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            self.get_data(),
        );

        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &wgpu_context.bind_group.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(
                        &wgpu_context.bind_group.white_sampler,
                    ),
                },
            ],
            label: Some("Image Bind Group"),
        });

        wgpu_context
            .texture_cache
            .insert(hash, (texture.clone(), bind_group.clone()));

        (Some(texture), Some(bind_group))
    }

    fn get_vertices(&self, _wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        let left = 0.0;
        let right = self.size.width.value * 2.0;
        let top = 0.0;
        let bottom = -self.size.height.value * 2.0;

        let color = constants::DEFAULT_FILL_COLOR.to_float_array();

        let vertices = vec![
            // Triangle 1
            Vertex::new([left, top, 0.0], color, [0.0, 0.0]),
            Vertex::new([right, top, 0.0], color, [1.0, 0.0]),
            Vertex::new([left, bottom, 0.0], color, [0.0, 1.0]),
            // Triangle 2
            Vertex::new([right, top, 0.0], color, [1.0, 0.0]),
            Vertex::new([right, bottom, 0.0], color, [1.0, 1.0]),
            Vertex::new([left, bottom, 0.0], color, [0.0, 1.0]),
        ];

        [vertices, vec![]]
    }
}
