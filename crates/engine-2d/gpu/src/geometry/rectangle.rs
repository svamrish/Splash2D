use crate::{geometry::GpuShapeTrait, vertex::Vertex, wgpu_context::WgpuContext};
use splash2d_core::{
    geometry::shapes::rect::Rectangle,
    sys::constants::{DEFAULT_FILL_COLOR, DEFAULT_STROKE_COLOR},
};

pub fn triangulate_quad(vertices: [[f32; 2]; 4], color: [f32; 4]) -> Vec<Vertex> {
    let tl = [vertices[0][0], vertices[0][1], 0.0];
    let tr = [vertices[1][0], vertices[1][1], 0.0];
    let bl = [vertices[2][0], vertices[2][1], 0.0];
    let br = [vertices[3][0], vertices[3][1], 0.0];

    let uv_scale = std::f32::consts::FRAC_1_SQRT_2;
    vec![
        // Triangle 1
        Vertex::new(tl, color, [-uv_scale, uv_scale]),
        Vertex::new(tr, color, [uv_scale, uv_scale]),
        Vertex::new(br, color, [uv_scale, -uv_scale]),
        // Triangle 2
        Vertex::new(br, color, [uv_scale, -uv_scale]),
        Vertex::new(bl, color, [-uv_scale, -uv_scale]),
        Vertex::new(tr, color, [uv_scale, uv_scale]),
    ]
}

pub fn create_rect_vertices(
    start_ndc: [f32; 2],
    end_ndc: [f32; 2],
    color: [f32; 4],
) -> Vec<Vertex> {
    let left = start_ndc[0];
    let right = end_ndc[0];
    let top = start_ndc[1];
    let bottom = end_ndc[1];
    triangulate_quad(
        [[left, top], [right, top], [right, bottom], [left, bottom]],
        color,
    )
}

impl GpuShapeTrait for Rectangle {
    fn get_texture(
        &self,
        _wgpu_context: &mut WgpuContext,
    ) -> (Option<wgpu::Texture>, Option<wgpu::BindGroup>) {
        (None, None)
    }

    fn get_vertices(&self, wgpu_context: &mut WgpuContext) -> [Vec<Vertex>; 2] {
        use lyon_path::{builder::SvgPathBuilder, math::point, Path as LyonPath};
        use lyon_tessellation::{
            BuffersBuilder, FillOptions, FillTessellator, FillVertex, VertexBuffers,
        };

        let w = self.width.value;
        let h = self.height.value;
        let screen_w = wgpu_context.config.width as f32;
        let screen_h = wgpu_context.config.height as f32;

        let min_dim = screen_w.min(screen_h) * 0.5;
        let mut r_px = self.radius.value * min_dim;
        let w_px = w * screen_w;
        let h_px = h * screen_h;
        r_px = r_px.max(0.0).min(w_px * 0.5).min(h_px * 0.5);

        let rx = if screen_w > 0.0 { r_px / screen_w } else { 0.0 };
        let ry = if screen_h > 0.0 { r_px / screen_h } else { 0.0 };

        let mut builder = LyonPath::builder().with_svg();
        if r_px <= 0.001 {
            builder.move_to(point(0.0, 0.0));
            builder.line_to(point(w, 0.0));
            builder.line_to(point(w, h));
            builder.line_to(point(0.0, h));
            builder.line_to(point(0.0, 0.0));
            builder.close();
        } else {
            builder.move_to(point(rx, 0.0));
            builder.line_to(point(w - rx, 0.0));
            builder.arc_to(
                lyon_path::math::vector(rx, ry),
                lyon_path::math::Angle::radians(0.0),
                lyon_path::ArcFlags {
                    large_arc: false,
                    sweep: true,
                },
                point(w, ry),
            );
            builder.line_to(point(w, h - ry));
            builder.arc_to(
                lyon_path::math::vector(rx, ry),
                lyon_path::math::Angle::radians(0.0),
                lyon_path::ArcFlags {
                    large_arc: false,
                    sweep: true,
                },
                point(w - rx, h),
            );
            builder.line_to(point(rx, h));
            builder.arc_to(
                lyon_path::math::vector(rx, ry),
                lyon_path::math::Angle::radians(0.0),
                lyon_path::ArcFlags {
                    large_arc: false,
                    sweep: true,
                },
                point(0.0, h - ry),
            );
            builder.line_to(point(0.0, ry));
            builder.arc_to(
                lyon_path::math::vector(rx, ry),
                lyon_path::math::Angle::radians(0.0),
                lyon_path::ArcFlags {
                    large_arc: false,
                    sweep: true,
                },
                point(rx, 0.0),
            );
            builder.close();
        }
        let lyon_path = builder.build();

        let to_vertex = |pos: lyon_path::math::Point, color: [f32; 4]| -> Vertex {
            let vx = pos.x * 2.0;
            let vy = -pos.y * 2.0;

            let u = if w > 0.0 { (pos.x / w) - 0.5 } else { 0.0 };
            let v = if h > 0.0 { 0.5 - (pos.y / h) } else { 0.0 };

            Vertex::new([vx, vy, 0.0], color, [u, v])
        };

        let shape_size = splash2d_core::math::n32::from(w_px.max(h_px));
        let tolerance = wgpu_context.tessellator.calculate_tolerance(shape_size);

        let mut geometry: VertexBuffers<lyon_path::math::Point, u16> = VertexBuffers::new();
        let mut fill_tessellator = FillTessellator::new();
        let options = FillOptions::default().with_tolerance(tolerance);

        let mut fill_vertices = Vec::new();
        let mut stroke_vertices = Vec::new();

        let fill_color = DEFAULT_FILL_COLOR.to_float_array();
        let stroke_color = DEFAULT_STROKE_COLOR.to_float_array();

        if fill_tessellator
            .tessellate_path(
                &lyon_path,
                &options,
                &mut BuffersBuilder::new(&mut geometry, |vertex: FillVertex| vertex.position()),
            )
            .is_ok()
        {
            for index in geometry.indices {
                let p = geometry.vertices[index as usize];
                fill_vertices.push(to_vertex(p, fill_color));
            }
        }

        use lyon_path::iterator::PathIterator;
        for event in lyon_path.iter().flattened(tolerance) {
            match event {
                lyon_path::Event::Begin { at } | lyon_path::Event::Line { to: at, .. } => {
                    stroke_vertices.push(to_vertex(at, stroke_color));
                }
                lyon_path::Event::End { last, first, close } => {
                    if close && (first.x - last.x).hypot(first.y - last.y) > 1e-5 {
                        stroke_vertices.push(to_vertex(first, stroke_color));
                    }
                    stroke_vertices.push(Vertex::new(
                        [f32::NAN, f32::NAN, f32::NAN],
                        stroke_color,
                        [0.0, 0.0],
                    ));
                }
                _ => {}
            }
        }

        [fill_vertices, stroke_vertices]
    }

    fn is_text_shape(&self) -> bool {
        false
    }

    fn get_uv_offset(&self) -> [f32; 2] {
        [0.0, 0.0]
    }
}
