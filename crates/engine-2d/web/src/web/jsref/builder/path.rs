use std::{cell::RefCell, rc::Rc};

use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::{canvas::create_shape, shape_ref::ShapeRef};
use splash2d_core::engine::geometry::path::{Path, PathCommand};
use splash2d_core::sys::runtime::with_viewport;
use splash2d_core::sys::viewport::ViewportId;

#[wasm_bindgen]
pub struct PathBuilder {
    viewport_id: ViewportId,
    points: Vec<PathCommand>,
    closed: bool,
    stroke_width: Option<f32>,
    stroke_color: Option<String>,
    fill_color: Option<String>,
}

#[wasm_bindgen]
impl PathBuilder {
    pub(crate) fn new(viewport_id: ViewportId) -> PathBuilder {
        PathBuilder {
            viewport_id,
            points: Vec::new(),
            closed: false,
            stroke_width: None,
            stroke_color: None,
            fill_color: None,
        }
    }

    #[wasm_bindgen]
    pub fn stroke_width(mut self, width: f32) -> PathBuilder {
        self.stroke_width = Some(width);
        self
    }

    #[wasm_bindgen]
    pub fn stroke_color(mut self, color: String) -> PathBuilder {
        self.stroke_color = Some(color);
        self
    }

    #[wasm_bindgen]
    pub fn fill_color(mut self, color: String) -> PathBuilder {
        self.fill_color = Some(color);
        self
    }

    #[wasm_bindgen]
    pub fn add_point(mut self, x: f32, y: f32, radius: f32) -> PathBuilder {
        let viewport_id = self.viewport_id;
        with_viewport(&viewport_id, |viewport| {
            self.points.push(PathCommand::Line {
                position: viewport.normalize(x, y),
                radius: viewport.normalize_min(radius),
            });
        });
        self
    }

    #[wasm_bindgen]
    pub fn move_to(mut self, x: f32, y: f32) -> PathBuilder {
        let viewport_id = self.viewport_id;
        with_viewport(&viewport_id, |viewport| {
            self.points.push(PathCommand::Move {
                position: viewport.normalize(x, y),
            });
        });
        self
    }

    #[wasm_bindgen]
    #[allow(clippy::too_many_arguments)]
    pub fn arc(
        mut self,
        x: f32,
        y: f32,
        radius_x: f32,
        radius_y: f32,
        rotation: f32,
        _start_angle: f32,
        _end_angle: f32,
    ) -> PathBuilder {
        let viewport_id = self.viewport_id;
        with_viewport(&viewport_id, |viewport| {
            let radius = viewport.normalize_extent(radius_x, radius_y);
            self.points.push(PathCommand::Arc {
                radius_x: radius.width,
                radius_y: radius.height,
                x_axis_rotation: rotation,
                large_arc_flag: false,
                sweep_flag: true,
                position: viewport.normalize(x, y),
            });
        });
        self
    }

    #[wasm_bindgen]
    pub fn line_to(mut self, x: f32, y: f32) -> PathBuilder {
        let viewport_id = self.viewport_id;
        with_viewport(&viewport_id, |viewport| {
            self.points.push(PathCommand::Line {
                position: viewport.normalize(x, y),
                radius: splash2d_core::math::norm::n32::from(0.0),
            });
        });
        self
    }

    #[wasm_bindgen]
    pub fn quadratic_curve_to(mut self, cp_x: f32, cp_y: f32, x: f32, y: f32) -> PathBuilder {
        let viewport_id = self.viewport_id;
        with_viewport(&viewport_id, |viewport| {
            self.points.push(PathCommand::Quadratic {
                control: viewport.normalize(cp_x, cp_y),
                position: viewport.normalize(x, y),
            });
        });
        self
    }

    #[wasm_bindgen]
    pub fn cubic_curve_to(
        mut self,
        cp1_x: f32,
        cp1_y: f32,
        cp2_x: f32,
        cp2_y: f32,
        x: f32,
        y: f32,
    ) -> PathBuilder {
        let viewport_id = self.viewport_id;
        with_viewport(&viewport_id, |viewport| {
            self.points.push(PathCommand::Bezier {
                control1: viewport.normalize(cp1_x, cp1_y),
                control2: viewport.normalize(cp2_x, cp2_y),
                position: viewport.normalize(x, y),
            });
        });
        self
    }

    #[wasm_bindgen]
    pub fn bezier_curve_to(
        self,
        cp1_x: f32,
        cp1_y: f32,
        cp2_x: f32,
        cp2_y: f32,
        x: f32,
        y: f32,
    ) -> PathBuilder {
        self.cubic_curve_to(cp1_x, cp1_y, cp2_x, cp2_y, x, y)
    }

    #[wasm_bindgen]
    pub fn close(mut self) -> PathBuilder {
        self.closed = true;
        self
    }

    #[wasm_bindgen]
    pub fn build(&self) -> ShapeRef {
        let position =
            with_viewport(&self.viewport_id, |viewport| viewport.normalize(0.0, 0.0)).unwrap();

        let path = Path::new(self.points.clone(), self.closed);

        use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
        let shape_ref = create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Path(path))),
        );

        // Apply styles to the first transition (time 0)
        let mut _transition = shape_ref.create_transition(0.0, "linear".to_string());
        if let Some(width) = self.stroke_width {
            _transition = _transition.stroke_width(width);
        }
        if let Some(stroke_color) = &self.stroke_color {
            _transition = _transition.stroke(stroke_color.clone());
        }
        if let Some(fill_color) = &self.fill_color {
            _transition = _transition.color(fill_color.clone());
        } else if !self.closed {
            _transition = _transition.color("#00000000".to_string());
        }

        shape_ref
    }
}
