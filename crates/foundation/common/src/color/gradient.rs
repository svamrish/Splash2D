use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use crate::color::rgba::Color;

/// A 1D color stop along a gradient, pairing a normalized offset (`0.0..=1.0`) with a [`Color`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorStop {
    pub offset: f32,
    pub color: Color,
}

impl ColorStop {
    pub fn new(offset: f32, color: Color) -> Self {
        Self { offset, color }
    }

    pub fn from_hex(offset: f32, hex: &str) -> Self {
        Self {
            offset,
            color: Color::new_hex(hex),
        }
    }
}

/// A 2D area color stop placed at normalized `(u, v)` coordinates in `[0.0, 1.0] x [0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LatticeStop {
    pub u: f32,
    pub v: f32,
    pub color: Color,
}

impl LatticeStop {
    pub fn new(u: f32, v: f32, color: Color) -> Self {
        Self { u, v, color }
    }

    pub fn from_hex(u: f32, v: f32, hex: &str) -> Self {
        Self {
            u,
            v,
            color: Color::new_hex(hex),
        }
    }
}

/// How colors are spread outside the gradient bounds (`t < 0.0` or `t > 1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SpreadMode {
    /// Clamps to the start or end color stop (default).
    #[default]
    Pad,
    /// Repeats the gradient cyclically from `0.0` to `1.0`.
    Repeat,
    /// Oscillates back and forth (ping-pong / mirror).
    Reflect,
}

/// Color space used for gradient interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum GradientInterpolation {
    #[default]
    Srgb,
    LinearRgb,
    Hsl,
}

/// Surface interpolation kernel used by [`LatticeGradient`] across each 2D cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum LatticeInterpolation {
    /// Classic piecewise bilinear interpolation across each lattice cell.
    Bilinear,
    /// Cubic Hermite smoothstep (`t^2 * (3 - 2t)`) per cell for crease-free mesh blends.
    #[default]
    Smooth,
}

/// Maps an arbitrary coordinate `t` into `[0.0, 1.0]` according to [`SpreadMode`].
#[inline]
pub fn apply_spread(t: f32, spread: SpreadMode) -> f32 {
    if !t.is_finite() {
        return 0.0;
    }
    match spread {
        SpreadMode::Pad => t.clamp(0.0, 1.0),
        SpreadMode::Repeat => t.rem_euclid(1.0),
        SpreadMode::Reflect => {
            let t_mod = t.rem_euclid(2.0);
            if t_mod > 1.0 {
                2.0 - t_mod
            } else {
                t_mod
            }
        }
    }
}

/// Interpolates two colors by `alpha` (`0.0..=1.0`) in the specified [`GradientInterpolation`] space.
pub fn mix_colors(c0: Color, c1: Color, alpha: f32, interpolation: GradientInterpolation) -> Color {
    let alpha = alpha.clamp(0.0, 1.0);
    match interpolation {
        GradientInterpolation::Srgb => Color::mix(&c0, &c1, alpha),
        GradientInterpolation::LinearRgb => {
            let (r0, g0, b0, a0) = c0.to_float();
            let (r1, g1, b1, a1) = c1.to_float();

            let to_linear = |c: f32| c.powf(2.2);
            let to_gamma = |c: f32| c.powf(1.0 / 2.2);

            let r = to_gamma(to_linear(r0) + (to_linear(r1) - to_linear(r0)) * alpha);
            let g = to_gamma(to_linear(g0) + (to_linear(g1) - to_linear(g0)) * alpha);
            let b = to_gamma(to_linear(b0) + (to_linear(b1) - to_linear(b0)) * alpha);
            let a = a0 + (a1 - a0) * alpha;

            Color::from_float(r, g, b, a)
        }
        GradientInterpolation::Hsl => {
            let (h0, s0_val, l0): (f32, f32, f32) = c0.to_hsl();
            let (h1, s1_val, l1): (f32, f32, f32) = c1.to_hsl();

            let mut diff = (h1 - h0).rem_euclid(360.0);
            if diff > 180.0 {
                diff -= 360.0;
            }
            let h = (h0 + diff * alpha).rem_euclid(360.0);
            let s = s0_val + (s1_val - s0_val) * alpha;
            let l = l0 + (l1 - l0) * alpha;
            let a = (c0.a as f32 + (c1.a as f32 - c0.a as f32) * alpha).round() as u8;

            Color::from_hsl(h, s, l, a)
        }
    }
}

