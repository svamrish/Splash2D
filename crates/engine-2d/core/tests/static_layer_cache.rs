use std::{cell::RefCell, rc::Rc};

use splash2d_core::{
    engine::{
        geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive, EntityRegistry},
        render::{render_graph::LayerType, render_trait::RenderableTrait, renderer::Renderer},
    },
    geometry::shapes::rect::Rectangle,
    math::coords::NormVector,
};

type StaticLayerCallLog = Rc<RefCell<Vec<(u64, Vec<ShapeId>, bool)>>>;

struct StaticLayerMockContext {
    shapes: Vec<Option<Rc<RefCell<ShapePrimitive>>>>,
    handle_static: bool,
    pub static_calls: StaticLayerCallLog,
    pub render_shapes_calls: Rc<RefCell<Vec<Vec<ShapeId>>>>,
}

impl StaticLayerMockContext {
    fn new(handle_static: bool) -> Self {
        Self {
            shapes: Vec::new(),
            handle_static,
            static_calls: Rc::new(RefCell::new(Vec::new())),
            render_shapes_calls: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

impl RenderableTrait for StaticLayerMockContext {
    fn register(&mut self, shape_id: ShapeId, shape: Rc<RefCell<ShapePrimitive>>) {
        if shape_id >= self.shapes.len() {
            self.shapes.resize(shape_id + 1, None);
        }
        self.shapes[shape_id] = Some(shape);
    }

    fn unregister(&mut self, shape_id: ShapeId) {
        if shape_id < self.shapes.len() {
            self.shapes[shape_id] = None;
        }
    }

    fn update(&mut self, _shape_id: ShapeId, _entities: &EntityRegistry) {}

    fn remove(&mut self, shape_id: ShapeId, _entities: &EntityRegistry) {
        self.unregister(shape_id);
    }

    fn clear(&mut self) {
        self.shapes.clear();
    }

    fn move_shape_after(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}

    fn move_shape_before(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}

    fn render_shapes(&mut self, shape_ids: &[ShapeId], _entities: &EntityRegistry) {
        self.render_shapes_calls
            .borrow_mut()
            .push(shape_ids.to_vec());
    }

    fn render_static_layer(
        &mut self,
        target_id: u64,
        shape_ids: &[ShapeId],
        is_dirty: bool,
        _entities: &EntityRegistry,
    ) -> bool {
        self.static_calls
            .borrow_mut()
            .push((target_id, shape_ids.to_vec(), is_dirty));
        self.handle_static
    }

    fn step_shapes(&mut self, _time_ms: u64) -> bool {
        false
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn set_scale_factor(&mut self, _scale_factor: f32) {}

    fn get_shape(&self, shape_id: ShapeId) -> Option<Rc<RefCell<ShapePrimitive>>> {
        self.shapes.get(shape_id).and_then(|s| s.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn populate_three_static_shapes(renderer: &mut Renderer) {
    for i in 0..3 {
        let id = renderer.scene.entity_stores.add(
            NormVector::from_f32(0.1 * (i as f32), 0.1),
            NormVector::from_f32(0.1, 0.1),
        );
        renderer.render_context.register(
            id,
            Rc::new(RefCell::new(ShapePrimitive::Rectangle(Rectangle::new(
                0.1.into(),
                0.1.into(),
            )))),
        );
    }
}

#[test]
fn test_renderer_dispatches_static_layers_and_clears_is_dirty_when_handled() {
    let mock = StaticLayerMockContext::new(true);
    let static_calls = mock.static_calls.clone();
    let render_shapes_calls = mock.render_shapes_calls.clone();

    let mut renderer = Renderer::new(Box::new(mock), 800.0, 600.0);
    populate_three_static_shapes(&mut renderer);

    assert!(renderer.step(16.0));
    assert_eq!(static_calls.borrow().len(), 1);
    assert_eq!(static_calls.borrow()[0], (0, vec![0, 1, 2], true));
    assert!(render_shapes_calls.borrow().is_empty());

    match &renderer.render_graph.layers[0] {
        LayerType::Static {
            target_id,
            is_dirty,
            ..
        } => {
            assert_eq!(*target_id, Some(0));
            assert!(!*is_dirty);
        }
        other => panic!("expected static layer, got {other:?}"),
    }

    renderer.render_frame();
    assert_eq!(static_calls.borrow().len(), 2);
    assert_eq!(static_calls.borrow()[1], (0, vec![0, 1, 2], false));
    assert!(render_shapes_calls.borrow().is_empty());
}

#[test]
fn test_renderer_falls_back_to_render_shapes_when_static_layer_unhandled() {
    let mock = StaticLayerMockContext::new(false);
    let static_calls = mock.static_calls.clone();
    let render_shapes_calls = mock.render_shapes_calls.clone();

    let mut renderer = Renderer::new(Box::new(mock), 800.0, 600.0);
    populate_three_static_shapes(&mut renderer);

    assert!(renderer.step(16.0));
    assert_eq!(static_calls.borrow().len(), 1);
    assert_eq!(static_calls.borrow()[0], (0, vec![0, 1, 2], true));
    assert_eq!(&*render_shapes_calls.borrow(), &[vec![0, 1, 2]]);

    match &renderer.render_graph.layers[0] {
        LayerType::Static { is_dirty, .. } => {
            assert!(*is_dirty);
        }
        other => panic!("expected static layer, got {other:?}"),
    }
}
