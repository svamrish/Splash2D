use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::math::{
    coords::{NormExtent, NormVector},
    norm::n32,
};

/// Playback wrapping behavior for an animation sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AnimationWrapMode {
    /// Repeats continuously from the beginning.
    #[default]
    Loop,
    /// Plays once and stops on the final frame (`is_finished = true`).
    Once,
    /// Plays forward to the end, then reverses to the beginning, repeating continuously.
    PingPong,
    /// Plays once and clamps on the final frame indefinitely.
    ClampForever,
}

/// The current playback state of a sprite animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaybackState {
    /// The animation is actively ticking and progressing frames.
    Playing,
    /// The animation is frozen at the current frame and time.
    Paused,
    /// The animation is stopped and reset to the initial frame.
    #[default]
    Stopped,
}

/// A single frame within an animation sequence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteFrame {
    /// The 0-based index of this frame in the sprite's offset/texture slice list.
    pub index: usize,
    /// Duration of this frame in milliseconds.
    pub duration_ms: f32,
    /// Optional source rect [x, y, width, height] in pixel coordinates on the texture atlas.
    pub rect: Option<[f32; 4]>,
}

impl SpriteFrame {
    /// Creates a new frame pointing to a specific offset index with a duration.
    pub fn new(index: usize, duration_ms: f32) -> Self {
        Self {
            index,
            duration_ms: duration_ms.max(0.1),
            rect: None,
        }
    }

    /// Creates a new frame with source rectangle bounds.
    pub fn with_rect(index: usize, duration_ms: f32, rect: [f32; 4]) -> Self {
        Self {
            index,
            duration_ms: duration_ms.max(0.1),
            rect: Some(rect),
        }
    }
}

/// A named animation clip containing a sequence of frames, playback mode, and state transitions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationClip {
    /// Name identifier (e.g. "idle", "run", "jump", "attack").
    pub name: String,
    /// Sequential list of animation frames.
    pub frames: Vec<SpriteFrame>,
    /// How the animation behaves upon reaching the end.
    pub wrap_mode: AnimationWrapMode,
    /// Playback speed multiplier (1.0 = normal, 2.0 = double speed, 0.5 = half speed).
    pub speed: f32,
    /// Optional state to transition to when this clip finishes (only triggers with `Once` or `ClampForever`).
    pub next_animation: Option<String>,
}

impl AnimationClip {
    /// Creates a new empty animation clip.
    pub fn new(name: impl Into<String>, wrap_mode: AnimationWrapMode) -> Self {
        Self {
            name: name.into(),
            frames: Vec::new(),
            wrap_mode,
            speed: 1.0,
            next_animation: None,
        }
    }

    /// Builds a clip from a list of frame indices with uniform frame duration.
    pub fn from_indices(
        name: impl Into<String>,
        indices: &[usize],
        frame_duration_ms: f32,
        wrap_mode: AnimationWrapMode,
    ) -> Self {
        let frames = indices
            .iter()
            .map(|&idx| SpriteFrame::new(idx, frame_duration_ms))
            .collect();
        Self {
            name: name.into(),
            frames,
            wrap_mode,
            speed: 1.0,
            next_animation: None,
        }
    }

    /// Builds a clip from a range of frame indices `[start_idx..=end_idx]` with uniform frame duration.
    pub fn from_range(
        name: impl Into<String>,
        start_idx: usize,
        end_idx: usize,
        frame_duration_ms: f32,
        wrap_mode: AnimationWrapMode,
    ) -> Self {
        let indices: Vec<usize> = if start_idx <= end_idx {
            (start_idx..=end_idx).collect()
        } else {
            (end_idx..=start_idx).rev().collect()
        };
        Self::from_indices(name, &indices, frame_duration_ms, wrap_mode)
    }

    /// Sets the speed multiplier for this clip.
    pub fn with_speed(mut self, speed: f32) -> Self {
        self.speed = speed.max(0.001);
        self
    }

