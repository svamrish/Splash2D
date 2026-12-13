use std::{cell::RefCell, rc::Rc};

use crate::{
    engine::geometry::{
        path::{Path, PathCommand},
        shape_trait::PathTrait,
        text::Text,
    },
    math::{coords::NormVector, norm::n32},
};

impl PathTrait for Text {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let left = n32::default();
        let right = self.width.get();
        let top = n32::default();
        let bottom = self.height.get();

        let points = vec![
            PathCommand::Line {
                position: NormVector::new(left, top),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(right, top),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(right, bottom),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(left, bottom),
                radius: n32::default(),
            },
        ];

        Rc::new(RefCell::new(Path::new(points, true)))
    }
}
