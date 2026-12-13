use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::{
    engine::geometry::path::Path,
    sys::constants::{DEFAULT_FILL_COLOR, DEFAULT_STROKE_COLOR},
};

impl GpuShapeTrait for Path {
    fn get_texture(
        &self,
        _wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        (None, None)
    }

    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        wgpu_context.tessellator.tesellate(
            self,
            DEFAULT_FILL_COLOR.to_float_array(),
            DEFAULT_STROKE_COLOR.to_float_array(),
        )
    }
}