/// Helper function to interpolate across a sorted slice of color stops.
pub fn interpolate_stops(
    stops: &[ColorStop],
    t: f32,
    spread: SpreadMode,
    interpolation: GradientInterpolation,
) -> Color {
    if stops.is_empty() {
        return Color::default();
    }
    if stops.len() == 1 {
        return stops[0].color;
    }

    let t_mapped = apply_spread(t, spread);

    if t_mapped <= stops[0].offset {
        return stops[0].color;
    }
    if t_mapped >= stops.last().unwrap().offset {
        return stops.last().unwrap().color;
    }

    for i in 0..stops.len() - 1 {
        let s0 = &stops[i];
        let s1 = &stops[i + 1];

        if t_mapped >= s0.offset && t_mapped <= s1.offset {
            let span = s1.offset - s0.offset;
            let alpha = if span <= 1e-6 {
                0.0
            } else {
                (t_mapped - s0.offset) / span
            };
            return mix_colors(s0.color, s1.color, alpha, interpolation);
        }
    }

    stops.last().unwrap().color
}

fn sort_stops(stops: &mut [ColorStop]) {
    stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
}

fn rasterize_area<F>(width: usize, height: usize, mut sampler: F) -> Vec<Color>
where
    F: FnMut(f32, f32) -> Color,
{
    let w = width.max(1);
    let h = height.max(1);
    let mut out = Vec::with_capacity(w * h);
    let denom_x = if w > 1 { (w - 1) as f32 } else { 1.0 };
    let denom_y = if h > 1 { (h - 1) as f32 } else { 1.0 };
    for row in 0..h {
        let v = if h > 1 { row as f32 / denom_y } else { 0.5 };
        for col in 0..w {
            let u = if w > 1 { col as f32 / denom_x } else { 0.5 };
            out.push(sampler(u, v));
        }
    }
    out
}

fn colors_to_rgba_bytes(colors: &[Color]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(colors.len() * 4);
    for c in colors {
        bytes.extend_from_slice(&[c.r, c.g, c.b, c.a]);
    }
    bytes
}

/// A linear gradient transitioning colors along a vector between `start` and `end`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearGradient {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub stops: Vec<ColorStop>,
    pub spread: SpreadMode,
    pub interpolation: GradientInterpolation,
}

impl LinearGradient {
    pub fn new(start: [f32; 2], end: [f32; 2]) -> Self {
        Self {
            start,
            end,
            stops: Vec::new(),
            spread: SpreadMode::default(),
            interpolation: GradientInterpolation::default(),
        }
    }

    /// Creates a linear gradient spanning the unit `[0, 1] x [0, 1]` area at `angle_deg`
    /// (`0°` = left-to-right, `90°` = top-to-bottom, `45°` = top-left to bottom-right).
    pub fn from_angle(angle_deg: f32) -> Self {
        let rad = angle_deg.to_radians();
        let dx = rad.cos() * 0.5;
        let dy = rad.sin() * 0.5;
        Self::new([0.5 - dx, 0.5 - dy], [0.5 + dx, 0.5 + dy])
    }

    pub fn with_stops(mut self, mut stops: Vec<ColorStop>) -> Self {
        sort_stops(&mut stops);
        self.stops = stops;
        self
    }

    pub fn add_stop(mut self, offset: f32, color: Color) -> Self {
        self.stops.push(ColorStop::new(offset, color));
        sort_stops(&mut self.stops);
        self
    }

    pub fn add_stop_hex(self, offset: f32, hex: &str) -> Self {
        self.add_stop(offset, Color::new_hex(hex))
    }

    /// Updates an existing stop by index and re-sorts stops by offset.
    pub fn set_stop(&mut self, index: usize, offset: f32, color: Color) -> bool {
        if let Some(stop) = self.stops.get_mut(index) {
            stop.offset = offset;
            stop.color = color;
            sort_stops(&mut self.stops);
            true
        } else {
            false
        }
    }

