use std::{cell::RefCell, rc::Rc};

use wasm_bindgen::{prelude::wasm_bindgen, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{window, Response};

use crate::{
    engine::canvas::command_context::parse_css_font_spec,
    web::jsref::{canvas::create_shape, shape_ref::ShapeRef},
};
use splash2d_core::{
    engine::geometry::text::{Text, TextAlign},
    gfx::{color::Color, font_cache::get_font_cache},
    sys::{runtime::with_viewport, viewport::ViewportId},
};

#[wasm_bindgen]
pub struct TextBuilder {
    viewport_id: ViewportId,
    font_name: String,
    font_size: f32,
    font_color: Color,
    font_alignment: TextAlign,
}

#[wasm_bindgen(inline_js = "
export function load_font_face_js(family, data, weight, style) {
    if (typeof FontFace !== 'undefined' && typeof document !== 'undefined' && document.fonts) {
        try {
            const font = new FontFace(family, data, { weight, style });
            return font.load().then((loaded_face) => {
                document.fonts.add(loaded_face);
            }).catch(e => console.warn('Failed to load font face', e));
        } catch (e) {
            console.warn('Failed to construct FontFace', e);
        }
    }
    return Promise.resolve();
}
")]
extern "C" {
    fn load_font_face_js(
        family: &str,
        data: &js_sys::Uint8Array,
        weight: &str,
        style: &str,
    ) -> js_sys::Promise;
}

#[wasm_bindgen]
impl TextBuilder {
    pub(crate) fn new(viewport_id: ViewportId) -> TextBuilder {
        TextBuilder {
            viewport_id,
            font_name: "sans-serif".to_string(),
            font_size: 16.0,
            font_color: Color::default(),
            font_alignment: TextAlign::Center,
        }
    }

    #[wasm_bindgen]
    pub fn font_size(mut self, font_size: f32) -> TextBuilder {
        self.font_size = font_size;
        self
    }

    #[wasm_bindgen]
    pub fn font_color(mut self, font_color: String) -> TextBuilder {
        self.font_color = Color::new_hex(&font_color);
        self
    }

    #[wasm_bindgen]
    pub fn font_name(mut self, font_name: String) -> TextBuilder {
        self.font_name = font_name;
        self
    }

    #[wasm_bindgen]
    pub fn align(mut self, alignment: String) -> TextBuilder {
        self.font_alignment = match alignment.to_lowercase().as_str() {
            "left" => TextAlign::Left,
            "right" => TextAlign::Right,
            _ => TextAlign::Center,
        };
        self
    }

    #[wasm_bindgen]
    pub async fn build(&self, x: f32, y: f32, text: String) -> ShapeRef {
        self.ensure_font_buffer(&self.font_name).await;

        let position =
            with_viewport(&self.viewport_id, |viewport| viewport.normalize(x, y)).unwrap();

        use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
        let shape_ref = create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Text(Text::new(
                text.clone(),
                self.font_size as u32,
                self.font_name.clone(),
                None,
                None,
                Some(self.font_alignment),
            )))),
        );

        shape_ref.set_color(self.font_color.to_string())
    }

    pub async fn ensure_font_buffer(&self, font_name: &str) {
        let spec = parse_css_font_spec(font_name);
        if spec.is_generic {
            return;
        }

        let font_cache = get_font_cache();
        let has_font = font_cache.lock().unwrap().has_font_buffer(font_name);

        if !has_font {
            let Some(window) = window() else {
                return;
            };
            let promise = window.fetch_with_str(font_name);

            match JsFuture::from(promise).await {
                Ok(resp_value) => {
                    let resp: Response = resp_value.dyn_into().unwrap();
                    if resp.ok() {
                        match JsFuture::from(resp.array_buffer().unwrap()).await {
                            Ok(buf_value) => {
                                let buffer = js_sys::Uint8Array::new(&buf_value);
                                let font_data = buffer.to_vec();

                                font_cache
                                    .lock()
                                    .unwrap()
                                    .add_font_buffer(font_name.to_owned(), font_data);

                                let load_promise = load_font_face_js(
                                    &spec.family,
                                    &buffer,
                                    spec.weight,
                                    spec.style,
                                );
                                let _ = JsFuture::from(load_promise).await;
                            }
                            Err(e) => {
                                splash2d_core::log_error!("Failed to read font buffer: {:?}", e);
                            }
                        }
                    } else {
                        splash2d_core::log_error!("Failed to fetch font: {}", resp.status_text());
                    }
                }
                Err(e) => {
                    splash2d_core::log_error!("Failed to fetch font: {:?}", e);
                }
            }
        }
    }
}
