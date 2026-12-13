use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::engine::geometry::text::Text;
use splash2d_core::math::norm::n32;

impl GpuShapeTrait for Text {
    fn is_text_shape(&self) -> bool {
        true
    }

    fn get_texture_id(&self) -> Option<u64> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        self.font.hash(&mut hasher);
        Some(hasher.finish())
    }

    fn get_texture(
        &self,
        wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        wgpu_context.init_text_renderer(&self.font);
        let text_renderer = wgpu_context.text_renderers.get(&self.font).unwrap();
        (
            Some(text_renderer.borrow().atlas_texture.clone()),
            Some(text_renderer.borrow().bind_group.clone()),
        )
    }

    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        wgpu_context.init_text_renderer(&self.font);
        let text_renderer = wgpu_context.text_renderers.get(&self.font).unwrap();
        let mut tr = text_renderer.borrow_mut();

        if self.width.get().value == 0.0 || self.height.get().value == 0.0 {
            let raw_size = self.size as f32;
            let size_px = ((raw_size / 2.0).round() * 2.0).max(4.0);

            let mut width_px = 0.0_f32;
            let mut max_h = 0.0_f32;
            for ch in self.content.chars() {
                let metrics = tr.font.metrics(ch, size_px);
                width_px += metrics.advance_width;
                if metrics.height as f32 > max_h {
                    max_h = metrics.height as f32;
                }
            }
            let height_px = size_px.max(max_h);

            self.width
                .set(n32::new(width_px, wgpu_context.config.width as f32));
            self.height
                .set(n32::new(height_px, wgpu_context.config.height as f32));
        }

        let vertices = tr.generate_vertices(
            self,
            &wgpu_context.queue,
            wgpu_context.config.width as f32,
            wgpu_context.config.height as f32,
        );

        [vertices, vec![]]
    }
}
