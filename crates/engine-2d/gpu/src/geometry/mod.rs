pub mod arc;
pub mod ellipse;
pub mod group;
pub mod image;
pub mod line;
pub mod path;
pub mod rectangle;
pub mod sprite;
pub mod text;

use crate::vertex::Vertex;
use crate::wgpu_context::WgpuContext;
use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;

pub trait GpuShapeTrait {
    fn get_vertices(&self, _wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        [Vec::new(), Vec::new()]
    }

    fn get_texture(
        &self,
        _wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        (None, None)
    }

    fn is_text_shape(&self) -> bool {
        false
    }

    fn get_uv_offset(&self) -> [f32; 2] {
        [0.0, 0.0]
    }

    fn get_texture_id(&self) -> Option<u64> {
        None
    }
}

impl GpuShapeTrait for ShapePrimitive {
    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        splash2d_core::apply_shape_method!(self, get_vertices, wgpu_context)
    }

    fn get_texture(
        &self,
        wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        splash2d_core::apply_shape_method!(self, get_texture, wgpu_context)
    }

    fn is_text_shape(&self) -> bool {
        splash2d_core::apply_shape_method!(self, is_text_shape)
    }

    fn get_uv_offset(&self) -> [f32; 2] {
        splash2d_core::apply_shape_method!(self, get_uv_offset)
    }

    fn get_texture_id(&self) -> Option<u64> {
        splash2d_core::apply_shape_method!(self, get_texture_id)
    }
}
