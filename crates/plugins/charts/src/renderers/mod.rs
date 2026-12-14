pub mod cartesian;
pub mod geo;
pub mod specialized;

use std::collections::HashMap;

use crate::config::contrast_border;
use crate::data::{ChartDataset, StackCache};
use crate::geo::GeoTopology;
use crate::scales::Scale;
use crate::scene_sink::{ChartSceneSink, ShapeStyle, SlotId};
use crate::types::{ChartOrientation, ChartType, GeoConfig, MaterialSpec, Rect, LAYER_SERIES};

/// Retained animation descriptor for a rendered mark so `ChartController` can
/// mutate transforms in-place during entry animations instead of tearing down shapes.
#[derive(Debug, Clone, Copy)]
pub struct AnimatedMark {
    pub slot: SlotId,
    pub target_x: f32,
    pub target_y: f32,
    pub target_opacity: f32,
    pub stagger_delay: f32,
    pub duration_fraction: Option<f32>,
    pub animate_scale_y: bool,
    pub animate_scale_x: bool,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub pivot_px: Option<(f32, f32)>,
}

/// Exact polar wedge hit-test geometry for Pie/Donut slices.
#[derive(Debug, Clone, Copy)]
pub struct WedgeBounds {
    pub cx: f32,
    pub cy: f32,
    pub inner_r: f32,
    pub outer_r: f32,
    pub start_angle: f32,
    pub end_angle: f32,
}

impl WedgeBounds {
    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        let dx = px - self.cx;
        let dy = py - self.cy;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq < self.inner_r * self.inner_r || dist_sq > self.outer_r * self.outer_r {
            return false;
        }
        let sweep = self.end_angle - self.start_angle;
        if sweep >= std::f32::consts::TAU - 1e-4 {
            return true;
        }
        let mut angle = dy.atan2(dx) - self.start_angle;
        angle = angle.rem_euclid(std::f32::consts::TAU);
        angle <= sweep
    }
}

/// Exact geometric hit-test shapes for geographical marks (Choropleth polygons,
/// GeoScatter circles, GeoFlow arcs).
#[derive(Debug, Clone)]
pub enum HitShape {
    Polygon {
        rings: Vec<Vec<(f32, f32)>>,
    },
    Circle {
        cx: f32,
        cy: f32,
        radius: f32,
    },
    Polyline {
        points: Vec<(f32, f32)>,
        tolerance: f32,
    },
}

impl HitShape {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        match self {
            HitShape::Polygon { rings } => rings.iter().any(|ring| point_in_ring(px, py, ring)),
            HitShape::Circle { cx, cy, radius } => {
                let dx = px - *cx;
                let dy = py - *cy;
                dx * dx + dy * dy <= radius * radius
            }
            HitShape::Polyline { points, tolerance } => {
                let tol_sq = tolerance * tolerance;
                points.windows(2).any(|seg| {
                    point_to_segment_dist_sq(px, py, seg[0].0, seg[0].1, seg[1].0, seg[1].1)
                        <= tol_sq
                })
            }
        }
    }
}