    /// Removes a color stop at `index`, returning it if present.
    pub fn remove_stop(&mut self, index: usize) -> Option<ColorStop> {
        if index < self.stops.len() {
            Some(self.stops.remove(index))
        } else {
            None
        }
    }

    pub fn clear_stops(&mut self) {
        self.stops.clear();
    }

    pub fn stops(&self) -> &[ColorStop] {
        &self.stops
    }

    pub fn with_spread(mut self, spread: SpreadMode) -> Self {
        self.spread = spread;
        self
    }

    pub fn with_interpolation(mut self, interpolation: GradientInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    pub fn sample(&self, t: f32) -> Color {
        interpolate_stops(&self.stops, t, self.spread, self.interpolation)
    }

    pub fn sample_at(&self, x: f32, y: f32) -> Color {
        let dx = self.end[0] - self.start[0];
        let dy = self.end[1] - self.start[1];
        let len_sq = dx * dx + dy * dy;

        let t = if len_sq <= 1e-8 {
            0.0
        } else {
            let px = x - self.start[0];
            let py = y - self.start[1];
            (px * dx + py * dy) / len_sq
        };

        self.sample(t)
    }

    pub fn generate_lut(&self, size: usize) -> Vec<Color> {
        let count = size.max(2);
        (0..count)
            .map(|i| {
                let t = i as f32 / (count - 1) as f32;
                self.sample(t)
            })
            .collect()
    }

    /// Samples this gradient across a normalized `[0, 1] x [0, 1]` area in row-major order.
    pub fn sample_area(&self, width: usize, height: usize) -> Vec<Color> {
        rasterize_area(width, height, |u, v| self.sample_at(u, v))
    }

    /// Rasterizes this gradient across `[0, 1] x [0, 1]` into packed RGBA8 bytes.
    pub fn to_rgba_bytes(&self, width: usize, height: usize) -> Vec<u8> {
        colors_to_rgba_bytes(&self.sample_area(width, height))
    }
}

/// A radial gradient transitioning colors outward from a center (or focal) point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RadialGradient {
    pub center: [f32; 2],
    pub radius: f32,
    pub focal_point: Option<[f32; 2]>,
    pub stops: Vec<ColorStop>,
    pub spread: SpreadMode,
    pub interpolation: GradientInterpolation,
}

impl RadialGradient {
    pub fn new(center: [f32; 2], radius: f32) -> Self {
        Self {
            center,
            radius,
            focal_point: None,
            stops: Vec::new(),
            spread: SpreadMode::default(),
            interpolation: GradientInterpolation::default(),
        }
    }

    pub fn with_focal(mut self, focal: [f32; 2]) -> Self {
        self.focal_point = Some(focal);
        self
    }

    pub fn with_stops(mut self, mut stops: Vec<ColorStop>) -> Self {
        sort_stops(&mut stops);
        self.stops = stops;
        self
    }

    pub fn add_stop(mut self, offset: f32, color: Color) -> Self {
        self.stops.push(ColorStop::new(offset, color));
        sort_stops(&mut self.stops);
        self
    }

    pub fn add_stop_hex(self, offset: f32, hex: &str) -> Self {
        self.add_stop(offset, Color::new_hex(hex))
    }

    pub fn set_stop(&mut self, index: usize, offset: f32, color: Color) -> bool {
        if let Some(stop) = self.stops.get_mut(index) {
            stop.offset = offset;
            stop.color = color;
            sort_stops(&mut self.stops);
            true
        } else {
            false
        }
    }

    pub fn remove_stop(&mut self, index: usize) -> Option<ColorStop> {
        if index < self.stops.len() {
            Some(self.stops.remove(index))
        } else {
            None
        }
    }

    pub fn clear_stops(&mut self) {
        self.stops.clear();
    }

    pub fn stops(&self) -> &[ColorStop] {
        &self.stops
    }

    pub fn with_spread(mut self, spread: SpreadMode) -> Self {
        self.spread = spread;
        self
    }

