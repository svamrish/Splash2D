use serde::{Deserialize, Serialize};

use crate::engine::animation::{
    transform::Transform,
    transformer::get_tween_transform,
    tween::{Tween, TweenState, Tweenable},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct TweenFrames {
    pub start_time_in_ms: i64, // when the animation started
}

impl TweenFrames {
    pub fn new() -> Self {
        TweenFrames {
            start_time_in_ms: 0,
        }
    }
}

impl Default for TweenFrames {
    fn default() -> Self {
        Self::new()
    }
}

impl Tweenable for TweenFrames {
    fn get_transform_at_time(&self, tween: &Tween, time: u64) -> Option<Transform> {
        get_tween_transform(tween, time)
    }
}

#[derive(Clone, Default)]
pub struct Tweening {
    pub tween: Tween,
    pub state: TweenState,
}

// pub struct TweenCurve {
//     tweener: Curve,
// }

// impl TweenCurve {
//     pub fn create(curve: Curve) -> Self {
//         TweenCurve { tweener: curve }
//     }
// }

// impl Tweenable for TweenCurve {
//     fn get_transform_at_time(&self, tween: AnimTween, time: i64) -> Transform {
//         let anim_duration = tween.get_duration();
//         let time_elapsed = time % anim_duration;
//         let t = time_elapsed / anim_duration; // Normalize time to [0, 1]
//         let curve = self.tweener.get_curve_ref();
//         let point = curve.borrow().get_point_on_curve(t);

//         let mut transform = get_tween_transform(&tween, time as f64).unwrap();
//         transform.translate_x = point.x;
//         transform.translate_y = point.y;
//         return transform;
//     }
// }
