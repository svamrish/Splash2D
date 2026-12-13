use std::collections::HashSet;

use super::{
    collision::CollisionManager,
    spatial::SpatialIndexManager,
    storage::{Entity, EntityKind, EntityStorage, ShapeId},
};
use crate::engine::{
    animation::{
        easing::Easing, frame::KeyFrame, segment::TransformSegment, transform::Transform,
        tweening::Tweening,
    },
    geometry::{
        entities::transition::{ActiveTrack, TrackStepRef},
        traits::TransformStoreTrait,
    },
};

#[derive(Clone, Debug, Default)]
pub struct AnimationEngine {
    pub active_animations: HashSet<ShapeId>,
}

impl AnimationEngine {
    pub fn new() -> Self {
        Self {
            active_animations: HashSet::new(),
        }
    }

    #[inline]
    pub fn is_animating(&self, id: ShapeId) -> bool {
        self.active_animations.contains(&id)
    }

    pub fn start(&mut self, storage: &mut EntityStorage, id: Entity) {
        storage.with_store_mut(id, |store, idx| {
            store.start(idx);
            self.active_animations.insert(id);
        });
    }

    pub fn stop(&mut self, storage: &mut EntityStorage, id: Entity) {
        storage.with_store_mut(id, |store, idx| {
            store.stop(idx);
            self.active_animations.remove(&id);
        });
    }

    pub fn pause(&mut self, storage: &mut EntityStorage, id: Entity) {
        storage.with_store_mut(id, |store, idx| store.pause(idx));
    }

    pub fn resume(&mut self, storage: &mut EntityStorage, id: Entity) {
        storage.with_store_mut(id, |store, idx| {
            store.resume(idx);
            self.active_animations.insert(id);
        });
    }

    pub fn set_loop(&mut self, storage: &mut EntityStorage, id: Entity, loop_anim: bool) {
        storage.with_store_mut(id, |store, idx| store.set_loop(idx, loop_anim));
    }

    /// Plays an entity's transition track once on demand, anchoring `t = 0` to the next frame.
    pub fn play_once(&mut self, storage: &mut EntityStorage, id: Entity) {
        storage.with_store_mut(id, |store, idx| {
            store.play_once(idx);
            self.active_animations.insert(id);
        });
    }

    pub fn set_transition(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        time: u64,
        easing: Easing,
    ) {
        if storage.is_static(id) {
            let _idx = storage.promote_to_active(id);
            return self.set_transition(storage, id, time, easing);
        }

        if let Some((store, idx)) = storage.active_store_for_entity(id) {
            store.ensure_keyframe(idx, time, Some(easing));
        }

        self.active_animations.insert(id);
    }

    pub fn set_track(&mut self, storage: &mut EntityStorage, id: Entity, mut track: ActiveTrack) {
        let (store, idx) = if let Some(pair) = storage.active_store_for_entity(id) {
            pair
        } else {
            let act_idx = storage.promote_to_active(id);
            (&mut storage.active_entity_store, act_idx)
        };
        let current_transform = store.base.get_transform(idx).unwrap_or_default();
        if track.keyframes.is_empty() || track.keyframes[0].at_time > 0 {
            track.keyframes.insert(
                0,
                KeyFrame {
                    at_time: 0,
                    easing: Easing::Linear,
                    transform: current_transform,
                },
            );
        } else if let Some(first_kf) = track.keyframes.first() {
            if first_kf.at_time == 0 {
                store.base.set_transform(idx, &first_kf.transform);
            }
        }
        store.tracks[idx] = track;
        self.active_animations.insert(id);
    }

    pub fn set_tweening(&mut self, storage: &mut EntityStorage, id: Entity, tweening: Tweening) {
        self.set_track(storage, id, tweening.into());
    }

    pub fn update_transition<F: FnMut(&mut Transform)>(
        &mut self,
        storage: &mut EntityStorage,
        collision: &CollisionManager,
        id: Entity,
        at_time: u64,
        mut update: F,
    ) {
        if at_time == 0 {
            if let Some(desc) = storage.entities.get(id) {
                if desc.kind == EntityKind::Static {
                    storage.entity_store.update(desc.store_idx, |t| update(t));
                } else if let Some((store, idx)) = storage.active_store_for_entity(id) {
                    store.update_keyframe(idx, 0, |t| update(t));
                }
                if collision.is_collidable(storage, id) {
                    if let (Some(transform), Some(origin)) =
                        (storage.get_transform(id), storage.get_origin(id))
                    {
                        storage.entities[id]
                            .collider
                            .update_scale(transform.scale, origin);
                    }
                }
            }
        } else {
            let (store, idx) = if let Some(pair) = storage.active_store_for_entity(id) {
                pair
            } else {
                let act_idx = storage.promote_to_active(id);
                (&mut storage.active_entity_store, act_idx)
            };
            store.update_keyframe(idx, at_time, |t| update(t));
            self.active_animations.insert(id);
        }
    }

