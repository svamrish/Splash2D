use crate::sys::{FpsProfiler, Viewport};

/// Generalized lifecycle abstraction for 2D and 3D renderers in Splash.
pub trait RendererTrait {
    /// Returns a reference to the active viewport.
    fn viewport(&self) -> &Viewport;

    /// Updates the viewport extents upon resize.
    fn resize(&mut self, width: f32, height: f32);

    /// Renders a single frame.
    fn render_frame(&mut self);

    /// Enables or disables vertical synchronization.
    fn set_vsync(&mut self, enabled: bool);

    /// Checks if vertical synchronization is currently enabled.
    fn is_vsync(&self) -> bool;

    /// Optional FPS and pipeline stage profiler reference.
    fn profiler(&self) -> Option<&FpsProfiler> {
        None
    }

    /// Optional mutable FPS and pipeline stage profiler reference.
    fn profiler_mut(&mut self) -> Option<&mut FpsProfiler> {
        None
    }

    /// Clears any cached frame or shape primitives.
    fn clear(&mut self) {}
}
