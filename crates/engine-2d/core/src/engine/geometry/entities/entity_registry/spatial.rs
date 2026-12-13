use super::{
    collision::CollisionManager,
    storage::{Entity, EntityStorage, ShapeId},
};
use crate::engine::geometry::entities::traits::SpatialTrait;
pub use crate::engine::geometry::quadtree::{QuadAABB, QuadTree};

#[derive(Clone, Debug)]
pub struct SpatialIndexManager {
    pub static_quadtree_initialized: bool,
    pub quadtree_dirty: bool,
}

impl Default for SpatialIndexManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialIndexManager {
    pub fn new() -> Self {
        Self {
            static_quadtree_initialized: false,
            quadtree_dirty: true,
        }
    }

    pub fn get_entity_aabb(
        &self,
        storage: &EntityStorage,
        collision: &CollisionManager,
        id: Entity,
    ) -> Option<QuadAABB> {
        if !collision.is_collidable(storage, id) {
            return None;
        }

        let boundary = collision.get_boundary(storage, id)?;
        let pos = storage.get_position(id)?;
        let world_boundary = boundary.offset(pos);
        let (min_point, max_point) = world_boundary.get_bounding_box();

        Some((
            min_point.x.value,
            min_point.y.value,
            max_point.x.value,
            max_point.y.value,
        ))
    }

    pub fn rebuild_static_quadtree(
        &mut self,
        storage: &mut EntityStorage,
        collision: &CollisionManager,
    ) {
        if collision.collidable_count == 0 {
            self.static_quadtree_initialized = true;
            return;
        }
        let mut collidable_shapes = Vec::new();
        for &id in &storage.entity_store.entity_ids {
            if let Some(aabb) = self.get_entity_aabb(storage, collision, id) {
                collidable_shapes.push((id, aabb));
            }
        }
        storage.entity_store.rebuild(&collidable_shapes);
        self.static_quadtree_initialized = true;
    }

    pub fn rebuild_active_quadtree(
        &mut self,
        storage: &mut EntityStorage,
        collision: &CollisionManager,
    ) {
        if collision.collidable_count == 0 {
            return;
        }
        let mut collidable_shapes = Vec::new();
        for &id in &storage.active_entity_store.base.entity_ids {
            if let Some(aabb) = self.get_entity_aabb(storage, collision, id) {
                collidable_shapes.push((id, aabb));
            }
        }
        storage.active_entity_store.rebuild(&collidable_shapes);
    }

    pub fn rebuild_reactive_quadtree(
        &mut self,
        storage: &mut EntityStorage,
        collision: &CollisionManager,
    ) {
        if collision.collidable_count == 0 {
            return;
        }
        let mut collidable_shapes = Vec::new();
        for &id in &storage.reactive_entity_store.base.base.entity_ids {
            if let Some(aabb) = self.get_entity_aabb(storage, collision, id) {
                collidable_shapes.push((id, aabb));
            }
        }
        storage.reactive_entity_store.rebuild(&collidable_shapes);
    }

    pub fn init_quadtrees(&mut self, storage: &mut EntityStorage, collision: &CollisionManager) {
        self.rebuild_static_quadtree(storage, collision);
        self.rebuild_active_quadtree(storage, collision);
        self.rebuild_reactive_quadtree(storage, collision);
    }

    pub fn rebuild_quadtree(&mut self, storage: &mut EntityStorage, collision: &CollisionManager) {
        if !self.static_quadtree_initialized {
            self.rebuild_static_quadtree(storage, collision);
        }
        self.rebuild_active_quadtree(storage, collision);
        self.rebuild_reactive_quadtree(storage, collision);
    }

    pub fn query_point(
        &self,
        storage: &EntityStorage,
        point: (f32, f32),
        results: &mut Vec<ShapeId>,
    ) {
        for store in storage.spatial_stores() {
            store.query_point(point, results);
        }
    }

    pub fn query_range(
        &self,
        storage: &EntityStorage,
        range: QuadAABB,
        results: &mut Vec<ShapeId>,
    ) {
        for store in storage.spatial_stores() {
            store.query_range(range, results);
        }
    }

    pub fn clear(&mut self) {
        self.static_quadtree_initialized = false;
        self.quadtree_dirty = true;
    }
}
