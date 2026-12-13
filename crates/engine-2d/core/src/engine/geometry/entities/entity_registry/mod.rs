pub mod animation;
pub mod collision;
pub mod reactive;
pub mod snapshot;
pub mod spatial;
pub mod storage;
pub mod variants;

pub use animation::AnimationEngine;
pub use collision::CollisionManager;
pub use reactive::ReactiveController;
pub use snapshot::{
    add_with_track, clone_entity, clone_entity_with_offset, snapshot_entity, spawn_from_snapshot,
    take_entity, EntitySnapshot,
};
pub use spatial::{QuadAABB, QuadTree, SpatialIndexManager};
pub use storage::{Entity, EntityKind, EntityStorage, ShapeDescriptor, ShapeId, StoreSnapshot};
pub use variants::{ShapeError, VariantManager};

pub use crate::engine::{
    animation::segment::TransformSegment,
    geometry::entities::traits::{
        PlayableTrait, SpatialTrait, SteppableTrait, StoreTrait, TransformStoreTrait,
    },
};

use crate::{
    engine::{
        animation::{easing::Easing, transform::Transform, tweening::Tweening},
        events::{Event, EventType},
        geometry::{
            collider::ColliderShape,
            path::Path,
            shape_primitive::ShapePrimitive,
            shape_trait::CollisionBoundary,
            shape_variant::{ShapeVariant, ShapeVariantState, VariantInfo},
            transition::ActiveTrack,
        },
    },
    math::coords::NormVector,
};

#[derive(Clone, Default)]
pub struct EntityRegistry {
    pub storage: EntityStorage,
    pub collision: CollisionManager,
    pub spatial: SpatialIndexManager,
    pub animation: AnimationEngine,
    pub reactive: ReactiveController,
    pub variants: VariantManager,
    pub version: usize,
}

impl std::ops::Deref for EntityRegistry {
    type Target = EntityStorage;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.storage
    }
}

impl std::ops::DerefMut for EntityRegistry {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.storage
    }
}

impl EntityRegistry {
    pub fn new() -> Self {
        Self {
            storage: EntityStorage::new(),
            collision: CollisionManager::new(),
            spatial: SpatialIndexManager::new(),
            animation: AnimationEngine::new(),
            reactive: ReactiveController::new(),
            variants: VariantManager::new(),
            version: 0,
        }
    }

    // --- Entity Lifecycle & Storage Delegation ---

    #[inline]
    pub fn is_static(&self, id: Entity) -> bool {
        self.storage.is_static(id)
    }

    #[inline]
    pub fn is_active(&self, id: Entity) -> bool {
        self.storage.is_active(id)
    }

    #[inline]
    pub fn is_reactive(&self, id: Entity) -> bool {
        self.storage.is_reactive(id)
    }

    #[inline]
    pub fn reserve(&mut self, count: usize) {
        self.storage.entities.reserve(count);
        self.storage.entity_store.reserve(count);
        self.storage.active_entity_store.reserve(count);
    }

    #[inline]
    pub fn spawn(&mut self) -> Entity {
        self.version += 1;
        self.storage.spawn()
    }

    #[inline]
    pub fn layer(&self, id: Entity) -> u16 {
        self.storage.layer(id)
    }

    #[inline]
    pub fn set_layer(&mut self, id: Entity, layer: u16) {
        self.storage.set_layer(id, layer);
        self.version = self.version.wrapping_add(1);
    }

    /// Returns all active (non-None) entities sorted by layer ascending,
    /// preserving insertion order within the same layer.
    pub fn layer_ordered_entities(&self) -> Vec<ShapeId> {
        let mut ids: Vec<ShapeId> = (0..self.storage.entities.len())
            .filter(|&id| self.storage.entities[id].kind != EntityKind::None)
            .collect();
        ids.sort_by_key(|&id| (self.storage.entities[id].layer, id));
        ids
    }

    pub fn add(&mut self, center: NormVector, position: NormVector) -> Entity {
        self.version += 1;
        self.storage.add(center, position)
    }

    pub fn promote_to_active(&mut self, id: Entity) -> usize {
        self.spatial.quadtree_dirty = true;
        self.storage.promote_to_active(id)
    }

