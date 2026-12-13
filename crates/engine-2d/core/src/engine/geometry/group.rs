use crate::{
    engine::{
        animation::transform::Transform,
        geometry::{
            collider::ColliderShape,
            path::Path,
            shape_primitive::ShapePrimitive,
            shape_trait::{
                CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
            },
            shape_variant::ShapeVariant,
            transition::ActiveTrack,
            EntityRegistry,
        },
    },
    math::coords::NormVector,
};
use std::{cell::RefCell, rc::Rc};

pub struct Group {
    pub entities: EntityRegistry,
    pub shapes: Vec<Option<Rc<RefCell<ShapePrimitive>>>>,
    min_pos: NormVector,
    max_pos: NormVector,
}

impl Clone for Group {
    fn clone(&self) -> Self {
        let shapes = self
            .shapes
            .iter()
            .map(|opt| {
                opt.as_ref()
                    .map(|s| Rc::new(RefCell::new(s.borrow().clone())))
            })
            .collect();
        Group {
            entities: self.entities.clone(),
            shapes,
            min_pos: self.min_pos,
            max_pos: self.max_pos,
        }
    }
}

impl Group {
    pub fn new() -> Self {
        Group {
            entities: EntityRegistry::default(),
            shapes: Vec::new(),
            min_pos: NormVector::default(),
            max_pos: NormVector::default(),
        }
    }

    pub fn set_collision_boundary(
        &mut self,
        entity_id: usize,
        boundary: Option<CollisionBoundary>,
    ) {
        self.entities.set_collision_boundary(entity_id, boundary);
    }

    pub fn add(
        &mut self,
        entity: Rc<RefCell<ShapePrimitive>>,
        origin: Option<NormVector>,
        transform: Option<Transform>,
        track: Option<ActiveTrack>,
        variants: Vec<ShapeVariant>,
        collider: Option<ColliderShape>,
    ) {
        let (min, max) = entity.borrow().get_minmax_xy();
        let center = entity.borrow().get_center();
        let shape_origin = origin.unwrap_or(center);
        let shape_transform = transform.unwrap_or_default();
        let shape_collider = collider.unwrap_or_default();

        let entity_id = self.entities.add_with_track(
            shape_origin,
            shape_transform,
            track,
            variants,
            shape_collider,
        );

        if entity_id >= self.shapes.len() {
            self.shapes.resize(entity_id + 1, None);
        }
        self.shapes[entity_id] = Some(entity.clone());

        self.min_pos.x = self.min_pos.x.min(min.x);
        self.min_pos.y = self.min_pos.y.min(min.y);
        self.max_pos.x = self.max_pos.x.max(max.x);
        self.max_pos.y = self.max_pos.y.max(max.y);
    }

    pub fn remove(&mut self, entity_id: usize) {
        if let Some(Some(entity)) = self.shapes.get(entity_id) {
            let (min, max) = entity.borrow().get_minmax_xy();
            self.min_pos.x = self.min_pos.x.max(min.x);
            self.min_pos.y = self.min_pos.y.max(min.y);
            self.max_pos.x = self.max_pos.x.min(max.x);
            self.max_pos.y = self.max_pos.y.max(max.y);
        }
        if entity_id < self.shapes.len() {
            self.shapes[entity_id] = None;
        }
        self.entities.remove(entity_id);
    }

    pub fn clear(&mut self) {
        self.entities.clear();
        self.shapes.clear();
        self.min_pos = NormVector::default();
        self.max_pos = NormVector::default();
    }

    pub fn take_entities(&mut self) -> (EntityRegistry, Vec<Option<Rc<RefCell<ShapePrimitive>>>>) {
        self.min_pos = NormVector::default();
        self.max_pos = NormVector::default();
        let shapes = std::mem::take(&mut self.shapes);
        let entities = std::mem::take(&mut self.entities);
        (entities, shapes)
    }
}

impl Default for Group {
    fn default() -> Self {
        Self::new()
    }
}

impl DimensionTrait for Group {
    fn get_min_xy(&self) -> NormVector {
        self.min_pos
    }

    fn get_max_xy(&self) -> NormVector {
        self.max_pos
    }
}

impl PathTrait for Group {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        Rc::new(RefCell::new(Path::default()))
    }
}

impl TransformTrait for Group {
    fn tranform(&mut self, time_ms: u64) -> bool {
        let mut has_changes = !self.entities.render_transition(time_ms).is_empty();
        for shape in self.shapes.iter().flatten() {
            if shape.borrow_mut().tranform(time_ms) {
                has_changes = true;
            }
        }
        has_changes
    }
}

impl CollisionTrait for Group {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        CollisionBoundary::Rectangle {
            min: self.min_pos,
            max: self.max_pos,
        }
    }
}
