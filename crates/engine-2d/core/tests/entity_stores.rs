use splash2d_core::{
    engine::{
        animation::transform::Transform,
        events::{Event, EventType},
        geometry::{
            active_entity_store::{ActiveEntityStore, ActiveTrack},
            entity_store::{EntityRegistry, EntityStore},
            reactive_entity_store::{ReactiveEntityStore, ReactiveTrack},
            PlayableTrait, SteppableTrait, TransformStoreTrait,
        },
    },
    math::{coords::NormVector, norm::n32},
};

#[test]
fn test_entity_store_basic() {
    let mut store = EntityStore::new();
    let mut t1 = Transform::default();
    t1.position.x = n32::from(15.0);
    let idx0 = store.add(10, NormVector::default(), t1);
    assert_eq!(idx0, 0);
    assert_eq!(store.len(), 1);
    assert_eq!(store.get_world_position(0).unwrap().x.value, 15.0);

    let mut t2 = Transform::default();
    t2.position.x = n32::from(30.0);
    let idx1 = store.add(11, NormVector::default(), t2);
    assert_eq!(idx1, 1);
    assert_eq!(store.len(), 2);

    let (moved, _, removed_t) = store.remove(0);
    assert_eq!(moved, Some(11));
    assert_eq!(removed_t.position.x.value, 15.0);
    assert_eq!(store.len(), 1);
    assert_eq!(store.get_world_position(0).unwrap().x.value, 30.0);
}

#[test]
fn test_active_entity_store_animation_controls() {
    let mut store = ActiveEntityStore::new();
    let mut track = ActiveTrack::new(Transform::default());
    let mut end_t = Transform::default();
    end_t.position.x = n32::from(100.0);
    track.set_transform(1000, end_t, None);

    let idx = store.add_with_track(1, NormVector::default(), Transform::default(), track);
    assert_eq!(idx, 0);

    // Initial step to 400ms: moves to 40.0
    let changed = store.step(400);
    assert_eq!(changed, vec![1]);
    let t = store.get_transform(idx).unwrap();
    assert!((t.position.x.value - 40.0).abs() < 1e-4);

    // Pause at 400ms: stepping further to 600ms does not change position
    store.pause(idx);
    let changed_paused = store.step(600);
    assert!(changed_paused.is_empty());
    let t_paused = store.get_transform(idx).unwrap();
    assert!((t_paused.position.x.value - 40.0).abs() < 1e-4);

    // Resume: stepping to 800ms advances by 200ms (from 400ms to 600ms -> position 60.0)
    store.resume(idx);
    let changed_resumed = store.step(800);
    assert_eq!(changed_resumed, vec![1]);
    let t_resumed = store.get_transform(idx).unwrap();
    assert!((t_resumed.position.x.value - 60.0).abs() < 1e-4);

    // Stop: resets playback to 0 and position back to keyframe 0
    store.stop(idx);
    let t_stopped = store.get_transform(idx).unwrap();
    assert_eq!(t_stopped.position.x.value, 0.0);

    // Start again: begins from 0
    store.start(idx);
    let changed_start = store.step(900);
    assert_eq!(changed_start, vec![1]);
    let t_restarted = store.get_transform(idx).unwrap();
    assert!((t_restarted.position.x.value - 90.0).abs() < 1e-4);

    // Test looping control via set_loop and r#loop
    store.set_loop(idx, false);
    assert!(!store.tracks[idx].loop_anim);
    store.r#loop(idx, true);
    assert!(store.tracks[idx].loop_anim);
}

