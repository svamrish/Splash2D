#[cfg(target_arch = "wasm32")]
use js_sys::Uint8ClampedArray;
#[cfg(target_arch = "wasm32")]
use splash2d_core::math::coords::{Extent, Scalable, Vector};
use splash2d_core::{
    engine::animation::transform::Transform, geometry::shapes::image::Image,
    math::coords::NormVector,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::{ImageData, OffscreenCanvas, OffscreenCanvasRenderingContext2d};

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

#[cfg(target_arch = "wasm32")]
use super::{compute_centered_affine_with_skew, is_identity_linear_transform_with_skew};
use super::{CanvasShapeRenderContext, CanvasShapeTrait};

#[cfg(target_arch = "wasm32")]
pub trait CachedImageTrait {
    fn get_offset_canvas(&self, width: u32, height: u32) -> Option<OffscreenCanvas>;
}

#[cfg(target_arch = "wasm32")]
impl CachedImageTrait for Image {
    fn get_offset_canvas(&self, width: u32, height: u32) -> Option<OffscreenCanvas> {
        let (w, h) = self.pixel_dimensions(width, height);

        if let Ok(canvas) = OffscreenCanvas::new(w, h) {
            if let Ok(Some(ctx)) = canvas.get_context("2d") {
                if let Ok(ctx) = ctx.dyn_into::<OffscreenCanvasRenderingContext2d>() {
                    let array = Uint8ClampedArray::from(self.get_data());
                    if let Ok(image_data) =
                        ImageData::new_with_js_u8_clamped_array_and_sh(&array, w, h)
                    {
                        let _ = ctx.put_image_data(&image_data, 0.0, 0.0);
                        return Some(canvas);
                    }
                }
            }
        }
        None
    }
}

impl CanvasShapeTrait for Image {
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
            let width = self.size.width.scale(extent.width);
            let height = self.size.height.scale(extent.height);

            if self.get_data().is_empty() || width <= 0.0 || height <= 0.0 {
                return;
            }

            let image_data = context
                .offscreen_canvas
                .entry(self.get_hash())
                .or_insert_with(|| {
                    self.get_offset_canvas(width.round() as u32, height.round() as u32)
                        .unwrap_or_else(|| OffscreenCanvas::new(1, 1).unwrap())
                })
                .clone();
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

            let src_w = image_data.width() as f32;
            let src_h = image_data.height() as f32;
            let apply_alpha = transform.opacity < 0.999;
            if apply_alpha {
                context.set_global_alpha(transform.opacity.clamp(0.0, 1.0));
            }
            context.draw_image(
                image_data.into(),
                Vector::new(0.0, 0.0),
                Extent::new(src_w, src_h),
                Vector::new(dx, dy),
                Extent::new(width, height),
            );
            if apply_alpha {
                context.set_global_alpha(1.0);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (context, transform, origin, render_ctx);
    }
}
