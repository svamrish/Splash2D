use crate::engine::animation::easing::Easing;
use crate::engine::animation::transform::Transform;

#[derive(Debug, Clone, Copy)]
pub struct KeyFrame {
    pub at_time: u64, // in milliseconds
    pub easing: Easing,
    pub transform: Transform, // list of transforms to apply at this frame
}

impl Default for KeyFrame {
    fn default() -> Self {
        KeyFrame {
            at_time: 0,
            easing: Easing::Linear,
            transform: Transform::default(),
        }
    }
}
