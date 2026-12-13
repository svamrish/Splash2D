use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::engine::geometry::group::Group;

impl GpuShapeTrait for Group {
    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        let mut all_shape_vertices = Vec::new();
        let mut all_stroke_vertices = Vec::new();

        for i in 0..self.shapes.len() {
            if let Some(child) = &self.shapes[i] {
                let child_shape = child.borrow();
                let [mut shape_vertices, mut stroke_vertices] =
                    child_shape.get_vertices(wgpu_context);

                if let Some(transform) = self.entities.get_transform(i) {
                    let origin = self.entities.get_origin(i).unwrap_or_default();

                    let s = (-transform.rotation).sin();
                    let c = (-transform.rotation).cos();

                    let ox = origin.x.value * 2.0;
                    let oy = origin.y.value * -2.0;
                    let tx = transform.position.x.value * 2.0;
                    let ty = transform.position.y.value * -2.0;

                    let sx = transform.scale.x.value;
                    let sy = transform.scale.y.value;

                    let apply = |v: &mut Vertex, color: [f32; 4]| {
                        v.color = color;

                        let px = v.position[0] - ox;
                        let py = v.position[1] - oy;

                        let scaled_x = px * sx;
                        let scaled_y = py * sy;

                        let rot_x = scaled_x * c - scaled_y * s;
                        let rot_y = scaled_y * c + scaled_x * s;

                        v.position[0] = rot_x + tx + ox;
                        v.position[1] = rot_y + ty + oy;
                    };

                    for v in &mut shape_vertices {
                        apply(v, transform.fill);
                    }
                    for v in &mut stroke_vertices {
                        apply(v, transform.stroke);
                    }
                }

                all_shape_vertices.extend(shape_vertices);
                all_stroke_vertices.extend(stroke_vertices);
            }
        }

        [all_shape_vertices, all_stroke_vertices]
    }

    fn get_texture(
        &self,
        _wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        (None, None)
    }
}
