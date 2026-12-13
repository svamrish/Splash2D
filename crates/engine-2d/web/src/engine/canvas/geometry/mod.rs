use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::{path::PathCommand, shape_primitive::ShapePrimitive, text::TextAlign},
        material::PrincipledBsdf,
    },
    math::{
        coords::{Extent, NormVector, Scalable, Vector},
        norm::n32,
    },
};

use crate::engine::canvas::{command_context::Canvas2DCommandBuilder, paint::CanvasPaint};

pub mod arc;
pub mod ellipse;
pub mod group;
pub mod image;
pub mod line;
pub mod path;
pub mod rectangle;
pub mod sprite;
pub mod text;

/// Exact inverse of `Viewport::normalize_min` (which divides by `min(w, h) * 0.5`).
#[inline]
pub fn scale_min_px(norm_val: f32, extent: &Extent) -> f32 {
    norm_val * extent.width.min(extent.height) * 0.5
}

/// Exact inverse of `Viewport::normalize_width` (which divides by `extent.width`).
#[inline]
pub fn scale_stroke_width(stroke_width: n32, extent: &Extent) -> f32 {
    stroke_width.scale(extent.width)
}

/// Computes the 2D affine matrix `[a, b, c, d, e, f]` equivalent to:
/// `translate(pivot); rotate(rotation); skew(skew_x, skew_y); scale(scale_x, scale_y); translate(-origin_scaled);`
#[inline]
pub fn compute_pivot_affine_with_skew(
    pivot: Vector,
    origin_scaled: Vector,
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
    skew_x: f32,
    skew_y: f32,
) -> [f32; 6] {
    let (sin, cos) = rotation.sin_cos();
    let kx = if skew_x.abs() > 1e-6 {
        skew_x.tan()
    } else {
        0.0
    };
    let ky = if skew_y.abs() > 1e-6 {
        skew_y.tan()
    } else {
        0.0
    };
    let a = (cos - sin * ky) * scale_x;
    let b = (sin + cos * ky) * scale_x;
    let c = (cos * kx - sin) * scale_y;
    let d = (sin * kx + cos) * scale_y;
    let e = pivot.x - (a * origin_scaled.x + c * origin_scaled.y);
    let f = pivot.y - (b * origin_scaled.x + d * origin_scaled.y);
    [a, b, c, d, e, f]
}

/// Computes the 2D affine matrix `[a, b, c, d, e, f]` equivalent to `compute_pivot_affine_with_skew`
/// with zero skew.
#[inline]
pub fn compute_pivot_affine(
    pivot: Vector,
    origin_scaled: Vector,
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
) -> [f32; 6] {
    compute_pivot_affine_with_skew(pivot, origin_scaled, rotation, scale_x, scale_y, 0.0, 0.0)
}

/// Computes the centered 2D affine matrix `[a, b, c, d, e, f]` including skew around `pivot`.
#[inline]
pub fn compute_centered_affine_with_skew(
    pivot: Vector,
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
    skew_x: f32,
    skew_y: f32,
) -> [f32; 6] {
    let (sin, cos) = rotation.sin_cos();
    let kx = if skew_x.abs() > 1e-6 {
        skew_x.tan()
    } else {
        0.0
    };
    let ky = if skew_y.abs() > 1e-6 {
        skew_y.tan()
    } else {
        0.0
    };
    [
        (cos - sin * ky) * scale_x,
        (sin + cos * ky) * scale_x,
        (cos * kx - sin) * scale_y,
        (sin * kx + cos) * scale_y,
        pivot.x,
        pivot.y,
    ]
}

/// Computes the 2D affine matrix `[a, b, c, d, e, f]` for shapes that draw around `-origin_scaled`.
#[inline]
pub fn compute_centered_affine(
    pivot: Vector,
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
) -> [f32; 6] {
    compute_centered_affine_with_skew(pivot, rotation, scale_x, scale_y, 0.0, 0.0)
}

#[inline]
pub fn is_identity_linear_transform_with_skew(
    rotation: f32,
    scale_x: f32,
    scale_y: f32,
    skew_x: f32,
    skew_y: f32,
) -> bool {
    rotation.abs() <= 1e-6
        && (scale_x - 1.0).abs() <= 1e-6
        && (scale_y - 1.0).abs() <= 1e-6
        && skew_x.abs() <= 1e-6
        && skew_y.abs() <= 1e-6
}