    pub fn with_interpolation(mut self, interpolation: GradientInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    pub fn sample(&self, t: f32) -> Color {
        interpolate_stops(&self.stops, t, self.spread, self.interpolation)
    }

    pub fn sample_at(&self, x: f32, y: f32) -> Color {
        if self.radius <= 1e-8 {
            return self.sample(0.0);
        }

        let t = if let Some([fx, fy]) = self.focal_point {
            let [cx, cy] = self.center;
            let fdx = fx - cx;
            let fdy = fy - cy;
            let f_dist_sq = fdx * fdx + fdy * fdy;
            if f_dist_sq <= 1e-10 {
                ((x - cx).hypot(y - cy)) / self.radius
            } else {
                // Clamp focal point inside outer circle to keep the quadratic well-defined
                let max_f = self.radius * 0.999;
                let (efx, efy) = if f_dist_sq > max_f * max_f {
                    let s = max_f / f_dist_sq.sqrt();
                    (cx + fdx * s, cy + fdy * s)
                } else {
                    (fx, fy)
                };
                // Solve |(F + s*(P - F)) - C|^2 = R^2 for positive s, then t = 1 / s
                let px = x - efx;
                let py = y - efy;
                let p_len_sq = px * px + py * py;
                if p_len_sq <= 1e-10 {
                    0.0
                } else {
                    let ox = efx - cx;
                    let oy = efy - cy;
                    let b = ox * px + oy * py;
                    let c = ox * ox + oy * oy - self.radius * self.radius;
                    let disc = (b * b - p_len_sq * c).max(0.0);
                    let s = (-b + disc.sqrt()) / p_len_sq;
                    if s > 1e-8 {
                        1.0 / s
                    } else {
                        1.0
                    }
                }
            }
        } else {
            let dx = x - self.center[0];
            let dy = y - self.center[1];
            (dx * dx + dy * dy).sqrt() / self.radius
        };

        self.sample(t)
    }

    pub fn generate_lut(&self, size: usize) -> Vec<Color> {
        let count = size.max(2);
        (0..count)
            .map(|i| {
                let t = i as f32 / (count - 1) as f32;
                self.sample(t)
            })
            .collect()
    }

    /// Samples this radial gradient across a normalized `[0, 1] x [0, 1]` area in row-major order.
    pub fn sample_area(&self, width: usize, height: usize) -> Vec<Color> {
        rasterize_area(width, height, |u, v| self.sample_at(u, v))
    }

    /// Rasterizes this radial gradient across `[0, 1] x [0, 1]` into packed RGBA8 bytes.
    pub fn to_rgba_bytes(&self, width: usize, height: usize) -> Vec<u8> {
        colors_to_rgba_bytes(&self.sample_area(width, height))
    }
}

/// An angular (conic / sweep) gradient transitioning colors around a center point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AngularGradient {
    pub center: [f32; 2],
    pub start_angle: f32,
    pub end_angle: f32,
    pub stops: Vec<ColorStop>,
    pub spread: SpreadMode,
    pub interpolation: GradientInterpolation,
}

impl AngularGradient {
    pub fn new(center: [f32; 2]) -> Self {
        Self {
            center,
            start_angle: 0.0,
            end_angle: 2.0 * PI,
            stops: Vec::new(),
            spread: SpreadMode::default(),
            interpolation: GradientInterpolation::default(),
        }
    }

    pub fn with_angles(mut self, start_angle: f32, end_angle: f32) -> Self {
        self.start_angle = start_angle;
        self.end_angle = end_angle;
        self
    }

    pub fn with_stops(mut self, mut stops: Vec<ColorStop>) -> Self {
        sort_stops(&mut stops);
        self.stops = stops;
        self
    }

    pub fn add_stop(mut self, offset: f32, color: Color) -> Self {
        self.stops.push(ColorStop::new(offset, color));
        sort_stops(&mut self.stops);
        self
    }

    pub fn add_stop_hex(self, offset: f32, hex: &str) -> Self {
        self.add_stop(offset, Color::new_hex(hex))
    }

