use std::ops::{Deref, DerefMut};

use splash_common::Easing;

use crate::{
    engine::{
        animation::{segment::TransformSegment, transform::Transform, transforms::Transforms},
        events::{Event, EventType},
        geometry::{
            entities::{
                active_entity_store::{ActiveEntity, ActiveEntityStore},
                entity_store::ShapeId,
            },
            entity_registry::StoreSnapshot,
            quadtree::QuadAABB,
            traits::ManageStoreTrait,
            transition::{ActiveTrack, TrackStepRef},
            Entity,
        },
    },
    math::coords::NormVector,
};

#[derive(Clone, Debug, Default)]
pub struct ReactiveTrack {
    pub speed: NormVector,
    pub is_moving: bool,
    pub displacement: NormVector,
    pub trigger_on: Option<EventType>,
    pub trigger_mask: u16,
    pub last_step_time: Option<u64>,
}

impl ReactiveTrack {
    pub fn new(speed: NormVector) -> Self {
        Self {
            speed,
            is_moving: false,
            displacement: NormVector::default(),
            trigger_on: None,
            trigger_mask: 0,
            last_step_time: None,
        }
    }

    #[inline]
    pub fn register_event(&mut self, event_type: EventType) {
        self.trigger_mask |= event_type.mask();
        self.trigger_mask |= event_type.normalize().mask();
        if self.trigger_on.is_none() {
            self.trigger_on = Some(event_type);
        }
    }

    #[inline]
    pub fn add_trigger_event(&mut self, event_type: EventType) {
        self.register_event(event_type);
    }

    #[inline]
    pub fn set_trigger_on(&mut self, event_type: EventType) {
        self.trigger_on = Some(event_type);
        self.register_event(event_type);
    }

    #[inline]
    pub fn clear_trigger_events(&mut self) {
        self.trigger_mask = 0;
        self.trigger_on = None;
    }

    #[inline(always)]
    pub fn is_triggered_by(&self, event_type: EventType) -> bool {
        (self.trigger_mask & event_type.mask()) != 0
            || (self.trigger_mask & event_type.normalize().mask()) != 0
            || self.trigger_on == Some(event_type)
            || self.trigger_on == Some(event_type.normalize())
    }

    pub fn set_speed(&mut self, speed: NormVector) {
        self.speed = speed;
    }

    pub fn trigger(&mut self) {
        self.is_moving = true;
    }

    pub fn trigger_with(&mut self, speed: NormVector) {
        self.speed = speed;
        self.is_moving = true;
    }

    pub fn stop_moving(&mut self) {
        self.is_moving = false;
    }

    pub fn reset_movement(&mut self) {
        self.is_moving = false;
        self.displacement = NormVector::default();
        self.last_step_time = None;
    }

    pub fn is_moving(&self) -> bool {
        self.is_moving
    }

    pub fn step(&mut self, time_ms: u64) -> NormVector {
        if !self.is_moving {
            self.last_step_time = Some(time_ms);
            return NormVector::default();
        }

        let delta_ms = match self.last_step_time {
            None => {
                self.last_step_time = Some(time_ms);
                time_ms
            }
            Some(prev) => {
                self.last_step_time = Some(time_ms);
                time_ms.saturating_sub(prev)
            }
        };

        let dt_sec = delta_ms as f32 / 1000.0;
        let delta = self.speed * dt_sec;

        self.displacement = self.displacement + delta;

        delta
    }
}

#[derive(Clone, Debug)]
pub struct ReactiveEntity {
    pub active_entity: ActiveEntity,
    pub reactive_track: ReactiveTrack,
}

impl Deref for ReactiveEntity {
    type Target = ActiveEntity;

    fn deref(&self) -> &Self::Target {
        &self.active_entity
    }
}

impl DerefMut for ReactiveEntity {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.active_entity
    }
}

impl ReactiveEntity {
    pub fn new(active_entity: ActiveEntity, speed: NormVector) -> Self {
        Self {
            active_entity,
            reactive_track: ReactiveTrack::new(speed),
        }
    }

