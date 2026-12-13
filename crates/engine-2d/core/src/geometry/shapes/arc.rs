use std::{cell::RefCell, rc::Rc};

use crate::engine::geometry::shape_trait::{CollisionBoundary, CollisionTrait, TransformTrait};
use crate::math::coords::Extent;
use crate::math::{coords::NormVector, norm::n32};
use crate::{
    engine::geometry::{
        path::{Path, PathCommand},
        shape_trait::{DimensionTrait, PathTrait},
    },
    gfx::tessellation::get_path_segment_count,
};

#[derive(Debug, Clone)]
pub struct Arc {
    pub radius: n32,
    pub start_angle: f32,
    pub end_angle: f32,
}

impl Arc {
    /// Creates a new [`Arc`].
    pub fn new(radius: n32, start_angle: f32, end_angle: f32) -> Self {
        Arc {
            radius,
            start_angle,
            end_angle,
        }
    }
}

impl DimensionTrait for Arc {
    fn get_min_xy(&self) -> NormVector {
        NormVector::new(n32::from(0.0), n32::from(0.0))
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.radius * 2.0, self.radius * 2.0)
    }
}

impl PathTrait for Arc {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let mut nodes = Vec::new();

        let segments = get_path_segment_count(
            self.radius,
            self.start_angle,
            self.end_angle,
            2,
            &Extent::new(600.0, 600.0),
        ) as usize;

        let start = self.start_angle;
        let end = self.end_angle;
        let delta = end - start;

        let step = delta / segments as f32;

        let center = PathCommand::Line {
            position: NormVector::default(),
            radius: n32::default(),
        };
        let x = self.radius;
        let y = self.radius;

        for i in 0..segments {
            let angle1 = start + step * i as f32;
            let angle2 = start + step * (i + 1) as f32;

            let v1 = PathCommand::Line {
                position: NormVector::new(x * angle1.cos(), y * angle1.sin()),
                radius: n32::default(),
            };
            let v2 = PathCommand::Line {
                position: NormVector::new(x * angle2.cos(), y * angle2.sin()),
                radius: n32::default(),
            };

            nodes.push(center.clone());
            nodes.push(v1);
            nodes.push(v2);
        }

        Rc::new(RefCell::new(Path::new(nodes, false)))
    }
}

impl TransformTrait for Arc {}

impl CollisionTrait for Arc {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        CollisionBoundary::Circle {
            center: NormVector::new(self.radius, self.radius),
            radius: self.radius,
        }
    }
}
