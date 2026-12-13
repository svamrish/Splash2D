use std::ops;

use serde::{Deserialize, Serialize};

use crate::animation::lerp::Lerp;
use crate::math::coords::Extent;

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
pub struct N32 {
    pub value: f32,
}

#[allow(non_camel_case_types)]
pub type n32 = N32;

impl N32 {
    /// Creates a new Normalized value [`N32`].
    pub fn new(value: f32, length: f32) -> Self {
        Self {
            value: if length == 0.0 { 0.0 } else { value / length },
        }
    }

    pub fn hypot(&self, other: n32) -> n32 {
        n32 {
            value: self.value.hypot(other.value),
        }
    }

    pub fn max(&self, other: n32) -> n32 {
        n32 {
            value: self.value.max(other.value),
        }
    }

    pub fn min(&self, other: n32) -> n32 {
        n32 {
            value: self.value.min(other.value),
        }
    }

    pub fn scale(&self, length: f32) -> f32 {
        self.value * length
    }

    pub fn scale_min(&self, extent: &Extent) -> f32 {
        self.value * extent.width.min(extent.height)
    }

    pub fn scale_max(&self, extent: &Extent) -> f32 {
        self.value * extent.width.max(extent.height)
    }
}

impl Lerp for N32 {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        N32 {
            value: self.value + (other.value - self.value) * t,
        }
    }
}

impl ops::Mul<n32> for n32 {
    type Output = n32;

    /// Multiplies two [`N32`] values.
    fn mul(self, other: n32) -> n32 {
        n32 {
            value: self.value * other.value,
        }
    }
}

impl ops::Mul<f32> for n32 {
    type Output = n32;

    /// Multiplies a [`N32`] value by a scalar.
    fn mul(self, other: f32) -> n32 {
        n32 {
            value: self.value * other,
        }
    }
}

impl ops::Mul<n32> for f32 {
    type Output = n32;

    /// Multiplies a [`N32`] value by a scalar.
    fn mul(self, other: n32) -> n32 {
        n32 {
            value: self * other.value,
        }
    }
}

impl ops::Div<n32> for n32 {
    type Output = n32;

    /// Divides two [`N32`] values.
    fn div(self, other: n32) -> n32 {
        n32 {
            value: self.value / other.value,
        }
    }
}

impl ops::Div<f32> for n32 {
    type Output = n32;

    /// Divides a [`N32`] value by a scalar.
    fn div(self, other: f32) -> n32 {
        n32 {
            value: self.value / other,
        }
    }
}

impl ops::Sub<n32> for n32 {
    type Output = n32;

    /// Subtracts two [`N32`] values.
    fn sub(self, other: n32) -> n32 {
        n32 {
            value: self.value - other.value,
        }
    }
}

impl ops::Add<n32> for n32 {
    type Output = n32;

    /// Adds two [`N32`] values.
    fn add(self, other: n32) -> n32 {
        n32 {
            value: self.value + other.value,
        }
    }
}

impl ops::AddAssign<n32> for n32 {
    fn add_assign(&mut self, other: n32) {
        self.value += other.value;
    }
}

impl ops::SubAssign<n32> for n32 {
    fn sub_assign(&mut self, other: n32) {
        self.value -= other.value;
    }
}

impl ops::Neg for n32 {
    type Output = n32;

    fn neg(self) -> n32 {
        n32 { value: -self.value }
    }
}

impl From<f32> for N32 {
    fn from(value: f32) -> Self {
        Self { value }
    }
}

impl From<N32> for f32 {
    fn from(value: N32) -> Self {
        value.value
    }
}

impl From<&N32> for f32 {
    fn from(value: &N32) -> Self {
        value.value
    }
}