#[test]
fn test_reactive_entity_store_moves_only_when_triggered() {
    let mut store = ReactiveEntityStore::new();
    let initial_t = Transform::default();
    let speed = NormVector::from_f32(100.0, 0.0); // 100 px/sec in x (signed speed)

    let idx = store.add(42, NormVector::default(), initial_t, speed);
    assert_eq!(idx, 0);

    // Before being triggered, the reactive entity MUST NOT move reactively
    let changed_untriggered = store.step(500);
    assert!(changed_untriggered.is_empty());
    let t_before = store.get_transform(idx).unwrap();
    assert_eq!(t_before.position.x.value, 0.0);
    assert_eq!(t_before.position.y.value, 0.0);

    // Trigger the reactive entity via external event / trigger()
    store.trigger(idx);
    assert!(store.is_moving(idx));

    // After 1000ms (1 second), with speed 100.0, position.x should increase by 100.0
    let changed_after = store.step(1500);
    assert_eq!(changed_after, vec![42]);
    let t_after = store.get_transform(idx).unwrap();
    assert!((t_after.position.x.value - 100.0).abs() < 1e-3);
    assert_eq!(t_after.position.y.value, 0.0);

    // Stop moving: position freezes
    store.stop_moving(idx);
    let changed_stopped = store.step(2000);
    assert!(changed_stopped.is_empty());
    let t_stopped = store.get_transform(idx).unwrap();
    assert!((t_stopped.position.x.value - 100.0).abs() < 1e-3);
}

#[test]
fn test_reactive_entity_moves_along_with_base_animation() {
    let mut store = ReactiveEntityStore::new();

    // Base active animation: moves position from (0, 0) to (50, 50) and rotates from 0 to 180 degrees over 1000ms
    let mut track = ActiveTrack::new(Transform::default());
    let mut kf_end = Transform::default();
    kf_end.position.x = n32::from(50.0);
    kf_end.position.y = n32::from(50.0);
    kf_end.rotation = 180.0;
    track.set_transform(1000, kf_end, None);

    let speed = NormVector::from_f32(200.0, -100.0); // Moving right and up reactively with signed speed

    let rec_track = ReactiveTrack::new(speed);
    let idx = store.add_with_tracks(
        99,
        NormVector::default(),
        Transform::default(),
        track,
        rec_track,
    );

    // Trigger reactive movement
    store.trigger(idx);

    // Step 500ms:
    // Base animation: position = (25.0, 25.0), rotation = 90.0
    // Reactive movement over 0.5s:
    //   x displacement = speed.0 * dt = 200.0 * 0.5 = 100.0
    //   y displacement = speed.1 * dt = -100.0 * 0.5 = -50.0
    // Combined position:
    //   x = 25.0 + 100.0 = 125.0
    //   y = 25.0 - 50.0 = -25.0
    // Combined rotation:
    //   rotation = 90.0 (from base animation!)
    let changed = store.step(500);
    assert_eq!(changed, vec![99]);

    let t = store.get_transform(idx).unwrap();
    assert!((t.position.x.value - 125.0).abs() < 1e-2);
    assert!((t.position.y.value - (-25.0)).abs() < 1e-2);
    assert!((t.rotation - 90.0).abs() < 1e-2);
}

#[test]
fn test_reactive_entity_inherits_active_entity() {
    let mut store = ReactiveEntityStore::new();
    let speed = NormVector::from_f32(50.0, 50.0);

    let idx = store.add(7, NormVector::default(), Transform::default(), speed);

    // ReactiveEntity inherits ActiveEntity via Deref and DerefMut
    let mut rec_entity = store.get_reactive_entity(idx).unwrap();

    // ActiveEntity methods accessible on ReactiveEntity:
    assert_eq!(rec_entity.id, 7);
    assert!(rec_entity.track.is_playing());
    assert!(!rec_entity.is_paused());

    rec_entity.pause();
    assert!(rec_entity.is_paused());

    rec_entity.resume();
    assert!(!rec_entity.is_paused());

    rec_entity.set_loop(false);
    assert!(!rec_entity.track.loop_anim);

    rec_entity.r#loop(true);
    assert!(rec_entity.track.loop_anim);

    // ReactiveEntity specific methods:
    assert!(!rec_entity.is_moving());
    rec_entity.trigger();
    assert!(rec_entity.is_moving());
}

