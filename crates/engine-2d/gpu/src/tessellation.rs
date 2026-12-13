use lyon_path::{
    builder::SvgPathBuilder,
    math::{point, Point},
    Path as LyonPath,
};
use lyon_tessellation::{BuffersBuilder, FillOptions, FillTessellator, FillVertex, VertexBuffers};

use crate::vertex::Vertex;
use splash2d_core::{
    engine::geometry::{
        path::{Path, PathCommand},
        shape_trait::DimensionTrait,
    },
    gfx::tessellation::get_subpaths,
    math::{coords::NormVector, n32},
};

/// Configuration for dynamic tessellation tolerance based on shape size.
///
/// Tessellation converts continuous vector curves into discrete linear segments and triangles.
/// The tolerance defines the maximum allowable chord error (deviation between the true curve and
/// the linear approximation). Smaller shapes require less precision (higher tolerance) because sub-pixel
/// detail is imperceptible, whereas larger shapes require higher precision (lower tolerance) to avoid
/// visible polygonal faceting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tessellator {
    /// Lower bound of tolerance, applied to shapes of size >= `max_size` (default: 0.0001).
    pub min_tolerance: n32,
    /// Upper bound of tolerance, applied to shapes of size <= `min_size` (default: 0.1).
    pub max_tolerance: n32,
    /// Size threshold in pixels below which `max_tolerance` is used (default: 1.0).
    pub min_size: n32,
    /// Size threshold in pixels above which `min_tolerance` is used (default: 50.0).
    pub max_size: n32,
    /// Whether adaptive tessellation is enabled (default: false). When false, fixed 0.0001 is used.
    pub adaptive: bool,
}

impl Tessellator {
    /// Creates a new configuration with the specified min and max tolerances and default sizes (1.0 to 50.0 px).
    pub fn new(ref_size: n32) -> Self {
        Self {
            min_tolerance: n32::from(0.00001),
            max_tolerance: n32::from(0.001),
            min_size: ref_size,
            max_size: ref_size * 500.0,
            adaptive: false,
        }
    }

    /// Sets whether adaptive tessellation is enabled.
    pub fn set_adaptive(&mut self, adaptive: bool) {
        self.adaptive = adaptive;
    }

    /// Returns whether adaptive tessellation is enabled.
    pub fn is_adaptive(&self) -> bool {
        self.adaptive
    }

    /// - When adaptive tessellation is off, yields the fixed tolerance of 0.0001.
    /// - When adaptive tessellation is on:
    ///   - For shapes near or below `min_size`, yields `max_tolerance`.
    ///   - For shapes at or above `max_size`, yields `min_tolerance`.
    ///   - For intermediate sizes, maintains a proportional linear ratio between tolerances.
    pub fn calculate_tolerance(&self, shape_size: n32) -> f32 {
        if !self.adaptive {
            return 0.0001;
        }
        let tolerance = if shape_size <= self.min_size {
            self.max_tolerance
        } else if shape_size >= self.max_size {
            self.min_tolerance
        } else {
            let ratio = shape_size / self.max_size;
            self.max_tolerance - (ratio * (self.max_tolerance - self.min_tolerance))
        };
        tolerance.value
    }

