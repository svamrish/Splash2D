use std::{cell::RefCell, rc::Rc};

use crate::{
    engine::geometry::{
        path::{Path, PathCommand},
        shape_trait::{
            CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
        },
    },
    math::{coords::NormVector, norm::n32},
};

#[derive(Debug, Clone)]
pub struct Rectangle {
    pub width: n32,
    pub height: n32,
    pub radius: n32,
}

impl Rectangle {
    /// Creates a new [`Rect`].
    pub fn new(width: n32, height: n32) -> Self {
        Rectangle {
            width,
            height,
            radius: n32::default(),
        }
    }

    pub fn with_radius(mut self, radius: n32) -> Self {
        self.radius = radius;
        self
    }
}

impl DimensionTrait for Rectangle {
    fn get_min_xy(&self) -> NormVector {
        NormVector::default()
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.width, self.height)
    }
}

impl PathTrait for Rectangle {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let left = n32::default();
        let right = self.width;
        let top = n32::default();
        let bottom = self.height;

        let points = vec![
            PathCommand::Line {
                position: NormVector::new(left, top),
                radius: self.radius,
            },
            PathCommand::Line {
                position: NormVector::new(right, top),
                radius: self.radius,
            },
            PathCommand::Line {
                position: NormVector::new(right, bottom),
                radius: self.radius,
            },
            PathCommand::Line {
                position: NormVector::new(left, bottom),
                radius: self.radius,
            },
        ];

        Rc::new(RefCell::new(Path::new(points, true)))
    }
}

impl TransformTrait for Rectangle {}

impl CollisionTrait for Rectangle {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(self.width, self.height),
        }
    }
}
