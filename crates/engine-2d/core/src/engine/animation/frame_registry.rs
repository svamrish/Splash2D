use std::cell::RefCell;
use std::rc::Rc;

/// Opaque identifier returned when registering an animation frame listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameCallbackId(pub u32);

/// Lifecycle point inside a Splash animation frame at which a listener runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FramePhase {
    /// Runs before `Renderer::step(time)` so mutations take effect on the current frame.
    #[default]
    PreRender,
    /// Runs after `Renderer::step(time)` for profiling or post-frame inspection.
    PostRender,
}

/// Immutable timing payload emitted to animation frame listeners on each tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationFrameEvent {
    pub timestamp_ms: f64,
    pub delta_ms: f64,
    pub frame_index: u64,
}

/// Shared callback handle stored inside [`AnimationFrameRegistry`].
pub type FrameCallback = Rc<RefCell<dyn FnMut(AnimationFrameEvent)>>;

struct FrameEntry {
    id: FrameCallbackId,
    phase: FramePhase,
    once: bool,
    callback: FrameCallback,
}

/// Engine-agnostic, re-entrancy-safe registry for animation frame callbacks.
///
/// Callbacks are snapshotted via [`Self::take_callbacks_for_phase`] so callers
/// drop the registry borrow *before* invoking listeners. This allows listeners
/// to safely mutate scene state, register new listeners, or unregister
/// themselves without triggering `RefCell` borrow conflicts.
pub struct AnimationFrameRegistry {
    next_id: u32,
    entries: Vec<FrameEntry>,
    last_timestamp_ms: Option<f64>,
    frame_index: u64,
}

impl Default for AnimationFrameRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl AnimationFrameRegistry {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            entries: Vec::new(),
            last_timestamp_ms: None,
            frame_index: 0,
        }
    }

    fn alloc_id(&mut self) -> FrameCallbackId {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        FrameCallbackId(id)
    }

    /// Registers a recurring callback invoked on every animation frame in `phase`.
    pub fn register(&mut self, phase: FramePhase, callback: FrameCallback) -> FrameCallbackId {
        let id = self.alloc_id();
        self.entries.push(FrameEntry {
            id,
            phase,
            once: false,
            callback,
        });
        id
    }

    /// Registers a one-shot callback invoked on the next animation frame in `phase`
    /// and automatically removed prior to execution (mirrors `requestAnimationFrame`).
    pub fn register_once(&mut self, phase: FramePhase, callback: FrameCallback) -> FrameCallbackId {
        let id = self.alloc_id();
        self.entries.push(FrameEntry {
            id,
            phase,
            once: true,
            callback,
        });
        id
    }

    /// Unregisters a previously registered callback by ID. Returns `true` if found.
    pub fn unregister(&mut self, id: FrameCallbackId) -> bool {
        if let Some(pos) = self.entries.iter().position(|entry| entry.id == id) {
            self.entries.remove(pos);
            true
        } else {
            false
        }
    }

    /// Removes all registered callbacks.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Advances frame timing state and constructs the [`AnimationFrameEvent`] for this tick.
    pub fn begin_frame(&mut self, timestamp_ms: f64) -> AnimationFrameEvent {
        let delta_ms = match self.last_timestamp_ms {
            Some(prev) if timestamp_ms >= prev => (timestamp_ms - prev).min(250.0),
            _ => 0.0,
        };
        self.last_timestamp_ms = Some(timestamp_ms);
        let event = AnimationFrameEvent {
            timestamp_ms,
            delta_ms,
            frame_index: self.frame_index,
        };
        self.frame_index = self.frame_index.wrapping_add(1);
        event
    }

    /// Snapshots all callbacks scheduled for `phase`, removing one-shot entries
    /// immediately so the caller can drop any borrow on `self` before invoking them.
    pub fn take_callbacks_for_phase(
        &mut self,
        phase: FramePhase,
    ) -> Vec<(FrameCallbackId, FrameCallback)> {
        if self.entries.is_empty() {
            return Vec::new();
        }

        let mut out = Vec::with_capacity(self.entries.len());
        let mut idx = 0;
        while idx < self.entries.len() {
            if self.entries[idx].phase == phase {
                if self.entries[idx].once {
                    let entry = self.entries.remove(idx);
                    out.push((entry.id, entry.callback));
                    continue;
                } else {
                    out.push((self.entries[idx].id, Rc::clone(&self.entries[idx].callback)));
                }
            }
            idx += 1;
        }
        out
    }

    /// Convenience helper for standalone/native runners where `registry` is wrapped
    /// in an `Rc<RefCell<Self>>`: snapshots callbacks, drops the borrow, then invokes them.
    pub fn dispatch_phase(
        registry: &Rc<RefCell<Self>>,
        phase: FramePhase,
        event: AnimationFrameEvent,
    ) {
        let callbacks = registry.borrow_mut().take_callbacks_for_phase(phase);
        for (_id, cb) in callbacks {
            if let Ok(mut func) = cb.try_borrow_mut() {
                (func)(event);
            }
        }
    }
}
