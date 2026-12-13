#![cfg(target_arch = "wasm32")]
use splash2d_gpu::get_gpu_context;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{window, HtmlCanvasElement};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn test_wgpu_context_new() {
    let document = window().unwrap().document().unwrap();
    let canvas = Rc::new(RefCell::new(
        document
            .create_element("canvas")
            .unwrap()
            .dyn_into::<HtmlCanvasElement>()
            .unwrap(),
    ));
    canvas.borrow_mut().set_width(100);
    canvas.borrow_mut().set_height(100);

    let surface_canvas = canvas.borrow().clone();
    let _result = get_gpu_context(wgpu::SurfaceTarget::Canvas(surface_canvas), 100, 100).await;
}

#[wasm_bindgen_test]
async fn test_wgpu_context_methods() {
    let document = window().unwrap().document().unwrap();
    let canvas = Rc::new(RefCell::new(
        document
            .create_element("canvas")
            .unwrap()
            .dyn_into::<HtmlCanvasElement>()
            .unwrap(),
    ));
    canvas.borrow_mut().set_width(100);
    canvas.borrow_mut().set_height(100);

    let surface_canvas = canvas.borrow().clone();
    if let Some(mut context) =
        get_gpu_context(wgpu::SurfaceTarget::Canvas(surface_canvas), 100, 100).await
    {
        use splash2d_core::engine::render::render_trait::RenderableTrait;

        context.clear();
    }
}
