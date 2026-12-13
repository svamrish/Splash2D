use crate::animation::{easing::get_eased_progress, keyframe::Keyframe, lerp::Lerp, Easing};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track<T> {
    pub delay: u64,
    pub loop_anim: bool,
    pub keyframes: Vec<Keyframe<T>>,
    pub current_time: u64,
    pub is_playing: bool,
    pub is_paused: bool,
    pub is_settled: bool,
}

impl<T: Default> Default for Track<T> {
    fn default() -> Self {
        Self {
            delay: 0,
            loop_anim: true,
            keyframes: Vec::new(),
            current_time: 0,
            is_playing: true,
            is_paused: false,
            is_settled: false,
        }
    }
}

impl<T: Lerp> Track<T> {
    pub fn new(initial_value: T) -> Self {
        Self {
            delay: 0,
            loop_anim: true,
            keyframes: vec![Keyframe::new(0, initial_value, Easing::Linear)],
            current_time: 0,
            is_playing: true,
            is_paused: false,
            is_settled: true,
        }
    }

    pub fn with_delay(mut self, delay: u64) -> Self {
        self.delay = delay;
        self
    }

    pub fn with_loop(mut self, loop_anim: bool) -> Self {
        self.loop_anim = loop_anim;
        self
    }

    pub fn add_keyframe(&mut self, at_time: u64, value: T, easing: Easing) {
        if let Some(pos) = self.keyframes.iter().position(|k| k.at_time == at_time) {
            self.keyframes[pos] = Keyframe::new(at_time, value, easing);
        } else {
            self.keyframes.push(Keyframe::new(at_time, value, easing));
            self.keyframes.sort_by_key(|k| k.at_time);
        }
        self.is_settled = false;
    }

    pub fn get_duration(&self) -> u64 {
        self.keyframes.last().map(|k| k.at_time).unwrap_or(0)
    }

    pub fn sample(&self, time_ms: u64) -> Option<T> {
        if self.keyframes.is_empty() {
            return None;
        }

        let duration = self.get_duration();
        let mut time = time_ms;

        if self.loop_anim && duration > 0 {
            time = (time.saturating_sub(self.delay)) % duration;
        } else if time > self.delay + duration {
            time = duration;
        } else if time <= self.delay {
            time = 0;
        } else {
            time -= self.delay;
        }

        if self.keyframes.len() == 1 || time == 0 {
            return Some(self.keyframes[0].value.clone());
        }

        if time >= duration {
            return Some(self.keyframes.last().unwrap().value.clone());
        }

        // Find surrounding keyframes
        let next_idx = self
            .keyframes
            .iter()
            .position(|k| k.at_time >= time)
            .unwrap_or(self.keyframes.len() - 1);

        let prev_idx = if next_idx > 0 { next_idx - 1 } else { 0 };

        let prev = &self.keyframes[prev_idx];
        let next = &self.keyframes[next_idx];

        if prev.at_time == next.at_time {
            return Some(prev.value.clone());
        }

        let seg_duration = (next.at_time - prev.at_time) as f32;
        let seg_progress = ((time - prev.at_time) as f32 / seg_duration).clamp(0.0, 1.0);
        let eased_progress = get_eased_progress(prev.easing, seg_progress);

        Some(prev.value.lerp(&next.value, eased_progress))
    }

    pub fn update(&mut self, delta_ms: u64) -> (Option<T>, bool) {
        if !self.is_playing || self.is_paused {
            return (self.sample(self.current_time), false);
        }

        self.current_time += delta_ms;
        let duration = self.get_duration();

        if !self.loop_anim && self.current_time >= self.delay + duration {
            self.is_settled = true;
        }

        (self.sample(self.current_time), true)
    }

    pub fn start(&mut self) {
        self.is_playing = true;
        self.is_paused = false;
        self.is_settled = false;
        self.current_time = 0;
    }

    pub fn stop(&mut self) {
        self.is_playing = false;
        self.is_paused = false;
        self.is_settled = true;
        self.current_time = 0;
    }

    pub fn pause(&mut self) {
        self.is_paused = true;
    }

    pub fn resume(&mut self) {
        self.is_paused = false;
        self.is_playing = true;
    }

    pub fn reset(&mut self) {
        self.current_time = 0;
        self.is_settled = false;
    }
}