    pub fn set_stop(&mut self, index: usize, offset: f32, color: Color) -> bool {
        if let Some(stop) = self.stops.get_mut(index) {
            stop.offset = offset;
            stop.color = color;
            sort_stops(&mut self.stops);
            true
        } else {
            false
        }
    }

    pub fn remove_stop(&mut self, index: usize) -> Option<ColorStop> {
        if index < self.stops.len() {
            Some(self.stops.remove(index))
        } else {
            None
        }
    }

    pub fn clear_stops(&mut self) {
        self.stops.clear();
    }

    pub fn stops(&self) -> &[ColorStop] {
        &self.stops
    }

    pub fn with_spread(mut self, spread: SpreadMode) -> Self {
        self.spread = spread;
        self
    }

    pub fn with_interpolation(mut self, interpolation: GradientInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    pub fn sample(&self, t: f32) -> Color {
        interpolate_stops(&self.stops, t, self.spread, self.interpolation)
    }

    pub fn sample_at(&self, x: f32, y: f32) -> Color {
        let dx = x - self.center[0];
        let dy = y - self.center[1];
        let theta = dy.atan2(dx).rem_euclid(2.0 * PI);

        let sweep = self.end_angle - self.start_angle;
        let t = if sweep.abs() <= 1e-8 {
            0.0
        } else {
            (theta - self.start_angle).rem_euclid(2.0 * PI) / sweep
        };

        self.sample(t)
    }

    pub fn generate_lut(&self, size: usize) -> Vec<Color> {
        let count = size.max(2);
        (0..count)
            .map(|i| {
                let t = i as f32 / (count - 1) as f32;
                self.sample(t)
            })
            .collect()
    }

    pub fn sample_area(&self, width: usize, height: usize) -> Vec<Color> {
        rasterize_area(width, height, |u, v| self.sample_at(u, v))
    }

    pub fn to_rgba_bytes(&self, width: usize, height: usize) -> Vec<u8> {
        colors_to_rgba_bytes(&self.sample_area(width, height))
    }
}

/// A 2D lattice (mesh) gradient managing color stops across a normalized `[0, 1] x [0, 1]` area.
///
/// Supports two modes seamlessly:
/// - **Structured lattice grid** (`cols >= 2`, `rows >= 2`): an `M x N` grid of color stops
///   positioned along `x_stops` and `y_stops` (uniform or custom offsets), evaluated with
///   [`LatticeInterpolation::Bilinear`] or [`LatticeInterpolation::Smooth`] (Hermite smoothstep).
/// - **Freeform area stops** (`LatticeGradient::from_stops`): arbitrary `(u, v, color)` stops
///   placed anywhere across the 2D area, blended smoothly via inverse-distance weighting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatticeGradient {
    pub cols: usize,
    pub rows: usize,
    pub x_stops: Vec<f32>,
    pub y_stops: Vec<f32>,
    pub stops: Vec<LatticeStop>,
    pub spread: SpreadMode,
    pub interpolation: GradientInterpolation,
    pub lattice_interpolation: LatticeInterpolation,
}

impl LatticeGradient {
    /// Creates a uniform `cols x rows` lattice gradient across `[0, 1] x [0, 1]`.
    /// `colors` is row-major (`row * cols + col`). Missing colors fall back to the last color
    /// or opaque black if empty.
    pub fn new(cols: usize, rows: usize, colors: Vec<Color>) -> Self {
        let cols = cols.max(2);
        let rows = rows.max(2);
        let x_stops: Vec<f32> = (0..cols).map(|c| c as f32 / (cols - 1) as f32).collect();
        let y_stops: Vec<f32> = (0..rows).map(|r| r as f32 / (rows - 1) as f32).collect();
        Self::from_axes(x_stops, y_stops, colors)
    }

