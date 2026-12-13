use crate::{
    engine::animation::{easing::Easing, transform::Transform},
    math::coords::NormVector,
};

/// A keyframe segment representing continuous interpolation between two keyframes.
#[derive(Clone, Debug)]
pub struct TransformSegment {
    pub start: Transform,
    pub end: Transform,
    pub origin: NormVector,
    pub start_time: f32,
    pub duration: f32,
    pub easing: Easing,
    pub is_animated: bool,
}