    /// Sets the next animation to transition to automatically upon completion.
    pub fn with_next(mut self, next: impl Into<String>) -> Self {
        self.next_animation = Some(next.into());
        self
    }

    /// Appends a frame to the clip.
    pub fn add_frame(mut self, frame: SpriteFrame) -> Self {
        self.frames.push(frame);
        self
    }

    /// Total duration of one cycle of this clip in milliseconds (accounting for clip speed).
    pub fn total_duration_ms(&self) -> f32 {
        let raw_duration: f32 = self.frames.iter().map(|f| f.duration_ms).sum();
        if self.speed > 0.0 {
            raw_duration / self.speed
        } else {
            raw_duration
        }
    }

    /// Total number of frames in the clip.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }
}

/// State machine controller orchestrating named sprite animations, playback timing, and state transitions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteAnimationController {
    /// Registry of named animation clips.
    clips: IndexMap<String, AnimationClip>,
    /// Currently active clip name.
    current_clip: Option<String>,
    /// Current frame index within the active clip's `frames` list.
    frame_idx: usize,
    /// Accumulated elapsed time within the current frame (in milliseconds).
    elapsed_in_frame_ms: f32,
    /// Current playback state.
    state: PlaybackState,
    /// Playback direction for PingPong (+1 for forward, -1 for reverse).
    direction: i32,
    /// Flag indicating whether a non-looping animation has reached its end.
    is_finished: bool,
    /// Optional default / fallback clip (e.g. "idle").
    default_animation: Option<String>,
    /// Global playback speed multiplier.
    pub global_speed: f32,
}

impl Default for SpriteAnimationController {
    fn default() -> Self {
        Self::new()
    }
}

impl SpriteAnimationController {
    /// Creates an empty animation controller.
    pub fn new() -> Self {
        Self {
            clips: IndexMap::new(),
            current_clip: None,
            frame_idx: 0,
            elapsed_in_frame_ms: 0.0,
            state: PlaybackState::Stopped,
            direction: 1,
            is_finished: false,
            default_animation: None,
            global_speed: 1.0,
        }
    }

    /// Adds an animation clip to the controller.
    pub fn add_clip(&mut self, clip: AnimationClip) -> &mut Self {
        let name = clip.name.clone();
        if self.default_animation.is_none() {
            self.default_animation = Some(name.clone());
        }
        self.clips.insert(name, clip);
        self
    }

    /// Sets the default / fallback animation state (e.g. "idle").
    pub fn set_default_animation(&mut self, name: Option<String>) -> &mut Self {
        self.default_animation = name;
        self
    }

    /// Plays a named animation clip. If already playing this clip, does not restart unless `force_restart` is true.
    pub fn play(&mut self, name: &str) -> bool {
        self.play_internal(name, false)
    }

    /// Plays a named animation clip, optionally restarting from the first frame.
    pub fn play_with_restart(&mut self, name: &str, restart: bool) -> bool {
        self.play_internal(name, restart)
    }

    fn play_internal(&mut self, name: &str, restart: bool) -> bool {
        if !self.clips.contains_key(name) {
            return false;
        }

        let is_same_clip = self.current_clip.as_deref() == Some(name);
        if is_same_clip && !restart && self.state == PlaybackState::Playing {
            return true;
        }

        self.current_clip = Some(name.to_string());
        if !is_same_clip || restart {
            self.frame_idx = 0;
            self.elapsed_in_frame_ms = 0.0;
            self.direction = 1;
            self.is_finished = false;
        }
        self.state = PlaybackState::Playing;
        true
    }

    /// Pauses playback at the current frame.
    pub fn pause(&mut self) {
        if self.state == PlaybackState::Playing {
            self.state = PlaybackState::Paused;
        }
    }

