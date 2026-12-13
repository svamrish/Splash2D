use crate::{
    engine::{
        animation::{segment::TransformSegment, transform::Transform, transforms::Transforms},
        geometry::{
            entities::entity_store::ShapeId, entity_registry::StoreSnapshot, quadtree::QuadAABB,
            Entity,
        },
    },
    math::coords::NormVector,
};

/// Spatial coordinates, origin, world position, and entity ID mapping.
pub trait TransformStoreTrait {
    fn get_transforms(&self) -> &Transforms;

    fn get_transforms_mut(&mut self) -> &mut Transforms;

    fn get_transform(&self, index: usize) -> Option<Transform> {
        self.get_transforms().get(index)
    }

    fn get_origin(&self, index: usize) -> Option<NormVector> {
        self.get_transforms().get_origin(index)
    }

    fn get_world_position(&self, index: usize) -> Option<NormVector> {
        self.get_transforms().get_world_position(index)
    }

    fn set_origin(&mut self, index: usize, origin: NormVector) {
        self.get_transforms_mut().set_origin(index, origin);
    }

    fn set_transform(&mut self, index: usize, transform: &Transform) {
        self.get_transforms_mut().set(index, transform);
    }

    fn set_entity_id(&mut self, index: usize, id: ShapeId);
    fn get_entity_id(&self, index: usize) -> Option<ShapeId>;
    fn get_transform_segment(&self, idx: usize) -> Option<TransformSegment>;
}

/// Animation timeline playback controls.
pub trait PlayableTrait {
    fn start(&mut self, _index: usize) {}
    fn stop(&mut self, _index: usize) {}
    fn pause(&mut self, _index: usize) {}
    fn resume(&mut self, _index: usize) {}
    fn set_loop(&mut self, _index: usize, _loop_anim: bool) {}
    fn r#loop(&mut self, _index: usize, _loop_anim: bool) {}
    fn play_once(&mut self, _index: usize) {}
}

/// Frame-time stepping and animation progression.
pub trait SteppableTrait {
    fn step(&mut self, time_ms: u64) -> Vec<ShapeId>;
}

/// Spatial partitioning and spatial query operations.
pub trait SpatialTrait {
    fn add_collidable(&mut self, id: ShapeId, aabb: QuadAABB);
    fn rebuild(&mut self, items: &[(ShapeId, QuadAABB)]);
    fn query_point(&self, point: (f32, f32), results: &mut Vec<ShapeId>);
    fn query_range(&self, range: QuadAABB, results: &mut Vec<ShapeId>);
}

pub trait ManageStoreTrait {
    fn remove(&mut self, store_idx: usize) -> (Option<Entity>, Option<StoreSnapshot>);
}

/// Unified trait combining spatial transform, animation playback, and spatial queries.
pub trait StoreTrait:
    TransformStoreTrait + PlayableTrait + SpatialTrait + ManageStoreTrait
{
}

impl<T: TransformStoreTrait + PlayableTrait + SpatialTrait + ManageStoreTrait + ?Sized> StoreTrait
    for T
{
}
