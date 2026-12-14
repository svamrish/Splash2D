use indexmap::IndexMap;

use crate::config::{format_compact_number, relative_luminance};

/// Open/Closed scale abstraction mapping domain values to pixel coordinates.
pub trait Scale {
    fn map_numeric(&self, value: f64) -> f32;
    fn map_category(&self, _label: &str) -> f32 {
        self.range().0
    }
    fn range(&self) -> (f32, f32);
    fn set_range(&mut self, range: (f32, f32));
    fn ticks(&self, target_count: usize) -> Vec<Tick>;
    fn bandwidth(&self) -> Option<f32> {
        None
    }
    fn step(&self) -> Option<f32> {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    pub value: f64,
    pub label: String,
    pub pixel: f32,
}

/// Linear continuous numeric scale with Wilkinson-style nice step intervals.
#[derive(Debug, Clone)]
pub struct ScaleLinear {
    pub domain: (f64, f64),
    pub range: (f32, f32),
    pub tick_interval: Option<f64>,
}

impl ScaleLinear {
    pub fn new(domain: (f64, f64), range: (f32, f32)) -> Self {
        Self {
            domain,
            range,
            tick_interval: None,
        }
    }

    pub fn compute_nice_step(span: f64, target_ticks: usize) -> f64 {
        let count = target_ticks.max(2) as f64;
        let raw = (span.abs() / count).max(1e-9);
        let mag = 10.0_f64.powf(raw.log10().floor());
        let norm = raw / mag;
        let nice = if norm <= 1.0 {
            1.0
        } else if norm <= 2.0 {
            2.0
        } else if norm <= 5.0 {
            5.0
        } else {
            10.0
        };
        nice * mag
    }

    pub fn nice(&mut self, target_ticks: usize) {
        let (d0, d1) = self.domain;
        let span = (d1 - d0).abs();
        if span <= 1e-12 {
            self.domain = (d0 - 1.0, d1 + 1.0);
            return;
        }
        let step = self
            .tick_interval
            .unwrap_or_else(|| Self::compute_nice_step(span, target_ticks));
        self.tick_interval = Some(step);
        self.domain = ((d0 / step).floor() * step, (d1 / step).ceil() * step);
    }
}

impl Scale for ScaleLinear {
    #[inline]
    fn map_numeric(&self, value: f64) -> f32 {
        let (d0, d1) = self.domain;
        let (r0, r1) = self.range;
        let span = d1 - d0;
        if span.abs() <= 1e-12 {
            return (r0 + r1) * 0.5;
        }
        let t = ((value - d0) / span) as f32;
        r0 + t * (r1 - r0)
    }

    fn range(&self) -> (f32, f32) {
        self.range
    }

    fn set_range(&mut self, range: (f32, f32)) {
        self.range = range;
    }

    fn ticks(&self, target_count: usize) -> Vec<Tick> {
        let (d0, d1) = self.domain;
        let lo = d0.min(d1);
        let hi = d0.max(d1);
        let span = (hi - lo).max(1e-9);
        let step = self
            .tick_interval
            .unwrap_or_else(|| Self::compute_nice_step(span, target_count));
        if step <= 0.0 || !step.is_finite() {
            return Vec::new();
        }
        let start = (lo / step).ceil() * step;
        let mut out = Vec::new();
        let mut v = start;
        let mut guard = 0usize;
        while v <= hi + step * 1e-6 && guard < 128 {
            let clean = if v.abs() < step * 1e-9 { 0.0 } else { v };
            out.push(Tick {
                value: clean,
                label: format_compact_number(clean),
                pixel: self.map_numeric(clean),
            });
            v += step;
            guard += 1;
        }
        out
    }
}

/// Time scale supporting seconds (`MM:SS`, `HH:MM:SS`) and epoch milliseconds.
#[derive(Debug, Clone)]
pub struct ScaleTime {
    pub domain: (f64, f64),
    pub range: (f32, f32),
    pub is_epoch_ms: bool,
    pub tick_interval: Option<f64>,
}

const NICE_SECOND_INTERVALS: &[f64] = &[
    1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
    7200.0, 14400.0, 43200.0, 86400.0,
];

const NICE_MS_INTERVALS: &[f64] = &[
    1_000.0,
    5_000.0,
    15_000.0,
    30_000.0,
    60_000.0,
    300_000.0,
    900_000.0,
    3_600_000.0,
    14_400_000.0,
    43_200_000.0,
    86_400_000.0,
    604_800_000.0,
    2_592_000_000.0,
    31_536_000_000.0,
];

impl ScaleTime {
    pub fn new(domain: (f64, f64), range: (f32, f32)) -> Self {
        let is_epoch_ms = domain.0.abs() > 1e11 || domain.1.abs() > 1e11;
        Self {
            domain,
            range,
            is_epoch_ms,
            tick_interval: None,
        }
    }

