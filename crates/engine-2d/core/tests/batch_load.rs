//! Tests for transactional batch loading and the render gate
//! (`begin_batch` / `commit_batch` / `set_ready`) on `Renderer`.

use splash2d_core::{
    engine::{
        geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive, EntityRegistry},
        render::{render_trait::RenderableTrait, renderer::Renderer},
    },
    math::coords::NormVector,
};
use std::{any::Any, cell::RefCell, rc::Rc};

#[derive(Default)]
struct Stats {
    frames: usize,
    invalidations: usize,
    reserved: usize,
    last_update_batch_len: usize,
}

struct RecordingRenderable {
    stats: Rc<RefCell<Stats>>,
}

impl RenderableTrait for RecordingRenderable {
    fn reserve(&mut self, count: usize) {
        self.stats.borrow_mut().reserved += count;
    }
    fn register(&mut self, _shape_id: ShapeId, _shape: Rc<RefCell<ShapePrimitive>>) {}
    fn unregister(&mut self, _shape_id: ShapeId) {}
    fn update(&mut self, _shape_id: ShapeId, _entities: &EntityRegistry) {}
    fn update_batch(&mut self, shape_ids: &[ShapeId], _entities: &EntityRegistry) {
        self.stats.borrow_mut().last_update_batch_len = shape_ids.len();
    }
    fn remove(&mut self, _shape_id: ShapeId, _entities: &EntityRegistry) {}
    fn clear(&mut self) {}
    fn move_shape_after(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}
    fn move_shape_before(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}
    fn render_shapes(&mut self, _shape_ids: &[ShapeId], _entities: &EntityRegistry) {}
    fn end_frame(&mut self) {
        self.stats.borrow_mut().frames += 1;
    }
    fn invalidate_batches(&mut self) {
        self.stats.borrow_mut().invalidations += 1;
    }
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

fn make_renderer() -> (Renderer, Rc<RefCell<Stats>>) {
    let stats = Rc::new(RefCell::new(Stats::default()));
    let renderer = Renderer::new(
        Box::new(RecordingRenderable {
            stats: stats.clone(),
        }),
        800.0,
        600.0,
    );
    (renderer, stats)
}

fn add_entities(renderer: &mut Renderer, count: usize) {
    for _ in 0..count {
        renderer
            .scene
            .entity_stores
            .add(NormVector::default(), NormVector::default());
    }
}

#[test]
fn renderer_is_ready_by_default() {
    let (mut renderer, stats) = make_renderer();
    assert!(renderer.is_ready());
    assert!(!renderer.is_batching());

    assert!(renderer.step(0.0));
    assert_eq!(stats.borrow().frames, 1);
}

#[test]
fn begin_batch_reserves_capacity_and_gates_rendering() {
    let (mut renderer, stats) = make_renderer();

    renderer.begin_batch(Some(128));
    assert!(renderer.is_batching());
    assert!(!renderer.is_ready());
    assert_eq!(stats.borrow().reserved, 128);

    add_entities(&mut renderer, 50);

    // No frames may be presented while the batch is open.
    for t in 0..10 {
        assert!(!renderer.step(t as f64 * 16.0));
    }
    renderer.render_once();
    assert_eq!(stats.borrow().frames, 0);
}

#[test]
fn commit_batch_presents_all_entities_in_one_frame() {
    let (mut renderer, stats) = make_renderer();

    renderer.begin_batch(None);
    add_entities(&mut renderer, 64);
    renderer.step(0.0);
    assert_eq!(stats.borrow().frames, 0);

    assert!(renderer.commit_batch());
    assert!(renderer.is_ready());
    assert!(!renderer.is_batching());
    assert!(stats.borrow().invalidations >= 1);
    assert!(!renderer.scene.entity_stores.spatial.quadtree_dirty);

    assert!(renderer.step(16.0));
    assert_eq!(stats.borrow().frames, 1);
    assert_eq!(stats.borrow().last_update_batch_len, 64);
}

#[test]
fn commit_after_first_frame_forces_full_refresh() {
    let (mut renderer, stats) = make_renderer();
    add_entities(&mut renderer, 4);
    renderer.step(0.0);
    assert_eq!(stats.borrow().frames, 1);

    // Stream a second batch into an already running scene.
    renderer.begin_batch(Some(10));
    add_entities(&mut renderer, 10);
    assert!(!renderer.step(16.0));
    assert!(renderer.commit_batch());

    assert!(renderer.step(32.0));
    assert_eq!(stats.borrow().frames, 2);
    assert_eq!(stats.borrow().last_update_batch_len, 14);

    // Refresh is one-shot: an idle frame afterwards does no work.
    assert!(!renderer.step(48.0));
    assert_eq!(stats.borrow().frames, 2);
}

#[test]
fn commit_without_open_batch_is_noop() {
    let (mut renderer, _stats) = make_renderer();
    assert!(!renderer.commit_batch());
    assert!(renderer.is_ready());
}

#[test]
fn nested_begin_batch_keeps_single_transaction() {
    let (mut renderer, _stats) = make_renderer();
    renderer.begin_batch(None);
    renderer.begin_batch(None);
    assert!(renderer.commit_batch());
    assert!(!renderer.is_batching());
    assert!(!renderer.commit_batch());
}

#[test]
fn set_ready_gates_independently_of_batching() {
    let (mut renderer, stats) = make_renderer();
    add_entities(&mut renderer, 8);

    renderer.set_ready(false);
    assert!(!renderer.is_ready());

    // Committing a batch must not override the manual gate.
    renderer.begin_batch(None);
    assert!(renderer.commit_batch());
    assert!(!renderer.is_ready());
    assert!(!renderer.step(0.0));
    assert_eq!(stats.borrow().frames, 0);

    renderer.set_ready(true);
    assert!(renderer.is_ready());
    assert!(renderer.step(16.0));
    assert_eq!(stats.borrow().frames, 1);
    assert_eq!(stats.borrow().last_update_batch_len, 8);
}