    pub fn promote_to_reactive(&mut self, id: Entity, speed: NormVector) -> usize {
        self.spatial.quadtree_dirty = true;
        self.storage.promote_to_reactive(id, speed)
    }

    #[inline]
    pub fn get_transform(&self, id: Entity) -> Option<Transform> {
        self.storage.get_transform(id)
    }

    #[inline]
    pub fn get(&self, id: Entity) -> Option<Transform> {
        self.get_transform(id)
    }

    #[inline]
    pub fn get_origin(&self, id: Entity) -> Option<NormVector> {
        self.storage.get_origin(id)
    }

    #[inline]
    pub fn get_position(&self, id: Entity) -> Option<NormVector> {
        self.storage.get_position(id)
    }

    #[inline]
    pub fn get_world_position(&self, id: Entity) -> Option<NormVector> {
        self.storage.get_world_position(id)
    }

    pub fn set_origin(&mut self, id: Entity, origin: NormVector) {
        self.version += 1;
        self.storage.set_origin(id, origin);
    }

    pub fn set_transform(&mut self, id: Entity, transform: &Transform) {
        self.version += 1;
        self.storage.set_transform(id, transform);
    }

    // --- Collision Subsystem Delegation ---

    pub fn set_collider(&mut self, id: Entity, collider: Option<ColliderShape>) {
        if id < self.storage.entities.len() {
            self.version += 1;
            let (is_static, _) = self.collision.set_collider(&mut self.storage, id, collider);
            if is_static {
                self.spatial.static_quadtree_initialized = false;
            }
            self.spatial.quadtree_dirty = true;
        }
    }

    pub fn set_collision_boundary(&mut self, id: Entity, boundary: Option<CollisionBoundary>) {
        self.set_collider(
            id,
            boundary.map(|b| ColliderShape::with_collidable(b, true)),
        );
    }

    pub fn with_collision_boundary(mut self, id: Entity, boundary: CollisionBoundary) -> Self {
        self.set_collision_boundary(id, Some(boundary));
        self
    }

    pub fn set_collidable(&mut self, id: Entity, collidable: bool) {
        let (is_static, _) = self
            .collision
            .set_collidable(&mut self.storage, id, collidable);
        if is_static {
            self.spatial.static_quadtree_initialized = false;
        }
        self.spatial.quadtree_dirty = true;
    }

    #[inline]
    pub fn is_collidable(&self, id: Entity) -> bool {
        self.collision.is_collidable(&self.storage, id)
    }

    pub fn with_collidable(mut self, id: Entity, collidable: bool) -> Self {
        self.set_collidable(id, collidable);
        self
    }

    #[inline]
    pub fn get_boundary(&self, id: Entity) -> Option<&CollisionBoundary> {
        self.collision.get_boundary(&self.storage, id)
    }

    #[inline]
    pub fn get_world_boundary(&self, id: Entity) -> Option<CollisionBoundary> {
        self.collision.get_world_boundary(&self.storage, id)
    }

    #[inline]
    pub fn check_collision(&self, a: Entity, b: Entity) -> bool {
        self.collision.check_collision(&self.storage, a, b)
    }

    #[inline]
    pub fn hit_test_point(&self, id: Entity, x: f32, y: f32) -> bool {
        self.collision.hit_test_point(&self.storage, id, x, y)
    }

    #[inline]
    pub fn calculate_collision_boundary(&self, shape: &ShapePrimitive) -> CollisionBoundary {
        self.collision.calculate_collision_boundary(shape)
    }

    pub fn init_collider(&mut self, id: Entity, shape: &ShapePrimitive) {
        let boundary = self.calculate_collision_boundary(shape);
        self.set_collision_boundary(id, Some(boundary));
    }

    pub fn get_collision_boundary(
        &self,
        id: Entity,
        shape: &ShapePrimitive,
    ) -> Option<CollisionBoundary> {
        self.collision
            .get_collision_boundary(&self.storage, id, shape)
    }

    pub fn update_collider_scale(&mut self, id: Entity, scale: NormVector) {
        self.collision
            .update_collider_scale(&mut self.storage, id, scale);
    }

