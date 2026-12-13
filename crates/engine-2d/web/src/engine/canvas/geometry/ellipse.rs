use splash2d_core::geometry::shapes::ellipse::Ellipse;
use splash2d_core::{
    engine::animation::transform::Transform,
    math::coords::{NormVector, Scalable, Vector},
};

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

use super::{
    compute_pivot_affine_with_skew, is_identity_linear_transform_with_skew,
    CanvasShapeRenderContext, CanvasShapeTrait,
};

impl CanvasShapeTrait for Ellipse {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        let extent = render_ctx.extent;
        let pivot = transform.pivot(*origin).scale(extent);
        let origin_scaled = origin.scale(extent);
        let center = if is_identity_linear_transform_with_skew(
            transform.rotation,
            transform.scale.x.value,
            transform.scale.y.value,
            transform.skew.x.value,
            transform.skew.y.value,
        ) {
            Vector::new(pivot.x - origin_scaled.x, pivot.y - origin_scaled.y)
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
            Vector::new(0.0, 0.0)
        };

        context.begin_path();
        context.ellipse(
            center,
            self.radius.scale(extent),
            0.0,
            0.0,
            std::f32::consts::PI * 2.0,
            false,
        );
        if transform.fill[3] > 0.0 {
            context.fill();
        }
        if transform.stroke_width.value > 0.0 && transform.stroke[3] > 0.0 {
            context.stroke();
        }
    }
}
