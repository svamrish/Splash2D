use std::collections::BTreeMap;
use std::sync::Arc;

use crate::engine::animation::{
    easing::Easing, frame::KeyFrame, transform::Transform, tweening::TweenFrames,
};

pub trait Tweenable: Send + Sync {
    fn get_transform_at_time(&self, tween: &Tween, time: u64) -> Option<Transform>;
}

pub enum AnimTweenType {
    Frame,
    Curve,
}

#[derive(Clone, Default)]
pub struct TweenState {
    pub current_keyframe: Option<KeyFrame>,
    pub next_keyframe: Option<KeyFrame>,
    //pub has_changes: bool,
    pub transform: Option<Transform>,
}

impl TweenState {
    pub fn update(&mut self, tween: &Tween, time_in_ms: u64) -> bool {
        let mut time = time_in_ms;
        let duration = tween.get_duration();

        if tween.loop_anim && duration > 0 {
            time %= duration;
        } else if time > duration {
            time = duration;
        } else if duration == 0 {
            time = 0;
        }

        // Check if we are already settled at the target time
        let is_settled = if time == duration || duration == 0 {
            let curr_time = self.current_keyframe.as_ref().map(|k| k.at_time);
            let next_time = self.next_keyframe.as_ref().map(|k| k.at_time);
            curr_time == Some(time) && next_time == Some(time)
        } else {
            false
        };

        if is_settled {
            return false;
        }

        // Extract the at_time values early to avoid holding immutable references
        // when we need to mutate self.state later
        let (state_current_time, state_next_time) = {
            let state_current_keyframe = self.current_keyframe.unwrap_or_default();
            let state_next_keyframe = self.next_keyframe.unwrap_or_default();
            (state_current_keyframe.at_time, state_next_keyframe.at_time)
        }; // Immutable borrows are dropped here

        let mut current_key = state_current_time;
        let mut next_key = state_next_time;

        if time <= tween.delay {
            current_key = 0;
            next_key = 0;
        } else if time >= duration {
            current_key = duration;
            next_key = duration;
        } else {
            let next_next_key = tween.get_next_key(time);
            if next_next_key > next_key {
                current_key = next_key;
                next_key = next_next_key;
            } else if next_next_key < next_key {
                current_key = 0;
                next_key = 0;
            }
        }

        // Clone the keyframes immediately to avoid holding borrows of self
        let current_keyframe = *tween.get_keyframe(current_key);
        let next_keyframe = *tween.get_keyframe(next_key);

        // Update the state keyframes if they've changed or are uninitialized
        if self.current_keyframe.is_none() || current_key != state_current_time {
            self.current_keyframe = Some(current_keyframe);
        }

        if self.next_keyframe.is_none() || next_key != state_next_time {
            self.next_keyframe = Some(next_keyframe);
        }

        let mut progress = 1.0;

        if duration > 0 && current_key != next_key {
            progress = (time - current_key) as f32 / (next_key - current_key) as f32;
        }

        // Now that we've updated the state, we can safely access it for interpolation
        self.transform = Some(current_keyframe.transform.interpolate(
            &next_keyframe.transform,
            current_keyframe.easing,
            progress,
        ));

        //log_debug!("AnimTween update {} {}", time, progress);

        true
    }
}

#[derive(Clone)]
pub struct Tween {
    pub delay: u64,      // in milliseconds
    pub loop_anim: bool, // whether the animation should loop
    tweener: Arc<dyn Tweenable>,
    keyframes: BTreeMap<u64, KeyFrame>,
}

impl Tween {
    pub fn create(delay: u64, in_loop: bool, frames: BTreeMap<u64, KeyFrame>) -> Self {
        Tween {
            delay,
            loop_anim: in_loop,
            keyframes: frames,
            tweener: Arc::new(TweenFrames::new()),
        }
    }

    pub fn has_frames(&self) -> bool {
        !self.keyframes.is_empty()
    }

    pub fn get_keyframe(&self, time_key: u64) -> &KeyFrame {
        self.keyframes.get(&time_key).unwrap()
    }

    pub fn get_next_key(&self, time_key: u64) -> u64 {
        let keys = self.keyframes.keys().collect::<Vec<_>>();
        let idx = keys.iter().position(|&k| k >= &time_key);
        if let Some(i) = idx {
            *keys[i]
        } else {
            *keys[keys.len() - 1]
        }
    }

    pub fn get_nearest_keyframes(&self, time: u64) -> (u64, u64) {
        let keys = self.keyframes.keys().collect::<Vec<_>>();

        let nearest_keys: (u64, u64);
        if keys.is_empty() {
            nearest_keys = (0, 0);
        } else {
            let idx = keys.iter().position(|&k| k >= &time);
            if let Some(i) = idx {
                if i == 0 {
                    nearest_keys = (*keys[0], *keys[0]);
                } else {
                    nearest_keys = (*keys[i - 1], *keys[i]);
                }
            } else {
                nearest_keys = (*keys[keys.len() - 1], *keys[keys.len() - 1]);
            }
        }

        nearest_keys
    }

    pub fn has_keyframe_at_time(&self, time: u64) -> bool {
        self.keyframes.contains_key(&time)
    }

    pub fn set_transform(&mut self, at_time: u64, transform: Transform, easing: Option<Easing>) {
        self.keyframes.insert(
            at_time,
            KeyFrame {
                at_time,
                transform,
                easing: easing.unwrap_or(Easing::Linear),
            },
        );
    }

    pub fn clear_keyframes(&mut self) {
        self.keyframes.clear();
    }

    pub fn get_transform(&self, time: u64) -> Option<Transform> {
        if time > self.get_duration() {
            return None;
        }
        self.tweener.get_transform_at_time(self, time)
    }

    pub fn get_duration(&self) -> u64 {
        self.keyframes.last_key_value().unwrap().1.at_time
    }

    pub fn get_last_frame(&self) -> &KeyFrame {
        self.keyframes.last_key_value().unwrap().1
    }

    pub fn ensure_transform(&mut self, at_time: u64, easing: Option<Easing>) -> Transform {
        if self.get_transform(at_time).is_none() {
            let prev_key_time = self.get_nearest_keyframes(at_time).1;
            let next_keyframe = self.get_keyframe(prev_key_time);
            let easing = easing.or(Some(next_keyframe.easing));
            self.set_transform(at_time, next_keyframe.transform, easing);
        }
        self.get_transform(at_time).unwrap()
    }

    pub fn update_transform<F: FnOnce(&mut Transform)>(&mut self, at_time: u64, update: F) {
        let mut transform = self.ensure_transform(at_time, None);
        update(&mut transform);
        self.set_transform(at_time, transform, Some(Easing::Linear));
    }

    pub fn into_keyframes(self) -> Vec<KeyFrame> {
        self.keyframes.into_values().collect()
    }

    pub fn get_keyframes(&self) -> &BTreeMap<u64, KeyFrame> {
        &self.keyframes
    }
}

impl Default for Tween {
    fn default() -> Self {
        Self {
            delay: 0,
            loop_anim: true,
            keyframes: BTreeMap::new(),
            tweener: Arc::new(TweenFrames::new()),
        }
    }
}
