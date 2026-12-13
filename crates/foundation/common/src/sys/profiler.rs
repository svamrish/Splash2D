use instant::Instant;

/// Performance profiler measuring frames-per-second, elapsed time, and pipeline stage timings.
#[derive(Debug, Clone)]
pub struct FpsProfiler {
    pub fps: f32,
    pub elapsed_time: f32,
    pub profile_times: [f32; 4],
    pub enable_fps: bool,
    last_time: Option<f64>,
    start_time: Option<f64>,
    frames: u32,
    step_t0: Option<Instant>,
    step_t1: Option<Instant>,
    step_t2: Option<Instant>,
    step_t3: Option<Instant>,
}

impl Default for FpsProfiler {
    fn default() -> Self {
        Self::new()
    }
}

impl FpsProfiler {
    pub fn new() -> Self {
        Self {
            fps: 0.0,
            elapsed_time: 0.0,
            profile_times: [0.0; 4],
            enable_fps: false,
            last_time: None,
            start_time: None,
            frames: 0,
            step_t0: None,
            step_t1: None,
            step_t2: None,
            step_t3: None,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enable_fps = enabled;
        if enabled {
            self.last_time = None;
            self.frames = 0;
        } else {
            self.fps = 0.0;
            self.profile_times = [0.0; 4];
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enable_fps
    }

    pub fn reset(&mut self) {
        self.start_time = None;
        self.last_time = None;
        self.frames = 0;
        self.fps = 0.0;
        self.elapsed_time = 0.0;
        self.profile_times = [0.0; 4];
    }

    pub fn begin_step(&mut self, time_ms: f64) -> (bool, f64) {
        let is_first_frame = self.start_time.is_none();
        if is_first_frame {
            self.start_time = Some(time_ms);
            self.last_time = Some(time_ms);
        }
        let elapsed = time_ms - self.start_time.unwrap();
        self.elapsed_time = (elapsed / 1000.0) as f32;

        if self.enable_fps {
            self.step_t0 = Some(Instant::now());
        }
        (is_first_frame, elapsed)
    }

    pub fn mark_transition_done(&mut self) {
        if self.enable_fps {
            self.step_t1 = Some(Instant::now());
        }
    }

    pub fn mark_batch_update_done(&mut self) {
        if self.enable_fps {
            self.step_t2 = Some(Instant::now());
        }
    }

    pub fn mark_step_shapes_done(&mut self) {
        if self.enable_fps {
            self.step_t3 = Some(Instant::now());
        }
    }

    pub fn on_frame_rendered(&mut self) {
        if self.enable_fps {
            self.frames += 1;
        }
    }

    pub fn end_step(&mut self, time_ms: f64) {
        if !self.enable_fps {
            return;
        }
        let t4 = Instant::now();
        if let Some(last) = self.last_time {
            if time_ms - last >= 1000.0 {
                self.fps = (self.frames as f64 * 1000.0 / (time_ms - last)) as f32;
                if let (Some(t0), Some(t1), Some(t2), Some(t3)) =
                    (self.step_t0, self.step_t1, self.step_t2, self.step_t3)
                {
                    self.profile_times = [
                        (t1 - t0).as_secs_f32() * 1000.0,
                        (t2 - t1).as_secs_f32() * 1000.0,
                        (t3 - t2).as_secs_f32() * 1000.0,
                        (t4 - t3).as_secs_f32() * 1000.0,
                    ];
                    log::info!(
                        "[PROFILE] FPS: {:.1} | trans: {:?} | update_batch: {:?} | step_shapes: {:?} | render: {:?}",
                        self.fps,
                        t1 - t0,
                        t2 - t1,
                        t3 - t2,
                        t4 - t3
                    );
                }
                self.frames = 0;
                self.last_time = Some(time_ms);
            }
        } else {
            self.last_time = Some(time_ms);
        }
    }

    pub fn profile_breakdown(&self) -> String {
        format!(
            "FPS: {:.1} | trans: {:.2}ms | update: {:.2}ms | write: {:.2}ms | render: {:.2}ms",
            self.fps,
            self.profile_times[0],
            self.profile_times[1],
            self.profile_times[2],
            self.profile_times[3]
        )
    }
}
