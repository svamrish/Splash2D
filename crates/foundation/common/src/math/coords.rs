use std::ops;

use serde::{Deserialize, Serialize};

use crate::animation::lerp::Lerp;
use crate::math::norm::n32;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vector {
    pub x: f32,
    pub y: f32,
}

impl Vector {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl Lerp for Vector {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        Vector {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }
}

impl ops::Add for Vector {
    type Output = Vector;

    fn add(self, other: Vector) -> Vector {
        Vector {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}

impl ops::Div<f32> for Vector {
    type Output = Vector;

    fn div(self, rhs: f32) -> Vector {
        Vector {
            x: self.x / rhs,
            y: self.y / rhs,
        }
    }
}

impl ops::Sub for Vector {
    type Output = Vector;

    fn sub(self, other: Vector) -> Vector {
        Vector {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct NormVector {
    pub x: n32,
    pub y: n32,
}

impl NormVector {
    pub fn new(x: n32, y: n32) -> Self {
        Self { x, y }
    }

    pub fn from_f32(x: f32, y: f32) -> Self {
        Self {
            x: n32::from(x),
            y: n32::from(y),
        }
    }

    pub fn to_float_array(&self) -> [f32; 2] {
        [self.x.value, self.y.value]
    }

    pub fn length(&self) -> f32 {
        (self.x * self.x + self.y * self.y).value.sqrt()
    }
}

impl Lerp for NormVector {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        NormVector {
            x: self.x.lerp(&other.x, t),
            y: self.y.lerp(&other.y, t),
        }
    }
}

impl From<(f32, f32)> for NormVector {
    fn from((x, y): (f32, f32)) -> Self {
        Self {
            x: n32::from(x),
            y: n32::from(y),
        }
    }
}

impl From<[f32; 2]> for NormVector {
    fn from([x, y]: [f32; 2]) -> Self {
        Self {
            x: n32::from(x),
            y: n32::from(y),
        }
    }
}

impl From<(n32, n32)> for NormVector {
    fn from((x, y): (n32, n32)) -> Self {
        Self { x, y }
    }
}

impl From<NormVector> for (f32, f32) {
    fn from(v: NormVector) -> Self {
        (v.x.value, v.y.value)
    }
}

impl ops::Add for NormVector {
    type Output = NormVector;

    fn add(self, other: NormVector) -> NormVector {
        NormVector {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}

impl ops::Add<(f32, f32)> for NormVector {
    type Output = NormVector;

    fn add(self, other: (f32, f32)) -> NormVector {
        NormVector {
            x: self.x + n32::from(other.0),
            y: self.y + n32::from(other.1),
        }
    }
}

impl ops::Sub for NormVector {
    type Output = NormVector;

    fn sub(self, other: NormVector) -> NormVector {
        NormVector {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
}

impl ops::Mul<f32> for NormVector {
    type Output = NormVector;

    fn mul(self, scalar: f32) -> NormVector {
        NormVector {
            x: self.x * n32::from(scalar),
            y: self.y * n32::from(scalar),
        }
    }
}

impl ops::Div<n32> for NormVector {
    type Output = NormVector;

    fn div(self, rhs: n32) -> NormVector {
        NormVector {
            x: self.x / rhs,
            y: self.y / rhs,
        }
    }
}

impl ops::Div<f32> for NormVector {
    type Output = NormVector;

    fn div(self, rhs: f32) -> NormVector {
        NormVector {
            x: self.x / n32::from(rhs),
            y: self.y / n32::from(rhs),
        }
    }
}

impl NormVector {
    pub fn interpolate(&self, target: &NormVector, progress: f32) -> NormVector {
        NormVector {
            x: n32::from(self.x.value + (target.x.value - self.x.value) * progress),
            y: n32::from(self.y.value + (target.y.value - self.y.value) * progress),
        }
    }

    pub fn squared_distance(&self, other: &NormVector) -> f32 {
        let dx = self.x.value - other.x.value;
        let dy = self.y.value - other.y.value;
        dx * dx + dy * dy
    }
}

pub trait Scalable {
    fn scale(&self, extent: &Extent) -> Vector;
}

impl Scalable for NormVector {
    fn scale(&self, extent: &Extent) -> Vector {
        Vector {
            x: self.x.scale(extent.width),
            y: self.y.scale(extent.height),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Extent {
    pub width: f32,
    pub height: f32,
}

impl Extent {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NormExtent {
    pub width: n32,
    pub height: n32,
}

impl NormExtent {
    pub fn new(width: n32, height: n32) -> Self {
        Self { width, height }
    }
}

pub type NormPosition = NormVector;
