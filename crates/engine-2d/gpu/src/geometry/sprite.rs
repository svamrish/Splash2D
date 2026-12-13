use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::{geometry::shapes::sprite::Sprite, sys::constants};

impl GpuShapeTrait for Sprite {
    fn get_texture_id(&self) -> Option<u64> {
        self.base.get_texture_id()
    }

    fn get_texture(
        &self,
        wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        // Delegate to base image
        self.base.get_texture(wgpu_context)
    }

    fn get_uv_offset(&self) -> [f32; 2] {
        if let Some(offset) = self.offsets.get(self.index as usize) {
            let u_min = offset.x.value;
            let v_min = offset.y.value;
            [u_min, v_min]
        } else {
            [0.0, 0.0]
        }
    }

    fn get_vertices(&self, _wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        let left = 0.0;
        let right = self.size.width.value * 2.0;
        let top = 0.0;
        let bottom = -self.size.height.value * 2.0;

        let color = constants::DEFAULT_FILL_COLOR.to_float_array();

        let u_min = 0.0;
        let v_min = 0.0;
        let u_max = self.block_size.width.value / self.base.size.width.value;
        let v_max = self.block_size.height.value / self.base.size.height.value;

        let vertices = vec![
            // Triangle 1
            Vertex::new([left, top, 0.0], color, [u_min, v_min]),
            Vertex::new([right, top, 0.0], color, [u_max, v_min]),
            Vertex::new([left, bottom, 0.0], color, [u_min, v_max]),
            // Triangle 2
            Vertex::new([right, top, 0.0], color, [u_max, v_min]),
            Vertex::new([right, bottom, 0.0], color, [u_max, v_max]),
            Vertex::new([left, bottom, 0.0], color, [u_min, v_max]),
        ];

        [vertices, vec![]]
    }
}
