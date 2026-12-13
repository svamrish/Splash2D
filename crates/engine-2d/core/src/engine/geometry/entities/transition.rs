use crate::engine::animation::{
    easing::Easing, frame::KeyFrame, transform::Transform, tween::Tween, tweening::Tweening,
};

#[derive(Clone, Debug)]
pub struct ActiveTrack {
    pub delay: u64,
    pub loop_anim: bool,
    pub keyframes: Vec<KeyFrame>,
    pub current_key_idx: usize,
    pub current_segment: Option<(usize, usize)>,
    pub is_settled: bool,
    pub is_playing: bool,
    pub is_paused: bool,
    pub current_time: u64,
    pub last_step_time: Option<u64>,
    pub last_eval_time: Option<u64>,
    pub last_loop_cycle: u64,
    pub anchor_on_next_step: bool,
}

impl Default for ActiveTrack {
    fn default() -> Self {
        Self {
            delay: 0,
            loop_anim: true,
            keyframes: Vec::new(),
            current_key_idx: 0,
            current_segment: None,
            is_settled: false,
            is_playing: true,
            is_paused: false,
            current_time: 0,
            last_step_time: None,
            last_eval_time: None,
            last_loop_cycle: 0,
            anchor_on_next_step: false,
        }
    }
}

impl From<Tween> for ActiveTrack {
    fn from(tween: Tween) -> Self {
        let delay = tween.delay;
        let loop_anim = tween.loop_anim;
        let keyframes = tween.into_keyframes();
        Self {
            delay,
            loop_anim,
            keyframes,
            current_key_idx: 0,
            current_segment: None,
            is_settled: false,
            is_playing: true,
            is_paused: false,
            current_time: 0,
            last_step_time: None,
            last_eval_time: None,
            last_loop_cycle: 0,
            anchor_on_next_step: false,
        }
    }
}

impl From<Tweening> for ActiveTrack {
    fn from(tweening: Tweening) -> Self {
        tweening.tween.into()
    }
}

impl ActiveTrack {
    pub fn new(initial_transform: Transform) -> Self {
        Self {
            delay: 0,
            loop_anim: true,
            keyframes: vec![KeyFrame {
                at_time: 0,
                easing: Easing::Linear,
                transform: initial_transform,
            }],
            current_key_idx: 0,
            current_segment: None,
            is_settled: true,
            is_playing: true,
            is_paused: false,
            current_time: 0,
            last_step_time: None,
            last_eval_time: Some(0),
            last_loop_cycle: 0,
            anchor_on_next_step: false,
        }
    }

    pub fn start(&mut self) {
        self.is_playing = true;
        self.is_paused = false;
        self.is_settled = false;
        self.current_time = 0;
        self.current_segment = None;
        self.last_step_time = None;
        self.last_eval_time = None;
        self.last_loop_cycle = 0;
        self.anchor_on_next_step = false;
    }

    /// Plays the track once from `t = 0` starting on the next stepped frame,
    /// regardless of how much global viewport time has already elapsed.
    pub fn play_once(&mut self) {
        self.loop_anim = false;
        self.is_playing = true;
        self.is_paused = false;
        self.is_settled = false;
        self.current_time = 0;
        self.current_segment = None;
        self.last_step_time = None;
        self.last_eval_time = None;
        self.last_loop_cycle = 0;
        self.anchor_on_next_step = true;
    }

    pub fn stop(&mut self) {
        self.is_playing = false;
        self.is_paused = false;
        self.is_settled = true;
        self.current_time = 0;
        self.current_segment = None;
        self.last_step_time = None;
        self.last_eval_time = None;
        self.last_loop_cycle = 0;
    }

    pub fn pause(&mut self) {
        self.is_paused = true;
    }

    pub fn resume(&mut self) {
        self.is_paused = false;
        self.is_playing = true;
        self.is_settled = false;
    }

    pub fn set_loop(&mut self, loop_anim: bool) {
        self.loop_anim = loop_anim;
    }

