use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};

use crate::color::rgba::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorConstants {
    pub fill_color: Color,
    pub stroke_color: Color,
    pub background_color: Color,
}

impl ColorConstants {
    pub fn new() -> Self {
        ColorConstants {
            fill_color: Color::new(0x00, 0xaf, 0xaf, 0xff),
            stroke_color: Color::new(0x00, 0x00, 0x00, 0xff),
            background_color: Color::new(0x0f, 0x17, 0x2a, 0xff),
        }
    }
}

impl Default for ColorConstants {
    fn default() -> Self {
        Self::new()
    }
}

pub static COLOR_CONSTANTS: Lazy<ColorConstants> = Lazy::new(ColorConstants::default);

// Constants exposed for backward compatibility and ease of use
pub static DEFAULT_FILL_COLOR: Lazy<Color> = Lazy::new(|| COLOR_CONSTANTS.fill_color);

pub static DEFAULT_STROKE_COLOR: Lazy<Color> = Lazy::new(|| COLOR_CONSTANTS.stroke_color);

pub static DEFAULT_VIEWPORT_BG_COLOR: Lazy<Color> = Lazy::new(|| COLOR_CONSTANTS.background_color);

pub static BLACK_COLOR: Lazy<Color> = Lazy::new(|| Color::new(0x00, 0x00, 0x00, 0xff));

pub static WHITE_COLOR: Lazy<Color> = Lazy::new(|| Color::new(0xff, 0xff, 0xff, 0xff));
