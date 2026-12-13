use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

pub fn ease_in(t: f32) -> f32 {
    t * t
}

pub fn ease_out(t: f32) -> f32 {
    t * (2.0 - t)
}

pub fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        -1.0 + (4.0 - 2.0 * t) * t
    }
}

pub fn linear(t: f32) -> f32 {
    t
}

pub fn easing_from_str(s: &str) -> Easing {
    match s {
        "linear" => Easing::Linear,
        "ease-in" => Easing::EaseIn,
        "ease-out" => Easing::EaseOut,
        "ease-in-out" => Easing::EaseInOut,
        _ => Easing::Linear,
    }
}

pub fn get_eased_progress(easing: Easing, progress: f32) -> f32 {
    match easing {
        Easing::Linear => linear(progress),
        Easing::EaseIn => ease_in(progress),
        Easing::EaseOut => ease_out(progress),
        Easing::EaseInOut => ease_in_out(progress),
    }
}