    /// Creates a structured lattice gradient with explicit non-uniform `x_stops` and `y_stops`.
    pub fn from_axes(mut x_stops: Vec<f32>, mut y_stops: Vec<f32>, colors: Vec<Color>) -> Self {
        if x_stops.len() < 2 {
            x_stops = vec![0.0, 1.0];
        }
        if y_stops.len() < 2 {
            y_stops = vec![0.0, 1.0];
        }
        x_stops.sort_by(|a, b| a.total_cmp(b));
        y_stops.sort_by(|a, b| a.total_cmp(b));

        let cols = x_stops.len();
        let rows = y_stops.len();
        let fallback = colors.last().copied().unwrap_or_default();
        let mut stops = Vec::with_capacity(cols * rows);
        for (r, &v) in y_stops.iter().enumerate() {
            for (c, &u) in x_stops.iter().enumerate() {
                let color = colors.get(r * cols + c).copied().unwrap_or(fallback);
                stops.push(LatticeStop::new(u, v, color));
            }
        }

        Self {
            cols,
            rows,
            x_stops,
            y_stops,
            stops,
            spread: SpreadMode::default(),
            interpolation: GradientInterpolation::default(),
            lattice_interpolation: LatticeInterpolation::default(),
        }
    }

    /// Creates a freeform 2D area gradient from arbitrary `(u, v, color)` stops across `[0, 1] x [0, 1]`.
    pub fn from_stops(stops: Vec<LatticeStop>) -> Self {
        Self {
            cols: 0,
            rows: 0,
            x_stops: Vec::new(),
            y_stops: Vec::new(),
            stops,
            spread: SpreadMode::default(),
            interpolation: GradientInterpolation::default(),
            lattice_interpolation: LatticeInterpolation::default(),
        }
    }

    /// Returns `true` when this lattice uses a structured `cols x rows` grid.
    #[inline]
    pub fn is_structured(&self) -> bool {
        self.cols >= 2
            && self.rows >= 2
            && self.x_stops.len() == self.cols
            && self.y_stops.len() == self.rows
            && self.stops.len() == self.cols * self.rows
    }

    /// Returns the color stop at grid intersection `(col, row)` for a structured lattice.
    pub fn node(&self, col: usize, row: usize) -> Option<&LatticeStop> {
        if self.is_structured() && col < self.cols && row < self.rows {
            self.stops.get(row * self.cols + col)
        } else {
            None
        }
    }

    /// Updates the color at grid intersection `(col, row)` for a structured lattice.
    pub fn set_node(&mut self, col: usize, row: usize, color: Color) -> bool {
        if self.is_structured() && col < self.cols && row < self.rows {
            self.stops[row * self.cols + col].color = color;
            true
        } else {
            false
        }
    }

    /// Moves column `col`'s normalized `u` position and syncs stop coordinates.
    pub fn set_column_offset(&mut self, col: usize, u: f32) -> bool {
        if !self.is_structured() || col >= self.cols {
            return false;
        }
        let u = u.clamp(0.0, 1.0);
        self.x_stops[col] = u;
        for row in 0..self.rows {
            self.stops[row * self.cols + col].u = u;
        }
        true
    }

    /// Moves row `row`'s normalized `v` position and syncs stop coordinates.
    pub fn set_row_offset(&mut self, row: usize, v: f32) -> bool {
        if !self.is_structured() || row >= self.rows {
            return false;
        }
        let v = v.clamp(0.0, 1.0);
        self.y_stops[row] = v;
        for col in 0..self.cols {
            self.stops[row * self.cols + col].v = v;
        }
        true
    }

    /// Adds a 2D area stop at `(u, v)`.
    ///
    /// If this gradient is a structured grid and `(u, v)` matches an existing grid node,
    /// that node's color is updated in-place; otherwise the gradient transitions to
    /// freeform area-stop mode retaining all existing stops plus the new stop.
    pub fn add_stop(mut self, u: f32, v: f32, color: Color) -> Self {
        let u = u.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        if let Some(existing) = self
            .stops
            .iter_mut()
            .find(|s| (s.u - u).abs() <= 1e-5 && (s.v - v).abs() <= 1e-5)
        {
            existing.color = color;
            return self;
        }
        self.cols = 0;
        self.rows = 0;
        self.x_stops.clear();
        self.y_stops.clear();
        self.stops.push(LatticeStop::new(u, v, color));
        self
    }

