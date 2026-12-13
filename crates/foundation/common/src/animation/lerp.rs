use crate::animation::simd::lerp_f32x4;

/// Trait for types that can be linearly interpolated across a factor `t` in `[0.0, 1.0]`.
pub trait Lerp: Clone {
    fn lerp(&self, other: &Self, t: f32) -> Self;
}

impl Lerp for f32 {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        *self + (*other - *self) * t
    }
}

impl Lerp for f64 {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        *self + (*other - *self) * (t as f64)
    }
}

impl Lerp for [f32; 2] {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        [
            self[0] + (other[0] - self[0]) * t,
            self[1] + (other[1] - self[1]) * t,
        ]
    }
}

impl Lerp for [f32; 3] {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        [
            self[0] + (other[0] - self[0]) * t,
            self[1] + (other[1] - self[1]) * t,
            self[2] + (other[2] - self[2]) * t,
        ]
    }
}

impl Lerp for [f32; 4] {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        lerp_f32x4(*self, *other, t)
    }
}
