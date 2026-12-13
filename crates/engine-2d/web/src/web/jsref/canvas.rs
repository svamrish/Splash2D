use std::{cell::RefCell, collections::HashMap, rc::Rc};
use uuid::Uuid;
use wasm_bindgen::{prelude::wasm_bindgen, prelude::Closure, JsCast};

use crate::engine::canvas::context::Canvas2DContext;
use crate::web::{
    html::{get_canvas, get_window},
    jsref::shape_ref::{create_shape_ref, ShapeRef},
};

use splash2d_core::{
    engine::{
        animation::anim_ref::AnimRunPolicy,
        geometry::entity_store::ShapeId,
        render::renderer::{RenderLoopMode, Renderer},
    },
    math::coords::NormVector,
    sys::{
        logger::{set_include_location, set_logging_enabled, set_min_log_level, LogLevel},
        runtime::{
            register_viewport_waker, unregister_viewport_waker, wake_viewport,
            with_frame_registry, with_renderer, with_renderer_no_wake, with_runtime,
        },
        viewport::ViewportId,
    },
};

use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;

pub(crate) fn add_shape_to_canvas(
    viewport_id: &ViewportId,
    shape_primitive: Rc<RefCell<ShapePrimitive>>,
    position: NormVector,
) -> ShapeRef {
    let shape_id = with_renderer(viewport_id, |renderer| {
        let mut r_borrow = renderer.borrow_mut();
        let r = &mut *r_borrow;
        use splash2d_core::engine::geometry::shape_trait::DimensionTrait;
        let center = shape_primitive.borrow().get_center();
        let id = r.scene.entity_stores.add(center, position);
        r.render_context.register(id, shape_primitive.clone());
        // While a batch is open, defer the per-shape transform upload: the
        // commit schedules a single full upload for all staged entities.
        if !r.is_batching() {
            r.render_context.update(id, &r.scene.entity_stores);
        }
        id
    })
    .expect("Failed to find renderer for viewport");

    create_shape_ref(shape_id, *viewport_id, 0.0, AnimRunPolicy::Once)
}

pub fn create_shape(
    viewport_id: &ViewportId,
    position: NormVector,
    shape: Rc<RefCell<ShapePrimitive>>,
) -> ShapeRef {
    add_shape_to_canvas(viewport_id, shape, position)
}

type RenderFunc = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

struct CanvasDomListeners {
    canvas: web_sys::HtmlCanvasElement,
    on_down: Closure<dyn FnMut(web_sys::PointerEvent)>,
    on_up: Closure<dyn FnMut(web_sys::PointerEvent)>,
    on_click: Closure<dyn FnMut(web_sys::MouseEvent)>,
    on_move: Closure<dyn FnMut(web_sys::PointerEvent)>,
    on_leave: Closure<dyn FnMut(web_sys::PointerEvent)>,
    on_cancel: Closure<dyn FnMut(web_sys::PointerEvent)>,
}

impl CanvasDomListeners {
    fn detach(&self) {
        let _ = self.canvas.remove_event_listener_with_callback(
            "pointerdown",
            self.on_down.as_ref().unchecked_ref(),
        );
        let _ = self
            .canvas
            .remove_event_listener_with_callback("pointerup", self.on_up.as_ref().unchecked_ref());
        let _ = self
            .canvas
            .remove_event_listener_with_callback("click", self.on_click.as_ref().unchecked_ref());
        let _ = self.canvas.remove_event_listener_with_callback(
            "pointermove",
            self.on_move.as_ref().unchecked_ref(),
        );
        let _ = self.canvas.remove_event_listener_with_callback(
            "pointerleave",
            self.on_leave.as_ref().unchecked_ref(),
        );
        let _ = self.canvas.remove_event_listener_with_callback(
            "pointercancel",
            self.on_cancel.as_ref().unchecked_ref(),
        );
    }
}

#[wasm_bindgen]
#[derive(Clone)]
pub struct SplashCanvas {
    #[wasm_bindgen(skip)]
    pub viewport_id: ViewportId,
    #[wasm_bindgen(skip)]
    pub id_map: Rc<RefCell<HashMap<String, ShapeId>>>,
    #[wasm_bindgen(skip)]
    pub is_rendering: Rc<RefCell<bool>>,
    #[wasm_bindgen(skip)]
    pub render_closure: RenderFunc,
    #[wasm_bindgen(skip)]
    raf_id: Rc<RefCell<Option<i32>>>,
    #[wasm_bindgen(skip)]
    canvas_element: Rc<RefCell<web_sys::HtmlCanvasElement>>,
    #[wasm_bindgen(skip)]
    listeners: Rc<RefCell<Option<CanvasDomListeners>>>,
    is_gpu: bool,
}