    /// Resumes playback from a paused state.
    pub fn resume(&mut self) {
        if self.state == PlaybackState::Paused {
            self.state = PlaybackState::Playing;
        } else if self.state == PlaybackState::Stopped {
            if let Some(clip) = self
                .current_clip
                .clone()
                .or_else(|| self.default_animation.clone())
            {
                self.play(&clip);
            }
        }
    }

    /// Stops playback and resets to the initial frame.
    pub fn stop(&mut self) {
        self.state = PlaybackState::Stopped;
        self.frame_idx = 0;
        self.elapsed_in_frame_ms = 0.0;
        self.direction = 1;
        self.is_finished = false;
    }

    /// Advances the animation by `dt_ms` milliseconds and returns the current sprite frame index.
    ///
    /// Handles:
    /// - Frame advancement and variable frame durations
    /// - Speed multipliers (`global_speed` and clip `speed`)
    /// - Wrap modes (`Loop`, `Once`, `PingPong`, `ClampForever`)
    /// - Automatic state transitions (via `next_animation`)
    pub fn update(&mut self, dt_ms: f32) -> Option<usize> {
        if self.state != PlaybackState::Playing || dt_ms <= 0.0 {
            return self.current_sprite_index();
        }

        let current_clip_name = match &self.current_clip {
            Some(name) => name.clone(),
            None => {
                if let Some(default) = &self.default_animation {
                    let d = default.clone();
                    self.play(&d);
                    d
                } else {
                    return None;
                }
            }
        };

        // Extract clip parameters
        let (num_frames, wrap_mode, clip_speed, next_animation) = {
            let clip = self.clips.get(&current_clip_name)?;
            (
                clip.frames.len(),
                clip.wrap_mode,
                clip.speed,
                clip.next_animation.clone(),
            )
        };

        if num_frames == 0 {
            return None;
        }

        // Clamp frame index
        if self.frame_idx >= num_frames {
            self.frame_idx = num_frames - 1;
        }

        // Advance elapsed time with effective speed
        let effective_dt = dt_ms * self.global_speed * clip_speed;
        self.elapsed_in_frame_ms += effective_dt;

        // Step through frames if duration exceeded
        loop {
            let frame_duration = {
                let clip = match self.clips.get(&current_clip_name) {
                    Some(c) => c,
                    None => break,
                };
                clip.frames[self.frame_idx].duration_ms
            };

            if self.elapsed_in_frame_ms < frame_duration {
                break;
            }

            self.elapsed_in_frame_ms -= frame_duration;

            match wrap_mode {
                AnimationWrapMode::Loop => {
                    self.frame_idx = (self.frame_idx + 1) % num_frames;
                }
                AnimationWrapMode::Once => {
                    if self.frame_idx + 1 >= num_frames {
                        self.frame_idx = num_frames - 1;
                        self.is_finished = true;
                        if let Some(next) = next_animation {
                            self.play(&next);
                            return self.current_sprite_index();
                        } else {
                            self.state = PlaybackState::Stopped;
                            break;
                        }
                    } else {
                        self.frame_idx += 1;
                    }
                }
                AnimationWrapMode::ClampForever => {
                    if self.frame_idx + 1 >= num_frames {
                        self.frame_idx = num_frames - 1;
                        self.is_finished = true;
                        if let Some(next) = next_animation {
                            self.play(&next);
                            return self.current_sprite_index();
                        } else {
                            break;
                        }
                    } else {
                        self.frame_idx += 1;
                    }
                }
                AnimationWrapMode::PingPong => {
                    if num_frames <= 1 {
                        self.frame_idx = 0;
                    } else if self.direction > 0 {
                        if self.frame_idx + 1 >= num_frames {
                            self.direction = -1;
                            self.frame_idx = num_frames - 2;
                        } else {
                            self.frame_idx += 1;
                        }
                    } else if self.frame_idx == 0 {
                        self.direction = 1;
                        self.frame_idx = 1;
                    } else {
                        self.frame_idx -= 1;
                    }
                }
            }
        }

        self.current_sprite_index()
    }