#[test]
fn test_meta_entity_with_reactive_entities_and_events() {
    let mut meta = EntityRegistry::new();
    let e = meta.spawn();

    let speed = NormVector::from_f32(100.0, 0.0);
    meta.promote_to_reactive(e, speed);

    assert!(meta.is_reactive(e));
    assert!(!meta.is_static(e));

    // Set a trigger event: MouseDown on this entity
    if meta.entities[e].kind == splash2d_core::engine::geometry::entity_store::EntityKind::Reactive
    {
        let idx = meta.entities[e].store_idx;
        meta.reactive_entity_store.reactive_tracks[idx].trigger_on = Some(EventType::MouseDown);
    }

    // Step before trigger: does not move
    let changed_before = meta.render_transition(200);
    assert!(changed_before.is_empty());

    // Dispatch MouseDown event matching the entity
    let event = Event::Mouse {
        event_type: EventType::MouseDown,
        x: 10.0,
        y: 10.0,
        target_id: Some(e),
    };
    let triggered = meta.handle_event(&event);
    assert_eq!(triggered, vec![e]);

    // Now it moves reactively over 500ms
    let changed_after = meta.render_transition(700);
    assert_eq!(changed_after, vec![e]);
    let pos = meta.get_world_position(e).unwrap();
    assert!((pos.x.value - 50.0).abs() < 1e-2);

    // Test animation controls via MetaEntity
    meta.pause(e);
    let changed_paused = meta.render_transition(900);
    assert!(changed_paused.is_empty());

    meta.stop(e);
    let pos_stopped = meta.get_world_position(e).unwrap();
    assert_eq!(pos_stopped.x.value, 0.0);
}

#[test]
fn test_entities_module_imports() {
    use splash2d_core::engine::geometry::entities::{
        ActiveEntityStore, ActiveTrack, EntityRegistry, EntityStore, ReactiveEntityStore,
        ReactiveTrack,
    };

    let mut meta = EntityRegistry::new();
    let entity_store = EntityStore::new();
    let active_store = ActiveEntityStore::new();
    let _active_track = ActiveTrack::default();
    let _reactive_track = ReactiveTrack::default();
    let reactive_store = ReactiveEntityStore::new();

    assert_eq!(entity_store.len(), 0);
    assert_eq!(active_store.len(), 0);
    assert_eq!(reactive_store.len(), 0);

    let id = meta.spawn();
    assert_eq!(id, 0);
}

#[test]
fn test_reactive_entity_auto_promotion_and_controls() {
    let mut meta = EntityRegistry::new();
    let e = meta.add(NormVector::default(), NormVector::default());
    assert!(meta.is_static(e));

    // Signed speed: 80.0 in x, 0.0 in y
    meta.set_speed(e, NormVector::from_f32(80.0, 0.0));
    assert!(!meta.is_moving(e));

    // Trigger movement
    meta.trigger(e);
    assert!(meta.is_moving(e));

    // Over 1000ms, should advance 80.0 in x
    let changed = meta.render_transition(1000);
    assert_eq!(changed, vec![e]);
    let pos = meta.get_world_position(e).unwrap();
    assert!((pos.x.value - 80.0).abs() < 1e-3);

    // Stop moving: freezes displacement
    meta.stop_moving(e);
    assert!(!meta.is_moving(e));
    let changed_stopped = meta.render_transition(1500);
    assert!(changed_stopped.is_empty());
    let pos_stopped = meta.get_world_position(e).unwrap();
    assert!((pos_stopped.x.value - 80.0).abs() < 1e-3);

    // Reset movement: resets displacement to 0
    meta.reset_movement(e);
    assert!(!meta.is_moving(e));
    let pos_reset = meta.get_world_position(e).unwrap();
    assert_eq!(pos_reset.x.value, 0.0);
}