#[inline]
pub fn is_identity_linear_transform(rotation: f32, scale_x: f32, scale_y: f32) -> bool {
    is_identity_linear_transform_with_skew(rotation, scale_x, scale_y, 0.0, 0.0)
}

#[inline]
fn transform_local_bounds_to_aabb(
    m: [f32; 6],
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    pad: f32,
    shadow_off: Vector,
) -> [f32; 4] {
    let corners = [
        (min_x, min_y),
        (max_x, min_y),
        (max_x, max_y),
        (min_x, max_y),
    ];
    let mut out_min_x = f32::INFINITY;
    let mut out_min_y = f32::INFINITY;
    let mut out_max_x = f32::NEG_INFINITY;
    let mut out_max_y = f32::NEG_INFINITY;
    for (lx, ly) in corners {
        let wx = m[0] * lx + m[2] * ly + m[4];
        let wy = m[1] * lx + m[3] * ly + m[5];
        out_min_x = out_min_x.min(wx);
        out_min_y = out_min_y.min(wy);
        out_max_x = out_max_x.max(wx);
        out_max_y = out_max_y.max(wy);
    }
    [
        out_min_x - pad + shadow_off.x.min(0.0),
        out_min_y - pad + shadow_off.y.min(0.0),
        out_max_x + pad + shadow_off.x.max(0.0),
        out_max_y + pad + shadow_off.y.max(0.0),
    ]
}

