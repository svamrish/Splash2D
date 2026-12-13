use crate::geometry::GpuShapeTrait;
use crate::vertex::Vertex;
use crate::wgpu_context::WgpuContext;
use crate::wgpu_util::{ndc_x, ndc_y};
use splash2d_core::geometry::shapes::arc::Arc;
use splash2d_core::gfx::tessellation::get_path_segment_count;
use splash2d_core::math::coords::Extent;
use splash2d_core::sys::constants;

impl GpuShapeTrait for Arc {
    fn get_texture(
        &self,
        _wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        (None, None)
    }

    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        let ndc_radius_x = ndc_x(self.radius);
        let ndc_radius_y = ndc_y(self.radius);

        let segments = get_path_segment_count(
            self.radius,
            self.start_angle,
            self.end_angle,
            2,
            &Extent::new(
                wgpu_context.config.width as f32,
                wgpu_context.config.height as f32,
            ),
        );

        let vertices = create_arc_vertices(
            ndc_radius_x,
            ndc_radius_y,
            self.start_angle,
            self.end_angle,
            segments,
            constants::DEFAULT_FILL_COLOR.to_float_array(),
        );

        let stroke_vertices = create_arc_stroke(
            ndc_radius_x,
            ndc_radius_y,
            self.start_angle,
            self.end_angle,
            segments,
            constants::DEFAULT_STROKE_COLOR.to_float_array(),
        );

        [vertices, stroke_vertices]
    }
}

fn create_arc_vertices(
    ndc_size_1: f32,
    ndc_size_2: f32,
    start_angle: f32,
    end_angle: f32,
    segments: u32,
    color: [f32; 4],
) -> Vec<Vertex> {
    let mut vertices = Vec::new();
    let center = Vertex::new([0.0, 0.0, 0.0], color, [0.0, 0.0]);

    let start = start_angle;
    let end = end_angle;
    let delta = end - start;
    let step = delta / segments as f32;

    for i in 0..segments {
        let angle1 = start + step * i as f32;
        let angle2 = start + step * (i + 1) as f32;

        let v1 = Vertex::new(
            [ndc_size_1 * angle1.cos(), ndc_size_2 * angle1.sin(), 0.0],
            color,
            [0.0, 0.0],
        );
        let v2 = Vertex::new(
            [ndc_size_1 * angle2.cos(), ndc_size_2 * angle2.sin(), 0.0],
            color,
            [0.0, 0.0],
        );

        vertices.push(center);
        vertices.push(v1);
        vertices.push(v2);
    }

    vertices
}

fn create_arc_stroke(
    ndc_size_1: f32,
    ndc_size_2: f32,
    start_angle: f32,
    end_angle: f32,
    segments: u32,
    color: [f32; 4],
) -> Vec<Vertex> {
    let mut vertices = Vec::new();

    let start = start_angle;
    let end = end_angle;
    let delta = end - start;
    let step = delta / segments as f32;

    for i in 0..segments {
        let angle1 = start + step * i as f32;
        let angle2 = start + step * (i + 1) as f32;

        let v1 = Vertex::new(
            [ndc_size_1 * angle1.cos(), ndc_size_2 * angle1.sin(), 0.0],
            color,
            [0.0, 0.0],
        );
        let v2 = Vertex::new(
            [ndc_size_1 * angle2.cos(), ndc_size_2 * angle2.sin(), 0.0],
            color,
            [0.0, 0.0],
        );

        // For stroke, we just need the path
        if i == 0 {
            vertices.push(v1);
        }
        vertices.push(v2);
    }

    vertices
}
