use crate::events::event_type::EventType;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event<Id = usize> {
    Mouse {
        event_type: EventType,
        x: f32,
        y: f32,
        target_id: Option<Id>,
    },
    Keyboard {
        event_type: EventType,
        key: String,
        code: String,
    },
    Collision {
        event_type: EventType,
        entity_a: Id,
        entity_b: Id,
    },
    Frame {
        event_type: EventType,
    },
}

impl<Id: Copy + Eq> Event<Id> {
    #[inline]
    pub fn event_type(&self) -> EventType {
        match self {
            Event::Mouse { event_type, .. } => *event_type,
            Event::Keyboard { event_type, .. } => *event_type,
            Event::Collision { event_type, .. } => *event_type,
            Event::Frame { event_type } => *event_type,
        }
    }

    #[inline]
    pub fn target_id(&self) -> Option<Id> {
        match self {
            Event::Mouse { target_id, .. } => *target_id,
            _ => None,
        }
    }

    #[inline]
    pub fn is_targeted_at(&self, id: Id) -> bool {
        match self {
            Event::Mouse { target_id, .. } => target_id.map(|t| t == id).unwrap_or(true),
            Event::Collision {
                entity_a, entity_b, ..
            } => *entity_a == id || *entity_b == id,
            Event::Keyboard { .. } | Event::Frame { .. } => true,
        }
    }
}
