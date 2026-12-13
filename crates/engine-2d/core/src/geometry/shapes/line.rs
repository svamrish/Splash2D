use std::cell::RefCell;
use std::rc::Rc;

use crate::engine::geometry::path::{Path, PathCommand};
use crate::engine::geometry::shape_trait::{
    CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
};
use crate::math::coords::NormVector;
use crate::math::norm::n32;

#[derive(Debug, Clone)]
pub struct Line {
    pub start: NormVector,
    pub end: NormVector,
}

impl Line {
    pub fn new(start: NormVector, end: NormVector) -> Self {
        Line { start, end }
    }
}

impl DimensionTrait for Line {
    fn get_min_xy(&self) -> NormVector {
        NormVector::new(self.start.x.min(self.end.x), self.start.y.min(self.end.y))
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.start.x.max(self.end.x), self.start.y.max(self.end.y))
    }
}

impl PathTrait for Line {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let mid_x = (self.start.x + self.end.x) / 2.0;
        let mid_y = (self.start.y + self.end.y) / 2.0;

        let points = vec![
            PathCommand::Line {
                position: NormVector::new(self.start.x - mid_x, self.start.y - mid_y),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(self.end.x - mid_x, self.end.y - mid_y),
                radius: n32::default(),
            },
        ];
        Rc::new(RefCell::new(Path::new(points, false)))
    }
}

impl TransformTrait for Line {}

impl CollisionTrait for Line {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        CollisionBoundary::Line {
            start: self.start,
            end: self.end,
        }
    }
}
