use std::cell::RefCell;
use std::rc::Rc;

use js_sys::Function;
use splash2d_core::{
    engine::animation::{AnimationFrameEvent, FrameCallback, FrameCallbackId, FramePhase},
    sys::{
        runtime::{begin_animation_frame, dispatch_frame_phase, with_frame_registry},
        viewport::ViewportId,
    },
};
use wasm_bindgen::JsValue;

/// Wraps a JS callback `(timestamp, delta, frameIndex) => void` into a `splash2d-core`
/// [`FrameCallback`] with exception isolation so a failing listener never breaks
/// other listeners or the Splash render loop.
pub(crate) fn wrap_js_frame_callback(callback: Function) -> FrameCallback {
    Rc::new(RefCell::new(move |event: AnimationFrameEvent| {
        let result = callback.call3(
            &JsValue::NULL,
            &JsValue::from_f64(event.timestamp_ms),
            &JsValue::from_f64(event.delta_ms),
            &JsValue::from_f64(event.frame_index as f64),
        );
        if let Err(err) = result {
            web_sys::console::error_1(&err);
        }
    }))
}

/// Registers a recurring JS animation-frame listener on `viewport_id`.
pub(crate) fn register_js_frame_callback(
    viewport_id: &ViewportId,
    phase: FramePhase,
    callback: Function,
) -> u32 {
    with_frame_registry(viewport_id, |registry| {
        registry
            .borrow_mut()
            .register(phase, wrap_js_frame_callback(callback))
            .0
    })
    .unwrap_or(0)
}

/// Registers a one-shot JS animation-frame listener (mirrors `requestAnimationFrame`).
pub(crate) fn request_js_frame_callback(
    viewport_id: &ViewportId,
    phase: FramePhase,
    callback: Function,
) -> u32 {
    with_frame_registry(viewport_id, |registry| {
        registry
            .borrow_mut()
            .register_once(phase, wrap_js_frame_callback(callback))
            .0
    })
    .unwrap_or(0)
}

/// Unregisters a previously registered animation-frame listener by ID.
pub(crate) fn unregister_frame_callback(viewport_id: &ViewportId, id: u32) -> bool {
    with_frame_registry(viewport_id, |registry| {
        registry.borrow_mut().unregister(FrameCallbackId(id))
    })
    .unwrap_or(false)
}

/// Clears all animation-frame listeners associated with `viewport_id`.
pub(crate) fn clear_frame_callbacks(viewport_id: &ViewportId) {
    with_frame_registry(viewport_id, |registry| {
        registry.borrow_mut().clear();
    });
}

/// Runs a full animation frame tick for `viewport_id`:
/// 1. Advances frame clock (`begin_animation_frame`).
/// 2. Emits `PreRender` callbacks outside any `Renderer` borrow.
/// 3. Runs `render_fn` (borrowing `Renderer` to step the frame).
/// 4. Emits `PostRender` callbacks outside any `Renderer` borrow.
pub(crate) fn run_frame_with_events<F>(viewport_id: &ViewportId, time_ms: f64, render_fn: F)
where
    F: FnOnce(),
{
    let event = begin_animation_frame(viewport_id, time_ms);
    if let Some(ev) = event {
        dispatch_frame_phase(viewport_id, FramePhase::PreRender, ev);
    }

    render_fn();

    if let Some(ev) = event {
        dispatch_frame_phase(viewport_id, FramePhase::PostRender, ev);
    }
}
