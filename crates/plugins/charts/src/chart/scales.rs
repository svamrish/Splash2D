use crate::data::{ChartDataset, HeatmapMatrix, HistogramData, SeriesStore, StackCache};
use crate::renderers::compute_bar_slot_geometry;
use crate::scales::{Scale, ScaleCategory, ScaleLinear, ScaleTime};
use crate::types::{
    AxisConfig, AxisType, ChartOptions, ChartOrientation, ChartType, Rect, SeriesDataType,
};

pub(super) struct ResolvedScales {
    pub(super) x: Box<dyn Scale>,
    pub(super) y: Box<dyn Scale>,
    pub(super) y_right: Option<Box<dyn Scale>>,
    pub(super) x_domain: (f64, f64),
    pub(super) y_domain: (f64, f64),
}

pub(super) fn resolve_series_type(options: &ChartOptions, store: &SeriesStore) -> SeriesDataType {
    match options.x_axis.axis_type {
        AxisType::Time => SeriesDataType::Time,
        AxisType::Linear | AxisType::Cartesian => SeriesDataType::Cartesian,
        AxisType::Category => SeriesDataType::Category,
        AxisType::Auto => store.infer_series_type(),
    }
}

pub(super) fn compute_scales(
    options: &ChartOptions,
    store: &SeriesStore,
    pa: &Rect,
    stack_cache: &StackCache,
    allow_x_nice: bool,
) -> ResolvedScales {
    let datasets = store.datasets();
    if options.chart_type == ChartType::Heatmap {
        let hm = HeatmapMatrix::from_datasets(datasets);
        return ResolvedScales {
            x: Box::new(ScaleCategory::new_tight(hm.cols, (pa.x, pa.x + pa.width))),
            y: Box::new(ScaleCategory::new_tight(hm.rows, (pa.y, pa.y + pa.height))),
            y_right: None,
            x_domain: (0.0, 1.0),
            y_domain: (0.0, 1.0),
        };
    }

    if options.chart_type == ChartType::Histogram {
        let hist = HistogramData::from_datasets(
            datasets,
            options.chart_type,
            options.bin_count,
            options.x_axis.domain,
            options.stacked,
        );
        let horizontal = options.orientation == ChartOrientation::Horizontal;
        let bin_range = if horizontal {
            (pa.y + pa.height, pa.y)
        } else {
            (pa.x, pa.x + pa.width)
        };
        let freq_range = if horizontal {
            (pa.x, pa.x + pa.width)
        } else {
            (pa.y + pa.height, pa.y)
        };

        let mut bin_scale = ScaleLinear::new(hist.domain_x, bin_range);
        bin_scale.tick_interval = options.x_axis.tick_interval;
        let bin_domain = bin_scale.domain;

        let freq_dom_raw = options
            .y_axis
            .domain
            .unwrap_or((0.0, hist.max_count + hist.max_count * 0.1));
        let freq_scale = build_linear_scale(freq_dom_raw, freq_range, &options.y_axis);
        let freq_domain = freq_scale.domain;

        return if horizontal {
            ResolvedScales {
                x: Box::new(freq_scale),
                y: Box::new(bin_scale),
                y_right: None,
                x_domain: freq_domain,
                y_domain: bin_domain,
            }
        } else {
            ResolvedScales {
                x: Box::new(bin_scale),
                y: Box::new(freq_scale),
                y_right: None,
                x_domain: bin_domain,
                y_domain: freq_domain,
            }
        };
    }

    let horizontal =
        options.orientation == ChartOrientation::Horizontal && options.chart_type == ChartType::Bar;
    let raw_index_range = if horizontal {
        (pa.y, pa.y + pa.height)
    } else {
        (pa.x, pa.x + pa.width)
    };
    let value_range = if horizontal {
        (pa.x, pa.x + pa.width)
    } else {
        (pa.y + pa.height, pa.y)
    };

    // 1. Index scale
    let series_type = resolve_series_type(options, store);
    let index_range = if series_type != SeriesDataType::Category {
        compute_bar_inset_range(options, datasets, raw_index_range)
    } else {
        raw_index_range
    };

    let (index_scale, x_domain) =
        build_index_scale(options, store, datasets, series_type, index_range, allow_x_nice);

    // 2. Primary & optional secondary value scales
    let y_dom_raw = compute_value_domain(options, datasets, stack_cache, 0, &options.y_axis);
    let val_scale = build_linear_scale(y_dom_raw, value_range, &options.y_axis);
    let y_domain = val_scale.domain;

    let has_right = !horizontal && datasets.iter().any(|d| d.visible && d.y_axis_index == 1);
    let y_right: Option<Box<dyn Scale>> = if has_right {
        let r_dom = compute_value_domain(options, datasets, stack_cache, 1, &options.y_axis_right);
        let rs = build_linear_scale(r_dom, (pa.y + pa.height, pa.y), &options.y_axis_right);
        Some(Box::new(rs))
    } else {
        None
    };

    if horizontal {
        ResolvedScales {
            x: Box::new(val_scale),
            y: index_scale,
            y_right: None,
            x_domain: y_domain,
            y_domain: x_domain,
        }
    } else {
        ResolvedScales {
            x: index_scale,
            y: Box::new(val_scale),
            y_right,
            x_domain,
            y_domain,
        }
    }
}

