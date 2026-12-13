pub mod heatmap;
pub mod histogram;

pub use heatmap::{HeatmapCell, HeatmapMatrix};
pub use histogram::{HistogramBin, HistogramData, HistogramSeries};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::config::{palette_color, parse_hex_rgba};
use crate::types::{ChartType, MaterialSpec, SeriesDataType};

/// Columnar representation of a single chart dataset.
///
/// Storing coordinates in contiguous `Vec<f64>` slices eliminates JS object
/// allocations and enables cache-friendly scans, O(log N) binary search,
/// and sub-millisecond LTTB downsampling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartDataset {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub x: Vec<f64>,
    #[serde(default)]
    pub y: Vec<f64>,
    /// Optional Z value (heatmap intensity, bubble radius, or flow magnitude).
    #[serde(default)]
    pub z: Vec<f64>,
    /// Optional destination X (longitude) for `GeoFlow` routes.
    #[serde(default)]
    pub x2: Vec<f64>,
    /// Optional destination Y (latitude) for `GeoFlow` routes.
    #[serde(default)]
    pub y2: Vec<f64>,
    /// Optional X category labels (1:1 with `x` when categorical).
    #[serde(default)]
    pub x_labels: Vec<String>,
    /// Optional Y category labels (e.g. heatmap rows).
    #[serde(default)]
    pub y_labels: Vec<String>,
    /// Optional per-point display labels (pie/funnel/waterfall).
    #[serde(default)]
    pub point_labels: Vec<String>,
    /// Optional per-point color overrides.
    #[serde(default)]
    pub point_colors: Vec<Option<[f32; 4]>>,
    /// Optional total-bar flags for waterfall charts.
    #[serde(default)]
    pub is_total: Vec<bool>,
    #[serde(default)]
    pub chart_type: Option<ChartType>,
    #[serde(default)]
    pub color: [f32; 4],
    #[serde(default)]
    pub border_color: Option<[f32; 4]>,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub curved: bool,
    #[serde(default = "default_true")]
    pub show_points: bool,
    #[serde(default)]
    pub point_radius: Option<f32>,
    #[serde(default)]
    pub y_axis_index: usize,
    #[serde(default)]
    pub stack_id: Option<String>,
    #[serde(default)]
    pub material: Option<MaterialSpec>,
    #[serde(default)]
    pub border_radius: Option<f32>,
    #[serde(default)]
    pub bar_width: Option<f32>,
}

fn default_stroke_width() -> f32 {
    2.5
}

fn default_opacity() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

impl ChartDataset {
    /// Creates a new columnar numeric dataset with default palette color.
    pub fn from_xy(id: impl Into<String>, label: impl Into<String>, x: Vec<f64>, y: Vec<f64>, index: usize) -> Self {
        let len = x.len().min(y.len());
        Self {
            id: id.into(),
            label: label.into(),
            x: x[..len].to_vec(),
            y: y[..len].to_vec(),
            z: Vec::new(),
            x2: Vec::new(),
            y2: Vec::new(),
            x_labels: Vec::new(),
            y_labels: Vec::new(),
            point_labels: Vec::new(),
            point_colors: Vec::new(),
            is_total: Vec::new(),
            chart_type: None,
            color: palette_color(index),
            border_color: None,
            stroke_width: default_stroke_width(),
            opacity: 1.0,
            visible: true,
            curved: false,
            show_points: true,
            point_radius: None,
            y_axis_index: 0,
            stack_id: None,
            material: None,
            border_radius: None,
            bar_width: None,
        }
    }

    pub fn with_color_hex(mut self, hex: &str) -> Self {
        self.color = parse_hex_rgba(hex);
        self
    }

