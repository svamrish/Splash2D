use crate::config::{format_compact_number, parse_hex_rgba, ThemeContrast};
use crate::data::{ChartDataset, HeatmapMatrix};
use crate::layout::{ChartLayout, TextMeasurer};
use crate::scales::ScaleColor;
use crate::scene_sink::{ChartSceneSink, ShapeStyle};
use crate::types::{
    ChartOptions, ChartType, HorizontalAlign, LegendOrientation, Rect, LAYER_CHROME,
};

pub(super) fn render_series_legend(
    sink: &mut dyn ChartSceneSink,
    options: &ChartOptions,
    datasets: &[ChartDataset],
    layout: &ChartLayout,
    contrast: &ThemeContrast,
    measurer: &dyn TextMeasurer,
) -> Vec<(String, Rect)> {
    let mut hits = Vec::new();
    if !layout.legend_visible || datasets.is_empty() {
        return hits;
    }

    let base_text_color = options
        .legend
        .text_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.legend_text);

    let font_size = options.legend.font_size;
    let swatch = 10.0;
    let swatch_gap = 6.0;
    let item_gap = options.legend.item_gap;

    if options.legend.orientation == LegendOrientation::Vertical {
        let row_h = font_size.max(swatch) + 8.0;
        let total_h = row_h * datasets.len() as f32;
        let start_y = (layout.legend.y + (layout.legend.height - total_h) * 0.5)
            .max(layout.legend.y + 4.0);
        let start_x = layout.legend.x + 8.0;

        for (idx, ds) in datasets.iter().enumerate() {
            let row_cy = start_y + idx as f32 * row_h + row_h * 0.5;
            if row_cy > layout.legend.y + layout.legend.height {
                break;
            }
            let label_w = measurer.measure_width(&ds.label, font_size);
            draw_legend_item(
                sink,
                ds,
                start_x,
                row_cy,
                swatch,
                swatch_gap,
                font_size,
                base_text_color,
            );
            hits.push((
                ds.id.clone(),
                Rect::new(
                    start_x - 4.0,
                    row_cy - row_h * 0.5,
                    swatch + swatch_gap + label_w + 8.0,
                    row_h,
                ),
            ));
        }
        return hits;
    }

    // Horizontal legend: center-align all items horizontally and middle-align vertically
    let widths: Vec<f32> = datasets
        .iter()
        .map(|ds| swatch + swatch_gap + measurer.measure_width(&ds.label, font_size))
        .collect();
    let total_w: f32 =
        widths.iter().sum::<f32>() + item_gap * datasets.len().saturating_sub(1) as f32;
    let mut cursor_x =
        (layout.legend.x + (layout.legend.width - total_w) * 0.5).max(layout.legend.x + 4.0);
    let cy = layout.legend.y + layout.legend.height * 0.5;
    let hit_h = font_size.max(swatch) + 10.0;

    for (ds, content_w) in datasets.iter().zip(widths.iter().copied()) {
        if cursor_x + swatch > layout.legend.x + layout.legend.width {
            break;
        }
        draw_legend_item(
            sink,
            ds,
            cursor_x,
            cy,
            swatch,
            swatch_gap,
            font_size,
            base_text_color,
        );
        hits.push((
            ds.id.clone(),
            Rect::new(cursor_x - 4.0, cy - hit_h * 0.5, content_w + 8.0, hit_h),
        ));
        cursor_x += content_w + item_gap;
    }
    hits
}

#[allow(clippy::too_many_arguments)]
fn draw_legend_item(
    sink: &mut dyn ChartSceneSink,
    ds: &ChartDataset,
    x: f32,
    cy: f32,
    swatch: f32,
    swatch_gap: f32,
    font_size: f32,
    base_text_color: [f32; 4],
) {
    let mut text_color = base_text_color;
    if !ds.visible {
        text_color[3] *= 0.35;
    }
    sink.create_round_rect(
        x,
        cy - swatch * 0.5,
        swatch,
        swatch,
        2.5,
        ShapeStyle {
            fill: ds.color,
            opacity: if ds.visible { 1.0 } else { 0.3 },
            layer: LAYER_CHROME,
            ..ShapeStyle::default()
        },
    );
    sink.create_text(
        x + swatch + swatch_gap,
        cy,
        &ds.label,
        font_size,
        text_color,
        HorizontalAlign::Left,
        LAYER_CHROME,
        0.0,
    );
}