    pub fn set_speed(&mut self, speed: NormVector) {
        self.reactive_track.set_speed(speed);
    }

    pub fn trigger(&mut self) {
        self.reactive_track.trigger();
    }

    pub fn trigger_with(&mut self, speed: NormVector) {
        self.reactive_track.trigger_with(speed);
    }

    pub fn stop_moving(&mut self) {
        self.reactive_track.stop_moving();
    }

    pub fn reset_movement(&mut self) {
        self.reactive_track.reset_movement();
    }

    pub fn is_moving(&self) -> bool {
        self.reactive_track.is_moving()
    }

    pub fn register_event(&mut self, event_type: EventType) {
        self.reactive_track.register_event(event_type);
    }

    pub fn add_trigger_event(&mut self, event_type: EventType) {
        self.reactive_track.add_trigger_event(event_type);
    }

    pub fn is_triggered_by(&self, event_type: EventType) -> bool {
        self.reactive_track.is_triggered_by(event_type)
    }

    pub fn step(&mut self, time_ms: u64) -> (Transform, bool) {
        let (mut base_transform, base_changed) = self.active_entity.track.evaluate(time_ms);
        let delta = self.reactive_track.step(time_ms);

        base_transform.position = base_transform.position + self.reactive_track.displacement;

        self.active_entity.transform = base_transform;
        (
            base_transform,
            base_changed || delta != NormVector::default(),
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct ReactiveEntityStore {
    pub base: ActiveEntityStore,
    pub reactive_tracks: Vec<ReactiveTrack>,
}

impl Deref for ReactiveEntityStore {
    type Target = ActiveEntityStore;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for ReactiveEntityStore {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl ReactiveEntityStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            base: ActiveEntityStore::with_capacity(capacity),
            reactive_tracks: Vec::with_capacity(capacity),
        }
    }

    pub fn add(
        &mut self,
        entity: ShapeId,
        origin: NormVector,
        initial_transform: Transform,
        speed: NormVector,
    ) -> usize {
        let index = self.base.add(entity, origin, initial_transform);
        self.reactive_tracks.push(ReactiveTrack::new(speed));
        index
    }

    pub fn add_with_tracks(
        &mut self,
        entity: ShapeId,
        origin: NormVector,
        current_transform: Transform,
        active_track: ActiveTrack,
        reactive_track: ReactiveTrack,
    ) -> usize {
        let index = self
            .base
            .add_with_track(entity, origin, current_transform, active_track);
        self.reactive_tracks.push(reactive_track);
        index
    }

    pub fn trigger(&mut self, index: usize) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.trigger();
        }
    }

