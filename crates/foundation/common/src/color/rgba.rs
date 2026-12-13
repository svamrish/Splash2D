use std::collections::HashMap;
use std::sync::Mutex;
use std::{fmt, ops};

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};

use crate::animation::lerp::Lerp;
use crate::color::gradient::{AngularGradient, LinearGradient, RadialGradient};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    color: u32,
}

/// Represents different color spaces for interpolation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorSpace {
    RGB,
    HSL,
    HSV,
}

pub static COLOR_CACHE: Lazy<Mutex<HashMap<u32, String>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

fn get_hex(r: u8, g: u8, b: u8, a: u8) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", r, g, b, a)
}

fn get_color_code(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (r as u32) << 24 | (g as u32) << 16 | (b as u32) << 8 | (a as u32)
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color {
            r,
            g,
            b,
            a,
            color: get_color_code(r, g, b, a),
        }
    }

    pub fn hex_to_byte_array(hex: &str) -> [u8; 4] {
        let hex = hex.trim_start_matches('#');
        if hex.len() == 3 || hex.len() == 4 {
            let r_str = &hex[0..1];
            let g_str = &hex[1..2];
            let b_str = &hex[2..3];
            let a_str = if hex.len() == 4 { &hex[3..4] } else { "f" };
            let r = u8::from_str_radix(&format!("{}{}", r_str, r_str), 16).unwrap_or(0);
            let g = u8::from_str_radix(&format!("{}{}", g_str, g_str), 16).unwrap_or(0);
            let b = u8::from_str_radix(&format!("{}{}", b_str, b_str), 16).unwrap_or(0);
            let a = u8::from_str_radix(&format!("{}{}", a_str, a_str), 16).unwrap_or(255);
            return [r, g, b, a];
        }
        let a = if hex.len() == 8 {
            u8::from_str_radix(&hex[6..8], 16).unwrap_or(255)
        } else {
            255
        };
        if hex.len() < 6 || hex.len() > 8 {
            return [0, 0, 0, 255];
        }
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        [r, g, b, a]
    }

    pub fn new_hex(hex: &str) -> Self {
        let [r, g, b, a] = Color::hex_to_byte_array(hex);
        Color::new(r, g, b, a)
    }

    pub fn hex_to_float_array(hex: &str) -> [f32; 4] {
        let [r, g, b, a] = Color::hex_to_byte_array(hex);
        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ]
    }

    /// Creates a color from floating point values (0.0 - 1.0)
    pub fn from_float(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color::new(
            (r.clamp(0.0, 1.0) * 255.0) as u8,
            (g.clamp(0.0, 1.0) * 255.0) as u8,
            (b.clamp(0.0, 1.0) * 255.0) as u8,
            (a.clamp(0.0, 1.0) * 255.0) as u8,
        )
    }

    /// Creates a Color from HSL (Hue, Saturation, Lightness) values
    pub fn from_hsl(h: f32, s: f32, l: f32, a: u8) -> Self {
        let h = h % 360.0;
        let s = s.clamp(0.0, 100.0) / 100.0;
        let l = l.clamp(0.0, 100.0) / 100.0;

        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = l - c / 2.0;

        let (r, g, b) = match h as u32 {
            0..=59 => (c, x, 0.0),
            60..=119 => (x, c, 0.0),
            120..=179 => (0.0, c, x),
            180..=239 => (0.0, x, c),
            240..=299 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        Color::new(
            ((r + m) * 255.0) as u8,
            ((g + m) * 255.0) as u8,
            ((b + m) * 255.0) as u8,
            a,
        )
    }

    /// Converts the color components to floating point values (0.0 - 1.0)
    pub fn to_float(&self) -> (f32, f32, f32, f32) {
        (
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        )
    }

    pub fn to_float_array(&self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    pub fn to_color(color: [u8; 4]) -> Color {
        Color::new(color[0], color[1], color[2], color[3])
    }

    // --- Gradient Extensions on Color ---

    /// Creates a 2-stop linear gradient from this color to `other`.
    pub fn linear_to(&self, other: Color, start: [f32; 2], end: [f32; 2]) -> LinearGradient {
        LinearGradient::new(start, end)
            .add_stop(0.0, *self)
            .add_stop(1.0, other)
    }

    /// Creates a 2-stop radial gradient from this color to `other`.
    pub fn radial_to(&self, other: Color, center: [f32; 2], radius: f32) -> RadialGradient {
        RadialGradient::new(center, radius)
            .add_stop(0.0, *self)
            .add_stop(1.0, other)
    }

    /// Creates a 2-stop angular/conic gradient from this color to `other`.
    pub fn angular_to(&self, other: Color, center: [f32; 2]) -> AngularGradient {
        AngularGradient::new(center)
            .add_stop(0.0, *self)
            .add_stop(1.0, other)
    }
}

impl Lerp for Color {
    #[inline(always)]
    fn lerp(&self, other: &Self, t: f32) -> Self {
        Color::mix(self, other, t)
    }
}

impl Default for Color {
    fn default() -> Self {
        Color::new(0, 0, 0, 255)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut cache = COLOR_CACHE.lock().unwrap();
        if let Some(hex) = cache.get(&self.color) {
            return write!(f, "{}", hex);
        }
        let hex = get_hex(self.r, self.g, self.b, self.a);
        cache.insert(self.color, hex.clone());
        write!(f, "{}", hex)
    }
}

impl ops::Add for Color {
    type Output = Color;

    fn add(self, other: Color) -> Color {
        Color::new(
            self.r.saturating_add(other.r),
            self.g.saturating_add(other.g),
            self.b.saturating_add(other.b),
            self.a.saturating_add(other.a),
        )
    }
}

impl ops::Sub for Color {
    type Output = Color;

    fn sub(self, other: Color) -> Color {
        Color::new(
            self.r.saturating_sub(other.r),
            self.g.saturating_sub(other.g),
            self.b.saturating_sub(other.b),
            self.a.saturating_sub(other.a),
        )
    }
}

impl ops::Mul for Color {
    type Output = Color;

    fn mul(self, other: Color) -> Color {
        Color::from_float(
            (self.r as f32 / 255.0) * (other.r as f32 / 255.0),
            (self.g as f32 / 255.0) * (other.g as f32 / 255.0),
            (self.b as f32 / 255.0) * (other.b as f32 / 255.0),
            (self.a as f32 / 255.0) * (other.a as f32 / 255.0),
        )
    }
}

impl ops::Mul<u8> for Color {
    type Output = Color;

    fn mul(self, other: u8) -> Color {
        Color::new(
            self.r.saturating_mul(other),
            self.g.saturating_mul(other),
            self.b.saturating_mul(other),
            self.a.saturating_mul(other),
        )
    }
}

impl ops::Div for Color {
    type Output = Color;

    fn div(self, other: Color) -> Color {
        Color::new(
            self.r.checked_div(other.r).unwrap_or(0),
            self.g.checked_div(other.g).unwrap_or(0),
            self.b.checked_div(other.b).unwrap_or(0),
            self.a.checked_div(other.a).unwrap_or(0),
        )
    }
}

impl ops::Div<u8> for Color {
    type Output = Color;

    fn div(self, other: u8) -> Color {
        Color::new(
            self.r.checked_div(other).unwrap_or(0),
            self.g.checked_div(other).unwrap_or(0),
            self.b.checked_div(other).unwrap_or(0),
            self.a.checked_div(other).unwrap_or(0),
        )
    }
}
