use std::collections::HashSet;

use super::storage::{Entity, EntityKind, EntityStorage, ShapeId};
use crate::{
    engine::events::{Event, EventType},
    math::coords::NormVector,
};

#[derive(Clone, Debug, Default)]
pub struct ReactiveController;

impl ReactiveController {
    pub fn new() -> Self {
        Self
    }

    pub fn set_speed(&mut self, storage: &mut EntityStorage, id: Entity, speed: NormVector) {
        if id >= storage.entities.len() {
            return;
        }
        let desc = &storage.entities[id];
        match desc.kind {
            EntityKind::Reactive => {
                storage
                    .reactive_entity_store
                    .set_speed(desc.store_idx, speed);
            }
            _ => {
                storage.promote_to_reactive(id, speed);
            }
        }
    }

    pub fn trigger(
        &mut self,
        storage: &mut EntityStorage,
        active_animations: &mut HashSet<ShapeId>,
        id: Entity,
    ) {
        if let Some(desc) = storage.entities.get(id) {
            if desc.kind == EntityKind::Reactive {
                storage.reactive_entity_store.trigger(desc.store_idx);
                active_animations.insert(id);
            }
        }
    }

    pub fn trigger_with(
        &mut self,
        storage: &mut EntityStorage,
        active_animations: &mut HashSet<ShapeId>,
        id: Entity,
        speed: NormVector,
    ) {
        if id >= storage.entities.len() {
            return;
        }
        let desc = &storage.entities[id];
        match desc.kind {
            EntityKind::Reactive => {
                storage
                    .reactive_entity_store
                    .trigger_with(desc.store_idx, speed);
            }
            _ => {
                let rec_idx = storage.promote_to_reactive(id, speed);
                storage.reactive_entity_store.trigger(rec_idx);
            }
        };
        active_animations.insert(id);
    }

    pub fn stop_moving(&mut self, storage: &mut EntityStorage, id: Entity) {
        if let Some(desc) = storage.entities.get(id) {
            if desc.kind == EntityKind::Reactive {
                storage.reactive_entity_store.stop_moving(desc.store_idx);
            }
        }
    }

    pub fn reset_movement(&mut self, storage: &mut EntityStorage, id: Entity) {
        if let Some(desc) = storage.entities.get(id) {
            if desc.kind == EntityKind::Reactive {
                storage.reactive_entity_store.reset_movement(desc.store_idx);
            }
        }
    }

    pub fn is_moving(&self, storage: &EntityStorage, id: Entity) -> bool {
        if let Some(desc) = storage.entities.get(id) {
            if desc.kind == EntityKind::Reactive {
                storage.reactive_entity_store.is_moving(desc.store_idx)
            } else {
                false
            }
        } else {
            false
        }
    }

    pub fn set_trigger_on(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        event_type: EventType,
    ) {
        if id >= storage.entities.len() {
            return;
        }
        let rec_idx = if storage.entities[id].kind == EntityKind::Reactive {
            storage.entities[id].store_idx
        } else {
            storage.promote_to_reactive(id, NormVector::default())
        };
        storage
            .reactive_entity_store
            .set_trigger_on(rec_idx, event_type);
    }

    pub fn register_event(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        event_type: EventType,
    ) {
        if id >= storage.entities.len() {
            return;
        }
        let rec_idx = if storage.entities[id].kind == EntityKind::Reactive {
            storage.entities[id].store_idx
        } else {
            storage.promote_to_reactive(id, NormVector::default())
        };
        storage
            .reactive_entity_store
            .register_event(rec_idx, event_type);
    }

    pub fn handle_event(
        &mut self,
        storage: &mut EntityStorage,
        active_animations: &mut HashSet<ShapeId>,
        event: &Event,
    ) -> Vec<ShapeId> {
        let triggered = storage.reactive_entity_store.handle_event(event);
        for &id in &triggered {
            active_animations.insert(id);
        }
        triggered
    }
}
