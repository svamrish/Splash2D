pub mod anim_ref;
pub mod easing;
pub mod keyframe;
pub mod lerp;
pub mod simd;
pub mod track;

pub use anim_ref::{AnimRef, AnimRunPolicy};
pub use easing::{
    ease_in, ease_in_out, ease_out, easing_from_str, get_eased_progress, linear, Easing,
};
pub use keyframe::Keyframe;
pub use lerp::Lerp;
pub use simd::{lerp_f32x4, lerp_f32x4_in_place, lerp_slice};
pub use track::Track;