    pub fn trigger_with(&mut self, index: usize, speed: NormVector) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.trigger_with(speed);
        }
    }

    pub fn set_speed(&mut self, index: usize, speed: NormVector) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.set_speed(speed);
        }
    }

    pub fn stop_moving(&mut self, index: usize) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.stop_moving();
        }
    }

    pub fn reset_movement(&mut self, index: usize) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.reset_movement();
        }
        if let Some(first_kf) = self
            .base
            .tracks
            .get(index)
            .and_then(|t| t.keyframes.first())
        {
            self.base.base.set_transform(index, &first_kf.transform);
        }
    }

    pub fn is_moving(&self, index: usize) -> bool {
        self.reactive_tracks
            .get(index)
            .map(|t| t.is_moving())
            .unwrap_or(false)
    }

    pub fn set_trigger_on(&mut self, index: usize, event_type: EventType) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.set_trigger_on(event_type);
        }
    }

    pub fn register_event(&mut self, index: usize, event_type: EventType) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.register_event(event_type);
        }
    }

    pub fn add_trigger_event(&mut self, index: usize, event_type: EventType) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.add_trigger_event(event_type);
        }
    }

    pub fn clear_trigger_events(&mut self, index: usize) {
        if let Some(track) = self.reactive_tracks.get_mut(index) {
            track.clear_trigger_events();
        }
    }

    pub fn is_triggered_by(&self, index: usize, event_type: EventType) -> bool {
        self.reactive_tracks
            .get(index)
            .map(|t| t.is_triggered_by(event_type))
            .unwrap_or(false)
    }

    pub fn get_reactive_entity(&self, index: usize) -> Option<ReactiveEntity> {
        let active_entity = self.base.get_active_entity(index)?;
        let reactive_track = self.reactive_tracks.get(index).cloned()?;
        Some(ReactiveEntity {
            active_entity,
            reactive_track,
        })
    }

    pub(crate) fn handle_event(&mut self, event: &Event) -> Vec<ShapeId> {
        let mut triggered = Vec::new();
        let event_type = event.event_type();

        match event {
            Event::Mouse { target_id, .. } => {
                for i in 0..self.reactive_tracks.len() {
                    let entity_id = self.base.base.entity_ids[i];
                    let matches_target = target_id.map(|t| t == entity_id).unwrap_or(false);
                    let matches_type = self.reactive_tracks[i].is_triggered_by(event_type);

                    if (matches_target
                        && (matches_type
                            || (self.reactive_tracks[i].trigger_mask == 0
                                && self.reactive_tracks[i].trigger_on.is_none())))
                        || (target_id.is_none() && matches_type)
                    {
                        self.reactive_tracks[i].trigger();
                        triggered.push(entity_id);
                    }
                }
            }
            Event::Collision {
                entity_a, entity_b, ..
            } => {
                for i in 0..self.reactive_tracks.len() {
                    let entity_id = self.base.base.entity_ids[i];
                    if (entity_id == *entity_a || entity_id == *entity_b)
                        && self.reactive_tracks[i].is_triggered_by(event_type)
                    {
                        self.reactive_tracks[i].trigger();
                        triggered.push(entity_id);
                    }
                }
            }
            Event::Keyboard { .. } | Event::Frame { .. } => {
                for i in 0..self.reactive_tracks.len() {
                    if self.reactive_tracks[i].is_triggered_by(event_type) {
                        self.reactive_tracks[i].trigger();
                        triggered.push(self.base.base.entity_ids[i]);
                    }
                }
            }
        }
        triggered
    }

    pub fn step_into(&mut self, time_ms: u64, changed: &mut Vec<ShapeId>) {
        if self.reactive_tracks.is_empty() {
            return;
        }
        for i in 0..self.reactive_tracks.len() {
            let track_step = self.base.tracks[i].step_eval_ref(time_ms);
            let delta = self.reactive_tracks[i].step(time_ms);
            let has_movement = delta != NormVector::default();

            let is_changed = match track_step {
                TrackStepRef::Unchanged => false,
                TrackStepRef::Keyframe(transform) => {
                    self.base.base.transforms.set(i, transform);
                    true
                }
                TrackStepRef::Interpolate {
                    start,
                    end,
                    easing,
                    progress,
                } => {
                    self.base
                        .base
                        .transforms
                        .interpolate_between(i, start, end, easing, progress);
                    true
                }
            };

            if is_changed || has_movement {
                let disp = self.reactive_tracks[i].displacement;
                if disp != NormVector::default() {
                    if let Some(pos) = self.base.base.transforms.position.get_mut(i) {
                        pos[0] += disp.x.value;
                        pos[1] += disp.y.value;
                    }
                }
                changed.push(self.base.base.entity_ids[i]);
            }
        }
    }

    pub fn step_segments_into(&mut self, time_ms: u64, changed: &mut Vec<ShapeId>) -> bool {
        if self.reactive_tracks.is_empty() {
            return false;
        }
        let mut has_active = false;
        for i in 0..self.reactive_tracks.len() {
            let (is_active, segment_changed) = self.base.tracks[i].step_segment(time_ms);
            let delta = self.reactive_tracks[i].step(time_ms);
            let has_movement = delta != NormVector::default();

            if is_active || self.reactive_tracks[i].is_moving() {
                has_active = true;
            }

            if segment_changed || has_movement {
                let disp = self.reactive_tracks[i].displacement;
                if disp != NormVector::default() {
                    if let Some(pos) = self.base.base.transforms.position.get_mut(i) {
                        pos[0] += disp.x.value;
                        pos[1] += disp.y.value;
                    }
                }
                changed.push(self.base.base.entity_ids[i]);
            }
        }
        has_active
    }

    pub fn remove(
        &mut self,
        index: usize,
    ) -> (
        Option<ShapeId>,
        NormVector,
        Transform,
        ActiveTrack,
        ReactiveTrack,
    ) {
        let (moved_entity, origin, transform, active_track) = self.base.remove(index);
        let reactive_track = self.reactive_tracks.swap_remove(index);
        (
            moved_entity,
            origin,
            transform,
            active_track,
            reactive_track,
        )
    }

    pub fn clear(&mut self) {
        self.base.clear();
        self.reactive_tracks.clear();
    }

    pub fn reserve(&mut self, additional: usize) {
        self.base.reserve(additional);
        self.reactive_tracks.reserve(additional);
    }
}

