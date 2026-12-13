use serde::{Deserialize, Serialize};

use crate::color::rgba::Color;

/// Represents different blending modes for colors
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
}

impl Color {
    pub fn mix(color1: &Color, color2: &Color, progress: f32) -> Color {
        let (r1, g1, b1, a1) = color1.to_float();
        let (r2, g2, b2, a2) = color2.to_float();

        // Linear interpolation of RGB components
        let r = r1 + (r2 - r1) * progress;
        let g = g1 + (g2 - g1) * progress;
        let b = b1 + (b2 - b1) * progress;
        let a = a1 + (a2 - a1) * progress;

        Color::from_float(r, g, b, a)
    }

    /// Calculates the relative luminance of the color (used for contrast calculations)
    pub fn relative_luminance(&self) -> f32 {
        let (r, g, b, _) = self.to_float();

        // Convert to linear RGB
        let r_linear = if r <= 0.03928 {
            r / 12.92
        } else {
            ((r + 0.055) / 1.055).powf(2.4)
        };
        let g_linear = if g <= 0.03928 {
            g / 12.92
        } else {
            ((g + 0.055) / 1.055).powf(2.4)
        };
        let b_linear = if b <= 0.03928 {
            b / 12.92
        } else {
            ((b + 0.055) / 1.055).powf(2.4)
        };

        // Calculate luminance
        0.2126 * r_linear + 0.7152 * g_linear + 0.0722 * b_linear
    }

    /// Calculates the contrast ratio between this color and another color
    pub fn contrast_ratio(&self, other: &Color) -> f32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();

        let (lighter, darker) = if l1 > l2 { (l1, l2) } else { (l2, l1) };

        (lighter + 0.05) / (darker + 0.05)
    }

    /// Returns whether the color meets WCAG contrast requirements
    pub fn meets_wcag_aa(&self, background: &Color) -> bool {
        let ratio = self.contrast_ratio(background);
        ratio >= 4.5
    }

    /// Blends this color with another color using the specified blend mode
    pub fn blend(&self, other: &Color, mode: BlendMode) -> Color {
        let (r1, g1, b1, a1) = self.to_float();
        let (r2, g2, b2, a2) = other.to_float();

        let result = match mode {
            BlendMode::Normal => (r2, g2, b2),
            BlendMode::Multiply => (r1 * r2, g1 * g2, b1 * b2),
            BlendMode::Screen => (
                1.0 - (1.0 - r1) * (1.0 - r2),
                1.0 - (1.0 - g1) * (1.0 - g2),
                1.0 - (1.0 - b1) * (1.0 - b2),
            ),
            BlendMode::Overlay => (
                if r1 < 0.5 {
                    2.0 * r1 * r2
                } else {
                    1.0 - 2.0 * (1.0 - r1) * (1.0 - r2)
                },
                if g1 < 0.5 {
                    2.0 * g1 * g2
                } else {
                    1.0 - 2.0 * (1.0 - g1) * (1.0 - g2)
                },
                if b1 < 0.5 {
                    2.0 * b1 * b2
                } else {
                    1.0 - 2.0 * (1.0 - b1) * (1.0 - b2)
                },
            ),
            BlendMode::Darken => (r1.min(r2), g1.min(g2), b1.min(b2)),
            BlendMode::Lighten => (r1.max(r2), g1.max(g2), b1.max(b2)),
            BlendMode::ColorDodge => (
                if r2 == 1.0 {
                    1.0
                } else {
                    (r1 / (1.0 - r2)).min(1.0)
                },
                if g2 == 1.0 {
                    1.0
                } else {
                    (g1 / (1.0 - g2)).min(1.0)
                },
                if b2 == 1.0 {
                    1.0
                } else {
                    (b1 / (1.0 - b2)).min(1.0)
                },
            ),
            BlendMode::ColorBurn => (
                if r2 == 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - r1) / r2).min(1.0)
                },
                if g2 == 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - g1) / g2).min(1.0)
                },
                if b2 == 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - b1) / b2).min(1.0)
                },
            ),
        };

        // Alpha compositing
        let a_out = a1 + a2 * (1.0 - a1);
        Color::from_float(result.0, result.1, result.2, a_out)
    }

    /// Converts the Color to HSL values
    pub fn to_hsl(&self) -> (f32, f32, f32) {
        let (r, g, b, _) = self.to_float();
        let max = r.max(g.max(b));
        let min = r.min(g.min(b));
        let delta = max - min;

        let h = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };

        let h = h.rem_euclid(360.0);
        let l = (max + min) / 2.0;
        let s = if delta == 0.0 {
            0.0
        } else {
            delta / (1.0 - (2.0 * l - 1.0).abs())
        };

        (h, s * 100.0, l * 100.0)
    }

    /// Generates a complementary color
    pub fn complementary(&self) -> Color {
        let (h, s, l) = self.to_hsl();
        Color::from_hsl((h + 180.0) % 360.0, s, l, self.a)
    }

    /// Generates a triadic color scheme
    pub fn triadic(&self) -> [Color; 3] {
        let (h, s, l) = self.to_hsl();
        [
            *self,
            Color::from_hsl((h + 120.0) % 360.0, s, l, self.a),
            Color::from_hsl((h + 240.0) % 360.0, s, l, self.a),
        ]
    }

    /// Generates an analogous color scheme
    pub fn analogous(&self) -> [Color; 3] {
        let (h, s, l) = self.to_hsl();
        [
            Color::from_hsl((h - 30.0).rem_euclid(360.0), s, l, self.a),
            *self,
            Color::from_hsl((h + 30.0) % 360.0, s, l, self.a),
        ]
    }
}
