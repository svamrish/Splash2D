use std::hash::Hash;

use crate::events::{event::Event, event_type::EventType, hit_test::HitTester, pub_sub::PubSub};

pub struct EventManager<Id: Copy + Eq + Hash = usize> {
    pub pub_sub: PubSub<Id>,
}

impl<Id: Copy + Eq + Hash> EventManager<Id> {
    pub fn new() -> Self {
        Self {
            pub_sub: PubSub::new(),
        }
    }

    pub fn handle_pointer_event(
        &mut self,
        event_type: EventType,
        x: f32,
        y: f32,
        hit_tester: &dyn HitTester<Id>,
    ) -> Event<Id> {
        let target_id = hit_tester.hit_test(x, y);

        let event = Event::Mouse {
            event_type,
            x,
            y,
            target_id,
        };

        self.pub_sub.publish(&event);
        event
    }

    pub fn handle_keyboard_event(
        &mut self,
        event_type: EventType,
        key: String,
        code: String,
    ) -> Event<Id> {
        let event = Event::Keyboard {
            event_type,
            key,
            code,
        };
        self.pub_sub.publish(&event);
        event
    }

    pub fn handle_collision_event(&mut self, entity_a: Id, entity_b: Id) -> Event<Id> {
        let event = Event::Collision {
            event_type: EventType::Collision,
            entity_a,
            entity_b,
        };
        self.pub_sub.publish(&event);
        event
    }

    pub fn handle_frame_event(&mut self, event_type: EventType) -> Event<Id> {
        let event = Event::Frame { event_type };
        self.pub_sub.publish(&event);
        event
    }

    pub fn dispatch(&mut self, event: &Event<Id>) {
        self.pub_sub.publish(event);
    }

    pub fn subscribe<F>(&mut self, entity_id: Id, event_type: EventType, callback: F)
    where
        F: FnMut(&Event<Id>) + 'static,
    {
        self.pub_sub.subscribe(entity_id, event_type, callback);
    }

    pub fn unsubscribe(&mut self, entity_id: Id) {
        self.pub_sub.unsubscribe(entity_id);
    }

    pub fn unsubscribe_event(&mut self, entity_id: Id, event_type: EventType) {
        self.pub_sub.unsubscribe_event(entity_id, event_type);
    }
}

impl<Id: Copy + Eq + Hash> Default for EventManager<Id> {
    fn default() -> Self {
        Self::new()
    }
}