#[test]
fn test_reactive_entity_trigger_with_impulse() {
    let mut meta = EntityRegistry::new();
    let e = meta.add(NormVector::default(), NormVector::default());

    // Directly trigger_with signed speed: starts moving
    meta.trigger_with(e, NormVector::from_f32(0.0, 120.0));
    assert!(meta.is_moving(e));

    let changed = meta.render_transition(1000);
    assert_eq!(changed, vec![e]);
    let pos = meta.get_world_position(e).unwrap();
    assert!((pos.y.value - 120.0).abs() < 1e-3);
    assert_eq!(pos.x.value, 0.0);
}

#[test]
fn test_reactive_track_applicable_for_each_entity() {
    // 1. Static entity promoted to reactive when speed is set
    let mut meta = EntityRegistry::new();
    let static_e = meta.add(NormVector::default(), NormVector::default());
    assert!(meta.is_static(static_e));
    meta.set_speed(static_e, NormVector::from_f32(50.0, -25.0));
    assert!(meta.is_reactive(static_e));
    meta.trigger(static_e);
    assert!(meta.is_moving(static_e));

    let changed = meta.render_transition(1000);
    assert!(changed.contains(&static_e));
    let pos = meta.get_world_position(static_e).unwrap();
    assert!((pos.x.value - 50.0).abs() < 1e-3);
    assert!((pos.y.value - (-25.0)).abs() < 1e-3);

    // 2. Active entity promoted to reactive when speed is set
    let mut meta_active = EntityRegistry::new();
    let active_e = meta_active.add(NormVector::default(), NormVector::default());
    meta_active.set_transition(
        active_e,
        1000,
        splash2d_core::engine::animation::easing::Easing::Linear,
    );
    assert!(meta_active.is_active(active_e));
    meta_active.set_speed(active_e, NormVector::from_f32(-30.0, 40.0));
    assert!(meta_active.is_reactive(active_e));
    meta_active.trigger(active_e);
    assert!(meta_active.is_moving(active_e));

    let changed2 = meta_active.render_transition(1000);
    assert!(changed2.contains(&active_e));
    let pos2 = meta_active.get_world_position(active_e).unwrap();
    assert!((pos2.x.value - (-30.0)).abs() < 1e-3);
    assert!((pos2.y.value - 40.0).abs() < 1e-3);
}

#[test]
fn test_variants_in_meta_entity() {
    use splash2d_core::engine::geometry::{entity_store::ShapeError, path::Path};

    let mut meta = EntityRegistry::new();
    let e0 = meta.add(NormVector::default(), NormVector::default());

    // Initially e0 has no variants
    assert!(!meta.has_variants(e0));
    assert!(!meta.is_interpolating(e0));
    assert!(meta.get_variants(e0).is_none());
    assert!(meta.get_variant_state(e0).is_none());

    // set_variant on entity without variants should return NoVariantsExist
    assert_eq!(meta.set_variant(e0, 0), Err(ShapeError::NoVariantsExist));

    // Add variant to e0: base path and a target variant path
    let base_path = Path::default();
    let morph_path = Path::default();
    meta.add_variant(e0, Some(500), base_path, morph_path);

    assert!(meta.has_variants(e0));
    assert!(!meta.is_interpolating(e0));
    let variants = meta.get_variants(e0).unwrap();
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].transition_time, 0);
    assert_eq!(variants[1].transition_time, 500);

    // Test out of bounds variant index
    assert_eq!(
        meta.set_variant(e0, 10),
        Err(ShapeError::VariantOutOfBounds(10))
    );

    // Setting valid variant index 1 triggers interpolation and registers animation
    assert_eq!(meta.set_variant(e0, 1), Ok(()));
    assert!(meta.is_interpolating(e0));
    assert!(meta.animation.active_animations.contains(&e0));
    let state = meta.get_variant_state(e0).unwrap();
    assert_eq!(state.current_index, 1);
    assert!(state.is_interpolating);
}

