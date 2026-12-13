use splash2d_core::{
    engine::{animation::transform::Transform, geometry::group::Group},
    math::coords::{NormVector, Scalable},
};

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

use super::{
    compute_pivot_affine_with_skew, emit_shape_styles, is_identity_linear_transform_with_skew,
    CanvasShapeRenderContext, CanvasShapeTrait,
};

impl CanvasShapeTrait for Group {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        let extent = render_ctx.extent;
        let pos = transform.position.scale(extent);
        let origin_scaled = origin.scale(extent);
        let local = pos + origin_scaled;

        context.save();
        if is_identity_linear_transform_with_skew(
            transform.rotation,
            transform.scale.x.value,
            transform.scale.y.value,
            transform.skew.x.value,
            transform.skew.y.value,
        ) {
            let tx = local.x - origin_scaled.x;
            let ty = local.y - origin_scaled.y;
            if tx.abs() > 1e-4 || ty.abs() > 1e-4 {
                context.translate(tx, ty);
            }
        } else {
            let m = compute_pivot_affine_with_skew(
                local,
                origin_scaled,
                transform.rotation,
                transform.scale.x.value,
                transform.scale.y.value,
                transform.skew.x.value,
                transform.skew.y.value,
            );
            context.transform(m[0], m[1], m[2], m[3], m[4], m[5]);
        }

        let child_render_ctx = CanvasShapeRenderContext::new(extent);
        for i in 0..self.shapes.len() {
            if let Some(child_rc) = &self.shapes[i] {
                if let Some(child_transform) = self.entities.get_transform(i) {
                    let combined_opacity =
                        (transform.opacity * child_transform.opacity).clamp(0.0, 1.0);
                    if combined_opacity <= 0.001 {
                        continue;
                    }

                    let child_origin = self.entities.get_origin(i).unwrap_or_default();
                    let trait_ref = child_rc.borrow();

                    let mut effective_transform = child_transform;
                    effective_transform.opacity = combined_opacity;

                    context.save();
                    emit_shape_styles(context, &effective_transform, extent, &trait_ref, false);
                    trait_ref.update_shape_commands(
                        context,
                        &effective_transform,
                        &child_origin,
                        &child_render_ctx,
                    );
                    context.restore();
                }
            }
        }

        context.restore();
    }
}
