use splash2d_core::{
    engine::animation::transform::Transform,
    geometry::shapes::line::Line,
    math::coords::{NormVector, Scalable},
};

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

use super::{
    compute_pivot_affine_with_skew, is_identity_linear_transform_with_skew,
    CanvasShapeRenderContext, CanvasShapeTrait,
};

impl CanvasShapeTrait for Line {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        let extent = render_ctx.extent;
        let start_pos = self.start.scale(extent);
        let end_pos = self.end.scale(extent);

        let center = (self.start + self.end) * 0.5;
        let center_scaled = center.scale(extent);

        let rel_start = start_pos - center_scaled;
        let rel_end = end_pos - center_scaled;

        let pivot = transform.pivot(*origin).scale(extent);
        let origin_scaled = origin.scale(extent);

        let (ox, oy) = if is_identity_linear_transform_with_skew(
            transform.rotation,
            transform.scale.x.value,
            transform.scale.y.value,
            transform.skew.x.value,
            transform.skew.y.value,
        ) {
            (pivot.x - origin_scaled.x, pivot.y - origin_scaled.y)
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
            (0.0, 0.0)
        };

        context.begin_path();
        context.move_to(rel_start.x + ox, rel_start.y + oy);
        context.line_to(rel_end.x + ox, rel_end.y + oy);

        // A line is purely a stroked primitive; stroke whenever visible
        if transform.opacity > 0.0
            && (transform.stroke[3] > 0.0
                || transform.fill[3] > 0.0
                || transform.stroke_width.value > 0.0)
        {
            context.stroke();
        }
    }
}