#[test]
fn test_variants_lifecycle_swap_remove_clear_take() {
    use splash2d_core::engine::geometry::{collider::ColliderShape, path::Path};

    let mut meta = EntityRegistry::new();
    let e0 = meta.add(NormVector::default(), NormVector::default());
    let e1 = meta.add(NormVector::default(), NormVector::default());

    meta.add_variant(e0, Some(300), Path::default(), Path::default());
    assert_eq!(meta.set_variant(e0, 1), Ok(()));
    assert!(meta.has_variants(e0));
    assert!(!meta.has_variants(e1));
    assert!(meta.is_interpolating(e0));
    assert!(!meta.is_interpolating(e1));

    // Swapping e0 and e1 should swap variants and variant state
    meta.swap(e0, e1);
    assert!(!meta.has_variants(e0));
    assert!(meta.has_variants(e1));
    assert!(!meta.is_interpolating(e0));
    assert!(meta.is_interpolating(e1));
    assert_eq!(meta.get_variants(e1).unwrap().len(), 2);

    // take_entity on e1 should return the variants and remove them from meta.variants
    let taken = meta.take_entity(e1);
    assert!(taken.is_some());
    let (_, _, _, taken_variants, _) = taken.unwrap();
    assert_eq!(taken_variants.len(), 2);
    assert!(!meta.has_variants(e1));

    // add_with_track with variants creates an entity with those variants
    let e2 = meta.add_with_track(
        NormVector::default(),
        Transform::default(),
        None,
        taken_variants,
        ColliderShape::default(),
    );
    assert!(meta.has_variants(e2));
    assert_eq!(meta.get_variants(e2).unwrap().len(), 2);

    // remove should clean up variants
    meta.remove(e2);
    assert!(!meta.has_variants(e2));

    // clear should empty all variants
    let e3 = meta.add(NormVector::default(), NormVector::default());
    meta.add_variant(e3, Some(100), Path::default(), Path::default());
    assert!(!meta.variants.is_empty());
    meta.clear();
    assert!(meta.variants.is_empty());
}

#[test]
fn test_reactive_entity_register_trigger_events() {
    let mut store = ReactiveEntityStore::new();
    let speed = NormVector::from_f32(100.0, 0.0);
    let idx = store.add(1, NormVector::default(), Transform::default(), speed);

    // Initial state: not triggered by anything
    assert!(!store.is_triggered_by(idx, EventType::MouseClick));
    assert!(!store.is_triggered_by(idx, EventType::KeyDown));
    assert!(!store.is_triggered_by(idx, EventType::Collision));

    // Register multiple events using zero-allocation bitmask
    store.register_event(idx, EventType::MouseClick);
    store.add_trigger_event(idx, EventType::KeyPress);
    store.add_trigger_event(idx, EventType::Collision);
    store.add_trigger_event(idx, EventType::MoveOver);

    // Verify checks
    assert!(store.is_triggered_by(idx, EventType::MouseClick));
    assert!(store.is_triggered_by(idx, EventType::Click)); // Alias check
    assert!(store.is_triggered_by(idx, EventType::KeyPress));
    assert!(store.is_triggered_by(idx, EventType::Collision));
    assert!(store.is_triggered_by(idx, EventType::MoveOver));
    assert!(store.is_triggered_by(idx, EventType::MouseOver)); // Alias check
    assert!(!store.is_triggered_by(idx, EventType::KeyUp));
    assert!(!store.is_triggered_by(idx, EventType::MouseOut));

    // Test clear
    store.clear_trigger_events(idx);
    assert!(!store.is_triggered_by(idx, EventType::MouseClick));
    assert!(!store.is_triggered_by(idx, EventType::Collision));
}

