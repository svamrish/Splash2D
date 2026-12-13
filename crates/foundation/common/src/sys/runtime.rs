use std::{any::Any, cell::RefCell, collections::HashMap, rc::Rc};

use crate::math::coords::{NormExtent, NormVector};
use crate::sys::viewport::{Viewport, ViewportId};

/// Multi-viewport engine runtime orchestrating viewports, renderers, and global events.
pub struct Runtime {
    viewports: HashMap<ViewportId, Viewport>,
    renderers: HashMap<ViewportId, Rc<dyn Any>>,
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
        }
    }

    /// Registers a viewport with the given dimensions.
    pub fn create_viewport(&mut self, viewport_id: ViewportId, width: f32, height: f32) {
        self.viewports
            .insert(viewport_id, Viewport::new(width, height));
    }

    /// Registers a viewport with the given dimensions and associates a typed renderer.
    pub fn create_viewport_with_renderer<R: 'static>(
        &mut self,
        viewport_id: ViewportId,
        width: f32,
        height: f32,
        renderer: R,
    ) {
        self.create_viewport(viewport_id, width, height);
        self.register_renderer(viewport_id, Rc::new(RefCell::new(renderer)));
    }

    /// Registers a typed renderer for a specific viewport.
    pub fn register_renderer<R: 'static>(
        &mut self,
        viewport_id: ViewportId,
        renderer: Rc<RefCell<R>>,
    ) {
        self.renderers.insert(viewport_id, renderer);
    }

    /// Registers a type-erased renderer for a specific viewport.
    pub fn register_any_renderer(&mut self, viewport_id: ViewportId, renderer: Rc<dyn Any>) {
        self.renderers.insert(viewport_id, renderer);
    }

    /// Removes a viewport and its associated renderer.
    pub fn destroy_viewport(&mut self, viewport_id: &ViewportId) {
        self.viewports.remove(viewport_id);
        self.renderers.remove(viewport_id);
    }

    /// Executes a closure with a reference to the specified viewport.
    pub fn with_viewport<F, Out>(&self, viewport_id: &ViewportId, f: F) -> Option<Out>
    where
        F: FnOnce(&Viewport) -> Out,
    {
        self.viewports.get(viewport_id).map(f)
    }

    /// Retrieves a copy of the specified viewport.
    pub fn get_viewport(&self, viewport_id: &ViewportId) -> Option<Viewport> {
        self.viewports.get(viewport_id).copied()
    }

    /// Executes a closure with a downcast typed renderer.
    pub fn with_renderer<R: 'static, F, Out>(&self, viewport_id: &ViewportId, f: F) -> Option<Out>
    where
        F: FnOnce(&Rc<RefCell<R>>) -> Out,
    {
        let any_renderer = self.renderers.get(viewport_id)?;
        let renderer = any_renderer.clone().downcast::<RefCell<R>>().ok()?;
        Some(f(&renderer))
    }
}

thread_local! {
    static RUNTIME: Rc<RefCell<Runtime>> = Rc::new(RefCell::new(Runtime::new()));
}

/// Destroys a viewport and its associated renderer in the thread-local runtime.
pub fn destroy_viewport(viewport_id: &ViewportId) {
    with_runtime(|runtime| runtime.destroy_viewport(viewport_id));
}

/// Executes a closure with a mutable reference to the thread-local runtime.
pub fn with_runtime<F, R>(f: F) -> R
where
    F: FnOnce(&mut Runtime) -> R,
{
    RUNTIME.with(|runtime| f(&mut runtime.borrow_mut()))
}

/// Executes a closure with a reference to a viewport in the thread-local runtime.
pub fn with_viewport<F, R>(viewport_id: &ViewportId, f: F) -> Option<R>
where
    F: FnOnce(&Viewport) -> R,
{
    RUNTIME.with(|runtime| runtime.borrow().with_viewport(viewport_id, f))
}

/// Executes a closure with a typed renderer in the thread-local runtime.
pub fn with_renderer<R: 'static, F, Out>(viewport_id: &ViewportId, f: F) -> Option<Out>
where
    F: FnOnce(&Rc<RefCell<R>>) -> Out,
{
    RUNTIME.with(|runtime| runtime.borrow().with_renderer::<R, F, Out>(viewport_id, f))
}

/// Retrieves a copy of a viewport from the thread-local runtime.
pub fn viewport(viewport_id: &ViewportId) -> Option<Viewport> {
    RUNTIME.with(|runtime| runtime.borrow().get_viewport(viewport_id))
}

/// Normalizes coordinates relative to the specified viewport extent.
pub fn normalize(viewport_id: &ViewportId, x: f32, y: f32) -> Option<NormVector> {
    RUNTIME.with(|runtime| {
        runtime
            .borrow()
            .with_viewport(viewport_id, |viewport| viewport.normalize(x, y))
    })
}

/// Normalizes extents relative to the specified viewport extent.
pub fn normalize_extent(viewport_id: &ViewportId, width: f32, height: f32) -> Option<NormExtent> {
    RUNTIME.with(|runtime| {
        runtime.borrow().with_viewport(viewport_id, |viewport| {
            viewport.normalize_extent(width, height)
        })
    })
}
