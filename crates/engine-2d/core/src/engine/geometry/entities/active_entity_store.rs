use std::ops::{Deref, DerefMut};

use crate::{
    engine::{
        animation::{
            easing::Easing, segment::TransformSegment, transform::Transform, transforms::Transforms,
        },
        geometry::{
            entities::entity_registry::ShapeId, entity_registry::StoreSnapshot,
            entity_store::EntityStore, traits::ManageStoreTrait, Entity,
        },
    },
    math::coords::NormVector,
};

pub use crate::engine::geometry::entities::transition::{ActiveTrack, TrackStep};

#[derive(Clone, Debug, Default)]
pub struct ActiveEntity {
    pub id: ShapeId,
    pub origin: NormVector,
    pub transform: Transform,
    pub track: ActiveTrack,
}

impl ActiveEntity {
    pub fn new(id: ShapeId, origin: NormVector, transform: Transform, track: ActiveTrack) -> Self {
        Self {
            id,
            origin,
            transform,
            track,
        }
    }
}

impl Deref for ActiveEntity {
    type Target = ActiveTrack;

    fn deref(&self) -> &Self::Target {
        &self.track
    }
}

impl DerefMut for ActiveEntity {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.track
    }
}

#[derive(Clone, Debug, Default)]
pub struct ActiveEntityStore {
    pub base: EntityStore,
    pub tracks: Vec<ActiveTrack>,
}

impl Deref for ActiveEntityStore {
    type Target = EntityStore;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for ActiveEntityStore {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl ActiveEntityStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            base: EntityStore::with_capacity(capacity),
            tracks: Vec::with_capacity(capacity),
        }
    }

    pub fn add(
        &mut self,
        entity: ShapeId,
        origin: NormVector,
        initial_transform: Transform,
    ) -> usize {
        let index = self.base.add(entity, origin, initial_transform);
        self.tracks.push(ActiveTrack::new(initial_transform));
        index
    }

    pub fn add_with_track(
        &mut self,
        entity: ShapeId,
        origin: NormVector,
        current_transform: Transform,
        track: ActiveTrack,
    ) -> usize {
        let index = self.base.add(entity, origin, current_transform);
        self.tracks.push(track);
        index
    }

    pub fn add_with_snapshot(&mut self, id: Entity, snapshot: StoreSnapshot) -> usize {
        let index = self.base.add(id, snapshot.origin, snapshot.transform);
        self.tracks.push(snapshot.track.unwrap());
        index
    }

    pub fn get_active_entity(&self, index: usize) -> Option<ActiveEntity> {
        let id = self.base.entity_ids.get(index).copied()?;
        let origin = self.base.get_origin(index)?;
        let transform = self.base.get_transform(index)?;
        let track = self.tracks.get(index).cloned()?;
        Some(ActiveEntity::new(id, origin, transform, track))
    }

    pub fn ensure_keyframe(
        &mut self,
        index: usize,
        at_time: u64,
        easing: Option<Easing>,
    ) -> Transform {
        self.tracks[index].ensure_keyframe(at_time, easing)
    }

    pub fn update_keyframe<F: FnOnce(&mut Transform)>(
        &mut self,
        index: usize,
        at_time: u64,
        update: F,
    ) {
        self.tracks[index].update_keyframe(at_time, update);
        if at_time == 0 {
            if let Some(kf) = self.tracks[index].get_keyframe(0) {
                self.base.set_transform(index, &kf.transform);
            }
        }
    }

    pub fn remove(
        &mut self,
        index: usize,
    ) -> (Option<ShapeId>, NormVector, Transform, ActiveTrack) {
        let (moved_entity, origin, transform) = self.base.remove(index);
        let track = self.tracks.swap_remove(index);
        (moved_entity, origin, transform, track)
    }

    pub fn clear(&mut self) {
        self.base.clear();
        self.tracks.clear();
    }

    pub fn reserve(&mut self, additional: usize) {
        self.base.reserve(additional);
        self.tracks.reserve(additional);
    }

    pub fn step(&mut self, time_ms: u64) -> Vec<ShapeId> {
        SteppableTrait::step(self, time_ms)
    }

    pub fn step_into(&mut self, time_ms: u64, changed: &mut Vec<ShapeId>) {
        for i in 0..self.tracks.len() {
            match self.tracks[i].step_eval_ref(time_ms) {
                TrackStepRef::Unchanged => {}
                TrackStepRef::Keyframe(transform) => {
                    self.base.transforms.set(i, transform);
                    changed.push(self.base.entity_ids[i]);
                }
                TrackStepRef::Interpolate {
                    start,
                    end,
                    easing,
                    progress,
                } => {
                    self.base
                        .transforms
                        .interpolate_between(i, start, end, easing, progress);
                    changed.push(self.base.entity_ids[i]);
                }
            }
        }
    }

    pub fn step_segments_into(&mut self, time_ms: u64, changed: &mut Vec<ShapeId>) -> bool {
        let mut has_active = false;
        for i in 0..self.tracks.len() {
            let (is_active, segment_changed) = self.tracks[i].step_segment(time_ms);
            if is_active {
                has_active = true;
            }
            if segment_changed {
                changed.push(self.base.entity_ids[i]);
            }
        }
        has_active
    }
}