#[wasm_bindgen]
impl SplashCanvas {
    #[wasm_bindgen]
    #[allow(unused_variables)]
    pub async fn create(canvas_id: String, use_gpu: Option<bool>) -> SplashCanvas {
        set_include_location(true);
        set_logging_enabled(true);
        set_min_log_level(LogLevel::Info);

        std::panic::set_hook(Box::new(|info| {
            web_sys::console::error_1(&format!("WASM PANIC: {}", info).into());
        }));

        let canvas = get_canvas(&canvas_id).unwrap();
        #[allow(unused_mut)]
        let mut canvas_ref = canvas;
        let canvas_width = canvas_ref.width() as f32;
        let canvas_height = canvas_ref.height() as f32;

        let viewport_id = Uuid::new_v4();

        let mut initialized = false;
        #[allow(unused_mut)]
        let mut actual_gpu = false;

        #[cfg(all(feature = "gpu", target_arch = "wasm32"))]
        if use_gpu.unwrap_or(false) {
            use splash2d_gpu::get_gpu_context;
            use wgpu::SurfaceTarget;

            if let Some(gpu_context) = get_gpu_context(
                SurfaceTarget::Canvas(canvas_ref.clone()),
                canvas_width as u32,
                canvas_height as u32,
            )
            .await
            {
                with_runtime(|runtime| {
                    runtime.create_viewport(
                        viewport_id,
                        canvas_width,
                        canvas_height,
                        Renderer::new(Box::new(gpu_context), canvas_width, canvas_height),
                    );
                });
                initialized = true;
                actual_gpu = true;
            } else {
                web_sys::console::warn_1(
                    &"Failed to initialize WebGPU context. Falling back to canvas renderer..."
                        .into(),
                );
                // If WebGPU failed, the canvas element has been claimed by WebGPU surface target
                // which causes canvas.getContext('2d') to return null. Replace it with a clean clone.
                if let Some(parent) = canvas_ref.parent_node() {
                    if let Ok(new_node) = canvas_ref.clone_node_with_deep(false) {
                        if let Ok(new_canvas) = new_node.dyn_into::<web_sys::HtmlCanvasElement>() {
                            let _ = parent.replace_child(&new_canvas, &canvas_ref);
                            canvas_ref = new_canvas;
                        }
                    }
                }
            }
        }

        if !initialized {
            #[cfg(feature = "canvas")]
            {
                let ctx = Canvas2DContext::new(canvas_ref.clone());
                canvas_ref = ctx.canvas_element().clone();

                with_runtime(|runtime| {
                    runtime.create_viewport(
                        viewport_id,
                        canvas_width,
                        canvas_height,
                        Renderer::new(Box::new(ctx), canvas_width, canvas_height),
                    );
                });
                initialized = true;
            }
        }

        if !initialized {
            panic!("Neither 'gpu' nor 'canvas' feature is enabled in this splash-web build.");
        }

        let canvas_dom = canvas_ref.clone();
        let vp_id = viewport_id;

        let map_coords = |canvas: &web_sys::HtmlCanvasElement,
                          vp_id: &ViewportId,
                          client_x: i32,
                          client_y: i32|
         -> (f32, f32) {
            let rect = canvas.get_bounding_client_rect();
            let (vp_w, vp_h) = splash2d_core::sys::runtime::viewport(vp_id)
                .map(|v| (v.get_width() as f64, v.get_height() as f64))
                .unwrap_or_else(|| (canvas.width() as f64, canvas.height() as f64));
            let rw = rect.width();
            let rh = rect.height();
            let sx = if rw > 0.0 { vp_w / rw } else { 1.0 };
            let sy = if rh > 0.0 { vp_h / rh } else { 1.0 };
            (
                ((client_x as f64 - rect.left()) * sx) as f32,
                ((client_y as f64 - rect.top()) * sy) as f32,
            )
        };

        // PointerDown listener
        let on_down = {
            let c = canvas_dom.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::PointerEvent| {
                let (x, y) = map_coords(&c, &vp_id, e.client_x(), e.client_y());
                let pending = with_renderer(&vp_id, |renderer| {
                    renderer
                        .try_borrow_mut()
                        .ok()
                        .map(|mut r| {
                            r.collect_pointer_event(
                                splash2d_core::engine::events::EventType::MouseDown,
                                x,
                                y,
                            )
                        })
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                for (ev, handlers) in pending {
                    for h in handlers {
                        h.borrow_mut()(&ev);
                    }
                }
            }) as Box<dyn FnMut(_)>);
            let _ = canvas_dom
                .add_event_listener_with_callback("pointerdown", cb.as_ref().unchecked_ref());
            cb
        };

        // PointerUp listener
        let on_up = {
            let c = canvas_dom.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::PointerEvent| {
                let (x, y) = map_coords(&c, &vp_id, e.client_x(), e.client_y());
                let pending = with_renderer(&vp_id, |renderer| {
                    renderer
                        .try_borrow_mut()
                        .ok()
                        .map(|mut r| {
                            r.collect_pointer_event(
                                splash2d_core::engine::events::EventType::MouseUp,
                                x,
                                y,
                            )
                        })
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                for (ev, handlers) in pending {
                    for h in handlers {
                        h.borrow_mut()(&ev);
                    }
                }
            }) as Box<dyn FnMut(_)>);
            let _ = canvas_dom
                .add_event_listener_with_callback("pointerup", cb.as_ref().unchecked_ref());
            cb
        };

        // Click listener
        let on_click = {
            let c = canvas_dom.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::MouseEvent| {
                let (x, y) = map_coords(&c, &vp_id, e.client_x(), e.client_y());
                let pending = with_renderer(&vp_id, |renderer| {
                    renderer
                        .try_borrow_mut()
                        .ok()
                        .map(|mut r| {
                            r.collect_pointer_event(
                                splash2d_core::engine::events::EventType::Click,
                                x,
                                y,
                            )
                        })
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                for (ev, handlers) in pending {
                    for h in handlers {
                        h.borrow_mut()(&ev);
                    }
                }
            }) as Box<dyn FnMut(_)>);
            let _ =
                canvas_dom.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
            cb
        };

        // PointerMove listener
        let on_move = {
            let c = canvas_dom.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::PointerEvent| {
                let (x, y) = map_coords(&c, &vp_id, e.client_x(), e.client_y());
                let pending = with_renderer(&vp_id, |renderer| {
                    renderer
                        .try_borrow_mut()
                        .ok()
                        .map(|mut r| {
                            r.collect_pointer_event(
                                splash2d_core::engine::events::EventType::MouseMove,
                                x,
                                y,
                            )
                        })
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                for (ev, handlers) in pending {
                    for h in handlers {
                        h.borrow_mut()(&ev);
                    }
                }
            }) as Box<dyn FnMut(_)>);
            let _ = canvas_dom
                .add_event_listener_with_callback("pointermove", cb.as_ref().unchecked_ref());
            cb
        };

        // PointerLeave listener
        let on_leave = {
            let c = canvas_dom.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::PointerEvent| {
                let (x, y) = map_coords(&c, &vp_id, e.client_x(), e.client_y());
                let pending = with_renderer(&vp_id, |renderer| {
                    renderer
                        .try_borrow_mut()
                        .ok()
                        .map(|mut r| r.collect_pointer_leave(x, y))
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                for (ev, handlers) in pending {
                    for h in handlers {
                        h.borrow_mut()(&ev);
                    }
                }
            }) as Box<dyn FnMut(_)>);
            let _ = canvas_dom
                .add_event_listener_with_callback("pointerleave", cb.as_ref().unchecked_ref());
            cb
        };

        // PointerCancel listener
        let on_cancel = {
            let c = canvas_dom.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::PointerEvent| {
                let (x, y) = map_coords(&c, &vp_id, e.client_x(), e.client_y());
                let pending = with_renderer(&vp_id, |renderer| {
                    renderer
                        .try_borrow_mut()
                        .ok()
                        .map(|mut r| r.collect_pointer_leave(x, y))
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                for (ev, handlers) in pending {
                    for h in handlers {
                        h.borrow_mut()(&ev);
                    }
                }
            }) as Box<dyn FnMut(_)>);
            let _ = canvas_dom
                .add_event_listener_with_callback("pointercancel", cb.as_ref().unchecked_ref());
            cb
        };

        let listeners = CanvasDomListeners {
            canvas: canvas_dom,
            on_down,
            on_up,
            on_click,
            on_move,
            on_leave,
            on_cancel,
        };

        SplashCanvas {
            viewport_id,
            id_map: Rc::new(RefCell::new(HashMap::new())),
            is_rendering: Rc::new(RefCell::new(false)),
            render_closure: Rc::new(RefCell::new(None)),
            raf_id: Rc::new(RefCell::new(None)),
            canvas_element: Rc::new(RefCell::new(canvas_ref)),
            listeners: Rc::new(RefCell::new(Some(listeners))),
            is_gpu: actual_gpu,
        }
    }