fn point_in_ring(px: f32, py: f32, ring: &[(f32, f32)]) -> bool {
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = ring[i];
        let (xj, yj) = ring[j];
        let intersects = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / (yj - yi + f32::EPSILON) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn point_to_segment_dist_sq(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-6 {
        let dx = px - ax;
        let dy = py - ay;
        return dx * dx + dy * dy;
    }
    let t = (((px - ax) * abx + (py - ay) * aby) / len_sq).clamp(0.0, 1.0);
    let proj_x = ax + t * abx;
    let proj_y = ay + t * aby;
    let dx = px - proj_x;
    let dy = py - proj_y;
    dx * dx + dy * dy
}

/// Shared hit-target record emitted by renderers for O(log N) / spatial hit-testing.
#[derive(Debug, Clone)]
pub struct HitTarget {
    pub dataset_index: usize,
    pub point_index: usize,
    pub x_value: f64,
    pub y_value: f64,
    pub label: Option<String>,
    pub screen_x: f32,
    pub screen_y: f32,
    pub bounds: Rect,
    pub wedge: Option<WedgeBounds>,
    pub shape: Option<HitShape>,
}

#[derive(Debug, Default)]
pub struct SeriesRenderOutput {
    pub slots: Vec<SlotId>,
    pub animated_marks: Vec<AnimatedMark>,
    pub hit_targets: Vec<HitTarget>,
}

pub struct SeriesRenderContext<'a> {
    pub dataset: &'a ChartDataset,
    pub all_datasets: &'a [ChartDataset],
    pub dataset_index: usize,
    pub default_type: ChartType,
    pub orientation: ChartOrientation,
    pub stacked: bool,
    pub show_values: bool,
    pub animate: bool,
    pub plot_area: Rect,
    pub x_scale: &'a dyn Scale,
    pub y_scale: &'a dyn Scale,
    pub stack_cache: &'a StackCache,
    pub series_material: Option<MaterialSpec>,
    pub default_border_radius: f32,
    pub max_render_points: usize,
    pub bin_count: Option<usize>,
    pub x_axis_domain: Option<(f64, f64)>,
    pub exploded_slices: &'a std::collections::HashSet<(usize, usize)>,
    /// `(dataset_index, point_index, now_exploded)` for animating a single clicked pie/donut slice.
    pub toggled_slice: Option<(usize, usize, bool)>,
    /// Theme-contrasting text color for series-level captions (e.g., multi-pie dataset titles).
    pub text_color: [f32; 4],
    /// Whether the active chart card surface is light (for theme-aware geo land/border defaults).
    pub is_light_surface: bool,
    /// Optional custom hex stops for continuous color scales (heatmap / choropleth).
    pub color_scale: Option<&'a [String]>,
    /// Optional geographical configuration.
    pub geo: Option<&'a GeoConfig>,
    /// Optional cached parsed geographic topology.
    pub geo_topology: Option<&'a GeoTopology>,
}

/// Open/Closed trait for extensible series renderers (SRP / OCP / LSP).
pub trait SeriesRenderer {
    fn chart_type(&self) -> ChartType;
    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput;
}

/// Registry mapping [`ChartType`] to its [`SeriesRenderer`] implementation.
pub struct SeriesRendererRegistry {
    renderers: HashMap<ChartType, Box<dyn SeriesRenderer>>,
}

impl Default for SeriesRendererRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl SeriesRendererRegistry {
    pub fn with_defaults() -> Self {
        let mut reg = Self {
            renderers: HashMap::new(),
        };
        reg.register(Box::new(cartesian::LineSeriesRenderer));
        reg.register(Box::new(cartesian::AreaSeriesRenderer));
        reg.register(Box::new(cartesian::BarSeriesRenderer));
        reg.register(Box::new(cartesian::ScatterSeriesRenderer));
        reg.register(Box::new(specialized::PieSeriesRenderer::new(ChartType::Pie)));
        reg.register(Box::new(specialized::PieSeriesRenderer::new(ChartType::Donut)));
        reg.register(Box::new(specialized::HeatmapSeriesRenderer));
        reg.register(Box::new(specialized::FunnelSeriesRenderer));
        reg.register(Box::new(specialized::WaterfallSeriesRenderer));
        reg.register(Box::new(specialized::HistogramSeriesRenderer));
        reg.register(Box::new(geo::ChoroplethSeriesRenderer));
        reg.register(Box::new(geo::GeoScatterSeriesRenderer));
        reg.register(Box::new(geo::GeoFlowSeriesRenderer));
        reg
    }

    pub fn register(&mut self, renderer: Box<dyn SeriesRenderer>) {
        self.renderers.insert(renderer.chart_type(), renderer);
    }

    pub fn get(&self, chart_type: ChartType) -> Option<&dyn SeriesRenderer> {
        self.renderers.get(&chart_type).map(|b| b.as_ref())
    }
}

/// Picks a high-contrast text color (dark or light) for labels drawn on top of a filled mark.
#[inline]
pub fn contrast_text_on_fill(fill: [f32; 4]) -> [f32; 4] {
    if crate::config::relative_luminance(fill) > 0.55 {
        [0.06, 0.09, 0.16, 1.0]
    } else {
        [0.97, 0.98, 1.0, 1.0]
    }
}

/// DRY helper resolving effective fill, border, material, and layer style for a mark.
#[inline]
pub fn resolve_mark_style(
    ds: &ChartDataset,
    point_idx: usize,
    fallback_material: Option<MaterialSpec>,
    stroke_width: f32,
    opacity: f32,
) -> ShapeStyle {
    let fill = ds
        .point_colors
        .get(point_idx)
        .and_then(|c| *c)
        .unwrap_or(ds.color);
    let stroke = ds.border_color.unwrap_or_else(|| contrast_border(fill));
    ShapeStyle {
        fill,
        stroke,
        stroke_width,
        opacity: (ds.opacity * opacity).clamp(0.0, 1.0),
        layer: LAYER_SERIES,
        material: ds.material.or(fallback_material),
    }
}

