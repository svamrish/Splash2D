use std::cell::RefCell;
use std::rc::Rc;

use splash2d_core::engine::animation::{
    AnimationFrameEvent, AnimationFrameRegistry, FrameCallbackId, FramePhase,
};

#[test]
fn recurring_and_once_callbacks_emit_in_registration_order() {
    let registry = Rc::new(RefCell::new(AnimationFrameRegistry::new()));
    type FrameLog = Rc<RefCell<Vec<(&'static str, u64, f64)>>>;
    let log: FrameLog = Rc::new(RefCell::new(Vec::new()));

    let log_a = Rc::clone(&log);
    let rec_id = registry.borrow_mut().register(
        FramePhase::PreRender,
        Rc::new(RefCell::new(move |ev: AnimationFrameEvent| {
            log_a.borrow_mut().push(("recurring", ev.frame_index, ev.delta_ms));
        })),
    );

    let log_b = Rc::clone(&log);
    let _once_id = registry.borrow_mut().register_once(
        FramePhase::PreRender,
        Rc::new(RefCell::new(move |ev: AnimationFrameEvent| {
            log_b.borrow_mut().push(("once", ev.frame_index, ev.delta_ms));
        })),
    );

    assert_eq!(registry.borrow().len(), 2);

    let ev0 = registry.borrow_mut().begin_frame(1000.0);
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PreRender, ev0);
    assert_eq!(registry.borrow().len(), 1);

    let ev1 = registry.borrow_mut().begin_frame(1016.5);
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PreRender, ev1);

    assert!(registry.borrow_mut().unregister(rec_id));
    assert!(registry.borrow().is_empty());

    let ev2 = registry.borrow_mut().begin_frame(1033.0);
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PreRender, ev2);

    let entries = log.borrow();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0], ("recurring", 0, 0.0));
    assert_eq!(entries[1], ("once", 0, 0.0));
    assert_eq!(entries[2], ("recurring", 1, 16.5));
}

#[test]
fn callbacks_can_reentrantly_register_and_unregister_without_borrow_panic() {
    let registry = Rc::new(RefCell::new(AnimationFrameRegistry::new()));
    let self_id: Rc<RefCell<Option<FrameCallbackId>>> = Rc::new(RefCell::new(None));
    let spawned_fired = Rc::new(RefCell::new(0u32));

    let reg_clone = Rc::clone(&registry);
    let id_clone = Rc::clone(&self_id);
    let fired_clone = Rc::clone(&spawned_fired);

    let id = registry.borrow_mut().register(
        FramePhase::PreRender,
        Rc::new(RefCell::new(move |_ev: AnimationFrameEvent| {
            // Self-unregister during dispatch
            if let Some(my_id) = *id_clone.borrow() {
                assert!(reg_clone.borrow_mut().unregister(my_id));
            }
            // Register a new one-shot listener for the next frame
            let fired_inner = Rc::clone(&fired_clone);
            reg_clone.borrow_mut().register_once(
                FramePhase::PreRender,
                Rc::new(RefCell::new(move |_| {
                    *fired_inner.borrow_mut() += 1;
                })),
            );
        })),
    );
    *self_id.borrow_mut() = Some(id);

    let ev0 = registry.borrow_mut().begin_frame(10.0);
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PreRender, ev0);
    assert_eq!(*spawned_fired.borrow(), 0);
    assert_eq!(registry.borrow().len(), 1);

    let ev1 = registry.borrow_mut().begin_frame(26.0);
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PreRender, ev1);
    assert_eq!(*spawned_fired.borrow(), 1);
    assert!(registry.borrow().is_empty());
}

#[test]
fn pre_and_post_render_phases_are_isolated() {
    let registry = Rc::new(RefCell::new(AnimationFrameRegistry::new()));
    let order = Rc::new(RefCell::new(Vec::<&'static str>::new()));

    let o1 = Rc::clone(&order);
    registry.borrow_mut().register(
        FramePhase::PostRender,
        Rc::new(RefCell::new(move |_| o1.borrow_mut().push("post"))),
    );
    let o2 = Rc::clone(&order);
    registry.borrow_mut().register(
        FramePhase::PreRender,
        Rc::new(RefCell::new(move |_| o2.borrow_mut().push("pre"))),
    );

    let ev = registry.borrow_mut().begin_frame(50.0);
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PreRender, ev);
    order.borrow_mut().push("render");
    AnimationFrameRegistry::dispatch_phase(&registry, FramePhase::PostRender, ev);

    assert_eq!(*order.borrow(), vec!["pre", "render", "post"]);
}

#[test]
fn active_track_play_once_anchors_to_late_timestamp_and_settles_without_looping() {
    use splash2d_core::engine::animation::{easing::Easing, transform::Transform};
    use splash2d_core::engine::geometry::entity_store::EntityRegistry;
    use splash2d_core::math::{coords::NormVector, norm::n32};

    let mut registry = EntityRegistry::new();
    let zero = NormVector::new(n32::from(0.0), n32::from(0.0));
    let id = registry.add(zero, zero);

    registry.set_transition(id, 0, Easing::EaseOut);
    registry.update_transition(id, 0, |t: &mut Transform| {
        t.opacity = 0.0;
    });
    registry.set_transition(id, 500, Easing::EaseOut);
    registry.update_transition(id, 500, |t: &mut Transform| {
        t.opacity = 1.0;
    });

    // Trigger on-demand run-once at a late wall-clock timestamp (t = 50_000ms)
    registry.play_once(id);

    // First frame anchors t=0 -> opacity stays 0.0 (does NOT skip to end!)
    let mut changed = Vec::new();
    registry
        .storage
        .active_entity_store
        .step_into(50_000, &mut changed);
    let op_start = registry.get_transform(id).unwrap().opacity;
    assert!((op_start - 0.0).abs() < 1e-4, "expected 0.0 at anchor, got {}", op_start);

    // Midpoint (250ms elapsed) -> opacity between 0 and 1
    changed.clear();
    registry
        .storage
        .active_entity_store
        .step_into(50_250, &mut changed);
    let op_mid = registry.get_transform(id).unwrap().opacity;
    assert!(op_mid > 0.1 && op_mid < 0.99, "expected mid opacity, got {}", op_mid);

    // End (500ms elapsed) -> reaches 1.0 and settles
    changed.clear();
    registry
        .storage
        .active_entity_store
        .step_into(50_500, &mut changed);
    let op_end = registry.get_transform(id).unwrap().opacity;
    assert!((op_end - 1.0).abs() < 1e-4, "expected 1.0 at end, got {}", op_end);

    // Well past end (52_000ms) -> stays settled at 1.0 (does NOT loop back to 0.0!)
    changed.clear();
    registry
        .storage
        .active_entity_store
        .step_into(52_000, &mut changed);
    let op_after = registry.get_transform(id).unwrap().opacity;
    assert!((op_after - 1.0).abs() < 1e-4, "expected settled 1.0, got {}", op_after);
    assert!(changed.is_empty(), "settled one-shot track should not report changes");
}
