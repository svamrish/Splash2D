//! Architecture-agnostic SIMD interpolation primitives for Splash 2D.

pub use splash_common::animation::simd::{lerp_f32x4, lerp_f32x4_in_place, lerp_slice};

use crate::engine::animation::transform::Transform;

// Compile-time assertion that Transform has exactly 26 contiguous f32 fields without padding.
const _: () = assert!(std::mem::size_of::<Transform>() == 26 * std::mem::size_of::<f32>());
const _: () = assert!(std::mem::align_of::<Transform>() == std::mem::align_of::<f32>());

/// Interpolates an entire `Transform` struct from `start` towards `end` by factor `t` using SIMD.
///
/// Since `Transform` is `#[repr(C)]` containing 26 contiguous `f32` attributes, this executes
/// 6 SIMD 4-lane vector operations (24 floats) plus 2 trailing scalar float interpolations.
#[inline]
pub fn lerp_transform(start: &Transform, end: &Transform, t: f32) -> Transform {
    let mut result = Transform::default();
    let s_slice =
        unsafe { std::slice::from_raw_parts(start as *const Transform as *const f32, 26) };
    let e_slice = unsafe { std::slice::from_raw_parts(end as *const Transform as *const f32, 26) };
    let out_slice =
        unsafe { std::slice::from_raw_parts_mut(&mut result as *mut Transform as *mut f32, 26) };
    lerp_slice(s_slice, e_slice, out_slice, t);
    result
}