    /// Returns the resolved sprite offset index of the current active frame.
    pub fn current_sprite_index(&self) -> Option<usize> {
        let clip_name = self.current_clip.as_ref()?;
        let clip = self.clips.get(clip_name)?;
        clip.frames.get(self.frame_idx).map(|f| f.index)
    }

    /// Returns the current active frame index within the playing clip (0-based).
    pub fn current_frame_number(&self) -> usize {
        self.frame_idx
    }

    /// Returns the name of the currently active animation clip.
    pub fn current_clip_name(&self) -> Option<&str> {
        self.current_clip.as_deref()
    }

    /// Returns a reference to the active animation clip.
    pub fn current_clip(&self) -> Option<&AnimationClip> {
        let name = self.current_clip.as_ref()?;
        self.clips.get(name)
    }

    /// Returns a reference to a clip by name.
    pub fn get_clip(&self, name: &str) -> Option<&AnimationClip> {
        self.clips.get(name)
    }

    /// Returns mutable reference to a clip by name.
    pub fn get_clip_mut(&mut self, name: &str) -> Option<&mut AnimationClip> {
        self.clips.get_mut(name)
    }

    /// Checks if the animation controller is currently actively playing.
    pub fn is_playing(&self) -> bool {
        self.state == PlaybackState::Playing
    }

    /// Checks if a non-looping animation clip has finished playing.
    pub fn is_finished(&self) -> bool {
        self.is_finished
    }

    /// Returns the playback state.
    pub fn state(&self) -> PlaybackState {
        self.state
    }

    /// Sets playback speed for a specific clip or globally if None.
    pub fn set_speed(&mut self, clip_name: Option<&str>, speed: f32) {
        if let Some(name) = clip_name {
            if let Some(clip) = self.clips.get_mut(name) {
                clip.speed = speed.max(0.001);
            }
        } else {
            self.global_speed = speed.max(0.001);
        }
    }

    /// Returns the list of registered animation clip names.
    pub fn clip_names(&self) -> Vec<String> {
        self.clips.keys().cloned().collect()
    }
}

/// Represents a parsed texture atlas containing frame geometries, meta sizes, and animation tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextureAtlas {
    /// Texture image dimensions [width, height].
    pub image_size: [f32; 2],
    /// Extracted frames with pixel rects [x, y, w, h] and optional frame durations.
    pub frames: Vec<AtlasFrame>,
    /// Extracted named animation clips/tags.
    pub tags: Vec<AtlasTag>,
}

/// A frame within an atlas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtlasFrame {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub duration_ms: Option<f32>,
}

/// A named animation sequence/tag inside an atlas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtlasTag {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub direction: String,
}

