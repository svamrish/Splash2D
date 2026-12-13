use splash_common::Easing;

pub use super::entity_registry::{
    Entity, EntityKind, EntityRegistry, ShapeDescriptor, ShapeError, ShapeId,
};

use crate::{
    engine::{
        animation::{segment::TransformSegment, transform::Transform, transforms::Transforms},
        geometry::{
            entity_registry::StoreSnapshot,
            quadtree::{QuadAABB, QuadTree},
            traits::ManageStoreTrait,
        },
    },
    math::coords::NormVector,
};

#[derive(Clone, Debug, Default)]
pub struct EntityStore {
    pub transforms: Transforms,
    pub entity_ids: Vec<Entity>,
    pub quadtree: QuadTree,
}

impl EntityStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            transforms: Transforms::with_capacity(capacity),
            entity_ids: Vec::with_capacity(capacity),
            quadtree: QuadTree::default(),
        }
    }

    pub fn len(&self) -> usize {
        self.transforms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.transforms.is_empty()
    }

    pub fn add(&mut self, entity: ShapeId, origin: NormVector, transform: Transform) -> usize {
        let index = self.transforms.len();
        self.transforms.push(origin, &transform);
        self.entity_ids.push(entity);
        index
    }

    pub fn remove(&mut self, index: usize) -> (Option<ShapeId>, NormVector, Transform) {
        let (origin, transform) = self.transforms.swap_remove(index);
        self.entity_ids.swap_remove(index);
        let moved_entity = if index < self.entity_ids.len() {
            Some(self.entity_ids[index])
        } else {
            None
        };
        (moved_entity, origin, transform)
    }

    pub fn swap_remove(&mut self, index: usize) -> Option<ShapeId> {
        self.remove(index).0
    }

    pub fn update<F: FnOnce(&mut Transform)>(&mut self, index: usize, update: F) {
        if let Some(mut t) = self.transforms.get(index) {
            update(&mut t);
            self.transforms.set(index, &t);
        }
    }

    pub fn clear(&mut self) {
        self.transforms.clear();
        self.entity_ids.clear();
        self.quadtree.clear();
    }

    pub fn reserve(&mut self, additional: usize) {
        self.transforms.reserve(additional);
        self.entity_ids.reserve(additional);
    }
}

use super::traits::{PlayableTrait, SpatialTrait, TransformStoreTrait};

impl TransformStoreTrait for EntityStore {
    fn set_entity_id(&mut self, index: usize, id: ShapeId) {
        if index < self.entity_ids.len() {
            self.entity_ids[index] = id;
        }
    }

    fn get_entity_id(&self, index: usize) -> Option<ShapeId> {
        self.entity_ids.get(index).copied()
    }

    fn get_transforms(&self) -> &Transforms {
        &self.transforms
    }

    fn get_transforms_mut(&mut self) -> &mut Transforms {
        &mut self.transforms
    }

    fn get_transform_segment(&self, idx: usize) -> Option<TransformSegment> {
        let origin = self.get_origin(idx).unwrap_or_default();
        let t = self.get_transform(idx).unwrap_or_default();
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

impl PlayableTrait for EntityStore {}

impl SpatialTrait for EntityStore {
    fn add_collidable(&mut self, id: ShapeId, aabb: QuadAABB) {
        self.quadtree.insert(id, aabb);
    }

    fn rebuild(&mut self, items: &[(ShapeId, QuadAABB)]) {
        self.quadtree.rebuild(items);
    }

    fn query_point(&self, point: (f32, f32), results: &mut Vec<ShapeId>) {
        self.quadtree.query_point(point, results);
    }

    fn query_range(&self, range: QuadAABB, results: &mut Vec<ShapeId>) {
        self.quadtree.query_range(range, results);
    }
}

impl ManageStoreTrait for EntityStore {
    fn remove(&mut self, store_idx: usize) -> (Option<Entity>, Option<StoreSnapshot>) {
        let (moved_entity, origin, transform) = self.remove(store_idx);
        (
            moved_entity,
            Some(StoreSnapshot {
                origin,
                transform,
                track: None,
                reactive_track: None,
            }),
        )
    }
}
