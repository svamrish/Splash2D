use std::default::Default;

use crate::{
    engine::animation::{
        easing::{get_eased_progress, Easing},
        simd::lerp_transform,
    },
    gfx::color::Color,
    math::{coords::NormVector, norm::n32},
    sys::constants::DEFAULT_STROKE_COLOR,
};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Transform {
    pub origin: NormVector,
    pub position: NormVector,
    pub scale: NormVector,
    pub skew: NormVector,
    pub shadow_offset: NormVector,
    pub rotation: f32,
    pub opacity: f32,
    pub stroke_width: n32,
    pub shadow_spread: f32,
    pub fill: [f32; 4],
    pub stroke: [f32; 4],
    pub shadow_color: [f32; 4],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            origin: NormVector::default(),
            position: NormVector::default(),
            scale: NormVector::new(n32::from(1.0), n32::from(1.0)),
            skew: NormVector::default(),
            shadow_offset: NormVector::default(),
            rotation: 0.0,
            opacity: 1.0,
            stroke_width: n32::default(),
            shadow_spread: 0.0,
            fill: Color::default().to_float_array(),
            stroke: DEFAULT_STROKE_COLOR.to_float_array(),
            shadow_color: Color::default().to_float_array(),
        }
    }
}

impl Transform {
    pub fn new(translate: NormVector, rotate: f32, scale: NormVector, color: Color) -> Self {
        Transform {
            position: translate,
            scale,
            rotation: rotate,
            fill: color.to_float_array(),
            ..Default::default()
        }
    }

    pub fn with_shadow(mut self, offset: NormVector, spread: f32, color: Color) -> Self {
        self.shadow_offset = offset;
        self.shadow_spread = spread;
        self.shadow_color = color.to_float_array();
        self
    }

    pub fn with_glow(mut self, spread: f32, color: Color) -> Self {
        self.shadow_offset = NormVector::default();
        self.shadow_spread = spread;
        self.shadow_color = color.to_float_array();
        self
    }

    pub fn pivot(&self, origin: NormVector) -> NormVector {
        self.position + origin
    }

    pub fn combine(
        &self,
        parent: &Transform,
        parent_origin: NormVector,
        child_origin: NormVector,
    ) -> Transform {
        let mut combined = *self;

        combined.rotation = parent.rotation + self.rotation;
        combined.scale.x = parent.scale.x * self.scale.x;
        combined.scale.y = parent.scale.y * self.scale.y;

        let local_pivot_x = self.position.x.value + child_origin.x.value;
        let local_pivot_y = self.position.y.value + child_origin.y.value;

        let ox = parent_origin.x.value;
        let oy = parent_origin.y.value;
        let px = local_pivot_x - ox;
        let py = local_pivot_y - oy;

        let scaled_x = px * parent.scale.x.value;
        let scaled_y = py * parent.scale.y.value;

        let s = (-parent.rotation).sin();
        let c = (-parent.rotation).cos();

        let rot_x = scaled_x * c - scaled_y * s;
        let rot_y = scaled_y * c + scaled_x * s;

        let world_pivot_x = rot_x + parent.position.x.value + ox;
        let world_pivot_y = rot_y + parent.position.y.value + oy;

        combined.position.x = n32::from(world_pivot_x - child_origin.x.value);
        combined.position.y = n32::from(world_pivot_y - child_origin.y.value);

        combined.opacity = parent.opacity * self.opacity;
        combined.fill[3] *= parent.opacity;
        combined.stroke[3] *= parent.opacity;

        combined
    }

    pub fn interpolate(&self, end: &Transform, easing: Easing, progress: f32) -> Transform {
        let eased_progress = get_eased_progress(easing, progress);
        lerp_transform(self, end, eased_progress)
    }
}

impl splash_common::animation::Lerp for Transform {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        lerp_transform(self, other, t)
    }
}

// /// Transforms a point from global space (parent) to local space (shape).
// /// This applies the inverse of the transform:
// /// Local = (Global - Translation) * Rotation^-1 * Scale^-1
// pub fn transform_point(&self, x: f32, y: f32) -> (f32, f32) {
//     // 1. Translate
//     let dx = x - self.position.x.value;
//     let dy = y - self.position.y.value;

//     // 2. Rotate
//     // Rotate (dx, dy) by -rotation around (0,0) (since we already translated origin)
//     // However, standard rotation center is usually shape center. Use pivot?
//     // Assuming transform applies: T * R * S * P
//     // so Inverse: P^-1 * S^-1 * R^-1 * T^-1

//     // Let's stick to simple T * R * S around center for now if pivot logic is complex usually.
//     // But we have pivot field.

//     let cos_r = (-self.rotation).cos();
//     let sin_r = (-self.rotation).sin();

//     let rx = dx * cos_r - dy * sin_r;
//     let ry = dx * sin_r + dy * cos_r;

//     // 3. Scale
//     // Avoid division by zero
//     let sx = if self.scale.x.value != 0.0 {
//         self.scale.x.value
//     } else {
//         1.0
//     };
//     let sy = if self.scale.y.value != 0.0 {
//         self.scale.y.value
//     } else {
//         1.0
//     };

//     (rx / sx, ry / sy)
// }

// #[derive(Debug, Clone, Default)]
// pub struct KeyTransform {
//     pub time_key: u64,
//     pub transform: Transform,
//     pub relative_transform: Transform,
// }
