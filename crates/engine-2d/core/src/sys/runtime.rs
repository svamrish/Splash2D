use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::engine::animation::{
    AnimationFrameEvent, AnimationFrameRegistry, FramePhase,
};
use crate::engine::geometry::EntityRegistry;
use crate::engine::render::renderer::{RenderLoopMode, Renderer};

use crate::math::coords::{NormExtent, NormVector};
use crate::sys::viewport::{Viewport, ViewportId};

pub struct Runtime {
    viewports: HashMap<ViewportId, Viewport>,
    renderers: HashMap<ViewportId, Rc<RefCell<Renderer>>>,
    frame_registries: HashMap<ViewportId, Rc<RefCell<AnimationFrameRegistry>>>,
    wakers: HashMap<ViewportId, Rc<dyn Fn()>>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

impl Runtime {
    pub fn new() -> Self {
        Runtime {
            viewports: HashMap::new(),
            renderers: HashMap::new(),
            frame_registries: HashMap::new(),
            wakers: HashMap::new(),
        }
    }

    pub fn create_viewport(
        &mut self,
        viewport_id: ViewportId,
        width: f32,
        height: f32,
        renderer: Renderer,
    ) {
        self.viewports
            .insert(viewport_id, Viewport::new(width, height));
        self.renderers
            .insert(viewport_id, Rc::new(RefCell::new(renderer)));
        self.frame_registries
            .insert(viewport_id, Rc::new(RefCell::new(AnimationFrameRegistry::new())));
    }

    pub fn destroy_viewport(&mut self, viewport_id: &ViewportId) {
        self.viewports.remove(viewport_id);
        self.renderers.remove(viewport_id);
        self.wakers.remove(viewport_id);
        if let Some(reg) = self.frame_registries.remove(viewport_id) {
            if let Ok(mut r) = reg.try_borrow_mut() {
                r.clear();
            }
        }
    }

    pub fn register_waker(&mut self, viewport_id: ViewportId, waker: Rc<dyn Fn()>) {
        self.wakers.insert(viewport_id, waker);
    }

    pub fn unregister_waker(&mut self, viewport_id: &ViewportId) {
        self.wakers.remove(viewport_id);
    }

    pub fn update_viewport(&mut self, viewport_id: &ViewportId, width: f32, height: f32) {
        if let Some(vp) = self.viewports.get_mut(viewport_id) {
            *vp = Viewport::new(width, height);
        }
    }

    pub fn with_viewport<F, R>(&self, viewport_id: &ViewportId, f: F) -> Option<R>
    where
        F: FnOnce(&Viewport) -> R,
    {
        self.viewports.get(viewport_id).map(f)
    }
}

thread_local! {
    static RUNTIME: Rc<RefCell<Runtime>> = Rc::new(RefCell::new(Runtime::new()));
}

pub fn destroy_viewport(viewport_id: &ViewportId) {
    with_runtime(|runtime| runtime.destroy_viewport(viewport_id));
}

pub fn update_viewport(viewport_id: &ViewportId, width: f32, height: f32) {
    with_runtime(|runtime| runtime.update_viewport(viewport_id, width, height));
}

pub fn with_runtime<F, R>(f: F) -> R
where
    F: FnOnce(&mut Runtime) -> R,
{
    RUNTIME.with(|runtime| f(&mut runtime.borrow_mut()))
}

pub fn with_viewport<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&Viewport) -> R,
{
    RUNTIME.with(|runtime| runtime.borrow().with_viewport(viewport_id, f))
}

pub fn register_viewport_waker(viewport_id: ViewportId, waker: Rc<dyn Fn()>) {
    with_runtime(|runtime| runtime.register_waker(viewport_id, waker));
}

pub fn unregister_viewport_waker(viewport_id: &ViewportId) {
    with_runtime(|runtime| runtime.unregister_waker(viewport_id));
}

pub fn wake_viewport(viewport_id: &ViewportId) {
    let waker = RUNTIME.with(|runtime| runtime.borrow().wakers.get(viewport_id).cloned());
    if let Some(w) = waker {
        w();
    }
}