    pub fn with_type(mut self, chart_type: ChartType) -> Self {
        self.chart_type = Some(chart_type);
        self
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.x.len().min(self.y.len())
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn x_label(&self, idx: usize) -> Option<&str> {
        self.x_labels.get(idx).map(|s| s.as_str()).filter(|s| !s.is_empty())
    }

    #[inline]
    pub fn y_label(&self, idx: usize) -> Option<&str> {
        self.y_labels.get(idx).map(|s| s.as_str()).filter(|s| !s.is_empty())
    }

    #[inline]
    pub fn point_label(&self, idx: usize) -> Option<&str> {
        self.point_labels
            .get(idx)
            .map(|s| s.as_str())
            .filter(|s| !s.is_empty())
    }

    #[inline]
    pub fn z_or_y(&self, idx: usize) -> f64 {
        self.z
            .get(idx)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or_else(|| self.y.get(idx).copied().unwrap_or(0.0))
    }

    /// Appends a single numeric point in O(1) amortized, enforcing an optional sliding window.
    pub fn append_xy(&mut self, x: f64, y: f64, max_points: Option<usize>) {
        self.x.push(x);
        self.y.push(y);
        if let Some(cap) = max_points {
            if cap > 0 && self.x.len() > cap {
                let drop_count = self.x.len() - cap;
                self.x.drain(0..drop_count);
                self.y.drain(0..drop_count);
                if self.z.len() >= drop_count {
                    self.z.drain(0..drop_count);
                }
                if self.x2.len() >= drop_count {
                    self.x2.drain(0..drop_count);
                }
                if self.y2.len() >= drop_count {
                    self.y2.drain(0..drop_count);
                }
                if self.x_labels.len() >= drop_count {
                    self.x_labels.drain(0..drop_count);
                }
                if self.y_labels.len() >= drop_count {
                    self.y_labels.drain(0..drop_count);
                }
                if self.point_labels.len() >= drop_count {
                    self.point_labels.drain(0..drop_count);
                }
                if self.point_colors.len() >= drop_count {
                    self.point_colors.drain(0..drop_count);
                }
                if self.is_total.len() >= drop_count {
                    self.is_total.drain(0..drop_count);
                }
            }
        }
    }

    /// Computes exact `(min_x, max_x)` and `(min_y, max_y)` in a single O(N) pass
    /// without recursion or stack-overflow risk.
    pub fn bounds(&self) -> Option<((f64, f64), (f64, f64))> {
        let n = self.len();
        if n == 0 {
            return None;
        }
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for i in 0..n {
            let xv = self.x[i];
            let yv = self.y[i];
            if xv.is_finite() {
                if xv < min_x {
                    min_x = xv;
                }
                if xv > max_x {
                    max_x = xv;
                }
            }
            if yv.is_finite() {
                if yv < min_y {
                    min_y = yv;
                }
                if yv > max_y {
                    max_y = yv;
                }
            }
        }
        if !min_x.is_finite() || !min_y.is_finite() {
            return None;
        }
        Some(((min_x, max_x), (min_y, max_y)))
    }
}

/// Manages all datasets for a chart, providing fast O(D * N) stacking,
/// O(N) category collection, and streaming updates.
#[derive(Debug, Default, Clone)]
pub struct SeriesStore {
    datasets: Vec<ChartDataset>,
}

impl SeriesStore {
    pub fn new() -> Self {
        Self {
            datasets: Vec::new(),
        }
    }

    pub fn set_datasets(&mut self, datasets: Vec<ChartDataset>) {
        self.datasets = datasets;
    }

    pub fn add_dataset(&mut self, dataset: ChartDataset) {
        self.datasets.push(dataset);
    }