impl TextureAtlas {
    /// Parses an Aseprite / TexturePacker JSON document (supports both array and hash formats).
    pub fn parse_aseprite_json(json_str: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(json_str).map_err(|e| format!("JSON parse error: {}", e))?;

        // 1. Parse Image Meta Dimensions
        let (img_w, img_h) = if let Some(meta_size) = value.get("meta").and_then(|m| m.get("size"))
        {
            let w = meta_size.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let h = meta_size.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            (w, h)
        } else {
            (0.0, 0.0)
        };

        // 2. Parse Frames (Array or Hash)
        let mut frames = Vec::new();
        if let Some(frames_arr) = value.get("frames").and_then(|f| f.as_array()) {
            for item in frames_arr {
                let name = item
                    .get("filename")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if let Some(frame_obj) = item.get("frame") {
                    let x = frame_obj.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let y = frame_obj.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let w = frame_obj.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let h = frame_obj.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let duration_ms = item
                        .get("duration")
                        .and_then(|v| v.as_f64())
                        .map(|d| d as f32);

                    frames.push(AtlasFrame {
                        name,
                        x,
                        y,
                        w,
                        h,
                        duration_ms,
                    });
                }
            }
        } else if let Some(frames_map) = value.get("frames").and_then(|f| f.as_object()) {
            for (key, item) in frames_map {
                if let Some(frame_obj) = item.get("frame") {
                    let x = frame_obj.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let y = frame_obj.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let w = frame_obj.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let h = frame_obj.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let duration_ms = item
                        .get("duration")
                        .and_then(|v| v.as_f64())
                        .map(|d| d as f32);

                    frames.push(AtlasFrame {
                        name: key.clone(),
                        x,
                        y,
                        w,
                        h,
                        duration_ms,
                    });
                }
            }
        } else {
            return Err("Missing or invalid 'frames' property in atlas JSON".to_string());
        }

        // 3. Parse Frame Tags (Animations)
        let mut tags = Vec::new();
        if let Some(tags_arr) = value
            .get("meta")
            .and_then(|m| m.get("frameTags"))
            .and_then(|t| t.as_array())
        {
            for tag in tags_arr {
                let name = tag
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("default")
                    .to_string();
                let from = tag.get("from").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let to = tag.get("to").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let direction = tag
                    .get("direction")
                    .and_then(|v| v.as_str())
                    .unwrap_or("forward")
                    .to_string();

                tags.push(AtlasTag {
                    name,
                    from,
                    to,
                    direction,
                });
            }
        }

        Ok(TextureAtlas {
            image_size: [img_w, img_h],
            frames,
            tags,
        })
    }