    pub fn compute_nice_step(&self, target_ticks: usize) -> f64 {
        let span = (self.domain.1 - self.domain.0).abs().max(1.0);
        let raw = span / target_ticks.max(2) as f64;
        let table = if self.is_epoch_ms {
            NICE_MS_INTERVALS
        } else {
            NICE_SECOND_INTERVALS
        };
        for &iv in table {
            if iv >= raw {
                return iv;
            }
        }
        *table.last().unwrap_or(&60.0)
    }

    pub fn format_time(&self, val: f64) -> String {
        if self.is_epoch_ms {
            let total_secs = (val / 1000.0).floor() as i64;
            let secs_in_day = total_secs.rem_euclid(86_400);
            let h = secs_in_day / 3600;
            let m = (secs_in_day % 3600) / 60;
            let s = secs_in_day % 60;
            if (self.domain.1 - self.domain.0).abs() >= 86_400_000.0 * 2.0 {
                let days = total_secs.div_euclid(86_400);
                format!("D+{}", days)
            } else {
                format!("{:02}:{:02}:{:02}", h, m, s)
            }
        } else {
            let sign = if val < 0.0 { "-" } else { "" };
            let abs = val.abs().round() as u64;
            let h = abs / 3600;
            let m = (abs % 3600) / 60;
            let s = abs % 60;
            if h > 0 {
                format!("{}{:02}:{:02}:{:02}", sign, h, m, s)
            } else {
                format!("{}{:02}:{:02}", sign, m, s)
            }
        }
    }
}

impl Scale for ScaleTime {
    #[inline]
    fn map_numeric(&self, value: f64) -> f32 {
        let span = self.domain.1 - self.domain.0;
        if span.abs() <= 1e-9 {
            return (self.range.0 + self.range.1) * 0.5;
        }
        let t = ((value - self.domain.0) / span) as f32;
        self.range.0 + t * (self.range.1 - self.range.0)
    }

    fn range(&self) -> (f32, f32) {
        self.range
    }

    fn set_range(&mut self, range: (f32, f32)) {
        self.range = range;
    }

    fn ticks(&self, target_count: usize) -> Vec<Tick> {
        let lo = self.domain.0.min(self.domain.1);
        let hi = self.domain.0.max(self.domain.1);
        let step = self
            .tick_interval
            .unwrap_or_else(|| self.compute_nice_step(target_count));
        let start = (lo / step).ceil() * step;
        let mut out = Vec::new();
        let mut v = start;
        let mut guard = 0usize;
        while v <= hi + step * 1e-6 && guard < 128 {
            out.push(Tick {
                value: v,
                label: self.format_time(v),
                pixel: self.map_numeric(v),
            });
            v += step;
            guard += 1;
        }
        out
    }
}

/// Discrete band scale with O(1) category lookup via `IndexMap`.
#[derive(Debug, Clone)]
pub struct ScaleCategory {
    pub categories: Vec<String>,
    lookup: IndexMap<String, usize>,
    pub range: (f32, f32),
    pub padding_inner: f32,
    pub padding_outer: f32,
}

impl ScaleCategory {
    pub fn new(categories: Vec<String>, range: (f32, f32)) -> Self {
        let mut lookup = IndexMap::with_capacity(categories.len());
        for (i, cat) in categories.iter().enumerate() {
            lookup.insert(cat.clone(), i);
        }
        Self {
            categories,
            lookup,
            range,
            padding_inner: 0.15,
            padding_outer: 0.1,
        }
    }

    /// Tight zero-padding category scale for flush 2D matrix heatmaps.
    pub fn new_tight(categories: Vec<String>, range: (f32, f32)) -> Self {
        let mut s = Self::new(categories, range);
        s.padding_inner = 0.0;
        s.padding_outer = 0.0;
        s
    }

    #[inline]
    pub fn band_step(&self) -> f32 {
        let n = self.categories.len().max(1) as f32;
        let span = (self.range.1 - self.range.0).abs();
        span / (n - self.padding_inner + 2.0 * self.padding_outer).max(1.0)
    }

    #[inline]
    pub fn band_width(&self) -> f32 {
        self.band_step() * (1.0 - self.padding_inner)
    }

    #[inline]
    pub fn map_index(&self, idx: usize) -> f32 {
        let step = self.band_step();
        let dir = if self.range.1 >= self.range.0 { 1.0 } else { -1.0 };
        self.range.0 + dir * (self.padding_outer * step + idx as f32 * step)
    }
}

impl Scale for ScaleCategory {
    fn map_numeric(&self, value: f64) -> f32 {
        let idx = value.round().max(0.0) as usize;
        self.map_index(idx.min(self.categories.len().saturating_sub(1)))
    }

