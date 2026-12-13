use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::{
    builder::{
        group::GroupBuilder, path::PathBuilder, sprite::SpriteBuilder, svg::SvgBuilder,
        text::TextBuilder,
    },
    canvas::{create_shape, SplashCanvas},
    shape_ref::ShapeRef,
};
use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
use splash2d_core::math::coords::NormVector;
use splash2d_core::sys::runtime::with_viewport;
use splash2d_core::{
    geometry::shapes::{ellipse::Ellipse, image::Image, line::Line, rect::Rectangle},
    math::coords::NormExtent,
};
use std::cell::RefCell;
use std::rc::Rc;

#[wasm_bindgen]
impl SplashCanvas {
    #[wasm_bindgen]
    pub fn image(&self, x: f32, y: f32, width: f32, height: f32, data: Vec<u8>) -> ShapeRef {
        let (position, (norm_w, norm_h)) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize(x, y),
                (
                    viewport.normalize_width(width),
                    viewport.normalize_height(height),
                ),
            )
        })
        .unwrap();

        let pw = width.round().max(0.0) as u32;
        let ph = height.round().max(0.0) as u32;
        let has_exact_dims = pw > 0
            && ph > 0
            && (pw as usize)
                .checked_mul(ph as usize)
                .and_then(|p| p.checked_mul(4))
                == Some(data.len());
        let mut img = Image::new(NormExtent::new(norm_w, norm_h), data);
        if has_exact_dims {
            img = img.with_pixel_size(pw, ph);
        }

        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Image(img))),
        )
    }

    #[wasm_bindgen]
    #[allow(clippy::too_many_arguments)]
    pub fn image_with_dimensions(
        &self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        pixel_width: u32,
        pixel_height: u32,
        data: Vec<u8>,
    ) -> ShapeRef {
        let (position, (norm_w, norm_h)) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize(x, y),
                (
                    viewport.normalize_width(width),
                    viewport.normalize_height(height),
                ),
            )
        })
        .unwrap();

        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Image(
                Image::new(NormExtent::new(norm_w, norm_h), data)
                    .with_pixel_size(pixel_width, pixel_height),
            ))),
        )
    }

    #[wasm_bindgen]
    pub fn ellipse(&self, x: f32, y: f32, radius_x: f32, radius_y: f32) -> ShapeRef {
        let (position, (norm_w, norm_h)) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize(x, y),
                (
                    viewport.normalize_width(radius_x),
                    viewport.normalize_height(radius_y),
                ),
            )
        })
        .unwrap();
        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Ellipse(Ellipse::new(
                NormVector::new(norm_w, norm_h),
            )))),
        )
    }

    #[wasm_bindgen]
    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32) -> ShapeRef {
        let (position, p1, p2) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize((x1 + x2) / 2.0, (y1 + y2) / 2.0),
                viewport.normalize(x1, y1),
                viewport.normalize(x2, y2),
            )
        })
        .unwrap();
        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Line(Line::new(p1, p2)))),
        )
    }

    #[wasm_bindgen]
    pub fn rectangle(&self, x: f32, y: f32, width: f32, height: f32) -> ShapeRef {
        self.round_rectangle(x, y, width, height, 0.0)
    }

    #[wasm_bindgen]
    pub fn round_rectangle(
        &self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
    ) -> ShapeRef {
        let (position, (norm_w, norm_h, norm_r)) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize(x, y),
                (
                    viewport.normalize_width(width),
                    viewport.normalize_height(height),
                    viewport.normalize_min(radius),
                ),
            )
        })
        .unwrap();
        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Rectangle(
                Rectangle::new(norm_w, norm_h).with_radius(norm_r),
            ))),
        )
    }

    #[wasm_bindgen]
    pub fn group_builder(&self, x: f32, y: f32) -> GroupBuilder {
        GroupBuilder::new(self.viewport_id, x, y)
    }

    #[wasm_bindgen]
    pub fn path_builder(&self) -> PathBuilder {
        PathBuilder::new(self.viewport_id)
    }

    #[wasm_bindgen]
    pub fn sprite_builder(
        &self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        data: Vec<u8>,
    ) -> SpriteBuilder {
        SpriteBuilder::new(self.viewport_id, x, y, width, height, data)
    }

    #[wasm_bindgen]
    pub fn sprite(&self, x: f32, y: f32, width: f32, height: f32, data: Vec<u8>) -> SpriteBuilder {
        SpriteBuilder::new(self.viewport_id, x, y, width, height, data)
    }

    #[wasm_bindgen]
    pub fn text_builder(&self) -> TextBuilder {
        TextBuilder::new(self.viewport_id)
    }

    #[wasm_bindgen]
    pub fn svg_builder(&self) -> SvgBuilder {
        SvgBuilder::new(self.viewport_id, self.id_map.clone())
    }

    #[wasm_bindgen(js_name = setBackgroundColor)]
    pub fn set_background_color(&self, color: String) {
        let rgba = splash2d_core::gfx::color::Color::hex_to_float_array(&color);
        splash2d_core::sys::runtime::with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.render_context.set_background_color(rgba);
                r.request_refresh();
            }
        });
    }
}
