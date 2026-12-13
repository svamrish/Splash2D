use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::{
    engine::geometry::shape_trait::PathTrait,
    geometry::shapes::ellipse::Ellipse,
    sys::constants::{DEFAULT_FILL_COLOR, DEFAULT_STROKE_COLOR},
};

impl GpuShapeTrait for Ellipse {
    fn get_texture(
        &self,
        _wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        (None, None)
    }

    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        let path = self.get_path().borrow().clone();
        wgpu_context.tessellator.tesellate(
            &path,
            DEFAULT_FILL_COLOR.to_float_array(),
            DEFAULT_STROKE_COLOR.to_float_array(),
        )
    }
}