/// For continuous (linear/time) axes with bar or waterfall series, inset the
/// index scale range by half the bar/group width so the first bar never crosses
/// past the Y-axis into negative X and the last bar stays inside the plot area.
fn compute_bar_inset_range(
    options: &ChartOptions,
    datasets: &[ChartDataset],
    raw_index_range: (f32, f32),
) -> (f32, f32) {
    let bar_datasets: Vec<&ChartDataset> = datasets
        .iter()
        .filter(|d| {
            d.visible
                && matches!(
                    d.chart_type.unwrap_or(options.chart_type),
                    ChartType::Bar | ChartType::Waterfall
                )
        })
        .collect();
    if bar_datasets.is_empty() {
        return raw_index_range;
    }

    let span = (raw_index_range.1 - raw_index_range.0).abs().max(1.0);
    let max_n = bar_datasets.iter().map(|d| d.len()).max().unwrap_or(1).max(1);
    let is_stacked = (options.stacked || bar_datasets.iter().any(|d| d.stack_id.is_some()))
        && bar_datasets.len() > 1;
    let group_count = if is_stacked {
        let mut keys: Vec<&str> = Vec::new();
        for d in &bar_datasets {
            let k = d.stack_id.as_deref().unwrap_or("__default__");
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        keys.len().max(1)
    } else {
        bar_datasets.len().max(1)
    };
    let explicit_w = bar_datasets.iter().find_map(|d| d.bar_width);
    let uniform_slot = span / max_n as f32;
    let mut xs: Vec<f64> = Vec::new();
    for d in &bar_datasets {
        for i in 0..d.len() {
            if d.x[i].is_finite() && d.y[i].is_finite() {
                xs.push(d.x[i]);
            }
        }
    }
    let slot_span = if xs.len() >= 2 {
        xs.sort_by(|a, b| a.total_cmp(b));
        let dom_span = xs.last().copied().unwrap_or(0.0) - xs[0];
        let mut min_dx = f64::INFINITY;
        for pair in xs.windows(2) {
            let dx = pair[1] - pair[0];
            if dx > 1e-9 && dx < min_dx {
                min_dx = dx;
            }
        }
        if dom_span > 1e-9 && min_dx.is_finite() {
            ((min_dx / dom_span) as f32 * span)
                .min(uniform_slot)
                .max(0.5)
        } else {
            uniform_slot
        }
    } else {
        uniform_slot
    };
    let (_, _, group_total) = compute_bar_slot_geometry(slot_span, group_count, explicit_w);
    let pad = (group_total * 0.5 + 4.0).min(span * 0.25);
    (raw_index_range.0 + pad, raw_index_range.1 - pad)
}

fn build_index_scale(
    options: &ChartOptions,
    store: &SeriesStore,
    datasets: &[ChartDataset],
    series_type: SeriesDataType,
    index_range: (f32, f32),
    allow_x_nice: bool,
) -> (Box<dyn Scale>, (f64, f64)) {
    match series_type {
        SeriesDataType::Category => {
            let cats = options
                .x_axis
                .categories
                .clone()
                .unwrap_or_else(|| store.collect_x_categories());
            let cats = if cats.is_empty() {
                vec!["1".into(), "2".into(), "3".into()]
            } else {
                cats
            };
            let max_i = cats.len().saturating_sub(1) as f64;
            (Box::new(ScaleCategory::new(cats, index_range)), (0.0, max_i))
        }
        SeriesDataType::Time => {
            let (lo, hi) = options
                .x_axis
                .domain
                .unwrap_or_else(|| visible_x_bounds(datasets, (0.0, 60.0)));
            let mut s = ScaleTime::new((lo, hi), index_range);
            s.tick_interval = options.x_axis.tick_interval;
            (Box::new(s), (lo, hi))
        }
        SeriesDataType::Cartesian => {
            let raw_dom = options
                .x_axis
                .domain
                .unwrap_or_else(|| visible_x_bounds(datasets, (0.0, 1.0)));
            let s = build_linear_scale_with_nice(
                raw_dom,
                index_range,
                &options.x_axis,
                allow_x_nice && options.chart_type == ChartType::Scatter,
            );
            let dom = s.domain;
            (Box::new(s), dom)
        }
    }
}

fn visible_x_bounds(datasets: &[ChartDataset], fallback: (f64, f64)) -> (f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    for d in datasets.iter().filter(|d| d.visible) {
        if let Some(((x0, x1), _)) = d.bounds() {
            min_x = min_x.min(x0);
            max_x = max_x.max(x1);
        }
    }
    if min_x.is_finite() {
        (min_x, max_x)
    } else {
        fallback
    }
}

fn compute_value_domain(
    options: &ChartOptions,
    datasets: &[ChartDataset],
    stack_cache: &StackCache,
    axis_idx: usize,
    cfg: &AxisConfig,
) -> (f64, f64) {
    if let Some(custom) = cfg.domain {
        return custom;
    }
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    if axis_idx == 0 && options.stacked && stack_cache.max_positive > 0.0 {
        min_y = min_y.min(stack_cache.min_negative);
        max_y = max_y.max(stack_cache.max_positive);
    } else {
        for d in datasets
            .iter()
            .filter(|d| d.visible && d.y_axis_index == axis_idx)
        {
            if let Some((_, (y0, y1))) = d.bounds() {
                min_y = min_y.min(y0);
                max_y = max_y.max(y1);
            }
        }
    }
    if !min_y.is_finite() || !max_y.is_finite() {
        return (0.0, 100.0);
    }
    let headroom = if options.show_values { 0.08 } else { 0.0 };
    if min_y >= 0.0 {
        let span = max_y.max(1.0);
        (0.0, max_y + span * headroom)
    } else if max_y <= 0.0 {
        let span = (-min_y).max(1.0);
        (min_y - span * headroom, 0.0)
    } else {
        let span = (max_y - min_y).max(1.0);
        (min_y - span * headroom, max_y + span * headroom)
    }
}

fn build_linear_scale(
    domain: (f64, f64),
    range: (f32, f32),
    cfg: &AxisConfig,
) -> ScaleLinear {
    build_linear_scale_with_nice(domain, range, cfg, true)
}

fn build_linear_scale_with_nice(
    domain: (f64, f64),
    range: (f32, f32),
    cfg: &AxisConfig,
    allow_nice: bool,
) -> ScaleLinear {
    let mut scale = ScaleLinear::new(domain, range);
    scale.tick_interval = cfg.tick_interval;
    if allow_nice && cfg.domain.is_none() && cfg.auto_domain {
        scale.nice(cfg.tick_count.unwrap_or(6));
    }
    scale
}
