use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventType {
    // Mouse events
    MouseClick,
    MouseDown,
    MouseUp,
    MouseMove,
    MoveOver,
    MouseOver,
    MouseOut,
    Click,      // Compatibility alias
    StartHover, // Compatibility alias
    EndHover,   // Compatibility alias

    // Keyboard events
    KeyPress,
    KeyDown,
    KeyUp,

    // Physics / interaction events
    Collision,

    // Engine / frame events
    RenderFrame,
}

impl EventType {
    /// Returns a unique bitmask flag (1 << discriminant) for fast zero-allocation checks.
    #[inline(always)]
    pub fn mask(self) -> u16 {
        1 << (self as u8)
    }

    /// Returns canonical normalized event type, mapping aliases to primary variants.
    #[inline]
    pub fn normalize(self) -> Self {
        match self {
            EventType::Click => EventType::MouseClick,
            EventType::StartHover => EventType::MouseOver,
            EventType::EndHover => EventType::MouseOut,
            EventType::MoveOver => EventType::MouseOver,
            other => other,
        }
    }
}