use super::traits::{PlayableTrait, SpatialTrait, SteppableTrait, TransformStoreTrait};
use crate::engine::geometry::quadtree::QuadAABB;

impl TransformStoreTrait for ActiveEntityStore {
    fn set_entity_id(&mut self, index: usize, id: ShapeId) {
        self.base.set_entity_id(index, id);
    }

    fn get_entity_id(&self, index: usize) -> Option<ShapeId> {
        self.base.get_entity_id(index)
    }

    fn get_transforms(&self) -> &Transforms {
        self.base.get_transforms()
    }

    fn get_transforms_mut(&mut self) -> &mut Transforms {
        self.base.get_transforms_mut()
    }

    fn get_transform_segment(&self, idx: usize) -> Option<TransformSegment> {
        let origin = self.base.get_origin(idx).unwrap_or_default();
        if let Some(track) = self.tracks.get(idx) {
            let (start, end, start_time, duration, easing, is_animated) = track.get_segment();
            Some(TransformSegment {
                start,
                end,
                origin,
                start_time,
                duration,
                easing,
                is_animated,
            })
        } else {
            self.base.get_transform_segment(idx)
        }
    }
}

impl PlayableTrait for ActiveEntityStore {
    fn start(&mut self, index: usize) {
        if let Some(track) = self.tracks.get_mut(index) {
            track.start();
        }
    }

    fn stop(&mut self, index: usize) {
        if let Some(track) = self.tracks.get_mut(index) {
            track.stop();
            if let Some(kf) = track.keyframes.first() {
                self.base.set_transform(index, &kf.transform);
            }
        }
    }

    fn pause(&mut self, index: usize) {
        if let Some(track) = self.tracks.get_mut(index) {
            track.pause();
        }
    }

    fn resume(&mut self, index: usize) {
        if let Some(track) = self.tracks.get_mut(index) {
            track.resume();
        }
    }

    fn set_loop(&mut self, index: usize, loop_anim: bool) {
        if let Some(track) = self.tracks.get_mut(index) {
            track.set_loop(loop_anim);
        }
    }

    fn r#loop(&mut self, index: usize, loop_anim: bool) {
        self.set_loop(index, loop_anim);
    }

    fn play_once(&mut self, index: usize) {
        if let Some(track) = self.tracks.get_mut(index) {
            track.play_once();
        }
    }
}

use super::transition::TrackStepRef;

impl SteppableTrait for ActiveEntityStore {
    fn step(&mut self, time_ms: u64) -> Vec<ShapeId> {
        let mut changed = Vec::with_capacity(self.tracks.len());
        self.step_into(time_ms, &mut changed);
        changed
    }
}

impl SpatialTrait for ActiveEntityStore {
    fn add_collidable(&mut self, id: ShapeId, aabb: QuadAABB) {
        self.base.add_collidable(id, aabb);
    }

    fn rebuild(&mut self, items: &[(ShapeId, QuadAABB)]) {
        self.base.rebuild(items);
    }

    fn query_point(&self, point: (f32, f32), results: &mut Vec<ShapeId>) {
        self.base.query_point(point, results);
    }

    fn query_range(&self, range: QuadAABB, results: &mut Vec<ShapeId>) {
        self.base.query_range(range, results);
    }
}

impl ManageStoreTrait for ActiveEntityStore {
    fn remove(&mut self, store_idx: usize) -> (Option<Entity>, Option<StoreSnapshot>) {
        let (moved_entity, origin, transform, track) = self.remove(store_idx);
        (
            moved_entity,
            Some(StoreSnapshot {
                origin,
                transform,
                track: Some(track),
                reactive_track: None,
            }),
        )
    }
}
