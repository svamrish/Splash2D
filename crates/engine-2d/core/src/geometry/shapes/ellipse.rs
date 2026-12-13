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
pub struct Ellipse {
    pub radius: NormVector,
}

impl Ellipse {
    pub fn new(radius: NormVector) -> Self {
        Ellipse { radius }
    }
}

impl DimensionTrait for Ellipse {
    fn get_min_xy(&self) -> NormVector {
        NormVector::new(n32::from(0.0), n32::from(0.0))
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.radius.x * 2.0, self.radius.y * 2.0)
    }
}

impl PathTrait for Ellipse {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let rx = self.radius.x;
        let ry = self.radius.y;

        let points = vec![
            PathCommand::Move {
                position: NormVector::new(rx, n32::from(0.0)),
            },
            PathCommand::Arc {
                radius_x: rx,
                radius_y: ry,
                x_axis_rotation: 0.0,
                large_arc_flag: false,
                sweep_flag: true,
                position: NormVector::new(-rx, n32::from(0.0)),
            },
            PathCommand::Arc {
                radius_x: rx,
                radius_y: ry,
                x_axis_rotation: 0.0,
                large_arc_flag: false,
                sweep_flag: true,
                position: NormVector::new(rx, n32::from(0.0)),
            },
        ];

        Rc::new(RefCell::new(Path::new(points, true)))
    }
}

impl TransformTrait for Ellipse {}

impl CollisionTrait for Ellipse {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        if (self.radius.x.value - self.radius.y.value).abs() < f32::EPSILON {
            CollisionBoundary::Circle {
                center: NormVector::new(self.radius.x, self.radius.y),
                radius: self.radius.x,
            }
        } else {
            CollisionBoundary::Ellipse {
                center: NormVector::new(self.radius.x, self.radius.y),
                radius_x: self.radius.x,
                radius_y: self.radius.y,
            }
        }
    }
}
