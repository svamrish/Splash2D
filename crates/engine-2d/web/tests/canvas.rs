#![cfg(target_arch = "wasm32")]
use splash2d_web::web::jsref::canvas::SplashCanvas;
use wasm_bindgen_test::*;
use web_sys::window;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn test_splash_canvas_create_2d() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-2d");
    document.body().unwrap().append_child(&canvas).unwrap();

    // Test creation with 2D context
    let splash = SplashCanvas::create("canvas-2d".to_string(), Some(false)).await;

    // Test shape addition (just verify it doesn't panic)
    let _rect_ref = splash.rectangle(10.0, 10.0, 50.0, 50.0);
}

#[wasm_bindgen_test]
async fn test_splash_canvas_create_gpu_fallback() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-gpu");
    document.body().unwrap().append_child(&canvas).unwrap();

    // Test creation with GPU context (might fallback to 2D if not supported in test env)
    let _splash = SplashCanvas::create("canvas-gpu".to_string(), Some(true)).await;
}

#[wasm_bindgen_test]
async fn test_splash_canvas_methods() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-methods");
    document.body().unwrap().append_child(&canvas).unwrap();

    let splash = SplashCanvas::create("canvas-methods".to_string(), Some(false)).await;

    splash.start_render_loop();
    splash.stop_render_loop();
    splash.render_step(Some(1.0));
    splash.clear();
}

#[wasm_bindgen_test]
async fn test_splash_canvas_clone_duplicate() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-clone");
    document.body().unwrap().append_child(&canvas).unwrap();

    let splash = SplashCanvas::create("canvas-clone".to_string(), Some(false)).await;
    let rect = splash.rectangle(10.0, 10.0, 50.0, 50.0);

    let cloned_shape = splash.clone_shape(&rect);
    assert!(cloned_shape.is_some());

    let dup_shape = splash.duplicate_shape(&rect, 20.0, 20.0);
    assert!(dup_shape.is_some());
}

#[wasm_bindgen_test]
async fn test_splash_canvas_clipboard() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-clip");
    document.body().unwrap().append_child(&canvas).unwrap();

    let splash = SplashCanvas::create("canvas-clip".to_string(), Some(false)).await;
    let rect = splash.rectangle(10.0, 10.0, 50.0, 50.0);

    assert!(!splash.has_clipboard());
    assert!(splash.copy_shape(&rect));
    assert!(splash.has_clipboard());

    let pasted = splash.paste();
    assert!(pasted.is_some());

    let pasted_at = splash.paste_at(100.0, 100.0);
    assert!(pasted_at.is_some());

    splash.clear_clipboard();
    assert!(!splash.has_clipboard());
}

#[wasm_bindgen_test]
async fn test_splash_canvas_resize_and_dpr() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-resize");
    document.body().unwrap().append_child(&canvas).unwrap();

    let splash = SplashCanvas::create("canvas-resize".to_string(), Some(false)).await;
    splash.resize(800.0, 600.0, Some(2.0));

    let el = splash.canvas_element();
    assert_eq!(el.width(), 1600);
    assert_eq!(el.height(), 1200);

    let vp = splash2d_core::sys::runtime::viewport(&splash.viewport_id)
        .expect("viewport should exist after resize");
    assert_eq!(vp.get_width(), 800.0);
    assert_eq!(vp.get_height(), 600.0);
}

#[wasm_bindgen_test]
async fn test_splash_canvas_image_dimensions_and_opacity() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-img-opacity");
    document.body().unwrap().append_child(&canvas).unwrap();

    let splash = SplashCanvas::create("canvas-img-opacity".to_string(), Some(false)).await;
    let data = vec![255u8; 2 * 2 * 4];
    let img = splash.image_with_dimensions(10.0, 20.0, 100.0, 100.0, 2, 2, data);
    img.set_opacity(0.5);

    splash.render_step(Some(16.0));
}

#[wasm_bindgen_test]
async fn test_splash_canvas_path_ccw_arc_and_destroy() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-destroy");
    document.body().unwrap().append_child(&canvas).unwrap();

    let mut splash = SplashCanvas::create("canvas-destroy".to_string(), Some(false)).await;
    let vp_id = splash.viewport_id;
    let _path = splash
        .path_builder()
        .move_to(50.0, 50.0)
        .arc(100.0, 100.0, 40.0, 40.0, 0.0, 0.0, 1.57)
        .close()
        .build();

    splash.render_step(Some(16.0));
    splash.destroy();

    assert!(splash2d_core::sys::runtime::viewport(&vp_id).is_none());
}

#[wasm_bindgen_test]
async fn test_splash_canvas_static_layer_culling_and_materials() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-p1-perf");
    document.body().unwrap().append_child(&canvas).unwrap();

    let mut splash = SplashCanvas::create("canvas-p1-perf".to_string(), Some(false)).await;
    splash.resize(800.0, 600.0, Some(1.0));

    // >2 static shapes trigger RenderGraph Static layer baking on Canvas 2D
    for i in 0..5 {
        let rect = splash.round_rectangle(20.0 + (i as f32) * 90.0, 40.0, 70.0, 50.0, 10.0);
        rect.set_color("#3388ff".to_string());
    }

    // Offscreen shape exercises viewport culling path
    let offscreen = splash.rectangle(2000.0, 2000.0, 60.0, 40.0);
    offscreen.set_color("#ee3333".to_string());

    // Rounded glass & gradient rectangles exercise DrawMaterialSurface cache path
    let card = splash.round_rectangle(50.0, 150.0, 160.0, 44.0, 12.0);
    card.set_color("#264073".to_string());
    card.set_material(
        0.8,
        1.5,
        0.0,
        0.1,
        0.0,
        Some(0.9),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );

    // Frame 1 populates static layer & material caches; Frame 2 hits both caches cleanly
    splash.render_step(Some(16.0));
    splash.render_step(Some(32.0));
    splash.destroy();
}

#[wasm_bindgen_test]
async fn test_splash_canvas_set_text_and_deferred_events() {
    let document = window().unwrap().document().unwrap();
    let canvas = document.create_element("canvas").unwrap();
    canvas.set_id("canvas-p2-arch");
    document.body().unwrap().append_child(&canvas).unwrap();

    let mut splash = SplashCanvas::create("canvas-p2-arch".to_string(), Some(false)).await;
    splash.resize(800.0, 600.0, Some(1.0));

    let btn = splash.round_rectangle(40.0, 40.0, 120.0, 40.0, 8.0);
    btn.set_color("#224466".to_string());
    btn.set_skew(0.1, 0.0);

    let cb = js_sys::Function::new_no_args("window.__p2_clicked = true;");
    btn.on_click(cb);

    let label = splash
        .text_builder()
        .font_name("sans-serif".to_string())
        .font_size(16.0)
        .build(100.0, 60.0, "Before".to_string())
        .await;
    label.set_text("After".to_string());

    splash.handle_pointer_event("mousemove".to_string(), 80.0, 60.0);
    splash.handle_pointer_event("click".to_string(), 80.0, 60.0);
    splash.render_step(Some(16.0));
    splash.destroy();
}
