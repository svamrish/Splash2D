use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimRunPolicy {
    Once,
    Loop,
    PingPong,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AnimRef {
    pub run_policy: AnimRunPolicy,
    is_animating: bool,
    start_time: f64,
    duration: f64, // in milliseconds
    progress: f64,
}

impl AnimRef {
    pub fn new(duration: f64, policy: AnimRunPolicy) -> AnimRef {
        AnimRef {
            progress: 0.0,
            duration,
            start_time: 0.0,
            is_animating: false,
            run_policy: policy,
        }
    }

    pub fn start(&mut self, time: f64) {
        self.progress = 0.0;
        self.is_animating = true;
        self.start_time = time;
    }

    pub fn end(&mut self) {
        self.progress = 1.0;
        self.is_animating = false;
    }

    pub fn pause(&mut self) {
        self.is_animating = false;
    }

    pub fn resume(&mut self, time: f64) {
        self.is_animating = true;
        self.start_time = time - (self.progress * self.duration);
    }

    #[inline]
    pub fn get_progress(&self) -> f64 {
        self.progress
    }

    #[inline]
    pub fn is_animating(&self) -> bool {
        self.is_animating
    }

    #[inline]
    pub fn get_duration(&self) -> f64 {
        self.duration
    }

    pub fn update(&mut self, time: f64) {
        if !self.is_animating {
            return;
        }

        let time_since_start_in_ms = time - self.start_time;

        if time_since_start_in_ms >= self.duration {
            match self.run_policy {
                AnimRunPolicy::Once => {
                    self.progress = 1.0;
                    self.is_animating = false;
                }
                AnimRunPolicy::Loop => {
                    self.start_time = time;
                    self.progress = 0.0;
                }
                AnimRunPolicy::PingPong => {
                    self.start_time = time;
                    self.progress = 0.0;
                }
            }
        } else {
            self.progress = (time_since_start_in_ms / self.duration).clamp(0.0, 1.0);
        }
    }

    pub fn reset(&mut self) {
        self.progress = 0.0;
        self.start_time = 0.0;
        self.is_animating = false;
    }
}