    pub fn render_transition_into(
        &mut self,
        storage: &mut EntityStorage,
        collision: &mut CollisionManager,
        spatial: &mut SpatialIndexManager,
        time_ms: u64,
        out: &mut Vec<ShapeId>,
    ) -> bool {
        storage.active_entity_store.step_into(time_ms, out);
        if !storage.reactive_entity_store.reactive_tracks.is_empty() {
            storage.reactive_entity_store.step_into(time_ms, out);
        }

        let has_changes = !out.is_empty();

        if collision.collidable_count > 0 {
            for &id in out.iter() {
                if collision.is_collidable(storage, id) {
                    if let (Some(transform), Some(origin)) =
                        (storage.get_transform(id), storage.get_origin(id))
                    {
                        storage.entities[id]
                            .collider
                            .update_scale(transform.scale, origin);
                    }
                }
            }

            if !spatial.static_quadtree_initialized {
                spatial.rebuild_static_quadtree(storage, collision);
            }

            spatial.rebuild_active_quadtree(storage, collision);
            spatial.rebuild_reactive_quadtree(storage, collision);

            if has_changes {
                spatial.quadtree_dirty = true;
            }
        }

        has_changes
    }

    pub fn render_transition_segments_into(
        &mut self,
        storage: &mut EntityStorage,
        collision: &mut CollisionManager,
        spatial: &mut SpatialIndexManager,
        time_ms: u64,
        out: &mut Vec<ShapeId>,
    ) -> bool {
        let active_has_changes = storage.active_entity_store.step_segments_into(time_ms, out);
        let reactive_has_changes = if !storage.reactive_entity_store.reactive_tracks.is_empty() {
            storage
                .reactive_entity_store
                .step_segments_into(time_ms, out)
        } else {
            false
        };

        let has_changes = active_has_changes || reactive_has_changes || !out.is_empty();

        if collision.collidable_count > 0 {
            for i in 0..storage.active_entity_store.tracks.len() {
                let id = storage.active_entity_store.base.entity_ids[i];
                if collision.is_collidable(storage, id) {
                    if let TrackStepRef::Interpolate {
                        start,
                        end,
                        easing,
                        progress,
                    } = storage.active_entity_store.tracks[i].step_eval_ref(time_ms)
                    {
                        storage
                            .active_entity_store
                            .base
                            .transforms
                            .interpolate_between(i, start, end, easing, progress);
                    }
                }
            }
            for &id in out.iter() {
                if collision.is_collidable(storage, id) {
                    if let (Some(transform), Some(origin)) =
                        (storage.get_transform(id), storage.get_origin(id))
                    {
                        storage.entities[id]
                            .collider
                            .update_scale(transform.scale, origin);
                    }
                }
            }
            if !spatial.static_quadtree_initialized {
                spatial.rebuild_static_quadtree(storage, collision);
            }
            spatial.rebuild_active_quadtree(storage, collision);
            spatial.rebuild_reactive_quadtree(storage, collision);

            if has_changes {
                spatial.quadtree_dirty = true;
            }
        }

        has_changes
    }

    pub fn render_transition(
        &mut self,
        storage: &mut EntityStorage,
        collision: &mut CollisionManager,
        spatial: &mut SpatialIndexManager,
        time_ms: u64,
    ) -> Vec<ShapeId> {
        let mut changed_ids = Vec::with_capacity(storage.entities.len());
        self.render_transition_into(storage, collision, spatial, time_ms, &mut changed_ids);
        changed_ids
    }

    pub fn get_transform_segment(
        &self,
        storage: &EntityStorage,
        id: Entity,
    ) -> Option<TransformSegment> {
        storage.with_store(id, |store, idx| store.get_transform_segment(idx))
    }

    pub fn clear(&mut self) {
        self.active_animations.clear();
    }
}