/// Accesses the viewport's `Renderer` without triggering the on-demand render waker.
/// Used internally by the render loop itself during `Renderer::step()`.
pub fn with_renderer_no_wake<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&Rc<RefCell<Renderer>>) -> R,
{
    let any_renderer =
        RUNTIME.with(|runtime| runtime.borrow().renderers.get(viewport_id).cloned())?;

    Some(f(&any_renderer))
}

pub fn with_renderer<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&Rc<RefCell<Renderer>>) -> R,
{
    let any_renderer =
        RUNTIME.with(|runtime| runtime.borrow().renderers.get(viewport_id).cloned())?;

    let result = f(&any_renderer);

    let should_wake = any_renderer
        .try_borrow()
        .map(|r| r.render_loop_mode() == RenderLoopMode::OnDemand && r.is_ready())
        .unwrap_or(false);
    if should_wake {
        wake_viewport(viewport_id);
    }

    Some(result)
}

/// Accesses the per-viewport [`AnimationFrameRegistry`] independently of the `Renderer` borrow.
pub fn with_frame_registry<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&Rc<RefCell<AnimationFrameRegistry>>) -> R,
{
    let registry = RUNTIME.with(|runtime| {
        runtime
            .borrow()
            .frame_registries
            .get(viewport_id)
            .cloned()
    })?;

    let result = f(&registry);

    let has_callbacks = registry
        .try_borrow()
        .map(|reg| !reg.is_empty())
        .unwrap_or(false);
    if has_callbacks {
        wake_viewport(viewport_id);
    }

    Some(result)
}

/// Advances the viewport's frame clock and returns the [`AnimationFrameEvent`] for this tick.
pub fn begin_animation_frame(
    viewport_id: &ViewportId,
    timestamp_ms: f64,
) -> Option<AnimationFrameEvent> {
    with_frame_registry(viewport_id, |registry| {
        registry.borrow_mut().begin_frame(timestamp_ms)
    })
}

/// Dispatches all registered animation frame callbacks for `phase` outside any
/// `Renderer` or `AnimationFrameRegistry` borrow.
pub fn dispatch_frame_phase(
    viewport_id: &ViewportId,
    phase: FramePhase,
    event: AnimationFrameEvent,
) {
    let Some(registry) =
        RUNTIME.with(|runtime| runtime.borrow().frame_registries.get(viewport_id).cloned())
    else {
        return;
    };
    AnimationFrameRegistry::dispatch_phase(&registry, phase, event);
}

pub fn with_entities<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&mut EntityRegistry) -> R,
{
    with_renderer(viewport_id, |renderer: &Rc<RefCell<Renderer>>| {
        if let Ok(mut r) = renderer.try_borrow_mut() {
            Some(f(&mut r.scene.entity_stores))
        } else {
            None
        }
    })
    .flatten()
}

pub fn with_entities_mut<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&mut EntityRegistry) -> R,
{
    with_entities::<F, R>(viewport_id, f)
}

pub fn set_origin(
    viewport_id: &ViewportId,
    shape_id: crate::engine::geometry::entity_store::ShapeId,
    origin: NormVector,
) {
    with_entities(viewport_id, |entities| {
        entities.set_origin(shape_id, origin);
    });
}

pub fn viewport(viewport_id: &ViewportId) -> Option<Viewport> {
    RUNTIME.with(|runtime| runtime.borrow().viewports.get(viewport_id).copied())
}

pub fn normalize(viewport_id: &ViewportId, x: f32, y: f32) -> Option<NormVector> {
    RUNTIME.with(|runtime| {
        runtime
            .borrow()
            .with_viewport(viewport_id, |viewport| viewport.normalize(x, y))
    })
}

pub fn normalize_extent(viewport_id: &ViewportId, width: f32, height: f32) -> Option<NormExtent> {
    RUNTIME.with(|runtime| {
        runtime.borrow().with_viewport(viewport_id, |viewport| {
            viewport.normalize_extent(width, height)
        })
    })
}
