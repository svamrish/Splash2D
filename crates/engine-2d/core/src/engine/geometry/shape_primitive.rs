use crate::{
    engine::geometry::{
        group::Group,
        path::Path,
        shape_trait::{
            CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
        },
        text::Text,
    },
    geometry::shapes::{
        arc::Arc, ellipse::Ellipse, image::Image, line::Line, rect::Rectangle, sprite::Sprite,
    },
    math::coords::NormVector,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub enum ShapePrimitive {
    Rectangle(Rectangle),
    Ellipse(Ellipse),
    Image(Image),
    Sprite(Sprite),
    Text(Text),
    Line(Line),
    Arc(Arc),
    Path(Path),
    Group(Box<Group>),
}

#[macro_export]
macro_rules! apply_shape_method {
    ($shape:expr, $method:ident $(, $args:expr)*) => {
        match $shape {
            ShapePrimitive::Rectangle(s) => s.$method($($args),*),
            ShapePrimitive::Ellipse(s) => s.$method($($args),*),
            ShapePrimitive::Image(s) => s.$method($($args),*),
            ShapePrimitive::Sprite(s) => s.$method($($args),*),
            ShapePrimitive::Text(s) => s.$method($($args),*),
            ShapePrimitive::Line(s) => s.$method($($args),*),
            ShapePrimitive::Arc(s) => s.$method($($args),*),
            ShapePrimitive::Path(s) => s.$method($($args),*),
            ShapePrimitive::Group(s) => s.$method($($args),*),
        }
    };
}

impl TransformTrait for ShapePrimitive {
    fn tranform(&mut self, time_ms: u64) -> bool {
        crate::apply_shape_method!(self, tranform, time_ms)
    }
}

impl DimensionTrait for ShapePrimitive {
    fn get_min_xy(&self) -> NormVector {
        crate::apply_shape_method!(self, get_min_xy)
    }

    fn get_max_xy(&self) -> NormVector {
        crate::apply_shape_method!(self, get_max_xy)
    }
}

impl PathTrait for ShapePrimitive {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        crate::apply_shape_method!(self, get_path)
    }
}

impl CollisionTrait for ShapePrimitive {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        crate::apply_shape_method!(self, get_collision_boundary)
    }
}
