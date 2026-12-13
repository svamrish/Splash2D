use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::shape_ref::ShapeRef;
use splash2d_core::{
    engine::events::{Event, EventType},
    sys::runtime::with_renderer,
};

macro_rules! run_with_renderer {
    ($viewport_id:expr, |$renderer:ident| $body:expr) => {
        with_renderer($viewport_id, |$renderer| $body)
    };
}

#[wasm_bindgen]
impl ShapeRef {
    #[wasm_bindgen]
    pub fn set_collidable(&self, collidable: bool) -> ShapeRef {
        let shape_id = self.shape_id;
        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if collidable {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                } else {
                    r.scene.entity_stores.set_collidable(shape_id, true);
                }
            } else {
                r.scene.entity_stores.set_collidable(shape_id, false);
            }
        });
        *self
    }

    #[wasm_bindgen]
    pub fn on_click(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;

        // Wrap JS callback in a Rust closure
        let closure = move |event: &Event| {
            if let Event::Mouse { x, y, .. } = event {
                let obj = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&obj, &"x".into(), &(*x as f64).into());
                let _ = js_sys::Reflect::set(&obj, &"y".into(), &(*y as f64).into());
                let _ = callback.call1(&wasm_bindgen::JsValue::NULL, &obj);
            } else {
                let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
            }
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(shape_id) {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                }
            }
            r.subscribe(shape_id, EventType::MouseClick, closure);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn on_hover(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;

        // Wrap JS callback in a Rust closure
        let closure = move |_: &Event| {
            let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(shape_id) {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                }
            }
            r.subscribe(shape_id, EventType::MouseOver, closure);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn on_down(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;

        // Wrap JS callback in a Rust closure
        let closure = move |event: &Event| {
            if let Event::Mouse { x, y, .. } = event {
                let obj = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&obj, &"x".into(), &(*x as f64).into());
                let _ = js_sys::Reflect::set(&obj, &"y".into(), &(*y as f64).into());
                let _ = callback.call1(&wasm_bindgen::JsValue::NULL, &obj);
            } else {
                let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
            }
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(shape_id) {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                }
            }
            r.subscribe(shape_id, EventType::MouseDown, closure);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn on_up(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;

        // Wrap JS callback in a Rust closure
        let closure = move |_: &Event| {
            let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(shape_id) {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                }
            }
            r.subscribe(shape_id, EventType::MouseUp, closure);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn on_mouse_out(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;

        let closure = move |_: &Event| {
            let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(shape_id) {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                }
            }
            r.subscribe(shape_id, EventType::MouseOut, closure);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn on_collision(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;

        let closure = move |_: &Event| {
            let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(shape_id) {
                let shape_rc = r.render_context.get_shape(shape_id);
                if let Some(shape_rc) = shape_rc {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(shape_id, &shape_borrow);
                }
            }
            r.subscribe(shape_id, EventType::Collision, closure);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn on_render_frame(&self, callback: js_sys::Function) -> ShapeRef {
        let shape_id = self.shape_id;
        // Wrap JS callback in a Rust closure
        let closure = move |event: &Event| {
            if let Event::Frame { .. } = event {
                let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
            }
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            renderer
                .borrow_mut()
                .subscribe(shape_id, EventType::RenderFrame, closure);
        });

        *self
    }
}