    pub fn remove_dataset(&mut self, id: &str) -> bool {
        if let Some(pos) = self.datasets.iter().position(|d| d.id == id) {
            self.datasets.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn datasets(&self) -> &[ChartDataset] {
        &self.datasets
    }

    pub fn datasets_mut(&mut self) -> &mut [ChartDataset] {
        &mut self.datasets
    }

    pub fn get(&self, id: &str) -> Option<&ChartDataset> {
        self.datasets.iter().find(|d| d.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut ChartDataset> {
        self.datasets.iter_mut().find(|d| d.id == id)
    }

    pub fn toggle_visibility(&mut self, id: &str) -> Option<bool> {
        let ds = self.get_mut(id)?;
        ds.visible = !ds.visible;
        Some(ds.visible)
    }

    pub fn set_series_typed(&mut self, id: &str, xs: &[f64], ys: &[f64]) -> bool {
        let Some(ds) = self.get_mut(id) else {
            return false;
        };
        let len = xs.len().min(ys.len());
        ds.x.clear();
        ds.y.clear();
        ds.x.extend_from_slice(&xs[..len]);
        ds.y.extend_from_slice(&ys[..len]);
        true
    }

    pub fn append_point(&mut self, id: &str, x: f64, y: f64, max_points: Option<usize>) -> bool {
        let Some(ds) = self.get_mut(id) else {
            return false;
        };
        ds.append_xy(x, y, max_points);
        true
    }

    /// Infers `SeriesDataType` across visible datasets in O(D).
    pub fn infer_series_type(&self) -> SeriesDataType {
        for ds in &self.datasets {
            if !ds.visible || ds.is_empty() {
                continue;
            }
            if !ds.x_labels.is_empty() {
                return SeriesDataType::Category;
            }
            if ds.x.iter().any(|&v| v > 1e11) {
                return SeriesDataType::Time;
            }
        }
        SeriesDataType::Cartesian
    }

    /// Collects unique X categories in insertion order in O(N) via `IndexMap` (replaces O(N^2) `Array.includes`).
    pub fn collect_x_categories(&self) -> Vec<String> {
        let mut seen: IndexMap<String, ()> = IndexMap::new();
        for ds in &self.datasets {
            if !ds.visible {
                continue;
            }
            for i in 0..ds.len() {
                let key = ds
                    .x_label(i)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("{}", ds.x[i]));
                seen.entry(key).or_insert(());
            }
        }
        seen.into_keys().collect()
    }

    /// Collects unique Y categories (for heatmaps) in O(N).
    pub fn collect_y_categories(&self) -> Vec<String> {
        let mut seen: IndexMap<String, ()> = IndexMap::new();
        for ds in &self.datasets {
            if !ds.visible {
                continue;
            }
            for i in 0..ds.len() {
                let key = ds
                    .y_label(i)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| ds.label.clone());
                seen.entry(key).or_insert(());
            }
        }
        seen.into_keys().collect()
    }
}

/// Precomputed O(D * N) stack baselines replacing the O(D^2 * N^2) nested scan.
#[derive(Debug, Default, Clone)]
pub struct StackCache {
    /// For each dataset index, the cumulative baseline `y` before that dataset at each point index.
    pub baselines: Vec<Vec<f64>>,
    pub max_positive: f64,
    pub min_negative: f64,
}

impl StackCache {
    pub fn compute(datasets: &[ChartDataset], default_type: ChartType, stacked: bool) -> Self {
        let mut baselines = vec![Vec::new(); datasets.len()];
        let mut pos_acc: IndexMap<(String, String), f64> = IndexMap::new();
        let mut neg_acc: IndexMap<(String, String), f64> = IndexMap::new();
        let mut max_pos = 0.0_f64;
        let mut min_neg = 0.0_f64;

        for (ds_idx, ds) in datasets.iter().enumerate() {
            if !ds.visible {
                continue;
            }
            let effective_type = ds.chart_type.unwrap_or(default_type);
            let participates = stacked
                && matches!(effective_type, ChartType::Bar | ChartType::Area)
                || ds.stack_id.is_some();

            let n = ds.len();
            let mut ds_bases = vec![0.0_f64; n];

            if participates {
                let stack_key = ds.stack_id.clone().unwrap_or_else(|| "__default__".to_string());
                for (i, base_slot) in ds_bases.iter_mut().enumerate().take(n) {
                    let yv = ds.y[i];
                    if !yv.is_finite() {
                        continue;
                    }
                    let x_key = ds
                        .x_label(i)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("{:.6}", ds.x[i]));
                    let bucket = (stack_key.clone(), x_key);
                    if yv >= 0.0 {
                        let entry = pos_acc.entry(bucket).or_insert(0.0);
                        *base_slot = *entry;
                        *entry += yv;
                        if *entry > max_pos {
                            max_pos = *entry;
                        }
                    } else {
                        let entry = neg_acc.entry(bucket).or_insert(0.0);
                        *base_slot = *entry;
                        *entry += yv;
                        if *entry < min_neg {
                            min_neg = *entry;
                        }
                    }
                }
            }
            baselines[ds_idx] = ds_bases;
        }

        Self {
            baselines,
            max_positive: max_pos,
            min_negative: min_neg,
        }
    }
}

/// Largest-Triangle-Three-Buckets (LTTB) downsampler returning preserved point indices.
///
/// Reduces high-density time-series (10k-1M points) to `threshold` visually faithful
/// points in O(N) before Canvas 2D or WebGPU builds path geometry.
pub fn downsample_lttb_indices(xs: &[f64], ys: &[f64], threshold: usize) -> Vec<usize> {
    let n = xs.len().min(ys.len());
    if threshold == 0 || n == 0 {
        return Vec::new();
    }
    if n <= threshold || threshold <= 2 {
        return (0..n).collect();
    }

    let mut sampled = Vec::with_capacity(threshold);
    sampled.push(0);

    let bucket_size = (n - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;

    for i in 0..(threshold - 2) {
        let next_start = (((i + 1) as f64) * bucket_size).floor() as usize + 1;
        let next_end = ((((i + 2) as f64) * bucket_size).floor() as usize + 1).min(n);

        let mut avg_x = 0.0;
        let mut avg_y = 0.0;
        let next_count = (next_end.saturating_sub(next_start)).max(1) as f64;
        for j in next_start..next_end {
            avg_x += xs[j];
            avg_y += ys[j];
        }
        avg_x /= next_count;
        avg_y /= next_count;

        let range_offs = ((i as f64) * bucket_size).floor() as usize + 1;
        let range_to = ((((i + 1) as f64) * bucket_size).floor() as usize + 1).min(n - 1);

        let ax = xs[a];
        let ay = ys[a];

        let mut max_area = -1.0_f64;
        let mut best_idx = range_offs;
        for j in range_offs..range_to {
            let area = ((ax - avg_x) * (ys[j] - ay) - (ax - xs[j]) * (avg_y - ay)).abs() * 0.5;
            if area > max_area {
                max_area = area;
                best_idx = j;
            }
        }

        sampled.push(best_idx);
        a = best_idx;
    }

    sampled.push(n - 1);
    sampled
}