/// Computes a conservative world-space AABB `[min_x, min_y, max_x, max_y]` in logical pixels
/// for viewport frustum culling. Returns `None` for shapes whose bounds are dynamic/unknown
/// (e.g. `Group` or unmeasured `Text`) so they are never falsely culled.
pub fn compute_shape_world_aabb(
    primitive: &ShapePrimitive,
    transform: &Transform,
    origin: &NormVector,
    extent: &Extent,
) -> Option<[f32; 4]> {
    let rot = transform.rotation;
    let sx = transform.scale.x.value;
    let sy = transform.scale.y.value;
    let skx = transform.skew.x.value;
    let sky = transform.skew.y.value;
    let origin_scaled = origin.scale(extent);

    let mut stroke_pad = if transform.stroke_width.value > 0.0 && transform.stroke[3] > 0.0 {
        scale_stroke_width(transform.stroke_width, extent) * 0.5 + 2.0
    } else {
        0.0
    };
    let shadow_pad = if transform.shadow_spread > 0.0 {
        scale_min_px(transform.shadow_spread, extent) * 2.0 + 4.0
    } else {
        0.0
    };
    let shadow_off = if transform.shadow_spread > 0.0 {
        transform.shadow_offset.scale(extent)
    } else {
        Vector::new(0.0, 0.0)
    };

    let (m, min_x, min_y, max_x, max_y, extra_pad) = match primitive {
        ShapePrimitive::Rectangle(rect) => {
            let w = rect.width.scale(extent.width);
            let h = rect.height.scale(extent.height);
            let pos = transform.position.scale(extent);
            let local = pos + origin_scaled;
            let m = compute_centered_affine_with_skew(local, rot, sx, sy, skx, sky);
            (
                m,
                -origin_scaled.x,
                -origin_scaled.y,
                -origin_scaled.x + w,
                -origin_scaled.y + h,
                0.0,
            )
        }
        ShapePrimitive::Image(img) => {
            let w = img.size.width.scale(extent.width);
            let h = img.size.height.scale(extent.height);
            let pos = transform.pivot(*origin).scale(extent);
            let m = compute_centered_affine_with_skew(pos, rot, sx, sy, skx, sky);
            (
                m,
                -origin_scaled.x,
                -origin_scaled.y,
                -origin_scaled.x + w,
                -origin_scaled.y + h,
                0.0,
            )
        }
        ShapePrimitive::Sprite(sprite) => {
            let w = sprite.size.width.scale(extent.width);
            let h = sprite.size.height.scale(extent.height);
            let pos = transform.pivot(*origin).scale(extent);
            let m = compute_centered_affine_with_skew(pos, rot, sx, sy, skx, sky);
            (
                m,
                -origin_scaled.x,
                -origin_scaled.y,
                -origin_scaled.x + w,
                -origin_scaled.y + h,
                0.0,
            )
        }
        ShapePrimitive::Arc(arc) => {
            let r = scale_min_px(arc.radius.value, extent).abs();
            let pivot = transform.pivot(*origin).scale(extent);
            let m = compute_pivot_affine_with_skew(pivot, origin_scaled, rot, sx, sy, skx, sky);
            (m, -r, -r, r, r, 0.0)
        }
        ShapePrimitive::Ellipse(ellipse) => {
            let rad = ellipse.radius.scale(extent);
            let rx = rad.x.abs();
            let ry = rad.y.abs();
            let pivot = transform.pivot(*origin).scale(extent);
            let m = compute_pivot_affine_with_skew(pivot, origin_scaled, rot, sx, sy, skx, sky);
            (m, -rx, -ry, rx, ry, 0.0)
        }
        ShapePrimitive::Line(line) => {
            let start_pos = line.start.scale(extent);
            let end_pos = line.end.scale(extent);
            let center_scaled = ((line.start + line.end) * 0.5).scale(extent);
            let rel_start = start_pos - center_scaled;
            let rel_end = end_pos - center_scaled;
            stroke_pad = stroke_pad
                .max(scale_stroke_width(transform.stroke_width, extent).max(1.0) * 0.5 + 2.0);
            let pivot = transform.pivot(*origin).scale(extent);
            let m = compute_pivot_affine_with_skew(pivot, origin_scaled, rot, sx, sy, skx, sky);
            (
                m,
                rel_start.x.min(rel_end.x),
                rel_start.y.min(rel_end.y),
                rel_start.x.max(rel_end.x),
                rel_start.y.max(rel_end.y),
                0.0,
            )
        }
        ShapePrimitive::Path(path) => {
            if path.points.is_empty() {
                return None;
            }
            let mut lmin_x = f32::INFINITY;
            let mut lmin_y = f32::INFINITY;
            let mut lmax_x = f32::NEG_INFINITY;
            let mut lmax_y = f32::NEG_INFINITY;
            let mut arc_pad = 0.0_f32;
            for cmd in &path.points {
                let pt = cmd.get_position().scale(extent);
                lmin_x = lmin_x.min(pt.x);
                lmin_y = lmin_y.min(pt.y);
                lmax_x = lmax_x.max(pt.x);
                lmax_y = lmax_y.max(pt.y);
                match cmd {
                    PathCommand::Quadratic { control, .. } => {
                        let c = control.scale(extent);
                        lmin_x = lmin_x.min(c.x);
                        lmin_y = lmin_y.min(c.y);
                        lmax_x = lmax_x.max(c.x);
                        lmax_y = lmax_y.max(c.y);
                    }
                    PathCommand::Bezier {
                        control1, control2, ..
                    } => {
                        let c1 = control1.scale(extent);
                        let c2 = control2.scale(extent);
                        lmin_x = lmin_x.min(c1.x).min(c2.x);
                        lmin_y = lmin_y.min(c1.y).min(c2.y);
                        lmax_x = lmax_x.max(c1.x).max(c2.x);
                        lmax_y = lmax_y.max(c1.y).max(c2.y);
                    }
                    PathCommand::Arc {
                        radius_x, radius_y, ..
                    } => {
                        arc_pad = arc_pad
                            .max(radius_x.scale(extent.width).abs())
                            .max(radius_y.scale(extent.height).abs());
                    }
                    _ => {}
                }
            }
            if !lmin_x.is_finite() {
                return None;
            }
            let pivot = transform.pivot(*origin).scale(extent);
            let m = compute_pivot_affine_with_skew(pivot, origin_scaled, rot, sx, sy, skx, sky);
            (m, lmin_x, lmin_y, lmax_x, lmax_y, arc_pad)
        }
        ShapePrimitive::Text(text) => {
            let w_norm = text.width.get().value;
            let h_norm = text.height.get().value;
            if w_norm <= 0.0 || h_norm <= 0.0 {
                return None;
            }
            let w = w_norm * extent.width;
            let h = h_norm * extent.height;
            let (lx0, lx1) = match text.alignment {
                TextAlign::Left => (0.0, w),
                TextAlign::Center => (-w * 0.5, w * 0.5),
                TextAlign::Right => (-w, 0.0),
            };
            let ly0 = -h * 0.5;
            let ly1 = h * 0.5;
            let pivot = transform.pivot(*origin).scale(extent);
            let m = compute_pivot_affine_with_skew(pivot, origin_scaled, rot, sx, sy, skx, sky);
            (m, lx0, ly0, lx1, ly1, 4.0)
        }
        ShapePrimitive::Group(_) => return None,
    };

    Some(transform_local_bounds_to_aabb(
        m,
        min_x,
        min_y,
        max_x,
        max_y,
        stroke_pad + shadow_pad + extra_pad + 1.0,
        shadow_off,
    ))
}