    pub fn add_stop_hex(self, u: f32, v: f32, hex: &str) -> Self {
        self.add_stop(u, v, Color::new_hex(hex))
    }

    /// Removes a stop by index (transitions a structured lattice to freeform mode).
    pub fn remove_stop(&mut self, index: usize) -> Option<LatticeStop> {
        if index < self.stops.len() {
            self.cols = 0;
            self.rows = 0;
            self.x_stops.clear();
            self.y_stops.clear();
            Some(self.stops.remove(index))
        } else {
            None
        }
    }

    pub fn stops(&self) -> &[LatticeStop] {
        &self.stops
    }

    pub fn with_spread(mut self, spread: SpreadMode) -> Self {
        self.spread = spread;
        self
    }

    pub fn with_interpolation(mut self, interpolation: GradientInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    pub fn with_lattice_interpolation(mut self, mode: LatticeInterpolation) -> Self {
        self.lattice_interpolation = mode;
        self
    }

    /// Samples along the primary diagonal `(t, t)` for 1D LUT compatibility.
    pub fn sample(&self, t: f32) -> Color {
        self.sample_at(t, t)
    }

    /// Evaluates the 2D lattice gradient at normalized area coordinates `(u, v)`.
    pub fn sample_at(&self, u: f32, v: f32) -> Color {
        if self.stops.is_empty() {
            return Color::default();
        }
        if self.stops.len() == 1 {
            return self.stops[0].color;
        }

        let u_mapped = apply_spread(u, self.spread);
        let v_mapped = apply_spread(v, self.spread);

        if self.is_structured() {
            self.sample_structured(u_mapped, v_mapped)
        } else {
            self.sample_scattered(u_mapped, v_mapped)
        }
    }

    fn sample_structured(&self, u: f32, v: f32) -> Color {
        let (c0, c1, raw_tx) = locate_axis_segment(&self.x_stops, u);
        let (r0, r1, raw_ty) = locate_axis_segment(&self.y_stops, v);

        let (tx, ty) = match self.lattice_interpolation {
            LatticeInterpolation::Bilinear => (raw_tx, raw_ty),
            LatticeInterpolation::Smooth => (smoothstep(raw_tx), smoothstep(raw_ty)),
        };

        let c00 = self.stops[r0 * self.cols + c0].color;
        let c10 = self.stops[r0 * self.cols + c1].color;
        let c01 = self.stops[r1 * self.cols + c0].color;
        let c11 = self.stops[r1 * self.cols + c1].color;

        let top = mix_colors(c00, c10, tx, self.interpolation);
        let bot = mix_colors(c01, c11, tx, self.interpolation);
        mix_colors(top, bot, ty, self.interpolation)
    }

    fn sample_scattered(&self, u: f32, v: f32) -> Color {
        let power = match self.lattice_interpolation {
            LatticeInterpolation::Bilinear => 2.0_f32,
            LatticeInterpolation::Smooth => 3.0_f32,
        };

        let mut w_sum = 0.0_f32;
        let mut r_acc = 0.0_f32;
        let mut g_acc = 0.0_f32;
        let mut b_acc = 0.0_f32;
        let mut a_acc = 0.0_f32;

        let to_linear = |c: f32| c.powf(2.2);
        let to_gamma = |c: f32| c.powf(1.0 / 2.2);

        for stop in &self.stops {
            let du = u - stop.u;
            let dv = v - stop.v;
            let dist_sq = du * du + dv * dv;
            if dist_sq <= 1e-10 {
                return stop.color;
            }
            let w = 1.0 / dist_sq.powf(power * 0.5);
            let (r, g, b, a) = stop.color.to_float();
            match self.interpolation {
                GradientInterpolation::LinearRgb => {
                    r_acc += to_linear(r) * w;
                    g_acc += to_linear(g) * w;
                    b_acc += to_linear(b) * w;
                }
                GradientInterpolation::Srgb | GradientInterpolation::Hsl => {
                    r_acc += r * w;
                    g_acc += g * w;
                    b_acc += b * w;
                }
            }
            a_acc += a * w;
            w_sum += w;
        }

        if w_sum <= 1e-12 {
            return Color::default();
        }
        let inv = 1.0 / w_sum;
        match self.interpolation {
            GradientInterpolation::LinearRgb => Color::from_float(
                to_gamma(r_acc * inv),
                to_gamma(g_acc * inv),
                to_gamma(b_acc * inv),
                a_acc * inv,
            ),
            GradientInterpolation::Srgb | GradientInterpolation::Hsl => {
                Color::from_float(r_acc * inv, g_acc * inv, b_acc * inv, a_acc * inv)
            }
        }
    }

    pub fn generate_lut(&self, size: usize) -> Vec<Color> {
        let count = size.max(2);
        (0..count)
            .map(|i| {
                let t = i as f32 / (count - 1) as f32;
                self.sample(t)
            })
            .collect()
    }

    /// Samples this lattice gradient across `[0, 1] x [0, 1]` in row-major order.
    pub fn sample_area(&self, width: usize, height: usize) -> Vec<Color> {
        rasterize_area(width, height, |u, v| self.sample_at(u, v))
    }

    /// Rasterizes this lattice gradient across `[0, 1] x [0, 1]` into packed RGBA8 bytes.
    pub fn to_rgba_bytes(&self, width: usize, height: usize) -> Vec<u8> {
        colors_to_rgba_bytes(&self.sample_area(width, height))
    }
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn locate_axis_segment(stops: &[f32], coord: f32) -> (usize, usize, f32) {
    let last = stops.len() - 1;
    if coord <= stops[0] {
        return (0, 0, 0.0);
    }
    if coord >= stops[last] {
        return (last, last, 0.0);
    }
    for i in 0..last {
        let a = stops[i];
        let b = stops[i + 1];
        if coord >= a && coord <= b {
            let span = b - a;
            let t = if span <= 1e-6 {
                0.0
            } else {
                (coord - a) / span
            };
            return (i, i + 1, t);
        }
    }
    (last, last, 0.0)
}

/// Unified gradient enum wrapping Linear, Radial, Angular, and Lattice (2D area mesh) gradients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ColorGradient {
    Linear(LinearGradient),
    Radial(RadialGradient),
    Angular(AngularGradient),
    Lattice(LatticeGradient),
}

impl ColorGradient {
    pub fn sample(&self, t: f32) -> Color {
        match self {
            ColorGradient::Linear(g) => g.sample(t),
            ColorGradient::Radial(g) => g.sample(t),
            ColorGradient::Angular(g) => g.sample(t),
            ColorGradient::Lattice(g) => g.sample(t),
        }
    }

