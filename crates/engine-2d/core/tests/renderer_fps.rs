use splash2d_core::engine::{
    geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive, EntityRegistry},
    render::{render_trait::RenderableTrait, renderer::Renderer},
};
use std::{any::Any, cell::RefCell, rc::Rc};

struct DummyRenderable;

impl RenderableTrait for DummyRenderable {
    fn register(&mut self, _shape_id: ShapeId, _shape: Rc<RefCell<ShapePrimitive>>) {}
    fn unregister(&mut self, _shape_id: ShapeId) {}
    fn update(&mut self, _shape_id: ShapeId, _entities: &EntityRegistry) {}
    fn remove(&mut self, _shape_id: ShapeId, _entities: &EntityRegistry) {}
    fn clear(&mut self) {}
    fn move_shape_after(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}
    fn move_shape_before(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}
    fn render_shapes(&mut self, _shape_ids: &[ShapeId], _entities: &EntityRegistry) {}
    fn step_shapes(&mut self, _time_ms: u64) -> bool {
        false
    }
    fn get_shape(&self, _shape_id: ShapeId) -> Option<Rc<RefCell<ShapePrimitive>>> {
        None
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[test]
fn test_optional_fps_calculation() {
    let mut renderer = Renderer::new(Box::new(DummyRenderable), 800.0, 600.0);

    // 1. By default, FPS calculation must be disabled for optimal performance
    assert!(!renderer.is_fps_enabled());
    assert!(!renderer.profiler.is_enabled());
    assert_eq!(renderer.fps(), 0.0);
    assert_eq!(renderer.profiler.fps, 0.0);
    assert_eq!(renderer.profile_times(), [0.0; 4]);
    assert_eq!(renderer.profiler.profile_times, [0.0; 4]);

    // Stepping frames when disabled keeps fps at 0.0 without executing profiling overhead
    renderer.step(0.0);
    renderer.step(500.0);
    renderer.step(1100.0);
    renderer.step(2000.0);
    assert_eq!(renderer.fps(), 0.0);
    assert_eq!(renderer.profiler.fps, 0.0);
    assert_eq!(renderer.profile_times(), [0.0; 4]);

    // 2. Enable FPS calculation
    renderer.set_enable_fps(true);
    assert!(renderer.is_fps_enabled());
    assert!(renderer.profiler.is_enabled());

    // Step across a 1000ms+ window to trigger calculation
    renderer.mark_dirty(0);
    renderer.step(2100.0);
    for t in (2200..=3200).step_by(100) {
        renderer.mark_dirty(0);
        renderer.step(t as f64);
    }

    // Now FPS should be calculated and non-zero
    assert!(renderer.fps() > 0.0);
    assert!(renderer.profiler.fps > 0.0);

    // 3. Disabling FPS resets the values and stops further calculations
    renderer.set_enable_fps(false);
    assert!(!renderer.is_fps_enabled());
    assert!(!renderer.profiler.is_enabled());
    assert_eq!(renderer.fps(), 0.0);
    assert_eq!(renderer.profiler.fps, 0.0);
    assert_eq!(renderer.profile_times(), [0.0; 4]);

    renderer.step(4500.0);
    assert_eq!(renderer.fps(), 0.0);
    assert_eq!(renderer.profiler.fps, 0.0);
}
