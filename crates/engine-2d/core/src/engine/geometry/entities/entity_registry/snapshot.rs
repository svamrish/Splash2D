use super::{
    animation::AnimationEngine,
    collision::CollisionManager,
    spatial::SpatialIndexManager,
    storage::{Entity, EntityKind, EntityStorage},
    variants::VariantManager,
};
use crate::{
    engine::{
        animation::transform::Transform,
        geometry::{
            collider::ColliderShape,
            entities::{
                reactive_entity_store::ReactiveTrack, traits::TransformStoreTrait,
                transition::ActiveTrack,
            },
            shape_variant::{ShapeVariant, VariantInfo},
        },
    },
    math::coords::NormVector,
};

#[derive(Clone, Debug)]
pub struct EntitySnapshot {
    pub origin: NormVector,
    pub transform: Transform,
    pub track: Option<ActiveTrack>,
    pub reactive_track: Option<ReactiveTrack>,
    pub variants: Vec<ShapeVariant>,
    pub collider: ColliderShape,
    pub is_animating: bool,
}

pub fn snapshot_entity(
    storage: &EntityStorage,
    variants: &VariantManager,
    animations: &AnimationEngine,
    id: Entity,
) -> Option<EntitySnapshot> {
    if id >= storage.entities.len() || storage.entities[id].kind == EntityKind::None {
        return None;
    }
    let desc = &storage.entities[id];
    let idx = desc.store_idx;
    let (origin, transform, track, reactive_track) = match desc.kind {
        EntityKind::Static => {
            let origin = storage.entity_store.get_origin(idx)?;
            let transform = storage.entity_store.get_transform(idx)?;
            (origin, transform, None, None)
        }
        EntityKind::Active => {
            let origin = storage.active_entity_store.base.get_origin(idx)?;
            let transform = storage.active_entity_store.base.get_transform(idx)?;
            let track = storage.active_entity_store.tracks.get(idx).cloned();
            (origin, transform, track, None)
        }
        EntityKind::Reactive => {
            let origin = storage.reactive_entity_store.base.base.get_origin(idx)?;
            let transform = storage.reactive_entity_store.base.base.get_transform(idx)?;
            let track = storage.reactive_entity_store.base.tracks.get(idx).cloned();
            let reactive_track = storage
                .reactive_entity_store
                .reactive_tracks
                .get(idx)
                .cloned();
            (origin, transform, track, reactive_track)
        }
        EntityKind::None => return None,
    };

    let vars = variants
        .variants
        .get(&id)
        .map(|v| v.variants.clone())
        .unwrap_or_default();
    let collider = storage.entities[id].collider.clone();
    let is_animating = animations.active_animations.contains(&id);

    Some(EntitySnapshot {
        origin,
        transform,
        track,
        reactive_track,
        variants: vars,
        collider,
        is_animating,
    })
}

pub fn spawn_from_snapshot(
    storage: &mut EntityStorage,
    collision: &mut CollisionManager,
    spatial: &mut SpatialIndexManager,
    variants: &mut VariantManager,
    animations: &mut AnimationEngine,
    snapshot: &EntitySnapshot,
    offset: Option<NormVector>,
) -> Entity {
    let id = storage.spawn();
    let mut transform = snapshot.transform;
    let mut track = snapshot.track.clone();

    if let Some(off) = offset {
        if off.x.value != 0.0 || off.y.value != 0.0 {
            transform.position.x += off.x;
            transform.position.y += off.y;
            if let Some(t) = &mut track {
                for kf in &mut t.keyframes {
                    kf.transform.position.x += off.x;
                    kf.transform.position.y += off.y;
                }
            }
        }
    }

    storage.entities[id].collider = snapshot.collider.clone();
    if snapshot.collider.collidable {
        collision.collidable_count += 1;
        spatial.quadtree_dirty = true;
    }

    if !snapshot.variants.is_empty() {
        variants
            .variants
            .insert(id, VariantInfo::with_variants(snapshot.variants.clone()));
    }

    if let Some(rec_track) = &snapshot.reactive_track {
        let act_track = track.unwrap_or_else(|| ActiveTrack::new(transform));
        let idx = storage.reactive_entity_store.add_with_tracks(
            id,
            snapshot.origin,
            transform,
            act_track,
            rec_track.clone(),
        );
        storage.entities[id].kind = EntityKind::Reactive;
        storage.entities[id].store_idx = idx;
    } else if let Some(act_track) = track {
        let idx =
            storage
                .active_entity_store
                .add_with_track(id, snapshot.origin, transform, act_track);
        storage.entities[id].kind = EntityKind::Active;
        storage.entities[id].store_idx = idx;
    } else {
        let idx = storage.entity_store.add(id, snapshot.origin, transform);
        storage.entities[id].kind = EntityKind::Static;
        storage.entities[id].store_idx = idx;
    }

    if snapshot.is_animating {
        animations.active_animations.insert(id);
    }

    id
}

