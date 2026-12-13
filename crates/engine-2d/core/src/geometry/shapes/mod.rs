pub mod arc;
pub mod ellipse;
pub mod image;
pub mod line;
pub mod rect;
pub mod sprite;
pub mod text;

// use crate::engine::geometry::group::Group;
// use crate::engine::geometry::path::Path;
// use crate::engine::geometry::shape_trait::{DimensionTrait, PathTrait, Shape, ShapeTrait};
// use crate::engine::geometry::text::Text;
// use crate::geometry::shapes::arc::Arc;
// use crate::geometry::shapes::ellipse::Ellipse;
// use crate::geometry::shapes::image::Image;
// use crate::geometry::shapes::line::Line;
// use crate::geometry::shapes::rect::Rectangle;
// use crate::geometry::shapes::sprite::Sprite;

// pub enum Shapes {
//     Arc(Shape<Arc>),
//     Ellipse(Shape<Ellipse>),
//     Group(Shape<Group>),
//     Image(Shape<Image>),
//     Line(Shape<Line>),
//     Path(Shape<Path>),
//     Rectangle(Shape<Rectangle>),
//     Sprite(Shape<Sprite>),
//     Text(Shape<Text>),
//     Any(Shape<dyn ShapeTrait>),
// }

// use crate::math::coords::NormVector;
// use std::any::{Any, TypeId};
// use std::cell::RefCell;
// use std::rc::Rc;

// pub fn get_all_shapes() -> Vec<TypeId> {
//     vec![
//         TypeId::of::<Arc>(),
//         TypeId::of::<Ellipse>(),
//         TypeId::of::<Group>(),
//         TypeId::of::<Image>(),
//         TypeId::of::<Line>(),
//         TypeId::of::<Path>(),
//         TypeId::of::<Rectangle>(),
//         TypeId::of::<Sprite>(),
//         TypeId::of::<Text>(),
//     ]
// }

// impl DimensionTrait for Shapes {
//     fn get_min_xy(&self) -> NormVector {
//         let shape = Shapes::Any(self);
//         match self {
//             Shapes::Arc(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Ellipse(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Group(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Image(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Line(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Path(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Rectangle(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Sprite(s) => s.shape_ref.borrow().get_min_xy(),
//             Shapes::Text(s) => s.shape_ref.borrow().get_min_xy(),
//         }
//     }

//     fn get_max_xy(&self) -> NormVector {
//         let shape = Shapes::Any(self);
//         match self {
//             Shapes::Ellipse(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Group(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Image(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Line(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Path(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Rectangle(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Sprite(s) => s.shape_ref.borrow().get_max_xy(),
//             Shapes::Text(s) => s.shape_ref.borrow().get_max_xy(),
//         }
//     }
// }

// impl PathTrait for Shapes {
//     fn get_path(&self) -> Rc<RefCell<Path>> {
//         match self {
//             Shapes::Arc(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Ellipse(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Group(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Image(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Line(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Path(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Rectangle(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Sprite(s) => s.shape_ref.borrow().get_path(),
//             Shapes::Text(s) => s.shape_ref.borrow().get_path(),
//         }
//     }
// }
