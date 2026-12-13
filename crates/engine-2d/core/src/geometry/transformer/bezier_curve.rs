use wasm_bindgen::prelude::wasm_bindgen;

use crate::shapes::{position::Position2d, shape_trait::Drawable, transformer::curve::CurveTrait};

#[wasm_bindgen]
pub struct QuadraticBezierCurve {
    pub start: Position2d,
    pub control: Position2d,
    pub end: Position2d,
}

impl QuadraticBezierCurve {
    pub fn new(points: Vec<Position2d>) -> Self {
        QuadraticBezierCurve {
            start: points[0].clone(),
            control: points[1].clone(),
            end: points[2].clone(),
        }
    }
}

impl CurveTrait for QuadraticBezierCurve {
    fn get_points(&self) -> Vec<Position2d> {
        vec![self.start.clone(), self.control.clone(), self.end.clone()]
    }

    fn get_point_on_curve(&self, t: f64) -> Position2d {
        let u = 1.0 - t;
        Position2d {
            x: u * u * self.start.x + 2.0 * u * t * self.control.x + t * t * self.end.x,
            y: u * u * self.start.y + 2.0 * u * t * self.control.y + t * t * self.end.y,
        }
    }

    fn get_rotation_on_curve(&self, t: f64) -> f64 {
        let point1 = self.get_point_on_curve(t);
        let point2 = self.get_point_on_curve((t + 0.01).min(1.0));
        (point2.y - point1.y).atan2(point2.x - point1.x)
    }
}

impl Drawable for QuadraticBezierCurve {
    fn get_width(&self) -> f64 {
        self.end.x.max(self.control.x).max(self.start.x) - self.start.x
    }

    fn get_height(&self) -> f64 {
        self.end.y.max(self.control.y).max(self.start.y) - self.start.y
    }

    fn get_position(&self) -> Position2d {
        self.start.clone()
    }
}

#[wasm_bindgen]
pub struct CubicBezierCurve {
    pub start: Position2d,
    pub control1: Position2d,
    pub control2: Position2d,
    pub end: Position2d,
}

impl CubicBezierCurve {
    pub fn new(points: Vec<Position2d>) -> Self {
        CubicBezierCurve {
            start: points[0].clone(),
            control1: points[1].clone(),
            control2: points[2].clone(),
            end: points[3].clone(),
        }
    }
}

impl CurveTrait for CubicBezierCurve {
    fn get_points(&self) -> Vec<Position2d> {
        vec![
            self.start.clone(),
            self.control1.clone(),
            self.control2.clone(),
            self.end.clone(),
        ]
    }

    fn get_point_on_curve(&self, t: f64) -> Position2d {
        let u = 1.0 - t;
        Position2d {
            x: u * u * u * self.start.x
                + 3.0 * u * u * t * self.control1.x
                + 3.0 * u * t * t * self.control2.x
                + t * t * t * self.end.x,
            y: u * u * u * self.start.y
                + 3.0 * u * u * t * self.control1.y
                + 3.0 * u * t * t * self.control2.y
                + t * t * t * self.end.y,
        }
    }

    fn get_rotation_on_curve(&self, t: f64) -> f64 {
        let point1 = self.get_point_on_curve(t);
        let point2 = self.get_point_on_curve((t + 0.01).min(1.0));
        (point2.y - point1.y).atan2(point2.x - point1.x)
    }
}

impl Drawable for CubicBezierCurve {
    fn get_width(&self) -> f64 {
        self.end
            .x
            .max(self.control1.x)
            .max(self.control2.x)
            .max(self.start.x)
            - self.start.x
    }

    fn get_height(&self) -> f64 {
        self.end
            .y
            .max(self.control1.y)
            .max(self.control2.y)
            .max(self.start.y)
            - self.start.y
    }

    fn get_position(&self) -> Position2d {
        self.start.clone()
    }
}