use super::traits::{PlayableTrait, SpatialTrait, SteppableTrait, TransformStoreTrait};

impl TransformStoreTrait for ReactiveEntityStore {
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
        let origin = self.base.base.get_origin(idx).unwrap_or_default();
        let disp = self
            .reactive_tracks
            .get(idx)
            .map(|t| t.displacement)
            .unwrap_or_default();
        if let Some(track) = self.base.tracks.get(idx) {
            let (mut start, mut end, start_time, duration, easing, is_animated) =
                track.get_segment();
            start.position.x += disp.x;
            start.position.y += disp.y;
            end.position.x += disp.x;
            end.position.y += disp.y;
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
            let mut t = self.base.base.get_transform(idx).unwrap_or_default();
            t.position.x += disp.x;
            t.position.y += disp.y;
            Some(TransformSegment {
                start: t,
                end: t,
                origin,
                start_time: 0.0,
                duration: 0.0,
                easing: Easing::Linear,
                is_animated: false,
            })
        }
    }
}

impl PlayableTrait for ReactiveEntityStore {
    fn start(&mut self, index: usize) {
        self.base.start(index);
    }

    fn stop(&mut self, index: usize) {
        self.base.stop(index);
        self.reset_movement(index);
    }

    fn pause(&mut self, index: usize) {
        self.base.pause(index);
        self.stop_moving(index);
    }

    fn resume(&mut self, index: usize) {
        self.base.resume(index);
        self.trigger(index);
    }

    fn set_loop(&mut self, index: usize, loop_anim: bool) {
        self.base.set_loop(index, loop_anim);
    }

    fn play_once(&mut self, index: usize) {
        self.base.play_once(index);
    }
}

impl SteppableTrait for ReactiveEntityStore {
    fn step(&mut self, time_ms: u64) -> Vec<ShapeId> {
        let mut changed = Vec::with_capacity(self.reactive_tracks.len());
        self.step_into(time_ms, &mut changed);
        changed
    }
}

impl SpatialTrait for ReactiveEntityStore {
    fn add_collidable(&mut self, id: ShapeId, aabb: QuadAABB) {
        self.base.base.add_collidable(id, aabb);
    }

    fn rebuild(&mut self, items: &[(ShapeId, QuadAABB)]) {
        self.base.base.rebuild(items);
    }

    fn query_point(&self, point: (f32, f32), results: &mut Vec<ShapeId>) {
        self.base.base.query_point(point, results);
    }

    fn query_range(&self, range: QuadAABB, results: &mut Vec<ShapeId>) {
        self.base.base.query_range(range, results);
    }
}

impl ManageStoreTrait for ReactiveEntityStore {
    fn remove(&mut self, store_idx: usize) -> (Option<Entity>, Option<StoreSnapshot>) {
        let (moved_entity, origin, transform, track, reactive_track) = self.remove(store_idx);
        (
            moved_entity,
            Some(StoreSnapshot {
                origin,
                transform,
                track: Some(track),
                reactive_track: Some(reactive_track),
            }),
        )
    }
}
