use splash2d_core::{
    engine::animation::transform::Transform,
    geometry::shapes::rect::Rectangle,
    math::coords::{NormVector, Scalable},
};

use crate::engine::canvas::{
    command_context::Canvas2DCommandBuilder,
    paint::{CanvasPaint, MaterialSurfaceDesc},
};

use super::{
    compute_centered_affine_with_skew, is_identity_linear_transform_with_skew, scale_min_px,
    scale_stroke_width, CanvasShapeRenderContext, CanvasShapeTrait,
};

impl CanvasShapeTrait for Rectangle {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        let extent = render_ctx.extent;
        let width = self.width.scale(extent.width);
        let height = self.height.scale(extent.height);
        let pos = transform.position.scale(extent);
        let origin_scaled = origin.scale(extent);
        let (dx, dy) = if is_identity_linear_transform_with_skew(
            transform.rotation,
            transform.scale.x.value,
            transform.scale.y.value,
            transform.skew.x.value,
            transform.skew.y.value,
        ) {
            (pos.x, pos.y)
        } else {
            let local = pos + origin_scaled;
            let m = compute_centered_affine_with_skew(
                local,
                transform.rotation,
                transform.scale.x.value,
                transform.scale.y.value,
                transform.skew.x.value,
                transform.skew.y.value,
            );
            context.transform(m[0], m[1], m[2], m[3], m[4], m[5]);
            (-origin_scaled.x, -origin_scaled.y)
        };

        let radius = scale_min_px(self.radius.value, extent)
            .max(0.0)
            .min(width * 0.5)
            .min(height * 0.5);

        let mut fill = transform.fill;
        fill[3] *= transform.opacity;
        let stroke = [
            transform.stroke[0],
            transform.stroke[1],
            transform.stroke[2],
            transform.stroke[3] * transform.opacity,
        ];
        let stroke_w = scale_stroke_width(transform.stroke_width, extent);

        if let Some(mat) = render_ctx.material {
            let desc = MaterialSurfaceDesc::from_bsdf(
                dx, dy, width, height, radius, stroke_w, fill, stroke, mat,
            );
            context.draw_material_surface(&desc);
            return;
        }

        let has_gradient_paint = match render_ctx.paint {
            Some(CanvasPaint::LinearGradient(grad)) => {
                context.set_linear_gradient_fill(grad, dx, dy, width, height);
                true
            }
            Some(CanvasPaint::RadialGradient(grad)) => {
                context.set_radial_gradient_fill(grad, dx, dy, width, height);
                true
            }
            _ => false,
        };

        let has_fill = fill[3] > 0.0 || has_gradient_paint;
        if radius > 0.001 {
            context.round_rect(dx, dy, width, height, radius);
            if has_fill {
                context.fill();
            }
            if stroke_w > 0.0 && stroke[3] > 0.0 {
                if has_fill {
                    context.clear_shadow_if_active();
                }
                context.stroke();
            }
        } else {
            if has_fill {
                context.fill_rect(dx, dy, width, height);
            }
            if stroke_w > 0.0 && stroke[3] > 0.0 {
                if has_fill {
                    context.clear_shadow_if_active();
                }
                context.stroke_rect(dx, dy, width, height);
            }
        }
    }
}