    fn map_category(&self, label: &str) -> f32 {
        let idx = self.lookup.get(label).copied().unwrap_or(0);
        self.map_index(idx)
    }

    fn range(&self) -> (f32, f32) {
        self.range
    }

    fn set_range(&mut self, range: (f32, f32)) {
        self.range = range;
    }

    fn ticks(&self, _target_count: usize) -> Vec<Tick> {
        let half_band = self.band_width() * 0.5;
        let dir = if self.range.1 >= self.range.0 { 1.0 } else { -1.0 };
        self.categories
            .iter()
            .enumerate()
            .map(|(i, cat)| Tick {
                value: i as f64,
                label: cat.clone(),
                pixel: self.map_index(i) + dir * half_band,
            })
            .collect()
    }

    fn bandwidth(&self) -> Option<f32> {
        Some(self.band_width())
    }

    fn step(&self) -> Option<f32> {
        Some(self.band_step())
    }
}

/// Continuous multi-stop color ramp for heatmaps.
#[derive(Debug, Clone)]
pub struct ScaleColor {
    pub domain: (f64, f64),
    pub stops: Vec<[f32; 4]>,
}

impl ScaleColor {
    pub fn new(domain: (f64, f64)) -> Self {
        Self {
            domain,
            stops: vec![
                [0.12, 0.23, 0.54, 1.0], // deep blue
                [0.15, 0.65, 0.78, 1.0], // cyan
                [0.20, 0.83, 0.60, 1.0], // emerald
                [0.98, 0.75, 0.15, 1.0], // amber
                [0.94, 0.27, 0.27, 1.0], // coral red
            ],
        }
    }

    /// Creates a color ramp with explicit RGBA stops, falling back to [`ScaleColor::new`] if empty.
    pub fn with_stops(domain: (f64, f64), stops: Vec<[f32; 4]>) -> Self {
        if stops.is_empty() {
            Self::new(domain)
        } else {
            Self { domain, stops }
        }
    }

    /// Creates a color ramp from optional CSS hex strings, falling back to [`ScaleColor::new`] when
    /// `None` or empty.
    pub fn from_hex_stops(domain: (f64, f64), hex_stops: Option<&[String]>) -> Self {
        match hex_stops {
            Some(list) if !list.is_empty() => {
                let stops = list
                    .iter()
                    .map(|hex| crate::config::parse_hex_rgba(hex))
                    .collect();
                Self::with_stops(domain, stops)
            }
            _ => Self::new(domain),
        }
    }

    /// Converts this color ramp into a horizontal Splash [`LinearGradient`] (`[0, 0.5]` -> `[1, 0.5]`).
    pub fn to_linear_gradient(&self) -> splash2d_core::gfx::gradient::LinearGradient {
        use splash2d_core::gfx::{color::Color, gradient::LinearGradient};
        let mut grad = LinearGradient::new([0.0, 0.5], [1.0, 0.5]);
        let count = self.stops.len();
        if count == 0 {
            return grad.add_stop(0.0, Color::from_float(0.22, 0.74, 0.97, 1.0));
        }
        for (i, s) in self.stops.iter().enumerate() {
            let offset = if count > 1 {
                i as f32 / (count - 1) as f32
            } else {
                0.0
            };
            grad = grad.add_stop(offset, Color::from_float(s[0], s[1], s[2], s[3]));
        }
        grad
    }

    pub fn map(&self, value: f64) -> [f32; 4] {
        if self.stops.is_empty() {
            return [0.22, 0.74, 0.97, 1.0];
        }
        let span = self.domain.1 - self.domain.0;
        let t = if span.abs() <= 1e-12 {
            0.5
        } else {
            ((value - self.domain.0) / span).clamp(0.0, 1.0) as f32
        };
        let scaled = t * (self.stops.len() - 1) as f32;
        let lo = (scaled.floor() as usize).min(self.stops.len() - 1);
        let hi = (lo + 1).min(self.stops.len() - 1);
        let frac = scaled - lo as f32;
        let a = self.stops[lo];
        let b = self.stops[hi];
        [
            a[0] + (b[0] - a[0]) * frac,
            a[1] + (b[1] - a[1]) * frac,
            a[2] + (b[2] - a[2]) * frac,
            a[3] + (b[3] - a[3]) * frac,
        ]
    }

    pub fn contrast_text(&self, value: f64) -> [f32; 4] {
        let bg = self.map(value);
        if relative_luminance(bg) > 0.45 {
            [0.06, 0.09, 0.16, 1.0]
        } else {
            [0.97, 0.98, 0.99, 1.0]
        }
    }
}
