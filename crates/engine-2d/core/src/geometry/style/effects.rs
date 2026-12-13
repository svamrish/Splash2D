use crate::gfx::color::Color;
use crate::math::coords::NormVector;
use crate::math::norm::n32;

#[derive(Clone, Debug, Copy, Default)]
pub struct Shadow {
    pub offset: NormVector,
    pub spread: n32,
    pub color: Color,
}

impl Shadow {
    pub fn new(offset_x: n32, offset_y: n32, spread: n32, color: Color) -> Self {
        Self {
            offset: NormVector::new(offset_x, offset_y),
            spread,
            color,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Glow {
    pub base: Shadow,
}

impl Glow {
    pub fn new(spread: n32, color: Color) -> Self {
        Self {
            base: Shadow::new(n32 { value: 0.0 }, n32 { value: 0.0 }, spread, color),
        }
    }
}
