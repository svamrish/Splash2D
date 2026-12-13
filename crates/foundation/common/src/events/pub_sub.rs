use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

use crate::events::{event::Event, event_type::EventType};

pub type EventHandler<Id> = Rc<RefCell<dyn FnMut(&Event<Id>)>>;

pub struct PubSub<Id: Copy + Eq + Hash = usize> {
    handlers: HashMap<(Id, EventType), EventHandler<Id>>,
}

impl<Id: Copy + Eq + Hash> PubSub<Id> {
    pub fn new() -> Self {
        Self {
            handlers: HashMap::new(),
        }
    }

    /// Registers an event handler callback for `event_type` targeted at `entity_id`.
    pub fn subscribe<F>(&mut self, entity_id: Id, event_type: EventType, callback: F)
    where
        F: FnMut(&Event<Id>) + 'static,
    {
        self.handlers
            .insert((entity_id, event_type), Rc::new(RefCell::new(callback)));
    }

    /// Removes all event handlers for the given `entity_id`.
    pub fn unsubscribe(&mut self, entity_id: Id) {
        self.handlers.retain(|(id, _), _| *id != entity_id);
    }

    /// Removes the event handler for a specific `(entity_id, event_type)`.
    pub fn unsubscribe_event(&mut self, entity_id: Id, event_type: EventType) {
        self.handlers.remove(&(entity_id, event_type));
    }

    /// Checks if a handler exists for `(entity_id, event_type)`.
    #[inline]
    pub fn has_handler(&self, entity_id: Id, event_type: EventType) -> bool {
        self.handlers.contains_key(&(entity_id, event_type))
            || self
                .handlers
                .contains_key(&(entity_id, event_type.normalize()))
    }

    /// Compatibility alias for `has_handler`.
    #[inline]
    pub fn has_subscribers(&self, entity_id: Id, event_type: EventType) -> bool {
        self.has_handler(entity_id, event_type)
    }

    /// Checks if any handler is registered for `(entity_id, event_type)` across `types`.
    #[inline]
    pub fn has_any_handler(&self, entity_id: Id, types: &[EventType]) -> bool {
        types.iter().any(|&t| self.has_handler(entity_id, t))
    }

    /// Collects matching event handler closures without invoking them so callers can
    /// release mutable borrows before running re-entrant user callbacks.
    pub fn collect_handlers(&self, event: &Event<Id>) -> Vec<EventHandler<Id>> {
        if self.handlers.is_empty() {
            return Vec::new();
        }

        let event_type = event.event_type();
        let norm_type = event_type.normalize();
        let mut out = Vec::new();

        match event {
            Event::Mouse { target_id, .. } => {
                if let Some(id) = *target_id {
                    self.collect_entity_handlers(id, event_type, norm_type, &mut out);
                }
            }
            Event::Collision {
                entity_a, entity_b, ..
            } => {
                self.collect_entity_handlers(*entity_a, event_type, norm_type, &mut out);
                self.collect_entity_handlers(*entity_b, event_type, norm_type, &mut out);
            }
            Event::Keyboard { .. } | Event::Frame { .. } => {
                for ((_, sub_type), handler) in self.handlers.iter() {
                    if *sub_type == event_type || *sub_type == norm_type {
                        out.push(handler.clone());
                    }
                }
            }
        }

        out
    }

    /// Dispatches an event to matching entity handlers.
    pub fn publish(&mut self, event: &Event<Id>) {
        let handlers = self.collect_handlers(event);
        for handler in handlers {
            handler.borrow_mut()(event);
        }
    }

    #[inline]
    fn collect_entity_handlers(
        &self,
        id: Id,
        event_type: EventType,
        norm_type: EventType,
        out: &mut Vec<EventHandler<Id>>,
    ) {
        if let Some(handler) = self.handlers.get(&(id, event_type)) {
            out.push(handler.clone());
        }
        if norm_type != event_type {
            if let Some(handler) = self.handlers.get(&(id, norm_type)) {
                out.push(handler.clone());
            }
        }
    }
}

impl<Id: Copy + Eq + Hash> Default for PubSub<Id> {
    fn default() -> Self {
        Self::new()
    }
}