#[test]
fn test_pub_sub_entity_handlers_and_collision() {
    use splash2d_core::engine::events::pub_sub::PubSub;
    use std::cell::Cell;
    use std::rc::Rc;

    let mut pub_sub = PubSub::new();

    let entity1 = 10;
    let entity2 = 20;

    let e1_clicked = Rc::new(Cell::new(false));
    let e1_clicked_clone = e1_clicked.clone();
    pub_sub.subscribe(entity1, EventType::MouseClick, move |_| {
        e1_clicked_clone.set(true);
    });

    let e2_clicked = Rc::new(Cell::new(false));
    let e2_clicked_clone = e2_clicked.clone();
    pub_sub.subscribe(entity2, EventType::MouseClick, move |_| {
        e2_clicked_clone.set(true);
    });

    // 1. Click entity 1: only entity 1 handler fires
    let click_e1 = Event::Mouse {
        event_type: EventType::MouseClick,
        x: 10.0,
        y: 10.0,
        target_id: Some(entity1),
    };
    pub_sub.publish(&click_e1);

    assert!(e1_clicked.get());
    assert!(!e2_clicked.get());

    // 2. Test Collision event: fires handlers for both entity1 and entity2
    let e1_collided = Rc::new(Cell::new(false));
    let e1_collided_clone = e1_collided.clone();
    pub_sub.subscribe(entity1, EventType::Collision, move |_| {
        e1_collided_clone.set(true);
    });

    let e2_collided = Rc::new(Cell::new(false));
    let e2_collided_clone = e2_collided.clone();
    pub_sub.subscribe(entity2, EventType::Collision, move |_| {
        e2_collided_clone.set(true);
    });

    let collision_event = Event::Collision {
        event_type: EventType::Collision,
        entity_a: entity1,
        entity_b: entity2,
    };
    pub_sub.publish(&collision_event);

    assert!(e1_collided.get());
    assert!(e2_collided.get());

    // 3. Unsubscribe entity1
    pub_sub.unsubscribe(entity1);
    e1_clicked.set(false);
    pub_sub.publish(&click_e1);
    assert!(!e1_clicked.get()); // Handler removed!
    assert!(!pub_sub.has_handler(entity1, EventType::MouseClick));

    // 4. Test handler replacement: overwrites previous handler directly
    let counter = Rc::new(Cell::new(0));
    let counter_clone = counter.clone();
    pub_sub.subscribe(entity2, EventType::MouseClick, move |_| {
        counter_clone.set(100);
    });
    assert!(pub_sub.has_handler(entity2, EventType::MouseClick));
    let click_e2 = Event::Mouse {
        event_type: EventType::MouseClick,
        x: 0.0,
        y: 0.0,
        target_id: Some(entity2),
    };
    pub_sub.publish(&click_e2);
    assert_eq!(counter.get(), 100);
}

#[test]
fn test_event_manager_and_entity_registry_integration() {
    use splash2d_core::engine::events::event_manager::EventManager;
    use std::cell::Cell;
    use std::rc::Rc;

    let mut meta = EntityRegistry::new();
    let mut event_mgr = EventManager::new();

    let e = meta.spawn();
    let speed = NormVector::from_f32(50.0, 0.0);
    meta.promote_to_reactive(e, speed);

    // Register trigger event on reactive entity
    meta.register_event(e, EventType::MouseClick);

    // Register handler outside ReactiveEntityStore on EventManager
    let handler_fired = Rc::new(Cell::new(false));
    let handler_fired_clone = handler_fired.clone();
    event_mgr.subscribe(e, EventType::MouseClick, move |_| {
        handler_fired_clone.set(true);
    });

    let click = Event::Mouse {
        event_type: EventType::MouseClick,
        x: 0.0,
        y: 0.0,
        target_id: Some(e),
    };

    // Dispatch: EventManager executes handler, meta handles reactive motion
    event_mgr.dispatch(&click);
    let triggered = meta.handle_event(&click);

    assert!(handler_fired.get());
    assert_eq!(triggered, vec![e]);

    // Stepping moves the triggered entity
    let changed = meta.render_transition(500);
    assert_eq!(changed, vec![e]);
    let pos = meta.get_world_position(e).unwrap();
    assert!((pos.x.value - 25.0).abs() < 1e-2);
}