pub fn clone_entity(
    storage: &mut EntityStorage,
    collision: &mut CollisionManager,
    spatial: &mut SpatialIndexManager,
    variants: &mut VariantManager,
    animations: &mut AnimationEngine,
    src_id: Entity,
) -> Option<Entity> {
    let snapshot = snapshot_entity(storage, variants, animations, src_id)?;
    Some(spawn_from_snapshot(
        storage, collision, spatial, variants, animations, &snapshot, None,
    ))
}

pub fn clone_entity_with_offset(
    storage: &mut EntityStorage,
    collision: &mut CollisionManager,
    spatial: &mut SpatialIndexManager,
    variants: &mut VariantManager,
    animations: &mut AnimationEngine,
    src_id: Entity,
    offset: NormVector,
) -> Option<Entity> {
    let snapshot = snapshot_entity(storage, variants, animations, src_id)?;
    Some(spawn_from_snapshot(
        storage,
        collision,
        spatial,
        variants,
        animations,
        &snapshot,
        Some(offset),
    ))
}

#[allow(clippy::type_complexity)]
pub fn take_entity(
    storage: &mut EntityStorage,
    variants: &mut VariantManager,
    id: Entity,
) -> Option<(
    NormVector,
    Transform,
    Option<ActiveTrack>,
    Vec<ShapeVariant>,
    ColliderShape,
)> {
    if id >= storage.entities.len() || storage.entities[id].kind == EntityKind::None {
        return None;
    }

    let collider = std::mem::take(&mut storage.entities[id].collider);
    let vars = variants.remove(&id).map(|v| v.variants).unwrap_or_default();
    let extracted = storage.remove(id)?;

    Some((
        extracted.origin,
        extracted.transform,
        extracted.track,
        vars,
        collider,
    ))
}

#[allow(clippy::too_many_arguments)]
pub fn add_with_track(
    storage: &mut EntityStorage,
    variants: &mut VariantManager,
    animations: &mut AnimationEngine,
    origin: NormVector,
    current_transform: Transform,
    track: Option<ActiveTrack>,
    variants_vec: Vec<ShapeVariant>,
    collider: ColliderShape,
) -> Entity {
    let id = storage.spawn();
    if !variants_vec.is_empty() {
        variants
            .variants
            .insert(id, VariantInfo::with_variants(variants_vec));
    }
    storage.entities[id].collider = collider;

    if let Some(act_track) = track {
        let act_idx =
            storage
                .active_entity_store
                .add_with_track(id, origin, current_transform, act_track);
        storage.entities[id].kind = EntityKind::Active;
        storage.entities[id].store_idx = act_idx;
        animations.active_animations.insert(id);
    } else {
        let static_idx = storage.entity_store.add(id, origin, current_transform);
        storage.entities[id].kind = EntityKind::Static;
        storage.entities[id].store_idx = static_idx;
    }

    id
}
