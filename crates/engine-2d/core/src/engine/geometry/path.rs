use std::cell::RefCell;
use std::rc::Rc;

use crate::engine::geometry::shape_trait::{
    CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
};
use crate::math::{coords::NormVector, norm::n32};

#[derive(Clone, Debug)]
pub enum PathCommand {
    Move {
        position: NormVector,
    },
    Line {
        position: NormVector,
        radius: n32,
    },
    Quadratic {
        control: NormVector,
        position: NormVector,
    },
    Bezier {
        control1: NormVector,
        control2: NormVector,
        position: NormVector,
    },
    Arc {
        radius_x: n32,
        radius_y: n32,
        x_axis_rotation: f32,
        large_arc_flag: bool,
        sweep_flag: bool,
        position: NormVector,
    },
}

impl PathCommand {
    pub fn get_position(&self) -> NormVector {
        match self {
            PathCommand::Move { position, .. } => *position,
            PathCommand::Line { position, .. } => *position,
            PathCommand::Quadratic { position, .. } => *position,
            PathCommand::Bezier { position, .. } => *position,
            PathCommand::Arc { position, .. } => *position,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Path {
    pub points: Vec<PathCommand>,
    pub closed: bool,
}

impl Default for Path {
    fn default() -> Self {
        Self::new(Vec::new(), false)
    }
}

impl Path {
    pub fn new(points: Vec<PathCommand>, closed: bool) -> Self {
        Path { points, closed }
    }

    fn dimension(&self, include_x: bool, include_y: bool) -> Vec<n32> {
        if self.points.is_empty() {
            return vec![n32::default(); 4];
        }

        let mut max_x = n32::from(f32::MIN);
        let mut min_x = n32::from(f32::MAX);
        let mut max_y = n32::from(f32::MIN);
        let mut min_y = n32::from(f32::MAX);

        let mut set_minmax_x = |v: n32| {
            if include_x {
                min_x = min_x.min(v);
                max_x = max_x.max(v);
            }
        };

        let mut set_minmax_y = |v: n32| {
            if include_y {
                min_y = min_y.min(v);
                max_y = max_y.max(v);
            }
        };

        for p in &self.points {
            match p {
                PathCommand::Move { position } => {
                    set_minmax_x(position.x);
                    set_minmax_y(position.y);
                }
                PathCommand::Line { position, .. } => {
                    set_minmax_x(position.x);
                    set_minmax_y(position.y);
                }
                PathCommand::Quadratic { control, position } => {
                    set_minmax_x(control.x);
                    set_minmax_x(position.x);
                    set_minmax_y(control.y);
                    set_minmax_y(position.y);
                }
                PathCommand::Bezier {
                    control1,
                    control2,
                    position,
                } => {
                    set_minmax_x(control1.x);
                    set_minmax_x(control2.x);
                    set_minmax_x(position.x);
                    set_minmax_y(control1.y);
                    set_minmax_y(control2.y);
                    set_minmax_y(position.y);
                }
                PathCommand::Arc {
                    radius_x,
                    radius_y,
                    position,
                    ..
                } => {
                    set_minmax_x(position.x + *radius_x);
                    set_minmax_x(position.x - *radius_x);
                    set_minmax_y(position.y + *radius_y);
                    set_minmax_y(position.y - *radius_y);
                }
            }
        }

        let mut ret = vec![n32::default(); 4];

        ret[0] = min_x;
        ret[1] = max_x;

        ret[2] = min_y;
        ret[3] = max_y;

        ret
    }
}

impl DimensionTrait for Path {
    fn get_min_xy(&self) -> NormVector {
        let dim = self.dimension(true, true);
        NormVector::new(dim[0], dim[2])
    }

    fn get_max_xy(&self) -> NormVector {
        let dim = self.dimension(true, true);
        NormVector::new(dim[1], dim[3])
    }

    fn get_minmax_xy(&self) -> (NormVector, NormVector) {
        let dim = self.dimension(true, true);
        (
            NormVector::new(dim[0], dim[2]),
            NormVector::new(dim[1], dim[3]),
        )
    }
}

impl PathTrait for Path {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        Rc::new(RefCell::new(self.clone()))
    }
}

impl TransformTrait for Path {}

impl CollisionTrait for Path {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        let (min, max) = self.get_minmax_xy();
        CollisionBoundary::Rectangle { min, max }
    }
}