/// DRY helper mapping a dataset point's X coordinate through either a category or continuous scale.
#[inline]
pub fn map_x_coord(ds: &ChartDataset, idx: usize, scale: &dyn Scale) -> f32 {
    let base = if let Some(cat) = ds.x_label(idx) {
        scale.map_category(cat)
    } else {
        scale.map_numeric(ds.x[idx])
    };
    if let Some(bw) = scale.bandwidth() {
        base + bw * 0.5
    } else {
        base
    }
}

/// Computes the effective slot span for bar-like series along `index_scale`.
///
/// For discrete band scales (`ScaleCategory`), returns the exact band step.
/// For continuous scales (`ScaleLinear`, `ScaleTime`), computes the minimum
/// positive pixel distance between adjacent distinct mapped bar centers across
/// all visible bar datasets so closer bars never collide.
pub fn compute_bar_slot_span(
    datasets: &[&ChartDataset],
    index_scale: &dyn Scale,
    fallback_span: f32,
) -> f32 {
    if let Some(step) = index_scale.step().or_else(|| index_scale.bandwidth()) {
        return step.max(0.5);
    }

    let mut positions: Vec<f32> = Vec::new();
    let mut max_n = 1usize;
    for ds in datasets {
        let n = ds.len();
        max_n = max_n.max(n);
        for i in 0..n {
            if !ds.y[i].is_finite() {
                continue;
            }
            let pos = map_x_coord(ds, i, index_scale);
            if pos.is_finite() {
                positions.push(pos);
            }
        }
    }

    let uniform_fallback = (fallback_span / max_n as f32).max(1.0);
    if positions.len() < 2 {
        return uniform_fallback;
    }

    positions.sort_by(|a, b| a.total_cmp(b));
    let mut min_delta = f32::INFINITY;
    for pair in positions.windows(2) {
        let delta = pair[1] - pair[0];
        if delta > 1e-3 && delta < min_delta {
            min_delta = delta;
        }
    }

    if min_delta.is_finite() {
        min_delta.min(uniform_fallback)
    } else {
        uniform_fallback
    }
}

/// DRY helper computing bar width & inter-bar gap for both vertical and horizontal bar layouts.
pub fn compute_bar_slot_geometry(
    slot_span: f32,
    group_count: usize,
    explicit_bar_width: Option<f32>,
) -> (f32, f32, f32) {
    let groups = group_count.max(1) as f32;
    let slot = slot_span.max(0.5);
    let (bar_w, gap) = if let Some(bw) = explicit_bar_width.filter(|&w| w > 0.0) {
        let raw_gap = if group_count > 1 {
            (bw * 0.12).max(2.0)
        } else {
            0.0
        };
        let raw_total = groups * bw + (groups - 1.0) * raw_gap;
        let max_group = (slot * 0.88).max(0.5);
        if raw_total > max_group {
            if group_count <= 1 {
                (max_group, 0.0)
            } else {
                let scale = max_group / raw_total;
                let max_gap = ((max_group - groups * 1.0) / (groups - 1.0)).max(0.0);
                let scaled_gap = (raw_gap * scale).min(max_gap);
                let scaled_bw = ((max_group - scaled_gap * (groups - 1.0)) / groups).max(0.5);
                (scaled_bw, scaled_gap)
            }
        } else {
            (bw, raw_gap)
        }
    } else if group_count <= 1 {
        let max_w = (slot * 0.80).max(0.5);
        let pref = (slot * 0.62).clamp(16.0, 68.0);
        (pref.min(max_w), 0.0)
    } else {
        let max_group = (slot * 0.85).max(0.5);
        let total = (slot * 0.72).max(24.0_f32.min(max_group)).min(max_group);
        let max_gap = ((total - groups * 1.0) / (groups - 1.0)).max(0.0);
        let gap = ((total * 0.08) / (groups - 1.0)).clamp(0.0, 6.0).min(max_gap);
        let bw = ((total - gap * (groups - 1.0)) / groups).max(0.5);
        (bw, gap)
    };
    let group_total = groups * bar_w + (groups - 1.0) * gap;
    (bar_w, gap, group_total)
}