#[inline]
pub fn is_shape_visible_in_viewport(aabb: [f32; 4], viewport: &Extent, margin: f32) -> bool {
    aabb[2] >= -margin
        && aabb[3] >= -margin
        && aabb[0] <= viewport.width + margin
        && aabb[1] <= viewport.height + margin
}

/// Per-shape rendering context passed to [`CanvasShapeTrait::update_shape_commands`]
/// so top-level and group child shapes share identical rendering paths (SRP / OCP).
pub struct CanvasShapeRenderContext<'a> {
    pub extent: &'a Extent,
    pub material: Option<PrincipledBsdf>,
    pub paint: Option<&'a CanvasPaint>,
}

impl<'a> CanvasShapeRenderContext<'a> {
    #[inline]
    pub fn new(extent: &'a Extent) -> Self {
        Self {
            extent,
            material: None,
            paint: None,
        }
    }

    #[inline]
    pub fn with_material(mut self, material: Option<PrincipledBsdf>) -> Self {
        self.material = material;
        self
    }

    #[inline]
    pub fn with_paint(mut self, paint: Option<&'a CanvasPaint>) -> Self {
        self.paint = paint;
        self
    }
}

/// Emits Canvas 2D shadow, fill, and stroke state consistently for any shape primitive
/// before `update_shape_commands`, avoiding duplicated setup between top-level and group shapes.
pub fn emit_shape_styles(
    commands: &mut Canvas2DCommandBuilder,
    transform: &Transform,
    extent: &Extent,
    primitive: &ShapePrimitive,
    has_material: bool,
) {
    if transform.shadow_spread > 0.0 {
        let blur = scale_min_px(transform.shadow_spread, extent);
        let mut shadow_color = transform.shadow_color;
        shadow_color[3] *= transform.opacity;
        let shadow_off = transform.shadow_offset.scale(extent);
        commands.set_shadow_blur(blur);
        commands.set_shadow_color(shadow_color);
        commands.set_shadow_offset_x(shadow_off.x);
        commands.set_shadow_offset_y(shadow_off.y);
    } else {
        commands.clear_shadow_if_active();
    }

    let mut fill = transform.fill;
    fill[3] *= transform.opacity;
    let stroke = [
        transform.stroke[0],
        transform.stroke[1],
        transform.stroke[2],
        transform.stroke[3] * transform.opacity,
    ];
    let stroke_w = scale_stroke_width(transform.stroke_width, extent);

    match primitive {
        ShapePrimitive::Line(_) => {
            let effective_stroke = if stroke[3] <= 0.0 && fill[3] > 0.0 {
                fill
            } else {
                stroke
            };
            let line_w = if stroke_w > 0.0 { stroke_w } else { 1.0 };
            commands.set_stroke_style(effective_stroke);
            commands.set_line_width(line_w);
        }
        ShapePrimitive::Image(_) | ShapePrimitive::Sprite(_) | ShapePrimitive::Group(_) => {}
        ShapePrimitive::Rectangle(_) if has_material => {}
        ShapePrimitive::Text(_) => {
            if fill[3] > 0.0 {
                commands.set_fill_style(fill);
            }
        }
        _ => {
            if fill[3] > 0.0 {
                commands.set_fill_style(fill);
            }
            if stroke_w > 0.0 && stroke[3] > 0.0 {
                commands.set_stroke_style(stroke);
                commands.set_line_width(stroke_w);
            }
        }
    }
}

pub trait CanvasShapeTrait {
    fn update_shape_commands(
        &self,
        _context: &mut Canvas2DCommandBuilder,
        _transform: &Transform,
        _origin: &NormVector,
        _render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
    }
}

impl CanvasShapeTrait for ShapePrimitive {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        splash2d_core::apply_shape_method!(
            self,
            update_shape_commands,
            context,
            transform,
            origin,
            render_ctx
        )
    }
}