    pub fn sample_at(&self, x: f32, y: f32) -> Color {
        match self {
            ColorGradient::Linear(g) => g.sample_at(x, y),
            ColorGradient::Radial(g) => g.sample_at(x, y),
            ColorGradient::Angular(g) => g.sample_at(x, y),
            ColorGradient::Lattice(g) => g.sample_at(x, y),
        }
    }

    pub fn generate_lut(&self, size: usize) -> Vec<Color> {
        match self {
            ColorGradient::Linear(g) => g.generate_lut(size),
            ColorGradient::Radial(g) => g.generate_lut(size),
            ColorGradient::Angular(g) => g.generate_lut(size),
            ColorGradient::Lattice(g) => g.generate_lut(size),
        }
    }

    pub fn sample_area(&self, width: usize, height: usize) -> Vec<Color> {
        match self {
            ColorGradient::Linear(g) => g.sample_area(width, height),
            ColorGradient::Radial(g) => g.sample_area(width, height),
            ColorGradient::Angular(g) => g.sample_area(width, height),
            ColorGradient::Lattice(g) => g.sample_area(width, height),
        }
    }

    pub fn to_rgba_bytes(&self, width: usize, height: usize) -> Vec<u8> {
        match self {
            ColorGradient::Linear(g) => g.to_rgba_bytes(width, height),
            ColorGradient::Radial(g) => g.to_rgba_bytes(width, height),
            ColorGradient::Angular(g) => g.to_rgba_bytes(width, height),
            ColorGradient::Lattice(g) => g.to_rgba_bytes(width, height),
        }
    }
}
