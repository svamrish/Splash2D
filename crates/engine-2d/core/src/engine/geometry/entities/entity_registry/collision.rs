use super::storage::{Entity, EntityStorage};
use crate::{
    engine::geometry::{
        collider::ColliderShape,
        collision::DEFAULT_COLLIDABLE_SIZE_THRESHOLD,
        shape_primitive::ShapePrimitive,
        shape_trait::{CollisionBoundary, CollisionTrait, DimensionTrait},
    },
    math::coords::NormVector,
};

#[derive(Clone, Debug)]
pub struct CollisionManager {
    pub size_threshold: f32,
    pub collidable_count: usize,
}

impl Default for CollisionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CollisionManager {
    pub fn new() -> Self {
        Self {
            size_threshold: DEFAULT_COLLIDABLE_SIZE_THRESHOLD,
            collidable_count: 0,
        }
    }

    #[inline]
    pub fn is_collidable(&self, storage: &EntityStorage, id: Entity) -> bool {
        storage
            .entities
            .get(id)
            .map(|e| e.collider.collidable)
            .unwrap_or(false)
    }

    #[inline]
    pub fn get_boundary<'a>(
        &self,
        storage: &'a EntityStorage,
        id: Entity,
    ) -> Option<&'a CollisionBoundary> {
        if !self.is_collidable(storage, id) {
            return None;
        }
        storage.entities.get(id).map(|e| &e.collider.boundary)
    }

    pub fn get_world_boundary(
        &self,
        storage: &EntityStorage,
        id: Entity,
    ) -> Option<CollisionBoundary> {
        if !self.is_collidable(storage, id) {
            return None;
        }
        let boundary = self.get_boundary(storage, id)?;
        let pos = storage.get_position(id)?;
        Some(boundary.offset(pos))
    }

    pub fn check_collision(&self, storage: &EntityStorage, a: Entity, b: Entity) -> bool {
        let wb_a = match self.get_world_boundary(storage, a) {
            Some(wb) => wb,
            None => return false,
        };
        let wb_b = match self.get_world_boundary(storage, b) {
            Some(wb) => wb,
            None => return false,
        };
        wb_a.intersects(&wb_b)
    }

    pub fn hit_test_point(&self, storage: &EntityStorage, id: Entity, x: f32, y: f32) -> bool {
        let wb = match self.get_world_boundary(storage, id) {
            Some(wb) => wb,
            None => return false,
        };
        wb.contains_point(NormVector::from_f32(x, y))
    }

    pub fn calculate_collision_boundary(&self, shape: &ShapePrimitive) -> CollisionBoundary {
        let (w, h) = shape.get_wh();
        let max_dim = w.value.max(h.value);
        if self.size_threshold > 0.0 && max_dim > 0.0 && max_dim <= self.size_threshold {
            let (min, max) = shape.get_minmax_xy();
            CollisionBoundary::Rectangle { min, max }
        } else {
            shape.get_collision_boundary()
        }
    }

    pub fn init_collider(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        shape: &ShapePrimitive,
    ) -> (bool, bool) {
        let boundary = self.calculate_collision_boundary(shape);
        self.set_collision_boundary(storage, id, Some(boundary))
    }

    pub fn get_collision_boundary(
        &self,
        storage: &EntityStorage,
        id: Entity,
        shape: &ShapePrimitive,
    ) -> Option<CollisionBoundary> {
        if !self.is_collidable(storage, id) {
            return None;
        }

        if let Some(entity) = storage.entities.get(id) {
            if entity.collider.collidable && entity.collider.base_boundary.is_some() {
                return Some(entity.collider.boundary.clone());
            }
        }

        Some(self.calculate_collision_boundary(shape))
    }

    /// Sets collider. Returns (is_static, collidable_changed).
    pub fn set_collider(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        collider: Option<ColliderShape>,
    ) -> (bool, bool) {
        if id >= storage.entities.len() {
            return (false, false);
        }
        let was_collidable = storage.entities[id].collider.collidable;
        let is_static = storage.is_static(id);
        let mut collidable_changed = false;

        if let Some(mut col) = collider {
            if let (Some(transform), Some(origin)) =
                (storage.get_transform(id), storage.get_origin(id))
            {
                col.update_scale(transform.scale, origin);
            }
            let is_col = col.collidable;
            storage.entities[id].collider = col;
            if !was_collidable && is_col {
                self.collidable_count += 1;
                collidable_changed = true;
            } else if was_collidable && !is_col {
                self.collidable_count = self.collidable_count.saturating_sub(1);
                collidable_changed = true;
            }
        } else {
            if was_collidable {
                self.collidable_count = self.collidable_count.saturating_sub(1);
                collidable_changed = true;
            }
            storage.entities[id].collider.collidable = false;
        }
        (is_static, collidable_changed)
    }

    pub fn set_collision_boundary(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        boundary: Option<CollisionBoundary>,
    ) -> (bool, bool) {
        self.set_collider(
            storage,
            id,
            boundary.map(|b| ColliderShape::with_collidable(b, true)),
        )
    }

    pub fn set_collidable(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        collidable: bool,
    ) -> (bool, bool) {
        if let Some(entity) = storage.entities.get_mut(id) {
            let was = entity.collider.collidable;
            entity.collider.collidable = collidable;
            let mut collidable_changed = false;
            if !was && collidable {
                self.collidable_count += 1;
                collidable_changed = true;
            } else if was && !collidable {
                self.collidable_count = self.collidable_count.saturating_sub(1);
                collidable_changed = true;
            }
            (entity.kind.is_static(), collidable_changed)
        } else {
            (false, false)
        }
    }

    pub fn update_collider_scale(
        &mut self,
        storage: &mut EntityStorage,
        id: Entity,
        scale: NormVector,
    ) {
        if self.is_collidable(storage, id) {
            let origin = storage.get_origin(id).unwrap_or_default();
            if let Some(entity) = storage.entities.get_mut(id) {
                entity.collider.update_scale(scale, origin);
            }
        }
    }

    pub fn set_min_size_threshold(&mut self, threshold: f32) {
        self.size_threshold = threshold;
    }

    pub fn get_min_size_threshold(&self) -> f32 {
        self.size_threshold
    }

    pub fn clear(&mut self) {
        self.collidable_count = 0;
    }
}
