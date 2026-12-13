use std::{cell::RefCell, rc::Rc};

use wasm_bindgen::prelude::wasm_bindgen;

use crate::shapes::{
    position::Position2d,
    transformer::bezier_curve::{CubicBezierCurve, QuadraticBezierCurve},
};

#[wasm_bindgen]
pub enum CurveType {
    QuadraticBezier,
    CubicBezier,
    //CatmullRom,
}

pub trait CurveTrait {
    fn get_points(&self) -> Vec<Position2d>;
    fn get_point_on_curve(&self, t: i64) -> Position2d;
    fn get_rotation_on_curve(&self, t: i64) -> f64;
}

pub struct Curve {
    curve_ref: Rc<RefCell<dyn CurveTrait>>,
}

impl Curve {
    pub fn new(curve_type: CurveType, curve_points: Vec<Position2d>) -> Self {
        Curve {
            curve_ref: match curve_type {
                CurveType::CubicBezier => {
                    Rc::new(RefCell::new(CubicBezierCurve::new(curve_points)))
                }
                CurveType::QuadraticBezier => {
                    Rc::new(RefCell::new(QuadraticBezierCurve::new(curve_points)))
                }
            },
        }
    }

    pub fn get_curve_ref(&self) -> Rc<RefCell<dyn CurveTrait>> {
        return self.curve_ref.clone();
    }
}
