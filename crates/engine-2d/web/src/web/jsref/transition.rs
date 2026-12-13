use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::shape_ref::ShapeRef;
use splash2d_core::{
    engine::animation::transform::Transform,
    gfx::color::Color,
    math::{coords::NormVector, norm::n32},
    sys::viewport::Viewport,
};

#[derive(Debug, Clone, Copy)]
#[wasm_bindgen]
pub struct Transition {
    pub(crate) time: u64,
    pub(crate) shape_ref: ShapeRef,
}

#[wasm_bindgen]
impl Transition {
    fn update_transform<F>(&self, update: F) -> Transition
    where
        F: FnMut(&mut Transform, &Viewport),
    {
        self.shape_ref.update_transition(self.time, update);
        *self
    }

    #[wasm_bindgen]
    pub fn translate(&self, x: f32, y: f32) -> Transition {
        self.update_transform(|transform, viewport| {
            transform.position = viewport.normalize(x, y);
        })
    }

    #[wasm_bindgen]
    pub fn rotate(&self, angle: f32) -> Transition {
        self.update_transform(|transform, _viewport| {
            transform.rotation = angle;
        })
    }

    #[wasm_bindgen]
    pub fn scale(&self, x: f32, y: f32) -> Transition {
        self.update_transform(|transform, _viewport| {
            transform.scale = NormVector::new(n32::from(x), n32::from(y));
        })
    }

    #[wasm_bindgen]
    pub fn skew(&self, x: f32, y: f32) -> Transition {
        self.update_transform(|transform, _viewport| {
            transform.skew = NormVector::new(n32::from(x), n32::from(y));
        })
    }

    #[wasm_bindgen]
    pub fn opacity(&self, opacity: f32) -> Transition {
        self.update_transform(|transform, _viewport| {
            transform.opacity = opacity;
        })
    }

    #[wasm_bindgen]
    pub fn color(&self, color: String) -> Transition {
        self.update_transform(|transform, _viewport| {
            transform.fill = Color::hex_to_float_array(&color);
        })
    }

    #[wasm_bindgen]
    pub fn stroke(&self, color: String) -> Transition {
        self.update_transform(|transform, _viewport| {
            transform.stroke = Color::hex_to_float_array(&color);
        })
    }

    #[wasm_bindgen]
    pub fn stroke_width(&self, width: f32) -> Transition {
        self.update_transform(|transform, viewport| {
            transform.stroke_width = viewport.normalize_width(width);
        })
    }

    #[wasm_bindgen]
    pub fn shadow(&self, offset_x: f32, offset_y: f32, spread: f32, color: String) -> Transition {
        self.update_transform(|transform, viewport| {
            transform.shadow_offset = viewport.normalize(offset_x, offset_y);
            transform.shadow_spread = viewport.normalize_min(spread).value;
            transform.shadow_color = Color::hex_to_float_array(&color);
        })
    }

    #[wasm_bindgen]
    pub fn glow(&self, spread: f32, color: String) -> Transition {
        self.shadow(0.0, 0.0, spread, color)
    }
}