    #[wasm_bindgen]
    pub fn canvas_element(&self) -> web_sys::HtmlCanvasElement {
        self.canvas_element.borrow().clone()
    }

    #[wasm_bindgen]
    pub fn resize(&self, width: f32, height: f32, dpr: Option<f32>) {
        let logical_w = width.max(1.0);
        let logical_h = height.max(1.0);
        let scale = dpr.unwrap_or(1.0).max(0.1);
        let phys_w = (logical_w * scale).round().max(1.0) as u32;
        let phys_h = (logical_h * scale).round().max(1.0) as u32;

        {
            let canvas = self.canvas_element.borrow();
            canvas.set_width(phys_w);
            canvas.set_height(phys_h);
        }

        splash2d_core::sys::runtime::update_viewport(&self.viewport_id, logical_w, logical_h);

        with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.set_scale_factor(scale);
                if self.is_gpu {
                    r.viewport = splash2d_core::sys::viewport::Viewport::new(logical_w, logical_h);
                    r.render_context.resize(phys_w, phys_h);
                    r.request_refresh();
                } else {
                    r.update_viewport(logical_w, logical_h);
                }
            }
        });
    }

    #[wasm_bindgen]
    pub fn is_gpu(&self) -> bool {
        self.is_gpu
    }

    #[wasm_bindgen]
    pub fn start_render_loop(&self) {
        if *self.is_rendering.borrow() {
            return;
        }
        *self.is_rendering.borrow_mut() = true;

        let viewport_id = self.viewport_id;
        let window = get_window().unwrap();
        let is_rendering = self.is_rendering.clone();
        let raf_id = self.raf_id.clone();

        let f: RenderFunc = self.render_closure.clone();
        let g: RenderFunc = f.clone();
        let weak_f = Rc::downgrade(&f);
        let mut last_log_time = 0.0f64;

        let schedule_next_frame = {
            let window = window.clone();
            let is_rendering = is_rendering.clone();
            let raf_id = raf_id.clone();
            let weak_f = weak_f.clone();
            Rc::new(move || {
                if !*is_rendering.borrow() || raf_id.borrow().is_some() {
                    return;
                }
                if let Some(f_rc) = weak_f.upgrade() {
                    if let Some(closure) = f_rc.borrow().as_ref() {
                        if let Ok(id) =
                            window.request_animation_frame(closure.as_ref().unchecked_ref())
                        {
                            *raf_id.borrow_mut() = Some(id);
                        }
                    }
                }
            })
        };

        register_viewport_waker(viewport_id, schedule_next_frame.clone());

        let schedule_in_loop = schedule_next_frame.clone();
        *g.borrow_mut() = Some(Closure::wrap(Box::new(move |time: f64| {
            *raf_id.borrow_mut() = None;
            if !*is_rendering.borrow() {
                return;
            }

            let mut loop_mode = RenderLoopMode::Continuous;
            let mut stepped_changes = false;
            let mut has_more_work = false;

            crate::web::jsref::frame_events::run_frame_with_events(&viewport_id, time, || {
                with_renderer_no_wake(&viewport_id, |renderer| match renderer.try_borrow_mut() {
                    Ok(mut r) => {
                        stepped_changes = r.step(time);
                        loop_mode = r.render_loop_mode();
                        has_more_work = r.has_pending_work();
                        if r.profiler.is_enabled() && time - last_log_time >= 1000.0 {
                            last_log_time = time;
                            if r.profiler.fps > 0.0 {
                                web_sys::console::log_1(
                                    &format!("[PROFILE 100k] {}", r.profiler.profile_breakdown())
                                        .into(),
                                );
                            }
                        }
                    }
                    Err(e) => {
                        loop_mode = RenderLoopMode::OnDemand;
                        web_sys::console::error_1(
                            &format!("[WASM Step Borrow Error] {:?}", e).into(),
                        );
                    }
                });
            });

            if *is_rendering.borrow() {
                let should_continue = match loop_mode {
                    RenderLoopMode::Continuous => true,
                    RenderLoopMode::OnDemand => {
                        let has_frame_callbacks = with_frame_registry(&viewport_id, |reg| {
                            reg.try_borrow().map(|r| !r.is_empty()).unwrap_or(false)
                        })
                        .unwrap_or(false);
                        stepped_changes || has_more_work || has_frame_callbacks
                    }
                };
                if should_continue {
                    schedule_in_loop();
                }
            }
        }) as Box<dyn FnMut(f64)>));

        schedule_next_frame();
    }

    #[wasm_bindgen]
    pub fn stop_render_loop(&self) {
        *self.is_rendering.borrow_mut() = false;
        unregister_viewport_waker(&self.viewport_id);
        if let Some(id) = self.raf_id.borrow_mut().take() {
            if let Some(window) = get_window() {
                let _ = window.cancel_animation_frame(id);
            }
        }
    }

    /// Sets the `requestAnimationFrame` scheduling mode: `"continuous"` (default)
    /// or `"on-demand"` (only schedules frames on mutations or active animations).
    #[wasm_bindgen]
    pub fn set_render_loop_mode(&self, mode: String) {
        let parsed = match mode.trim().to_lowercase().as_str() {
            "on-demand" | "ondemand" | "on_demand" => RenderLoopMode::OnDemand,
            _ => RenderLoopMode::Continuous,
        };
        with_renderer_no_wake(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.set_render_loop_mode(parsed);
            }
        });
        if parsed == RenderLoopMode::Continuous {
            wake_viewport(&self.viewport_id);
        }
    }

    /// Returns the active render loop scheduling mode (`"continuous"` or `"on-demand"`).
    #[wasm_bindgen]
    pub fn get_render_loop_mode(&self) -> String {
        let mode = with_renderer_no_wake(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.render_loop_mode())
                .unwrap_or(RenderLoopMode::Continuous)
        })
        .unwrap_or(RenderLoopMode::Continuous);
        match mode {
            RenderLoopMode::Continuous => "continuous".to_string(),
            RenderLoopMode::OnDemand => "on-demand".to_string(),
        }
    }

    /// Boolean toggle for on-demand `requestAnimationFrame` scheduling.
    /// `true` = on-demand, `false` = continuous.
    #[wasm_bindgen]
    pub fn set_on_demand_render(&self, enabled: bool) {
        let mode = if enabled {
            RenderLoopMode::OnDemand
        } else {
            RenderLoopMode::Continuous
        };
        with_renderer_no_wake(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.set_render_loop_mode(mode);
            }
        });
        if !enabled {
            wake_viewport(&self.viewport_id);
        }
    }

    /// Returns `true` if the render loop is currently in on-demand mode.
    #[wasm_bindgen]
    pub fn is_on_demand_render(&self) -> bool {
        with_renderer_no_wake(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.render_loop_mode() == RenderLoopMode::OnDemand)
                .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    /// Requests a single frame to be rendered on the next animation frame.
    /// Useful when in on-demand mode after out-of-band canvas changes.
    #[wasm_bindgen]
    pub fn request_render(&self) {
        with_renderer_no_wake(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.request_refresh();
            }
        });
        wake_viewport(&self.viewport_id);
    }

    #[wasm_bindgen]
    pub fn register_animation_frame(&self, callback: js_sys::Function) -> u32 {
        crate::web::jsref::frame_events::register_js_frame_callback(
            &self.viewport_id,
            splash2d_core::engine::animation::FramePhase::PreRender,
            callback,
        )
    }

    #[wasm_bindgen]
    pub fn register_post_animation_frame(&self, callback: js_sys::Function) -> u32 {
        crate::web::jsref::frame_events::register_js_frame_callback(
            &self.viewport_id,
            splash2d_core::engine::animation::FramePhase::PostRender,
            callback,
        )
    }

    #[wasm_bindgen]
    pub fn request_animation_frame(&self, callback: js_sys::Function) -> u32 {
        crate::web::jsref::frame_events::request_js_frame_callback(
            &self.viewport_id,
            splash2d_core::engine::animation::FramePhase::PreRender,
            callback,
        )
    }

    #[wasm_bindgen]
    pub fn unregister_animation_frame(&self, id: u32) -> bool {
        crate::web::jsref::frame_events::unregister_frame_callback(&self.viewport_id, id)
    }

    #[wasm_bindgen]
    pub fn clear_animation_frames(&self) {
        crate::web::jsref::frame_events::clear_frame_callbacks(&self.viewport_id);
    }

    fn cleanup_resources(&self) {
        self.stop_render_loop();
        *self.render_closure.borrow_mut() = None;
        crate::web::jsref::frame_events::clear_frame_callbacks(&self.viewport_id);
        if let Some(listeners) = self.listeners.borrow_mut().take() {
            listeners.detach();
        }
        self.id_map.borrow_mut().clear();
    }

    #[wasm_bindgen]
    pub fn destroy(&mut self) {
        self.cleanup_resources();
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().clear_shapes()
        });
        splash2d_core::sys::runtime::destroy_viewport(&self.viewport_id);
    }

    #[wasm_bindgen]
    pub fn reserve(&self, count: usize) {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().reserve(count);
        });
    }

    /// Opens a batch transaction: rendering is suppressed until `commit_batch()`.
    /// `expected_count` optionally pre-reserves memory for the incoming shapes.
    #[wasm_bindgen]
    pub fn begin_batch(&self, expected_count: Option<usize>) {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().begin_batch(expected_count);
        });
    }

    /// Closes the batch transaction and atomically arms the render pipeline.
    /// Returns `false` if no batch was open.
    #[wasm_bindgen]
    pub fn commit_batch(&self) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().commit_batch()
        })
        .unwrap_or(false)
    }

    /// Manual render gate, e.g. while awaiting `Promise.all` asset loads.
    #[wasm_bindgen]
    pub fn set_ready(&self, ready: bool) {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().set_ready(ready);
        });
    }

    /// `true` when the scene may be presented (ready and no open batch).
    #[wasm_bindgen]
    pub fn is_ready(&self) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.try_borrow().map(|r| r.is_ready()).unwrap_or(false)
        })
        .unwrap_or(false)
    }

    /// `true` while a batch transaction is open.
    #[wasm_bindgen]
    pub fn is_batching(&self) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.is_batching())
                .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn clear(&self) {
        self.id_map.borrow_mut().clear();
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().clear_shapes()
        });
    }

    #[wasm_bindgen]
    pub fn remove_shape(&self, shape: &ShapeRef) {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().remove_shape(shape.shape_id);
        });
    }

    #[wasm_bindgen]
    pub fn render_step(&self, time: Option<f64>) {
        let time = time.unwrap_or_else(|| {
            get_window()
                .and_then(|w| w.performance())
                .map(|p| p.now())
                .unwrap_or(0.0)
        });

        crate::web::jsref::frame_events::run_frame_with_events(&self.viewport_id, time, || {
            with_renderer(&self.viewport_id, |renderer| {
                if let Ok(mut r) = renderer.try_borrow_mut() {
                    r.step(time);
                }
            });
        });
    }

    #[wasm_bindgen]
    pub fn enable_fps(&self, enable: bool) {
        with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.set_enable_fps(enable);
            }
        });
    }

    #[wasm_bindgen]
    pub fn is_fps_enabled(&self) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.profiler.is_enabled())
                .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn get_fps(&self) -> f32 {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.try_borrow().map(|r| r.profiler.fps).unwrap_or(0.0)
        })
        .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn get_elapsed_seconds(&self) -> f32 {
        with_renderer(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.profiler.elapsed_time)
                .unwrap_or(0.0)
        })
        .unwrap_or(0.0)
    }

    #[wasm_bindgen]
    pub fn get_profile_breakdown(&self) -> String {
        with_renderer(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.profiler.profile_breakdown())
                .unwrap_or_default()
        })
        .unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn enable_multi_layer(&self, enable: bool) {
        with_renderer(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            r.render_graph.enable_multi_layer = enable;
            // Force a rebuild of the render graph on next step by invalidating version
            r.render_graph.last_version = None;
        });
    }

    #[wasm_bindgen]
    pub fn set_calculate_in_gpu(&self, enable: bool) {
        let strategy = if enable {
            splash2d_core::engine::render::render_trait::TransformStrategy::ContinuousSegment
        } else {
            splash2d_core::engine::render::render_trait::TransformStrategy::PerFrameCpu
        };
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().set_transform_strategy(strategy);
        });
    }

    #[wasm_bindgen]
    pub fn set_adaptive_tessellation(&self, enable: bool) {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().set_adaptive_tessellation(enable);
        });
    }

    #[wasm_bindgen]
    pub fn is_adaptive_tessellation(&self) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow().is_adaptive_tessellation()
        })
        .unwrap_or(true)
    }

    #[wasm_bindgen]
    pub fn handle_pointer_event(&self, event_type: String, x: f32, y: f32) {
        use splash2d_core::engine::events::EventType;
        let et = match event_type.to_lowercase().as_str() {
            "click" | "mouseclick" => EventType::MouseClick,
            "mousedown" | "pointerdown" | "down" => EventType::MouseDown,
            "mouseup" | "pointerup" | "up" => EventType::MouseUp,
            "mousemove" | "pointermove" | "move" => EventType::MouseMove,
            "moveover" => EventType::MoveOver,
            "mouseover" | "hover" | "starthover" => EventType::MouseOver,
            "mouseout" | "endhover" => EventType::MouseOut,
            _ => EventType::MouseClick,
        };
        let pending = with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().collect_pointer_event(et, x, y)
        })
        .unwrap_or_default();
        for (ev, handlers) in pending {
            for h in handlers {
                h.borrow_mut()(&ev);
            }
        }
    }

    #[wasm_bindgen]
    pub fn clone_shape(&self, shape: &ShapeRef) -> Option<ShapeRef> {
        let new_id = with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().clone_shape(shape.shape_id)
        })??;
        Some(create_shape_ref(
            new_id,
            self.viewport_id,
            0.0,
            AnimRunPolicy::Once,
        ))
    }

    #[wasm_bindgen]
    pub fn duplicate_shape(
        &self,
        shape: &ShapeRef,
        offset_x: f32,
        offset_y: f32,
    ) -> Option<ShapeRef> {
        let viewport = splash2d_core::sys::runtime::viewport(&self.viewport_id)?;
        let norm_offset = viewport.normalize(offset_x, offset_y);
        let new_id = with_renderer(&self.viewport_id, |renderer| {
            renderer
                .borrow_mut()
                .duplicate_shape(shape.shape_id, norm_offset)
        })??;
        Some(create_shape_ref(
            new_id,
            self.viewport_id,
            0.0,
            AnimRunPolicy::Once,
        ))
    }

    #[wasm_bindgen]
    pub fn copy_shape(&self, shape: &ShapeRef) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().copy_shape(shape.shape_id)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn cut_shape(&self, shape: &ShapeRef) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().cut_shape(shape.shape_id)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn paste(&self) -> Option<ShapeRef> {
        let new_id = with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().paste_shape(None)
        })??;
        Some(create_shape_ref(
            new_id,
            self.viewport_id,
            0.0,
            AnimRunPolicy::Once,
        ))
    }

    #[wasm_bindgen]
    pub fn paste_at(&self, x: f32, y: f32) -> Option<ShapeRef> {
        let viewport = splash2d_core::sys::runtime::viewport(&self.viewport_id)?;
        let world_pos = viewport.normalize(x, y);
        let new_id = with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().paste_shape_at(world_pos)
        })??;
        Some(create_shape_ref(
            new_id,
            self.viewport_id,
            0.0,
            AnimRunPolicy::Once,
        ))
    }

    #[wasm_bindgen]
    pub fn has_clipboard(&self) -> bool {
        with_renderer(&self.viewport_id, |renderer| {
            renderer
                .try_borrow()
                .map(|r| r.has_clipboard())
                .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn clear_clipboard(&self) {
        with_renderer(&self.viewport_id, |renderer| {
            renderer.borrow_mut().scene.clipboard.clear();
        });
    }

    #[wasm_bindgen]
    pub fn check_collision(&self, a: &ShapeRef, b: &ShapeRef) -> bool {
        a.collides_with(b)
    }

    #[wasm_bindgen]
    pub fn hit_test_point(&self, shape: &ShapeRef, x: f32, y: f32) -> bool {
        shape.contains_point(x, y)
    }
}

impl Drop for SplashCanvas {
    fn drop(&mut self) {
        if Rc::strong_count(&self.is_rendering) <= 1 {
            self.cleanup_resources();
            splash2d_core::sys::runtime::destroy_viewport(&self.viewport_id);
        }
    }
}