pub(super) fn render_heatmap_colorbar(
    sink: &mut dyn ChartSceneSink,
    options: &ChartOptions,
    datasets: &[ChartDataset],
    layout: &ChartLayout,
    contrast: &ThemeContrast,
    measurer: &dyn TextMeasurer,
) {
    if layout.legend.height <= 0.0 {
        return;
    }
    let (min_v, max_v, metric_label) = if options.chart_type == ChartType::Choropleth {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut label = String::new();
        for ds in datasets.iter().filter(|d| d.visible) {
            if label.is_empty() && !ds.label.trim().is_empty() {
                label = ds.label.clone();
            }
            for i in 0..ds.len() {
                let v = ds.y[i];
                if v.is_finite() {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if let Some((d0, d1)) = options.geo.as_ref().and_then(|g| g.color_domain) {
            lo = d0;
            hi = d1;
        }
        if !lo.is_finite() || !hi.is_finite() {
            lo = 0.0;
            hi = 100.0;
        } else if (hi - lo).abs() <= 1e-9 {
            hi = lo + 1.0;
        }
        (lo, hi, label)
    } else {
        let hm = HeatmapMatrix::from_datasets(datasets);
        (hm.min_val, hm.max_val, hm.metric_label)
    };

    let color_scale = ScaleColor::from_hex_stops((min_v, max_v), options.color_scale.as_deref());
    let text_color = options
        .legend
        .text_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.legend_text);

    let bar_w = (layout.legend.width * 0.34).clamp(110.0, 200.0);
    let bar_h = 10.0;
    let font_size = 10.5;
    let label_w = if metric_label.is_empty() {
        0.0
    } else {
        measurer.measure_width(&metric_label, 11.0) + 10.0
    };
    let total_w = label_w + bar_w;
    let start_x =
        (layout.legend.x + (layout.legend.width - total_w) * 0.5).max(layout.legend.x + 4.0);
    let bar_y = layout.legend.y + 3.0;

    if !metric_label.is_empty() {
        sink.create_text(
            start_x,
            bar_y + bar_h * 0.5,
            &metric_label,
            11.0,
            text_color,
            HorizontalAlign::Left,
            LAYER_CHROME,
            0.0,
        );
    }

    let bar_x = start_x + label_w;
    let bar_slot = sink.create_round_rect(
        bar_x,
        bar_y,
        bar_w,
        bar_h,
        3.0,
        ShapeStyle {
            fill: [1.0, 1.0, 1.0, 1.0],
            opacity: 1.0,
            layer: LAYER_CHROME,
            ..ShapeStyle::default()
        },
    );
    sink.set_fill_gradient(
        bar_slot,
        splash2d_core::gfx::gradient::ColorGradient::Linear(color_scale.to_linear_gradient()),
    );

    let tick_y = bar_y + bar_h + 9.0;
    let min_lbl = format_compact_number(min_v);
    let mid_lbl = format_compact_number((min_v + max_v) * 0.5);
    let max_lbl = format_compact_number(max_v);

    sink.create_text(
        bar_x,
        tick_y,
        &min_lbl,
        font_size,
        text_color,
        HorizontalAlign::Left,
        LAYER_CHROME,
        0.0,
    );
    sink.create_text(
        bar_x + bar_w * 0.5,
        tick_y,
        &mid_lbl,
        font_size,
        text_color,
        HorizontalAlign::Center,
        LAYER_CHROME,
        0.0,
    );
    sink.create_text(
        bar_x + bar_w,
        tick_y,
        &max_lbl,
        font_size,
        text_color,
        HorizontalAlign::Right,
        LAYER_CHROME,
        0.0,
    );
}
