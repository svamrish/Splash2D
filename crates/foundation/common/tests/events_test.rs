use std::cell::Cell;
use std::rc::Rc;

use splash_common::events::{Event, EventManager, EventType, PubSub};

#[test]
fn test_event_type_mask_and_normalize() {
    let click = EventType::Click;
    assert_eq!(click.normalize(), EventType::MouseClick);
    assert_eq!(EventType::StartHover.normalize(), EventType::MouseOver);
    assert_eq!(EventType::EndHover.normalize(), EventType::MouseOut);

    let mask = EventType::MouseClick.mask();
    assert!(mask > 0);
}

#[test]
fn test_pub_sub_dispatch() {
    let mut pub_sub = PubSub::<usize>::new();
    let clicked = Rc::new(Cell::new(false));

    let clicked_clone = Rc::clone(&clicked);
    pub_sub.subscribe(42, EventType::MouseClick, move |_event| {
        clicked_clone.set(true);
    });

    assert!(pub_sub.has_handler(42, EventType::MouseClick));
    assert!(pub_sub.has_handler(42, EventType::Click)); // normalized alias
    assert!(!pub_sub.has_handler(99, EventType::MouseClick));

    let event = Event::Mouse {
        event_type: EventType::MouseClick,
        x: 100.0,
        y: 200.0,
        target_id: Some(42),
    };

    pub_sub.publish(&event);
    assert!(clicked.get());
}

#[test]
fn test_event_manager_hit_test() {
    let mut mgr = EventManager::<usize>::new();
    let clicked_id = Rc::new(Cell::new(0));

    let clicked_clone = Rc::clone(&clicked_id);
    mgr.subscribe(10, EventType::MouseClick, move |ev| {
        if let Some(id) = ev.target_id() {
            clicked_clone.set(id);
        }
    });

    // Mock hit tester that hits entity 10 if x > 50
    let hit_tester = |x: f32, _y: f32| -> Option<usize> {
        if x > 50.0 {
            Some(10)
        } else {
            None
        }
    };

    let ev1 = mgr.handle_pointer_event(EventType::MouseClick, 10.0, 10.0, &hit_tester);
    assert_eq!(ev1.target_id(), None);
    assert_eq!(clicked_id.get(), 0);

    let ev2 = mgr.handle_pointer_event(EventType::MouseClick, 80.0, 10.0, &hit_tester);
    assert_eq!(ev2.target_id(), Some(10));
    assert_eq!(clicked_id.get(), 10);
}
