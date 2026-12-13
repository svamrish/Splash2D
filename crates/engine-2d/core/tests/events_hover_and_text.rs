use std::{cell::RefCell, rc::Rc};

use splash2d_core::{
    engine::{
        events::{Event, EventType},
        geometry::{
            entity_store::ShapeId,
            shape_primitive::ShapePrimitive,
            shape_trait::{CollisionBoundary, CollisionTrait},
            text::{Text, TextAlign},
            EntityRegistry,
        },
        render::{render_trait::RenderableTrait, renderer::Renderer},
    },
    geometry::shapes::rect::Rectangle,
    math::coords::NormVector,
};

struct HitTestMockContext {
    shapes: Vec<Option<Rc<RefCell<ShapePrimitive>>>>,
}

impl HitTestMockContext {
    fn new() -> Self {
        Self { shapes: Vec::new() }
    }
}

impl RenderableTrait for HitTestMockContext {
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

    fn render_shapes(&mut self, _shape_ids: &[ShapeId], _entities: &EntityRegistry) {}

    fn step_shapes(&mut self, _time_ms: u64) -> bool {
        false
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn set_scale_factor(&mut self, _scale_factor: f32) {}

    fn get_shape(&self, shape_id: ShapeId) -> Option<Rc<RefCell<ShapePrimitive>>> {
        self.shapes.get(shape_id).and_then(|s| s.clone())
    }

    fn hit_test(&self, shape_id: ShapeId, x: f32, y: f32, entities: &EntityRegistry) -> bool {
        let Some(tf) = entities.get_transform(shape_id) else {
            return false;
        };
        let Some(Some(shape_rc)) = self.shapes.get(shape_id) else {
            return false;
        };
        match &*shape_rc.borrow() {
            ShapePrimitive::Rectangle(r) => {
                x >= tf.position.x.value
                    && x <= tf.position.x.value + r.width.value
                    && y >= tf.position.y.value
                    && y <= tf.position.y.value + r.height.value
            }
            _ => false,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn add_box(renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32) -> ShapeId {
    let id = renderer
        .scene
        .entity_stores
        .add(NormVector::default(), NormVector::from_f32(x, y));
    let rect = ShapePrimitive::Rectangle(Rectangle::new(w.into(), h.into()));
    renderer.scene.entity_stores.init_collider(id, &rect);
    renderer
        .render_context
        .register(id, Rc::new(RefCell::new(rect)));
    id
}

#[test]
fn test_hover_enter_leave_synthesis_and_pointer_leave() {
    let mut renderer = Renderer::new(Box::new(HitTestMockContext::new()), 1000.0, 1000.0);
    let box_a = add_box(&mut renderer, 0.1, 0.1, 0.2, 0.2);
    let box_b = add_box(&mut renderer, 0.5, 0.1, 0.2, 0.2);
    renderer.scene.entity_stores.rebuild_quadtree();

    let log: Rc<RefCell<Vec<(ShapeId, &'static str)>>> = Rc::new(RefCell::new(Vec::new()));

    {
        let log = log.clone();
        renderer.subscribe(box_a, EventType::MouseOver, move |_| {
            log.borrow_mut().push((box_a, "over"));
        });
    }
    {
        let log = log.clone();
        renderer.subscribe(box_a, EventType::MouseOut, move |_| {
            log.borrow_mut().push((box_a, "out"));
        });
    }
    {
        let log = log.clone();
        renderer.subscribe(box_b, EventType::MouseOver, move |_| {
            log.borrow_mut().push((box_b, "over"));
        });
    }
    {
        let log = log.clone();
        renderer.subscribe(box_b, EventType::MouseOut, move |_| {
            log.borrow_mut().push((box_b, "out"));
        });
    }

    // Move onto A -> MouseOver(A)
    renderer.handle_pointer_event(EventType::MouseMove, 150.0, 150.0);
    assert_eq!(renderer.event_manager.hovered_entity(), Some(box_a));
    assert_eq!(&*log.borrow(), &[(box_a, "over")]);

    // Move onto B -> MouseOut(A) then MouseOver(B)
    renderer.handle_pointer_event(EventType::MouseMove, 550.0, 150.0);
    assert_eq!(renderer.event_manager.hovered_entity(), Some(box_b));
    assert_eq!(
        &*log.borrow(),
        &[(box_a, "over"), (box_a, "out"), (box_b, "over")]
    );

    // Move onto empty background -> MouseOut(B)
    renderer.handle_pointer_event(EventType::MouseMove, 900.0, 900.0);
    assert_eq!(renderer.event_manager.hovered_entity(), None);
    assert_eq!(
        &*log.borrow(),
        &[
            (box_a, "over"),
            (box_a, "out"),
            (box_b, "over"),
            (box_b, "out")
        ]
    );

    // Re-enter A, then leave canvas via pointerleave -> MouseOut(A)
    renderer.handle_pointer_event(EventType::MouseMove, 150.0, 150.0);
    let dispatches = renderer.collect_pointer_leave(0.0, 0.0);
    for (ev, handlers) in dispatches {
        for h in handlers {
            h.borrow_mut()(&ev);
        }
    }
    assert_eq!(renderer.event_manager.hovered_entity(), None);
    assert_eq!(
        &*log.borrow(),
        &[
            (box_a, "over"),
            (box_a, "out"),
            (box_b, "over"),
            (box_b, "out"),
            (box_a, "over"),
            (box_a, "out"),
        ]
    );
}

#[test]
fn test_deferred_event_dispatch_allows_reentrant_renderer_borrow_mut() {
    let renderer = Rc::new(RefCell::new(Renderer::new(
        Box::new(HitTestMockContext::new()),
        1000.0,
        1000.0,
    )));
    let id = {
        let mut r = renderer.borrow_mut();
        let id = add_box(&mut r, 0.1, 0.1, 0.2, 0.2);
        r.scene.entity_stores.rebuild_quadtree();
        id
    };

    let clicked = Rc::new(RefCell::new(false));
    {
        let r_clone = renderer.clone();
        let clicked_clone = clicked.clone();
        renderer
            .borrow_mut()
            .subscribe(id, EventType::MouseClick, move |ev: &Event| {
                assert_eq!(ev.event_type(), EventType::MouseClick);
                // Mutably borrowing Renderer inside callback MUST NOT panic
                r_clone.borrow_mut().mark_dirty(id);
                *clicked_clone.borrow_mut() = true;
            });
    }

    let pending = renderer
        .borrow_mut()
        .collect_pointer_event(EventType::MouseClick, 150.0, 150.0);
    for (ev, handlers) in pending {
        for h in handlers {
            h.borrow_mut()(&ev);
        }
    }

    assert!(*clicked.borrow());
}

#[test]
fn test_text_set_content_and_vertical_middle_collision_bounds() {
    let mut text = Text::new(
        "Hello".to_string(),
        20,
        "Inter".to_string(),
        Some(0.4.into()),
        Some(0.1.into()),
        Some(TextAlign::Left),
    );
    match text.get_collision_boundary() {
        CollisionBoundary::Rectangle { min, max } => {
            assert!(min.x.value.abs() < 1e-6);
            assert!((max.x.value - 0.4).abs() < 1e-6);
            assert!((min.y.value + 0.05).abs() < 1e-6);
            assert!((max.y.value - 0.05).abs() < 1e-6);
        }
        other => panic!("expected rectangle boundary, got {other:?}"),
    }

    text.alignment = TextAlign::Right;
    match text.get_collision_boundary() {
        CollisionBoundary::Rectangle { min, max } => {
            assert!((min.x.value + 0.4).abs() < 1e-6);
            assert!(max.x.value.abs() < 1e-6);
            assert!((min.y.value + 0.05).abs() < 1e-6);
            assert!((max.y.value - 0.05).abs() < 1e-6);
        }
        other => panic!("expected rectangle boundary, got {other:?}"),
    }

    text.set_content("Updated".to_string());
    assert_eq!(text.content, "Updated");
    assert_eq!(text.width.get().value, 0.0);
    assert_eq!(text.height.get().value, 0.0);
}