    #[inline]
    pub fn set_min_size_threshold(&mut self, threshold: f32) {
        self.collision.set_min_size_threshold(threshold);
    }

    #[inline]
    pub fn get_min_size_threshold(&self) -> f32 {
        self.collision.get_min_size_threshold()
    }

    // --- Spatial Index Subsystem Delegation ---

    #[inline]
    pub fn get_entity_aabb(&self, id: Entity) -> Option<QuadAABB> {
        self.spatial
            .get_entity_aabb(&self.storage, &self.collision, id)
    }

    pub fn rebuild_static_quadtree(&mut self) {
        self.spatial
            .rebuild_static_quadtree(&mut self.storage, &self.collision);
    }

    pub fn rebuild_active_quadtree(&mut self) {
        self.spatial
            .rebuild_active_quadtree(&mut self.storage, &self.collision);
    }

    pub fn rebuild_reactive_quadtree(&mut self) {
        self.spatial
            .rebuild_reactive_quadtree(&mut self.storage, &self.collision);
    }

    pub fn init_quadtrees(&mut self) {
        self.spatial
            .init_quadtrees(&mut self.storage, &self.collision);
    }

    pub fn rebuild_quadtree(&mut self) {
        self.spatial
            .rebuild_quadtree(&mut self.storage, &self.collision);
    }

    pub fn query_point(&self, point: (f32, f32), results: &mut Vec<ShapeId>) {
        self.spatial.query_point(&self.storage, point, results);
    }

    pub fn query_range(&self, range: QuadAABB, results: &mut Vec<ShapeId>) {
        self.spatial.query_range(&self.storage, range, results);
    }

    // --- Animation Subsystem Delegation ---

    pub fn start(&mut self, id: Entity) {
        self.animation.start(&mut self.storage, id);
    }

    pub fn stop(&mut self, id: Entity) {
        self.animation.stop(&mut self.storage, id);
    }

    pub fn pause(&mut self, id: Entity) {
        self.animation.pause(&mut self.storage, id);
    }

    pub fn resume(&mut self, id: Entity) {
        self.animation.resume(&mut self.storage, id);
    }

    pub fn set_loop(&mut self, id: Entity, loop_anim: bool) {
        self.animation.set_loop(&mut self.storage, id, loop_anim);
    }

