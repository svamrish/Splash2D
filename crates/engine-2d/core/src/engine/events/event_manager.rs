use crate::engine::{
    events::{
        pub_sub::{EventHandler, PubSub},
        Event, EventType,
    },
    geometry::{entity_store::ShapeId, EntityRegistry},
    render::render_trait::RenderableTrait,
};

pub struct EventManager {
    pub pub_sub: PubSub,
    hovered_entity: Option<ShapeId>,
}

impl EventManager {
    pub fn new() -> Self {
        Self {
            pub_sub: PubSub::new(),
            hovered_entity: None,
        }
    }

    #[inline]
    pub fn hovered_entity(&self) -> Option<ShapeId> {
        self.hovered_entity
    }

    #[inline]
    pub fn clear_hover_for(&mut self, entity_id: ShapeId) {
        if self.hovered_entity == Some(entity_id) {
            self.hovered_entity = None;
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.hovered_entity = None;
    }

    /// Performs hit-testing, updates hover state for `MouseMove` (synthesizing
    /// `MouseOut` and `MouseOver`), and collects matched callbacks without invoking
    /// them so callers can release mutable borrows before executing JS/user closures.
    pub fn collect_pointer_dispatches(
        &mut self,
        event_type: EventType,
        x: f32,
        y: f32,
        registry: &EntityRegistry,
        render_context: &dyn RenderableTrait,
    ) -> (Vec<Event>, Vec<(Event, Vec<EventHandler>)>) {
        let mut candidates = Vec::new();
        registry.query_point((x, y), &mut candidates);

        // Sort candidates descending so higher IDs (drawn on top) are checked first
        candidates.sort_by(|a, b| b.cmp(a));

        let mut hit_candidates = Vec::new();
        for id in candidates {
            if render_context.hit_test(id, x, y, registry) {
                hit_candidates.push(id);
            }
        }

        let mut target_id = None;
        for &id in &hit_candidates {
            let has_match = if event_type == EventType::MouseMove {
                self.pub_sub.has_any_handler(
                    id,
                    &[
                        EventType::MouseOver,
                        EventType::MouseOut,
                        EventType::MouseMove,
                    ],
                )
            } else {
                self.pub_sub.has_subscribers(id, event_type)
            };
            if has_match {
                target_id = Some(id);
                break;
            }
        }

        if target_id.is_none() {
            target_id = hit_candidates.first().copied();
        }

        let mut events = Vec::new();
        let mut dispatches = Vec::new();

        if event_type == EventType::MouseMove && target_id != self.hovered_entity {
            if let Some(prev) = self.hovered_entity {
                let out_event = Event::Mouse {
                    event_type: EventType::MouseOut,
                    x,
                    y,
                    target_id: Some(prev),
                };
                let handlers = self.pub_sub.collect_handlers(&out_event);
                if !handlers.is_empty() {
                    dispatches.push((out_event.clone(), handlers));
                }
                events.push(out_event);
            }

            if let Some(next) = target_id {
                let over_event = Event::Mouse {
                    event_type: EventType::MouseOver,
                    x,
                    y,
                    target_id: Some(next),
                };
                let handlers = self.pub_sub.collect_handlers(&over_event);
                if !handlers.is_empty() {
                    dispatches.push((over_event.clone(), handlers));
                }
                events.push(over_event);
            }

            self.hovered_entity = target_id;
        }

        let primary_event = Event::Mouse {
            event_type,
            x,
            y,
            target_id,
        };
        let handlers = self.pub_sub.collect_handlers(&primary_event);
        if !handlers.is_empty() {
            dispatches.push((primary_event.clone(), handlers));
        }
        events.push(primary_event);

        (events, dispatches)
    }

    /// Synthesizes a `MouseOut` event when the pointer leaves or is cancelled over the canvas.
    pub fn collect_pointer_leave_dispatches(
        &mut self,
        x: f32,
        y: f32,
    ) -> (Option<Event>, Vec<(Event, Vec<EventHandler>)>) {
        let Some(prev) = self.hovered_entity.take() else {
            return (None, Vec::new());
        };
        let out_event = Event::Mouse {
            event_type: EventType::MouseOut,
            x,
            y,
            target_id: Some(prev),
        };
        let handlers = self.pub_sub.collect_handlers(&out_event);
        let dispatches = if handlers.is_empty() {
            Vec::new()
        } else {
            vec![(out_event.clone(), handlers)]
        };
        (Some(out_event), dispatches)
    }

    pub fn handle_pointer_event(
        &mut self,
        event_type: EventType,
        x: f32,
        y: f32,
        registry: &EntityRegistry,
        render_context: &dyn RenderableTrait,
    ) -> Event {
        let (events, dispatches) =
            self.collect_pointer_dispatches(event_type, x, y, registry, render_context);
        for (ev, handlers) in dispatches {
            for handler in handlers {
                handler.borrow_mut()(&ev);
            }
        }
        events
            .into_iter()
            .last()
            .expect("collect_pointer_dispatches always emits primary event")
    }

    pub fn handle_keyboard_event(
        &mut self,
        event_type: EventType,
        key: String,
        code: String,
    ) -> Event {
        let event = Event::Keyboard {
            event_type,
            key,
            code,
        };
        self.pub_sub.publish(&event);
        event
    }

    pub fn handle_collision_event(&mut self, entity_a: ShapeId, entity_b: ShapeId) -> Event {
        let event = Event::Collision {
            event_type: EventType::Collision,
            entity_a,
            entity_b,
        };
        self.pub_sub.publish(&event);
        event
    }

    pub fn dispatch(&mut self, event: &Event) {
        self.pub_sub.publish(event);
    }

    pub fn subscribe<F>(&mut self, entity_id: ShapeId, event_type: EventType, callback: F)
    where
        F: FnMut(&Event) + 'static,
    {
        self.pub_sub.subscribe(entity_id, event_type, callback);
    }

    pub fn unsubscribe(&mut self, entity_id: ShapeId) {
        self.clear_hover_for(entity_id);
        self.pub_sub.unsubscribe(entity_id);
    }

    pub fn unsubscribe_event(&mut self, entity_id: ShapeId, event_type: EventType) {
        self.pub_sub.unsubscribe_event(entity_id, event_type);
    }
}

impl Default for EventManager {
    fn default() -> Self {
        Self::new()
    }
}
