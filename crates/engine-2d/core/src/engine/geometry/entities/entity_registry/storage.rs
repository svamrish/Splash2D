use splash_common::Easing;

use crate::{
    engine::{
        animation::transform::Transform,
        geometry::{
            collider::ColliderShape,
            entities::{
                active_entity_store::ActiveEntityStore,
                entity_store::EntityStore,
                reactive_entity_store::{ReactiveEntityStore, ReactiveTrack},
                traits::{SpatialTrait, StoreTrait},
                transition::ActiveTrack,
            },
        },
    },
    math::coords::NormVector,
    sys::constants::DEFAULT_FILL_COLOR,
};

pub type Entity = usize;
pub type ShapeId = Entity;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EntityKind {
    #[default]
    None,
    Static,
    Active,
    Reactive,
}

impl EntityKind {
    #[inline]
    pub fn is_static(&self) -> bool {
        matches!(self, EntityKind::Static)
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        matches!(self, EntityKind::Active)
    }

    #[inline]
    pub fn is_reactive(&self) -> bool {
        matches!(self, EntityKind::Reactive)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ShapeDescriptor {
    pub id: Entity,
    pub store_idx: usize,
    pub kind: EntityKind,
    pub collider: ColliderShape,
    pub layer: u16,
}

impl ShapeDescriptor {
    #[inline]
    pub fn is_static(&self) -> bool {
        self.kind == EntityKind::Static
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.kind == EntityKind::Active
    }

    #[inline]
    pub fn is_reactive(&self) -> bool {
        self.kind == EntityKind::Reactive
    }
}

pub struct StoreSnapshot {
    pub origin: NormVector,
    pub transform: Transform,
    pub track: Option<ActiveTrack>,
    pub reactive_track: Option<ReactiveTrack>,
}

#[derive(Clone, Default)]
pub struct EntityStorage {
    pub entity_store: EntityStore,
    pub active_entity_store: ActiveEntityStore,
    pub reactive_entity_store: ReactiveEntityStore,
    pub entities: Vec<ShapeDescriptor>,
    pub free_ids: Vec<Entity>,
}

impl EntityStorage {
    pub fn new() -> Self {
        Self {
            entity_store: EntityStore::new(),
            active_entity_store: ActiveEntityStore::new(),
            reactive_entity_store: ReactiveEntityStore::new(),
            entities: Vec::new(),
            free_ids: Vec::new(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    #[inline]
    pub fn is_static(&self, id: Entity) -> bool {
        self.entities
            .get(id)
            .is_some_and(|e| e.kind == EntityKind::Static)
    }

    #[inline]
    pub fn is_active(&self, id: Entity) -> bool {
        self.entities
            .get(id)
            .is_some_and(|e| e.kind == EntityKind::Active)
    }

    #[inline]
    pub fn is_reactive(&self, id: Entity) -> bool {
        self.entities
            .get(id)
            .is_some_and(|e| e.kind == EntityKind::Reactive)
    }

    fn store(&self, id: Entity) -> Option<(&dyn StoreTrait, usize)> {
        let desc = self.entities.get(id)?;
        match desc.kind {
            EntityKind::Static => Some((&self.entity_store, desc.store_idx)),
            EntityKind::Active => Some((&self.active_entity_store, desc.store_idx)),
            EntityKind::Reactive => Some((&self.reactive_entity_store, desc.store_idx)),
            EntityKind::None => None,
        }
    }

    fn store_mut(&mut self, id: Entity) -> Option<(&mut dyn StoreTrait, usize)> {
        let desc = self.entities.get(id)?;
        let idx = desc.store_idx;
        match desc.kind {
            EntityKind::Static => Some((&mut self.entity_store, idx)),
            EntityKind::Active => Some((&mut self.active_entity_store, idx)),
            EntityKind::Reactive => Some((&mut self.reactive_entity_store, idx)),
            EntityKind::None => None,
        }
    }

    pub fn with_store<F, R>(&self, id: Entity, f: F) -> R
    where
        F: FnOnce(&dyn StoreTrait, usize) -> R,
        R: Default,
    {
        match self.store(id) {
            Some((store, idx)) => f(store, idx),
            _ => R::default(),
        }
    }

    pub fn with_store_mut<F, R>(&mut self, id: Entity, f: F) -> R
    where
        F: FnOnce(&mut dyn StoreTrait, usize) -> R,
        R: Default,
    {
        match self.store_mut(id) {
            Some((store, idx)) => f(store, idx),
            _ => R::default(),
        }
    }

    #[inline]
    pub fn active_store_for_entity(
        &mut self,
        id: Entity,
    ) -> Option<(&mut ActiveEntityStore, usize)> {
        let desc = self.entities.get(id)?;
        match desc.kind {
            EntityKind::Active => Some((&mut self.active_entity_store, desc.store_idx)),
            EntityKind::Reactive => Some((&mut self.reactive_entity_store.base, desc.store_idx)),
            _ => None,
        }
    }

    pub fn spatial_stores(&self) -> [&dyn SpatialTrait; 3] {
        [
            &self.entity_store,
            &self.active_entity_store,
            &self.reactive_entity_store,
        ]
    }

    pub fn ensure_keyframe(
        &mut self,
        id: Entity,
        at_time: u64,
        easing: Option<Easing>,
    ) -> Option<Transform> {
        if self.is_static(id) {
            if at_time == 0 {
                return self.with_store(id, |store, idx| store.get_transform(idx));
            }
            self.promote_to_active(id);
        }
        self.active_store_for_entity(id)
            .map(|(store, idx)| store.ensure_keyframe(idx, at_time, easing))
    }

    pub fn spawn(&mut self) -> Entity {
        if let Some(id) = self.free_ids.pop() {
            if let Some(desc) = self.entities.get_mut(id) {
                *desc = ShapeDescriptor {
                    id,
                    store_idx: 0,
                    kind: EntityKind::None,
                    collider: ColliderShape::default(),
                    layer: 0,
                };
                return id;
            }
        }
        let id = self.entities.len();
        self.entities.push(ShapeDescriptor {
            id,
            store_idx: 0,
            kind: EntityKind::None,
            collider: ColliderShape::default(),
            layer: 0,
        });
        id
    }

    #[inline]
    pub fn layer(&self, id: Entity) -> u16 {
        self.entities.get(id).map(|d| d.layer).unwrap_or(0)
    }

    #[inline]
    pub fn set_layer(&mut self, id: Entity, layer: u16) {
        if let Some(desc) = self.entities.get_mut(id) {
            desc.layer = layer;
        }
    }

    pub fn add(&mut self, center: NormVector, position: NormVector) -> Entity {
        let transform = Transform {
            position,
            fill: DEFAULT_FILL_COLOR.to_float_array(),
            ..Default::default()
        };

        let id = self.spawn();
        let static_idx = self.entity_store.add(id, center, transform);
        self.entities[id].kind = EntityKind::Static;
        self.entities[id].store_idx = static_idx;
        id
    }

    pub fn remove(&mut self, id: Entity) -> Option<StoreSnapshot> {
        let desc = self.entities.get(id)?;
        if desc.kind == EntityKind::None {
            return None;
        }
        let store_idx = desc.store_idx;
        let (store, _) = self.store_mut(id)?;
        let (moved_entity, extracted) = store.remove(store_idx);
        if let Some(moved_id) = moved_entity {
            self.entities[moved_id].store_idx = store_idx;
        }
        self.entities[id].kind = EntityKind::None;
        self.entities[id].store_idx = 0;
        extracted
    }

    pub fn promote_to_active(&mut self, id: Entity) -> usize {
        if id >= self.entities.len() {
            return 0;
        }
        if self.entities[id].kind == EntityKind::Active {
            return self.entities[id].store_idx;
        }
        let (origin, transform, track) = if let Some(ext) = self.remove(id) {
            (ext.origin, ext.transform, ext.track)
        } else {
            (NormVector::default(), Transform::default(), None)
        };
        let act_idx = if let Some(track) = track {
            self.active_entity_store
                .add_with_track(id, origin, transform, track)
        } else {
            self.active_entity_store.add(id, origin, transform)
        };
        self.entities[id].kind = EntityKind::Active;
        self.entities[id].store_idx = act_idx;
        act_idx
    }

    pub fn promote_to_reactive(&mut self, id: Entity, speed: NormVector) -> usize {
        if id >= self.entities.len() {
            return 0;
        }
        if self.entities[id].kind == EntityKind::Reactive {
            let rec_idx = self.entities[id].store_idx;
            self.reactive_entity_store.set_speed(rec_idx, speed);
            return rec_idx;
        }
        let (origin, transform, track, reactive_track) = if let Some(ext) = self.remove(id) {
            (ext.origin, ext.transform, ext.track, ext.reactive_track)
        } else {
            (NormVector::default(), Transform::default(), None, None)
        };
        let mut rec_track = reactive_track.unwrap_or_else(|| ReactiveTrack::new(speed));
        rec_track.set_speed(speed);
        let rec_idx = if let Some(track) = track {
            self.reactive_entity_store
                .add_with_tracks(id, origin, transform, track, rec_track)
        } else {
            let active_track = ActiveTrack::new(transform);
            self.reactive_entity_store.add_with_tracks(
                id,
                origin,
                transform,
                active_track,
                rec_track,
            )
        };
        self.entities[id].kind = EntityKind::Reactive;
        self.entities[id].store_idx = rec_idx;
        rec_idx
    }

    #[inline]
    pub fn get_transform(&self, id: Entity) -> Option<Transform> {
        self.store(id)
            .and_then(|(store, idx)| store.get_transform(idx))
    }

    #[inline]
    pub fn get_origin(&self, id: Entity) -> Option<NormVector> {
        self.store(id)
            .and_then(|(store, idx)| store.get_origin(idx))
    }

    #[inline]
    pub fn get_position(&self, id: Entity) -> Option<NormVector> {
        self.store(id)
            .and_then(|(store, idx)| store.get_transform(idx).map(|t| t.position))
    }

    #[inline]
    pub fn get_world_position(&self, id: Entity) -> Option<NormVector> {
        self.store(id)
            .and_then(|(store, idx)| store.get_world_position(idx))
    }

    pub fn set_origin(&mut self, id: Entity, origin: NormVector) {
        if let Some((store, idx)) = self.store_mut(id) {
            store.set_origin(idx, origin);
        }
    }

    pub fn set_transform(&mut self, id: Entity, transform: &Transform) {
        if let Some((store, idx)) = self.store_mut(id) {
            store.set_transform(idx, transform);
        }
    }

    pub fn swap_slots(&mut self, id1: Entity, id2: Entity) {
        if id1 == id2 || id1 >= self.entities.len() || id2 >= self.entities.len() {
            return;
        }
        self.entities.swap(id1, id2);
        self.entities[id1].id = id1;
        self.entities[id2].id = id2;
        let idx1 = self.entities[id1].store_idx;
        let idx2 = self.entities[id2].store_idx;
        if let Some((store, _)) = self.store_mut(id1) {
            store.set_entity_id(idx1, id1);
        }
        if let Some((store, _)) = self.store_mut(id2) {
            store.set_entity_id(idx2, id2);
        }
    }

    pub fn clear(&mut self) {
        self.entity_store.clear();
        self.active_entity_store.clear();
        self.reactive_entity_store.clear();
        self.entities.clear();
        self.free_ids.clear();
    }
}