    pub fn r#loop(&mut self, id: Entity, loop_anim: bool) {
        self.set_loop(id, loop_anim);
    }

    pub fn play_once(&mut self, id: Entity) {
        self.animation.play_once(&mut self.storage, id);
    }

    pub fn set_transition(&mut self, id: Entity, time: u64, easing: Easing) {
        self.version += 1;
        self.animation
            .set_transition(&mut self.storage, id, time, easing);
    }

    pub fn set_track(&mut self, id: Entity, track: ActiveTrack) {
        self.version += 1;
        self.animation.set_track(&mut self.storage, id, track);
    }

    pub fn set_tweening(&mut self, id: Entity, tweening: Tweening) {
        self.set_track(id, tweening.into());
    }

    pub fn update_transition<F: FnMut(&mut Transform)>(
        &mut self,
        id: Entity,
        at_time: u64,
        update: F,
    ) {
        self.version += 1;
        self.animation
            .update_transition(&mut self.storage, &self.collision, id, at_time, update);
    }

    pub fn render_transition_into(&mut self, time_ms: u64, out: &mut Vec<ShapeId>) -> bool {
        self.animation.render_transition_into(
            &mut self.storage,
            &mut self.collision,
            &mut self.spatial,
            time_ms,
            out,
        )
    }

    pub fn render_transition_segments_into(
        &mut self,
        time_ms: u64,
        out: &mut Vec<ShapeId>,
    ) -> bool {
        self.animation.render_transition_segments_into(
            &mut self.storage,
            &mut self.collision,
            &mut self.spatial,
            time_ms,
            out,
        )
    }

    pub fn render_transition(&mut self, time_ms: u64) -> Vec<ShapeId> {
        let mut changed_ids = Vec::with_capacity(self.storage.entities.len());
        self.render_transition_into(time_ms, &mut changed_ids);
        changed_ids
    }

    pub fn get_transform_segment(&self, id: Entity) -> Option<TransformSegment> {
        self.animation.get_transform_segment(&self.storage, id)
    }

    /// Returns `true` if any active or reactive entity currently has an unsettled,
    /// playing animation that requires subsequent frames.
    pub fn has_active_animations(&self) -> bool {
        let is_track_running = |t: &ActiveTrack| {
            t.is_playing && !t.is_paused && !t.is_settled && t.keyframes.len() > 1
        };
        if self
            .storage
            .active_entity_store
            .tracks
            .iter()
            .any(is_track_running)
        {
            return true;
        }
        if self
            .storage
            .reactive_entity_store
            .reactive_tracks
            .iter()
            .any(|t| t.is_moving)
        {
            return true;
        }
        self.storage
            .reactive_entity_store
            .tracks
            .iter()
            .any(is_track_running)
    }

    // --- Reactive Subsystem Delegation ---

    pub fn set_speed(&mut self, id: Entity, speed: NormVector) {
        self.reactive.set_speed(&mut self.storage, id, speed);
    }

    pub fn trigger(&mut self, id: Entity) {
        self.reactive
            .trigger(&mut self.storage, &mut self.animation.active_animations, id);
    }

    pub fn trigger_with(&mut self, id: Entity, speed: NormVector) {
        self.reactive.trigger_with(
            &mut self.storage,
            &mut self.animation.active_animations,
            id,
            speed,
        );
    }

    pub fn stop_moving(&mut self, id: Entity) {
        self.reactive.stop_moving(&mut self.storage, id);
    }

    pub fn reset_movement(&mut self, id: Entity) {
        self.reactive.reset_movement(&mut self.storage, id);
    }

    pub fn is_moving(&self, id: Entity) -> bool {
        self.reactive.is_moving(&self.storage, id)
    }

    pub fn set_trigger_on(&mut self, id: Entity, event_type: EventType) {
        self.reactive
            .set_trigger_on(&mut self.storage, id, event_type);
    }

    pub fn register_event(&mut self, id: Entity, event_type: EventType) {
        self.reactive
            .register_event(&mut self.storage, id, event_type);
    }

    #[doc(hidden)]
    pub fn handle_event(&mut self, event: &Event) -> Vec<ShapeId> {
        self.reactive.handle_event(
            &mut self.storage,
            &mut self.animation.active_animations,
            event,
        )
    }

    // --- Variant Subsystem Delegation ---

    #[inline]
    pub fn has_variants(&self, id: Entity) -> bool {
        self.variants.has_variants(id)
    }

    #[inline]
    pub fn get_variant_info(&self, id: Entity) -> Option<&VariantInfo> {
        self.variants.get_variant_info(id)
    }

    #[inline]
    pub fn get_variant_info_mut(&mut self, id: Entity) -> Option<&mut VariantInfo> {
        self.variants.get_variant_info_mut(id)
    }

    #[inline]
    pub fn get_variants(&self, id: Entity) -> Option<&[ShapeVariant]> {
        self.variants.get_variants(id)
    }

    #[inline]
    pub fn get_variants_mut(&mut self, id: Entity) -> Option<&mut Vec<ShapeVariant>> {
        self.variants.get_variants_mut(id)
    }

    #[inline]
    pub fn get_variant_state(&self, id: Entity) -> Option<&ShapeVariantState> {
        self.variants.get_variant_state(id)
    }

    #[inline]
    pub fn get_variant_state_mut(&mut self, id: Entity) -> Option<&mut ShapeVariantState> {
        self.variants.get_variant_state_mut(id)
    }

    #[inline]
    pub fn is_interpolating(&self, id: Entity) -> bool {
        self.variants.is_interpolating(id)
    }

    pub fn add_variant(
        &mut self,
        id: Entity,
        transition_time: Option<u64>,
        base_path: Path,
        path: Path,
    ) {
        self.variants.add_variant(
            self.storage.entities.len(),
            id,
            transition_time,
            base_path,
            path,
        );
    }

    pub fn set_variant(&mut self, id: Entity, index: usize) -> Result<(), ShapeError> {
        let should_animate = self
            .variants
            .set_variant(self.storage.entities.len(), id, index)?;
        if should_animate {
            self.animation.active_animations.insert(id);
        }
        Ok(())
    }

    // --- Entity Snapshot & Mutation Delegation ---

    pub fn snapshot_entity(&self, id: Entity) -> Option<EntitySnapshot> {
        snapshot::snapshot_entity(&self.storage, &self.variants, &self.animation, id)
    }

    pub fn spawn_from_snapshot(
        &mut self,
        snapshot: &EntitySnapshot,
        offset: Option<NormVector>,
    ) -> Entity {
        self.version += 1;
        snapshot::spawn_from_snapshot(
            &mut self.storage,
            &mut self.collision,
            &mut self.spatial,
            &mut self.variants,
            &mut self.animation,
            snapshot,
            offset,
        )
    }

    pub fn clone_entity(&mut self, src_id: Entity) -> Option<Entity> {
        let snapshot = self.snapshot_entity(src_id)?;
        Some(self.spawn_from_snapshot(&snapshot, None))
    }

    pub fn clone_entity_with_offset(
        &mut self,
        src_id: Entity,
        offset: NormVector,
    ) -> Option<Entity> {
        let snapshot = self.snapshot_entity(src_id)?;
        Some(self.spawn_from_snapshot(&snapshot, Some(offset)))
    }

    #[allow(clippy::type_complexity)]
    pub fn take_entity(
        &mut self,
        id: Entity,
    ) -> Option<(
        NormVector,
        Transform,
        Option<ActiveTrack>,
        Vec<ShapeVariant>,
        ColliderShape,
    )> {
        self.version += 1;
        snapshot::take_entity(&mut self.storage, &mut self.variants, id)
    }

    pub fn add_with_track(
        &mut self,
        origin: NormVector,
        current_transform: Transform,
        track: Option<ActiveTrack>,
        variants: Vec<ShapeVariant>,
        collider: ColliderShape,
    ) -> Entity {
        self.version += 1;
        snapshot::add_with_track(
            &mut self.storage,
            &mut self.variants,
            &mut self.animation,
            origin,
            current_transform,
            track,
            variants,
            collider,
        )
    }

    pub fn swap(&mut self, id1: Entity, id2: Entity) {
        if id1 == id2 || id1 >= self.storage.entities.len() || id2 >= self.storage.entities.len() {
            return;
        }
        self.storage.swap_slots(id1, id2);
        self.variants.swap(id1, id2);
        self.version += 1;
    }

    pub fn move_after(&mut self, id: Entity, target: Entity) {
        if id == target
            || id >= self.storage.entities.len()
            || target >= self.storage.entities.len()
        {
            return;
        }
        self.version += 1;
        let mut min = id.min(target);
        let max = id.max(target);
        if id > target {
            min += 1;
        }
        for i in min..max {
            self.swap(i, i + 1);
        }
        self.swap(id, target);
    }

    pub fn move_before(&mut self, id: Entity, target: Entity) {
        if id == target
            || id >= self.storage.entities.len()
            || target >= self.storage.entities.len()
        {
            return;
        }
        self.version += 1;
        let mut min = id.min(target);
        let max = id.max(target);
        if id < target {
            min += 1;
        }
        for i in min..max {
            self.swap(i, i - 1);
        }
        self.swap(id, target);
    }

    pub fn remove(&mut self, id: Entity) {
        if id < self.storage.entities.len() {
            let was_alive = self.storage.entities[id].kind != EntityKind::None;
            self.version += 1;
            self.animation.active_animations.remove(&id);
            self.variants.remove(&id);
            self.storage.remove(id);
            if self.storage.entities[id].collider.collidable {
                self.collision.collidable_count = self.collision.collidable_count.saturating_sub(1);
            }
            self.storage.entities[id].collider.collidable = false;
            if was_alive {
                self.storage.free_ids.push(id);
            }
            self.spatial.quadtree_dirty = true;
        }
    }

    pub fn clear(&mut self) {
        self.storage.clear();
        self.variants.clear();
        self.animation.clear();
        self.spatial.clear();
        self.collision.clear();
        self.version += 1;
    }
}
