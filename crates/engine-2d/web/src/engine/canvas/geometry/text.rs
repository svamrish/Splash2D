use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::text::{Text, TextAlign},
    },
    math::{
        coords::{NormVector, Scalable},
        norm::n32,
    },
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

use crate::engine::canvas::command_context::Canvas2DCommandBuilder;

use super::{
    compute_pivot_affine_with_skew, is_identity_linear_transform_with_skew,
    CanvasShapeRenderContext, CanvasShapeTrait,
};

#[cfg(target_arch = "wasm32")]
thread_local! {
    static MEASURE_CTX: Option<web_sys::OffscreenCanvasRenderingContext2d> = {
        web_sys::OffscreenCanvas::new(1, 1)
            .ok()
            .and_then(|canvas| canvas.get_context("2d").ok().flatten())
            .and_then(|ctx| ctx.dyn_into::<web_sys::OffscreenCanvasRenderingContext2d>().ok())
    };
}

impl CanvasShapeTrait for Text {
    fn update_shape_commands(
        &self,
        context: &mut Canvas2DCommandBuilder,
        transform: &Transform,
        origin: &NormVector,
        render_ctx: &CanvasShapeRenderContext<'_>,
    ) {
        let extent = render_ctx.extent;
        if self.width.get().value == 0.0 || self.height.get().value == 0.0 {
            #[cfg(target_arch = "wasm32")]
            {
                let font_style = context.get_or_format_font(&self.font, self.size);
                let measured_w = MEASURE_CTX.with(|ctx_opt| {
                    if let Some(ctx) = ctx_opt {
                        ctx.set_font(font_style);
                        ctx.measure_text(&self.content)
                            .ok()
                            .map(|m| m.width() as f32)
                    } else {
                        None
                    }
                });
                let width_px = measured_w.unwrap_or_else(|| {
                    (self.content.chars().count().max(1) as f32) * (self.size as f32) * 0.6
                });
                let height_px = self.size as f32;
                self.width.set(n32::new(width_px, extent.width));
                self.height.set(n32::new(height_px, extent.height));
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let width_px =
                    (self.content.chars().count().max(1) as f32) * (self.size as f32) * 0.6;
                let height_px = self.size as f32;
                self.width.set(n32::new(width_px, extent.width));
                self.height.set(n32::new(height_px, extent.height));
            }
        }

        let pivot = transform.pivot(*origin).scale(extent);
        let origin_scaled = origin.scale(extent);

        let (tx, ty) = if is_identity_linear_transform_with_skew(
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

        context.set_font_by_params(&self.font, self.size);
        let align_str = match self.alignment {
            TextAlign::Left => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
        };
        context.set_text_align(align_str);
        context.set_text_baseline("middle");

        context.fill_text(&self.content, tx, ty);
    }
}
