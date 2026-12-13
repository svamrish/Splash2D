use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::path::{Path, PathCommand},
    },
    gfx::tessellation::get_subpaths,
    math::coords::{Extent, NormVector, Scalable, Vector},
};

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

use super::{
    compute_pivot_affine_with_skew, is_identity_linear_transform_with_skew, scale_min_px,
    CanvasShapeRenderContext, CanvasShapeTrait,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgArcCenterParams {
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
    pub rotation: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub anticlockwise: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn svg_arc_to_center_params(
    start: Vector,
    end: Vector,
    rx_in: f32,
    ry_in: f32,
    x_axis_rotation: f32,
    large_arc_flag: bool,
    sweep_flag: bool,
) -> Option<SvgArcCenterParams> {
    if (start.x - end.x).abs() < 1e-6 && (start.y - end.y).abs() < 1e-6 {
        return None;
    }

    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx <= 1e-6 || ry <= 1e-6 {
        return None;
    }

    let cos_rot = x_axis_rotation.cos();
    let sin_rot = x_axis_rotation.sin();

    let dx2 = (start.x - end.x) * 0.5;
    let dy2 = (start.y - end.y) * 0.5;
    let x1p = cos_rot * dx2 + sin_rot * dy2;
    let y1p = -sin_rot * dx2 + cos_rot * dy2;

    let x1p_sq = x1p * x1p;
    let y1p_sq = y1p * y1p;

    // SVG F.6.6: Scale up out-of-range radii so the ellipse reaches both endpoints.
    let lambda = x1p_sq / (rx * rx) + y1p_sq / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx_sq = rx * rx;
    let ry_sq = ry * ry;
    let denom = rx_sq * y1p_sq + ry_sq * x1p_sq;
    if denom <= 1e-12 {
        return None;
    }

    let num = (rx_sq * ry_sq - rx_sq * y1p_sq - ry_sq * x1p_sq).max(0.0);
    let mut factor = (num / denom).sqrt();
    if large_arc_flag == sweep_flag {
        factor = -factor;
    }

    let cxp = factor * rx * y1p / ry;
    let cyp = factor * -ry * x1p / rx;

    let mid_x = (start.x + end.x) * 0.5;
    let mid_y = (start.y + end.y) * 0.5;
    let cx = cos_rot * cxp - sin_rot * cyp + mid_x;
    let cy = sin_rot * cxp + cos_rot * cyp + mid_y;

    let vec_angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let len_u = (ux * ux + uy * uy).sqrt();
        let len_v = (vx * vx + vy * vy).sqrt();
        if len_u <= 1e-12 || len_v <= 1e-12 {
            return 0.0;
        }
        let sign = if ux * vy - uy * vx < 0.0 { -1.0 } else { 1.0 };
        let dot = ((ux * vx + uy * vy) / (len_u * len_v)).clamp(-1.0, 1.0);
        sign * dot.acos()
    };

    let vx1 = (x1p - cxp) / rx;
    let vy1 = (y1p - cyp) / ry;
    let vx2 = (-x1p - cxp) / rx;
    let vy2 = (-y1p - cyp) / ry;

    let start_angle = vec_angle(1.0, 0.0, vx1, vy1);
    let mut delta_angle = vec_angle(vx1, vy1, vx2, vy2);

    let two_pi = 2.0 * std::f32::consts::PI;
    if !sweep_flag && delta_angle > 0.0 {
        delta_angle -= two_pi;
    } else if sweep_flag && delta_angle < 0.0 {
        delta_angle += two_pi;
    }

    Some(SvgArcCenterParams {
        cx,
        cy,
        rx,
        ry,
        rotation: x_axis_rotation,
        start_angle,
        end_angle: start_angle + delta_angle,
        anticlockwise: !sweep_flag,
    })
}

fn build_path(
    subpath: &[(usize, &PathCommand)],
    context: &mut Canvas2DCommandBuilder,
    extent: &Extent,
    is_closed: bool,
) {
    let sub_len = subpath.len();
    if sub_len == 0 {
        return;
    }

    let rounded_closed_start = is_closed
        && matches!(
            subpath[0].1,
            PathCommand::Line { radius, .. } if radius.value > 0.0
        );

    let start_index = if rounded_closed_start {
        let first_p = subpath[0].1.get_position();
        let last_p = subpath[sub_len - 1].1.get_position();
        let start_pt = ((last_p + first_p) / 2.0).scale(extent);
        context.move_to(start_pt.x, start_pt.y);
        0
    } else {
        let first_pt = subpath[0].1.get_position().scale(extent);
        context.move_to(first_pt.x, first_pt.y);
        1
    };

    for i in start_index..sub_len {
        let p = subpath[i].1;
        match p {
            PathCommand::Move { position } => {
                context.move_to(
                    position.x.scale(extent.width),
                    position.y.scale(extent.height),
                );
            }
            PathCommand::Line { position, radius } => {
                let pt = position.scale(extent);

                if is_closed {
                    if radius.value > 0.0 {
                        let next_idx = (i + 1) % sub_len;
                        let next_p = subpath[next_idx].1;
                        let n = next_p.get_position().scale(extent);
                        context.arc_to(pt.x, pt.y, n.x, n.y, scale_min_px(radius.value, extent));
                    } else {
                        context.line_to(pt.x, pt.y);
                    }
                } else if radius.value > 0.0 && i + 1 < sub_len {
                    let (_, next_p) = subpath[i + 1];
                    let n = next_p.get_position().scale(extent);
                    context.arc_to(pt.x, pt.y, n.x, n.y, scale_min_px(radius.value, extent));
                } else {
                    context.line_to(pt.x, pt.y);
                }
            }
            PathCommand::Quadratic { control, position } => {
                let c = control.scale(extent);
                let pt = position.scale(extent);
                context.quadratic_curve_to(c.x, c.y, pt.x, pt.y);
            }
            PathCommand::Bezier {
                control1,
                control2,
                position,
            } => {
                let c1 = control1.scale(extent);
                let c2 = control2.scale(extent);
                let pt = position.scale(extent);
                context.bezier_curve_to(c1.x, c1.y, c2.x, c2.y, pt.x, pt.y);
            }
            PathCommand::Arc {
                radius_x,
                radius_y,
                x_axis_rotation,
                large_arc_flag,
                sweep_flag,
                position,
            } => {
                let (_, prev_p) = subpath[if i == 0 { sub_len - 1 } else { i - 1 }];
                let start = prev_p.get_position().scale(extent);
                let end = position.scale(extent);
                let rx = radius_x.scale(extent.width);
                let ry = radius_y.scale(extent.height);

                if let Some(params) = svg_arc_to_center_params(
                    start,
                    end,
                    rx,
                    ry,
                    *x_axis_rotation,
                    *large_arc_flag,
                    *sweep_flag,
                ) {
                    context.ellipse(
                        Vector {
                            x: params.cx,
                            y: params.cy,
                        },
                        Vector {
                            x: params.rx,
                            y: params.ry,
                        },
                        params.rotation,
                        params.start_angle,
                        params.end_angle,
                        params.anticlockwise,
                    );
                } else {
                    context.line_to(end.x, end.y);
                }
            }
        }
    }

    if is_closed {
        context.close_path();
    }
}

impl CanvasShapeTrait for Path {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        if self.points.len() < 2 {
            return;
        }

        let extent = render_ctx.extent;
        let pivot = transform.pivot(*origin).scale(extent);
        let origin_scaled = origin.scale(extent);
        if is_identity_linear_transform_with_skew(
            transform.rotation,
            transform.scale.x.value,
            transform.scale.y.value,
            transform.skew.x.value,
            transform.skew.y.value,
        ) {
            let tx = pivot.x - origin_scaled.x;
            let ty = pivot.y - origin_scaled.y;
            if tx.abs() > 1e-4 || ty.abs() > 1e-4 {
                context.translate(tx, ty);
            }
        } else {
            let m = compute_pivot_affine_with_skew(
                pivot,
                origin_scaled,
                transform.rotation,
                transform.scale.x.value,
                transform.scale.y.value,
                transform.skew.x.value,
                transform.skew.y.value,
            );
            context.transform(m[0], m[1], m[2], m[3], m[4], m[5]);
        }

        context.begin_path();

        for subpath in get_subpaths(self) {
            if subpath.is_empty() {
                continue;
            }
            build_path(&subpath, context, extent, self.closed);
        }

        if transform.fill[3] > 0.001 {
            context.fill();
        }

        if transform.stroke_width.value > 0.0 && transform.stroke[3] > 0.0 {
            context.stroke();
        }
    }
}
