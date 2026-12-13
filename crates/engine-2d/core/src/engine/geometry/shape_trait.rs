use crate::{
    engine::geometry::path::Path,
    math::{coords::NormVector, norm::n32},
};

use std::{any::Any, cell::RefCell, rc::Rc};

pub trait TransformTrait {
    fn tranform(&mut self, _time_ms: u64) -> bool {
        false
    }
}

pub trait DimensionTrait {
    fn get_min_xy(&self) -> NormVector;
    fn get_max_xy(&self) -> NormVector;

    fn get_minmax_xy(&self) -> (NormVector, NormVector) {
        (self.get_min_xy(), self.get_max_xy())
    }

    fn get_wh(&self) -> (n32, n32) {
        let (min_pos, max_pos) = self.get_minmax_xy();
        (max_pos.x - min_pos.x, max_pos.y - min_pos.y)
    }

    fn get_center(&self) -> NormVector {
        let (width, height) = self.get_wh();
        let min_pos = self.get_min_xy();
        NormVector::new(min_pos.x + width / 2.0, min_pos.y + height / 2.0)
    }
}

pub use crate::engine::geometry::collision::{CollisionBoundary, CollisionTrait};

pub trait PathTrait {
    fn get_path(&self) -> Rc<RefCell<Path>>;
}

pub trait ShapeTrait: DimensionTrait + PathTrait + TransformTrait + CollisionTrait {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: DimensionTrait + PathTrait + TransformTrait + CollisionTrait + 'static> ShapeTrait for T {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct Shape<T: ?Sized> {
    pub shape_ref: Rc<RefCell<T>>,
}

impl<T: ?Sized> Clone for Shape<T> {
    fn clone(&self) -> Self {
        Shape {
            shape_ref: self.shape_ref.clone(),
        }
    }
}
