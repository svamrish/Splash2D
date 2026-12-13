#[cfg(target_arch = "wasm32")]
use splash2d_core::math::coords::{Extent, Scalable, Vector};
use splash2d_core::{
    engine::animation::transform::Transform, geometry::shapes::sprite::Sprite,
    math::coords::NormVector,
};

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

#[cfg(target_arch = "wasm32")]
use super::{compute_centered_affine_with_skew, is_identity_linear_transform_with_skew};
use super::{CanvasShapeRenderContext, CanvasShapeTrait};

impl CanvasShapeTrait for Sprite {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        #[cfg(target_arch = "wasm32")]
        {
            let extent = render_ctx.extent;
            let image_width = self.base.size.width.scale(extent.width);
            let image_height = self.base.size.height.scale(extent.height);

            let d_width = self.size.width.scale(extent.width);
            let d_height = self.size.height.scale(extent.height);

            if self.base.get_data().is_empty() || d_width <= 0.0 || d_height <= 0.0 {
                return;
            }

            let image_data = context
                .offscreen_canvas
                .entry(self.base.get_hash())
                .or_insert_with(|| {
                    use crate::engine::canvas::geometry::image::CachedImageTrait;

                    self.base
                        .get_offset_canvas(image_width.round() as u32, image_height.round() as u32)
                        .unwrap_or_else(|| web_sys::OffscreenCanvas::new(1, 1).unwrap())
                })
                .clone();

            let src_atlas_w = image_data.width() as f32;
            let src_atlas_h = image_data.height() as f32;

            let s_width = if self.base.size.width.value > 0.0 {
                (self.block_size.width.value / self.base.size.width.value) * src_atlas_w
            } else {
                src_atlas_w
            };
            let s_height = if self.base.size.height.value > 0.0 {
                (self.block_size.height.value / self.base.size.height.value) * src_atlas_h
            } else {
                src_atlas_h
            };

            let (src_x, src_y) = if let Some(offset) = self.offsets.get(self.index as usize) {
                (offset.x.value * src_atlas_w, offset.y.value * src_atlas_h)
            } else {
                (0.0, 0.0)
            };

            let position = transform.pivot(*origin).scale(extent);
            let r = origin.scale(extent);
            let (dx, dy) = if is_identity_linear_transform_with_skew(
                transform.rotation,
                transform.scale.x.value,
                transform.scale.y.value,
                transform.skew.x.value,
                transform.skew.y.value,
            ) {
                (position.x - r.x, position.y - r.y)
            } else {
                let m = compute_centered_affine_with_skew(
                    position,
                    transform.rotation,
                    transform.scale.x.value,
                    transform.scale.y.value,
                    transform.skew.x.value,
                    transform.skew.y.value,
                );
                context.transform(m[0], m[1], m[2], m[3], m[4], m[5]);
                (-r.x, -r.y)
            };

            let apply_alpha = transform.opacity < 0.999;
            if apply_alpha {
                context.set_global_alpha(transform.opacity.clamp(0.0, 1.0));
            }
            context.draw_image(
                image_data.into(),
                Vector::new(src_x, src_y),
                Extent::new(s_width, s_height),
                Vector::new(dx, dy),
                Extent::new(d_width, d_height),
            );
            if apply_alpha {
                context.set_global_alpha(1.0);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (context, transform, origin, render_ctx);
    }
}