    pub fn tesellate(
        &self,
        path_obj: &Path,
        fill_color: [f32; 4],
        stroke_color: [f32; 4],
    ) -> [Vec<Vertex>; 2] {
        let (w, h) = path_obj.get_wh();
        let shape_size = w.max(h);
        let tolerance = if self.adaptive {
            self.calculate_tolerance(shape_size)
        } else {
            0.0001
        };

        let mut fill_vertices = Vec::new();
        let mut stroke_vertices = Vec::new();
        let points_len = path_obj.points.len();

        if points_len < 2 {
            return [fill_vertices, stroke_vertices];
        }

        let mut builder = LyonPath::builder().with_svg();

        let get_corner_points = |p_pos: NormVector,
                                 radius: f32,
                                 prev_p_pos: NormVector,
                                 next_p_pos: NormVector|
         -> Option<(Point, bool, Point)> {
            if radius <= 0.0 {
                return None;
            }

            let v1 = prev_p_pos - p_pos;
            let len1 = v1.length();
            let nv1 = v1 / len1;

            let v2 = next_p_pos - p_pos;
            let len2 = v2.length();
            let nv2 = v2 / len2;

            if len1 == 0.0 || len2 == 0.0 {
                return None;
            }

            let angle = (nv1.x * nv2.x + nv1.y * nv2.y)
                .value
                .clamp(-1.0, 1.0)
                .acos();
            let half_angle = angle / 2.0;
            let d = radius / half_angle.tan();

            let t1 = p_pos + nv1 * d;
            let t2 = p_pos + nv2 * d;

            let cross = v1.x * v2.y - v1.y * v2.x;
            let sweep = cross.value < 0.0;

            Some((
                point(t1.x.value, t1.y.value),
                sweep,
                point(t2.x.value, t2.y.value),
            ))
        };

        for subpath in get_subpaths(path_obj) {
            let sub_len = subpath.len();
            if sub_len == 0 {
                continue;
            }

            let get_start_point = || -> Point {
                let (_, p) = subpath[0];
                match p {
                    PathCommand::Move { position } => point(position.x.value, position.y.value),
                    PathCommand::Line { position, radius } => {
                        if radius.value > 0.0 {
                            let prev_idx = sub_len - 1;
                            let next_idx = 1 % sub_len;
                            if !path_obj.closed && sub_len < 2 {
                                return point(position.x.value, position.y.value);
                            }
                            let prev_p = subpath[prev_idx].1;
                            let next_p = subpath[next_idx].1;
                            if let Some((_, _, t2)) = get_corner_points(
                                *position,
                                radius.value,
                                prev_p.get_position(),
                                next_p.get_position(),
                            ) {
                                return t2;
                            }
                        }
                        point(position.x.value, position.y.value)
                    }
                    PathCommand::Quadratic {
                        control: _,
                        position,
                    } => point(position.x.value, position.y.value),
                    PathCommand::Bezier {
                        control1: _,
                        control2: _,
                        position,
                    } => point(position.x.value, position.y.value),
                    PathCommand::Arc { position, .. } => point(position.x.value, position.y.value),
                }
            };

            builder.move_to(get_start_point());

            let loop_end = if path_obj.closed {
                sub_len + 1
            } else {
                sub_len
            };
            for i in 1..loop_end {
                let actual_i = i % sub_len;
                let (_, p) = subpath[actual_i];

                match p {
                    PathCommand::Move { position } => {
                        builder.line_to(point(position.x.value, position.y.value));
                    }
                    PathCommand::Line { position, radius } => {
                        let is_end = !path_obj.closed && i == sub_len - 1;
                        if radius.value > 0.0 && !is_end {
                            let prev_idx = if actual_i == 0 {
                                sub_len - 1
                            } else {
                                actual_i - 1
                            };
                            let next_idx = (actual_i + 1) % sub_len;

                            let prev_p = subpath[prev_idx].1;
                            let next_p = subpath[next_idx].1;

                            if let Some((t1, sweep, t2)) = get_corner_points(
                                *position,
                                radius.value,
                                prev_p.get_position(),
                                next_p.get_position(),
                            ) {
                                builder.line_to(t1);
                                builder.arc_to(
                                    lyon_path::math::vector(radius.value, radius.value),
                                    lyon_path::math::Angle::radians(0.0),
                                    lyon_path::ArcFlags {
                                        large_arc: false,
                                        sweep,
                                    },
                                    t2,
                                );
                            } else {
                                builder.line_to(point(position.x.value, position.y.value));
                            }
                        } else {
                            builder.line_to(point(position.x.value, position.y.value));
                        }
                    }
                    PathCommand::Quadratic { control, position } => {
                        builder.quadratic_bezier_to(
                            point(control.x.value, control.y.value),
                            point(position.x.value, position.y.value),
                        );
                    }
                    PathCommand::Bezier {
                        control1,
                        control2,
                        position,
                    } => {
                        builder.cubic_bezier_to(
                            point(control1.x.value, control1.y.value),
                            point(control2.x.value, control2.y.value),
                            point(position.x.value, position.y.value),
                        );
                    }
                    PathCommand::Arc {
                        radius_x,
                        radius_y,
                        x_axis_rotation,
                        large_arc_flag,
                        sweep_flag,
                        position,
                    } => {
                        builder.arc_to(
                            lyon_path::math::vector(radius_x.value, radius_y.value),
                            lyon_path::math::Angle::radians(*x_axis_rotation),
                            lyon_path::ArcFlags {
                                large_arc: *large_arc_flag,
                                sweep: *sweep_flag,
                            },
                            point(position.x.value, position.y.value),
                        );
                    }
                }
            }

            if path_obj.closed {
                builder.close();
            }
        }
        let path = builder.build();

        let (min_pos, max_pos) = path_obj.get_minmax_xy();
        let vertex_min_x = min_pos.x.value * 2.0;
        let vertex_max_x = max_pos.x.value * 2.0;
        // Note: Y is inverted in vertex generation
        let vertex_min_y = -max_pos.y.value * 2.0;
        let vertex_max_y = -min_pos.y.value * 2.0;

        let width = vertex_max_x - vertex_min_x;
        let height = vertex_max_y - vertex_min_y;

        let to_vertex = |pos: Point, color: [f32; 4]| -> Vertex {
            let vx = pos.x * 2.0;
            let vy = -pos.y * 2.0;

            let u = if width > 0.0 {
                (vx - vertex_min_x) / width - 0.5
            } else {
                0.0
            };
            let v = if height > 0.0 {
                (vy - vertex_min_y) / height - 0.5
            } else {
                0.0
            };

            Vertex::new([vx, vy, 0.0], color, [u, v])
        };

        //let tolerance = tolerance.max(1e-6);

        // Fill (Canvas 2D always fills paths, even if they aren't explicitly closed)
        let mut geometry: VertexBuffers<Point, u16> = VertexBuffers::new();
        let mut fill_tessellator = FillTessellator::new();
        let options = FillOptions::default().with_tolerance(tolerance);

        if fill_tessellator
            .tessellate_path(
                &path,
                &options,
                &mut BuffersBuilder::new(&mut geometry, |vertex: FillVertex| vertex.position()),
            )
            .is_ok()
        {
            // Unroll indexed format to flat vector since wgpu_context uses `draw(start..end, 0..1)`
            // and primitive topology is TriangleList
            for index in geometry.indices {
                let p = geometry.vertices[index as usize];
                fill_vertices.push(to_vertex(p, fill_color));
            }
        }

        // Generate Stroke points for the LineStrip, inserting NAN breaks between subpaths
        // Note: we need the PathIterator trait to use `flattened`
        use lyon_path::iterator::PathIterator;
        for event in path.iter().flattened(tolerance) {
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
}
