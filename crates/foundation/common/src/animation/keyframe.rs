use crate::animation::easing::Easing;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe<T> {
    pub at_time: u64, // in milliseconds
    pub easing: Easing,
    pub value: T,
}

impl<T: Default> Default for Keyframe<T> {
    fn default() -> Self {
        Self {
            at_time: 0,
            easing: Easing::Linear,
            value: T::default(),
        }
    }
}

impl<T> Keyframe<T> {
    pub fn new(at_time: u64, value: T, easing: Easing) -> Self {
        Self {
            at_time,
            easing,
            value,
        }
    }
}