    /// Parses a simple declarative grid spritesheet JSON configuration.
    ///
    /// Example format:
    /// ```json
    /// {
    ///   "image_width": 256,
    ///   "image_height": 256,
    ///   "frame_width": 32,
    ///   "frame_height": 32,
    ///   "animations": {
    ///     "idle": { "frames": [0, 1, 2, 3], "fps": 10.0, "loop": true },
    ///     "run": { "frames": [4, 5, 6, 7], "fps": 12.0, "loop": true, "next": "idle" }
    ///   }
    /// }
    /// ```
    pub fn parse_grid_json(json_str: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(json_str).map_err(|e| format!("JSON parse error: {}", e))?;

        let img_w = value
            .get("image_width")
            .or_else(|| value.get("imageWidth"))
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "Missing 'image_width'".to_string())? as f32;
        let img_h = value
            .get("image_height")
            .or_else(|| value.get("imageHeight"))
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "Missing 'image_height'".to_string())? as f32;
        let frame_w = value
            .get("frame_width")
            .or_else(|| value.get("frameWidth"))
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "Missing 'frame_width'".to_string())? as f32;
        let frame_h = value
            .get("frame_height")
            .or_else(|| value.get("frameHeight"))
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "Missing 'frame_height'".to_string())? as f32;

        let cols = (img_w / frame_w).floor() as usize;
        let rows = (img_h / frame_h).floor() as usize;
        let total_frames = cols * rows;

        let mut frames = Vec::with_capacity(total_frames);
        for r in 0..rows {
            for c in 0..cols {
                let x = c as f32 * frame_w;
                let y = r as f32 * frame_h;
                frames.push(AtlasFrame {
                    name: format!("frame_{}", r * cols + c),
                    x,
                    y,
                    w: frame_w,
                    h: frame_h,
                    duration_ms: None,
                });
            }
        }

        let mut tags = Vec::new();
        if let Some(anim_map) = value.get("animations").and_then(|a| a.as_object()) {
            for (anim_name, anim_val) in anim_map {
                if let Some(frame_indices) = anim_val.get("frames").and_then(|f| f.as_array()) {
                    let from = frame_indices.first().and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let to = frame_indices
                        .last()
                        .and_then(|v| v.as_u64())
                        .unwrap_or(from as u64) as usize;
                    let is_loop = anim_val
                        .get("loop")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    let direction = if is_loop { "forward" } else { "once" }.to_string();

                    tags.push(AtlasTag {
                        name: anim_name.clone(),
                        from,
                        to,
                        direction,
                    });
                }
            }
        }

        Ok(TextureAtlas {
            image_size: [img_w, img_h],
            frames,
            tags,
        })
    }

    /// Auto-detects atlas format and parses from JSON string.
    pub fn from_json(json_str: &str) -> Result<Self, String> {
        // Try Aseprite / TexturePacker first
        if let Ok(atlas) = Self::parse_aseprite_json(json_str) {
            if !atlas.frames.is_empty() {
                return Ok(atlas);
            }
        }
        // Fallback to simple grid spritesheet
        Self::parse_grid_json(json_str)
    }

    /// Computes normalized UV offsets and normalized block extent for use in `Sprite`.
    pub fn compute_offsets(
        &self,
        image_width: f32,
        image_height: f32,
    ) -> (Vec<NormVector>, NormExtent) {
        let (tex_w, tex_h) = if self.image_size[0] > 0.0 && self.image_size[1] > 0.0 {
            (self.image_size[0], self.image_size[1])
        } else {
            (image_width.max(1.0), image_height.max(1.0))
        };

        let mut offsets = Vec::with_capacity(self.frames.len());
        let mut first_w = 1.0;
        let mut first_h = 1.0;

        for (i, frame) in self.frames.iter().enumerate() {
            if i == 0 {
                first_w = frame.w;
                first_h = frame.h;
            }
            let u = frame.x / tex_w;
            let v = frame.y / tex_h;
            offsets.push(NormVector::new(n32::new(u, 1.0), n32::new(v, 1.0)));
        }

        let block_w_norm = first_w / tex_w;
        let block_h_norm = first_h / tex_h;
        let block_extent =
            NormExtent::new(n32::new(block_w_norm, 1.0), n32::new(block_h_norm, 1.0));

        (offsets, block_extent)
    }

    /// Builds a configured `SpriteAnimationController` using the parsed tags and frames.
    pub fn build_controller(&self, default_fps: Option<f32>) -> SpriteAnimationController {
        let default_duration_ms = 1000.0 / default_fps.unwrap_or(10.0).max(0.1);
        let mut controller = SpriteAnimationController::new();

        if !self.tags.is_empty() {
            for tag in &self.tags {
                let wrap_mode = match tag.direction.as_str() {
                    "pingpong" => AnimationWrapMode::PingPong,
                    "once" => AnimationWrapMode::Once,
                    _ => AnimationWrapMode::Loop,
                };

                let mut frames = Vec::new();
                let start = tag.from.min(tag.to);
                let end = tag.from.max(tag.to);

                for idx in start..=end {
                    let dur = self
                        .frames
                        .get(idx)
                        .and_then(|f| f.duration_ms)
                        .unwrap_or(default_duration_ms);
                    frames.push(SpriteFrame::new(idx, dur));
                }

                if tag.direction == "reverse" {
                    frames.reverse();
                }

                let clip = AnimationClip {
                    name: tag.name.clone(),
                    frames,
                    wrap_mode,
                    speed: 1.0,
                    next_animation: None,
                };
                controller.add_clip(clip);
            }
        } else if !self.frames.is_empty() {
            // Default linear animation of all frames
            let frames: Vec<SpriteFrame> = (0..self.frames.len())
                .map(|idx| {
                    let dur = self
                        .frames
                        .get(idx)
                        .and_then(|f| f.duration_ms)
                        .unwrap_or(default_duration_ms);
                    SpriteFrame::new(idx, dur)
                })
                .collect();
            let clip = AnimationClip {
                name: "default".to_string(),
                frames,
                wrap_mode: AnimationWrapMode::Loop,
                speed: 1.0,
                next_animation: None,
            };
            controller.add_clip(clip);
        }

        controller
    }
}