    pub fn r#loop(&mut self, loop_anim: bool) {
        self.set_loop(loop_anim);
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused
    }

    pub fn set_transform(&mut self, at_time: u64, transform: Transform, easing: Option<Easing>) {
        if let Some(kf) = self.get_keyframe_mut(at_time) {
            kf.transform = transform;
            if let Some(e) = easing {
                kf.easing = e;
            }
        } else {
            let kf = KeyFrame {
                at_time,
                easing: easing.unwrap_or(Easing::Linear),
                transform,
            };
            let insert_pos = self
                .keyframes
                .binary_search_by_key(&at_time, |k| k.at_time)
                .unwrap_or_else(|e| e);
            self.keyframes.insert(insert_pos, kf);
        }
        self.is_settled = false;
    }

    pub fn get_duration(&self) -> u64 {
        self.keyframes.last().map(|k| k.at_time).unwrap_or(0)
    }

    pub fn get_keyframe(&self, at_time: u64) -> Option<&KeyFrame> {
        self.keyframes.iter().find(|k| k.at_time == at_time)
    }

    pub fn get_keyframe_mut(&mut self, at_time: u64) -> Option<&mut KeyFrame> {
        self.keyframes.iter_mut().find(|k| k.at_time == at_time)
    }

    pub fn find_bounding_keyframes(&self, time: u64) -> (usize, usize) {
        if self.keyframes.is_empty() {
            return (0, 0);
        }
        if time <= self.keyframes[0].at_time {
            return (0, 0);
        }
        let last_idx = self.keyframes.len() - 1;
        if time >= self.keyframes[last_idx].at_time {
            return (last_idx, last_idx);
        }

        let next_idx = match self.keyframes.binary_search_by_key(&time, |k| k.at_time) {
            Ok(idx) => idx,
            Err(idx) => idx,
        };
        let prev_idx = if next_idx > 0 { next_idx - 1 } else { 0 };
        (prev_idx, next_idx)
    }

    #[inline]
    pub fn find_bounding_keyframes_fast(&mut self, time: u64) -> (usize, usize) {
        let len = self.keyframes.len();
        if len <= 1 {
            return (0, 0);
        }
        if time < self.keyframes[0].at_time {
            self.current_key_idx = 0;
            return (0, 0);
        }
        let last_idx = len - 1;
        if time >= self.keyframes[last_idx].at_time {
            self.current_key_idx = last_idx;
            return (last_idx, last_idx);
        }

        // Fast path: check current_key_idx and next
        let cur = self.current_key_idx.min(last_idx - 1);
        if time >= self.keyframes[cur].at_time && time < self.keyframes[cur + 1].at_time {
            return (cur, cur + 1);
        }
        if cur + 2 < len
            && time >= self.keyframes[cur + 1].at_time
            && time < self.keyframes[cur + 2].at_time
        {
            self.current_key_idx = cur + 1;
            return (cur + 1, cur + 2);
        }

        let next_idx = match self.keyframes.binary_search_by_key(&time, |k| k.at_time) {
            Ok(idx) => {
                if idx < last_idx {
                    idx + 1
                } else {
                    idx
                }
            }
            Err(idx) => idx,
        };
        let prev_idx = if next_idx > 0 { next_idx - 1 } else { 0 };
        self.current_key_idx = prev_idx;
        (prev_idx, next_idx)
    }

    pub fn ensure_keyframe(&mut self, at_time: u64, easing: Option<Easing>) -> Transform {
        if let Some(kf) = self.get_keyframe_mut(at_time) {
            if let Some(e) = easing {
                kf.easing = e;
            }
            return kf.transform;
        }

        let (prev_idx, next_idx) = self.find_bounding_keyframes(at_time);
        let prev = &self.keyframes[prev_idx];
        let next = &self.keyframes[next_idx];

        let transform = if prev.at_time == next.at_time {
            prev.transform
        } else {
            let duration = next.at_time - prev.at_time;
            let progress = (at_time - prev.at_time) as f32 / duration as f32;
            prev.transform
                .interpolate(&next.transform, prev.easing, progress)
        };

        let easing = easing.unwrap_or(prev.easing);
        let kf = KeyFrame {
            at_time,
            easing,
            transform,
        };

        let insert_pos = self
            .keyframes
            .binary_search_by_key(&at_time, |k| k.at_time)
            .unwrap_or_else(|e| e);
        self.keyframes.insert(insert_pos, kf);
        self.is_settled = false;
        transform
    }

    pub fn update_keyframe<F: FnOnce(&mut Transform)>(&mut self, at_time: u64, update: F) {
        self.ensure_keyframe(at_time, None);
        if let Some(kf) = self.get_keyframe_mut(at_time) {
            update(&mut kf.transform);
        }
        self.current_segment = None;
        self.is_settled = false;
    }

    pub fn reset(&mut self) {
        self.current_time = 0;
        self.current_key_idx = 0;
        self.current_segment = None;
        self.is_settled = false;
        self.last_step_time = None;
        self.last_eval_time = None;
        self.last_loop_cycle = 0;
    }

    pub fn step(&mut self, delta_ms: u64) {
        if !self.is_playing || self.is_paused {
            return;
        }
        self.current_time += delta_ms;
        self.is_settled = false;
    }

    pub fn step_eval(&mut self, time_in_ms: u64) -> TrackStep {
        match self.step_eval_ref(time_in_ms) {
            TrackStepRef::Unchanged => TrackStep::Unchanged,
            TrackStepRef::Keyframe(t) => TrackStep::Keyframe(*t),
            TrackStepRef::Interpolate {
                start,
                end,
                easing,
                progress,
            } => TrackStep::Interpolate {
                start: *start,
                end: *end,
                easing,
                progress,
            },
        }
    }

    pub fn step_eval_ref(&mut self, time_in_ms: u64) -> TrackStepRef<'_> {
        if !self.is_playing {
            return TrackStepRef::Unchanged;
        }

        if self.is_paused {
            self.last_step_time = Some(time_in_ms);
            return TrackStepRef::Unchanged;
        }

        let delta = match self.last_step_time {
            None => {
                if self.anchor_on_next_step {
                    self.anchor_on_next_step = false;
                    0
                } else if self.current_time == 0 {
                    time_in_ms
                } else {
                    0
                }
            }
            Some(prev) => time_in_ms.saturating_sub(prev),
        };
        self.last_step_time = Some(time_in_ms);
        self.current_time += delta;

        if self.current_time < self.delay {
            return TrackStepRef::Unchanged;
        }

        if self.keyframes.is_empty() {
            return TrackStepRef::Unchanged;
        }

        let duration = self.get_duration();
        let mut eval_time = self.current_time;

        if self.loop_anim && duration > 0 {
            eval_time %= duration;
        } else if eval_time > duration {
            eval_time = duration;
        } else if duration == 0 {
            eval_time = 0;
        }

        if (!self.loop_anim && eval_time == duration || duration == 0)
            && self.is_settled
            && self.last_eval_time == Some(eval_time)
        {
            return TrackStepRef::Unchanged;
        }

        let (prev_idx, next_idx) = self.find_bounding_keyframes_fast(eval_time);
        self.is_settled = !self.loop_anim && (eval_time == duration || duration == 0);
        self.last_eval_time = Some(eval_time);
        self.current_segment = Some((prev_idx, next_idx));

        if prev_idx == next_idx {
            TrackStepRef::Keyframe(&self.keyframes[prev_idx].transform)
        } else {
            let prev = &self.keyframes[prev_idx];
            let next = &self.keyframes[next_idx];
            let progress = (eval_time - prev.at_time) as f32 / (next.at_time - prev.at_time) as f32;
            TrackStepRef::Interpolate {
                start: &prev.transform,
                end: &next.transform,
                easing: prev.easing,
                progress,
            }
        }
    }

    pub fn step_segment(&mut self, time_in_ms: u64) -> (bool, bool) {
        if !self.is_playing {
            return (false, false);
        }

        if self.is_paused {
            self.last_step_time = Some(time_in_ms);
            return (false, false);
        }

        let delta = match self.last_step_time {
            None => {
                if self.anchor_on_next_step {
                    self.anchor_on_next_step = false;
                    0
                } else if self.current_time == 0 {
                    time_in_ms
                } else {
                    0
                }
            }
            Some(prev) => time_in_ms.saturating_sub(prev),
        };
        self.last_step_time = Some(time_in_ms);
        self.current_time += delta;

        if self.current_time < self.delay {
            return (true, false);
        }

        if self.keyframes.is_empty() {
            return (false, false);
        }

        let duration = self.get_duration();
        let mut eval_time = self.current_time;

        if self.loop_anim && duration > 0 {
            eval_time %= duration;
        } else if eval_time > duration {
            eval_time = duration;
        } else if duration == 0 {
            eval_time = 0;
        }

        if (!self.loop_anim && eval_time == duration || duration == 0)
            && self.is_settled
            && self.last_eval_time == Some(eval_time)
        {
            return (false, false);
        }

        let loop_cycle = if self.loop_anim && duration > 0 {
            self.current_time / duration
        } else {
            0
        };
        let loop_wrapped = self.loop_anim && loop_cycle != self.last_loop_cycle;
        self.last_loop_cycle = loop_cycle;

        let (prev_idx, next_idx) = self.find_bounding_keyframes_fast(eval_time);
        self.is_settled = !self.loop_anim && (eval_time == duration || duration == 0);
        self.last_eval_time = Some(eval_time);

        let segment_changed = self.current_segment != Some((prev_idx, next_idx));
        self.current_segment = Some((prev_idx, next_idx));

        let needs_uniform_update = segment_changed || loop_wrapped;
        (
            !self.is_settled || needs_uniform_update,
            needs_uniform_update,
        )
    }

    pub fn get_segment(&self) -> (Transform, Transform, f32, f32, Easing, bool) {
        if self.keyframes.is_empty() {
            return (
                Transform::default(),
                Transform::default(),
                0.0,
                0.0,
                Easing::Linear,
                false,
            );
        }
        let (prev_idx, next_idx) = match self.current_segment {
            Some(seg) => seg,
            None => {
                let len = self.keyframes.len();
                if len <= 1 {
                    (0, 0)
                } else {
                    (0, 1)
                }
            }
        };
        if prev_idx == next_idx
            || prev_idx >= self.keyframes.len()
            || next_idx >= self.keyframes.len()
        {
            let kf = &self.keyframes[prev_idx.min(self.keyframes.len() - 1)];
            (kf.transform, kf.transform, 0.0, 0.0, Easing::Linear, false)
        } else {
            let prev = &self.keyframes[prev_idx];
            let next = &self.keyframes[next_idx];
            let duration = (next.at_time - prev.at_time) as f32;
            let total_dur = self.get_duration();
            let mut eval_time = self.current_time;
            if self.loop_anim && total_dur > 0 {
                eval_time %= total_dur;
            } else if eval_time > total_dur {
                eval_time = total_dur;
            }
            let start_time = (self.current_time as f32) - ((eval_time - prev.at_time) as f32);
            (
                prev.transform,
                next.transform,
                start_time,
                duration,
                prev.easing,
                true,
            )
        }
    }

    pub fn evaluate(&mut self, time_in_ms: u64) -> (Transform, bool) {
        match self.step_eval_ref(time_in_ms) {
            TrackStepRef::Unchanged => {
                let current = self
                    .keyframes
                    .first()
                    .map(|k| k.transform)
                    .unwrap_or_default();
                (current, false)
            }
            TrackStepRef::Keyframe(t) => (*t, true),
            TrackStepRef::Interpolate {
                start,
                end,
                easing,
                progress,
            } => (start.interpolate(end, easing, progress), true),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TrackStepRef<'a> {
    Unchanged,
    Keyframe(&'a Transform),
    Interpolate {
        start: &'a Transform,
        end: &'a Transform,
        easing: Easing,
        progress: f32,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum TrackStep {
    Unchanged,
    Keyframe(Transform),
    Interpolate {
        start: Transform,
        end: Transform,
        easing: Easing,
        progress: f32,
    },
}
