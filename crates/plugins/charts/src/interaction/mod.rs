use crate::config::{format_compact_number, parse_hex_rgba, ThemeContrast};
use crate::data::ChartDataset;
use crate::layout::TextMeasurer;
use crate::renderers::{HitShape, HitTarget};
use crate::scene_sink::{ChartSceneSink, PathOp, ShapeStyle};
use crate::types::{ChartHoverEvent, HorizontalAlign, Rect, TooltipConfig, LAYER_OVERLAY};

/// Analytical hit-tester eliminating per-mark JS hover closures.
/// Uses exact bounding-box checks with nearest-distance fallback.
#[derive(Debug, Default)]
pub struct HitTester {
    targets: Vec<HitTarget>,
    active_key: Option<(usize, usize)>,
}

impl HitTester {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_targets(&mut self, targets: Vec<HitTarget>) {
        self.targets = targets;
    }

    pub fn clear(&mut self) {
        self.targets.clear();
        self.active_key = None;
    }

    /// Resets only the active hover key while preserving hit targets for subsequent pointer moves.
    pub fn clear_hover(&mut self) {
        self.active_key = None;
    }

    /// Returns the exact [`HitShape`] for the currently hovered datum, if any.
    pub fn active_shape(&self) -> Option<&HitShape> {
        let (ds_idx, pt_idx) = self.active_key?;
        self.targets
            .iter()
            .find(|t| t.dataset_index == ds_idx && t.point_index == pt_idx)
            .and_then(|t| t.shape.as_ref())
    }

    /// Evaluates pointer coordinates and returns `Some(ChartHoverEvent)` ONLY when
    /// the hovered datum changes (preventing redundant overlay redraws).
    pub fn hit_test(
        &mut self,
        px: f32,
        py: f32,
        datasets: &[ChartDataset],
    ) -> Option<ChartHoverEvent> {
        let best_idx = self.find_target_index(px, py);

        match best_idx {
            Some(idx) => {
                let target = &self.targets[idx];
                let key = (target.dataset_index, target.point_index);
                if self.active_key == Some(key) {
                    return None;
                }
                let ds_id = datasets
                    .get(target.dataset_index)
                    .map(|d| d.id.clone())
                    .unwrap_or_default();
                let ev = ChartHoverEvent {
                    dataset_id: ds_id,
                    dataset_index: target.dataset_index,
                    point_index: target.point_index,
                    x_value: target.x_value,
                    y_value: target.y_value,
                    label: target.label.clone(),
                    screen_x: target.screen_x,
                    screen_y: target.screen_y,
                    hovered: true,
                };
                self.active_key = Some(key);
                Some(ev)
            }
            None => {
                let (ds_idx, pt_idx) = self.active_key.take()?;
                let ds_id = datasets.get(ds_idx).map(|d| d.id.clone()).unwrap_or_default();
                Some(ChartHoverEvent {
                    dataset_id: ds_id,
                    dataset_index: ds_idx,
                    point_index: pt_idx,
                    x_value: 0.0,
                    y_value: 0.0,
                    label: None,
                    screen_x: px,
                    screen_y: py,
                    hovered: false,
                })
            }
        }
    }

    /// Stateless hit lookup for click interactions (does not deduplicate against `active_key`).
    pub fn hit_test_click(
        &self,
        px: f32,
        py: f32,
        datasets: &[ChartDataset],
    ) -> Option<ChartHoverEvent> {
        let idx = self.find_target_index(px, py)?;
        let target = &self.targets[idx];
        let ds_id = datasets
            .get(target.dataset_index)
            .map(|d| d.id.clone())
            .unwrap_or_default();
        Some(ChartHoverEvent {
            dataset_id: ds_id,
            dataset_index: target.dataset_index,
            point_index: target.point_index,
            x_value: target.x_value,
            y_value: target.y_value,
            label: target.label.clone(),
            screen_x: target.screen_x,
            screen_y: target.screen_y,
            hovered: true,
        })
    }

    fn find_target_index(&self, px: f32, py: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (idx, target) in self.targets.iter().enumerate() {
            let hit = if let Some(ref shape) = target.shape {
                target.bounds.contains(px, py) && shape.contains(px, py)
            } else if let Some(ref w) = target.wedge {
                w.contains(px, py)
            } else {
                target.bounds.contains(px, py)
            };
            if hit {
                let dx = target.screen_x - px;
                let dy = target.screen_y - py;
                let dist_sq = dx * dx + dy * dy;
                if best.is_none_or(|(_, best_d)| dist_sq < best_d) {
                    best = Some((idx, dist_sq));
                }
            }
        }
        best.map(|(idx, _)| idx)
    }
}

/// Axis and series labels used to format the two-line tooltip (title + value).
#[derive(Debug, Default, Clone, Copy)]
pub struct TooltipLabels<'a> {
    /// Axis label for the tooltip title (visual X-axis on vertical charts, visual Y-axis on horizontal charts).
    pub title_axis: Option<&'a str>,
    /// Axis label for the tooltip value (visual Y-axis on vertical charts, visual X-axis on horizontal charts).
    pub value_axis: Option<&'a str>,
    /// Fallback series label if no value axis label is configured.
    pub dataset: Option<&'a str>,
}

/// Renders floating tooltip & crosshair strictly on `LAYER_OVERLAY = 3` so
/// Canvas 2D `StaticLayerCache` keeps Layers 0-2 baked.
#[allow(clippy::too_many_arguments)]
pub fn render_tooltip_overlay(
    sink: &mut dyn ChartSceneSink,
    event: &ChartHoverEvent,
    config: &TooltipConfig,
    labels: TooltipLabels<'_>,
    allow_crosshair: bool,
    plot_area: Rect,
    chart_bounds: Rect,
    contrast: &ThemeContrast,
    measurer: &dyn TextMeasurer,
    custom_text: Option<&str>,
    highlight_shape: Option<&HitShape>,
) {
    sink.clear_layer(LAYER_OVERLAY);
    if !config.enabled || !event.hovered {
        return;
    }

    if let Some(shape) = highlight_shape {
        let highlight_stroke = if contrast.is_light_surface {
            parse_hex_rgba("#0f172a")
        } else {
            parse_hex_rgba("#f8fafc")
        };
        let highlight_style = ShapeStyle {
            fill: [0.0, 0.0, 0.0, 0.0],
            stroke: highlight_stroke,
            stroke_width: 2.0,
            opacity: 0.92,
            layer: LAYER_OVERLAY,
            material: None,
        };
        match shape {
            HitShape::Polygon { rings } => {
                let mut ops = Vec::new();
                for ring in rings {
                    if ring.len() < 3 {
                        continue;
                    }
                    ops.push(PathOp::MoveTo(ring[0].0, ring[0].1));
                    for &(x, y) in &ring[1..] {
                        ops.push(PathOp::LineTo(x, y));
                    }
                    ops.push(PathOp::LineTo(ring[0].0, ring[0].1));
                }
                if !ops.is_empty() {
                    sink.create_path(&ops, true, highlight_style);
                }
            }
            HitShape::Circle { cx, cy, radius } => {
                let r = (*radius).min(24.0) + 2.0;
                sink.create_ellipse(*cx, *cy, r, r, highlight_style);
            }
            HitShape::Polyline { points, .. } => {
                if points.len() >= 2 {
                    let mut ops = Vec::with_capacity(points.len());
                    ops.push(PathOp::MoveTo(points[0].0, points[0].1));
                    for &(x, y) in &points[1..] {
                        ops.push(PathOp::LineTo(x, y));
                    }
                    sink.create_path(&ops, false, highlight_style);
                }
            }
        }
    }

    if allow_crosshair && config.show_crosshair && plot_area.contains(event.screen_x, event.screen_y)
    {
        let cross_style = ShapeStyle {
            stroke: contrast.axis,
            stroke_width: 1.0,
            opacity: 0.55,
            layer: LAYER_OVERLAY,
            ..ShapeStyle::default()
        };
        sink.create_line(
            event.screen_x,
            plot_area.y,
            event.screen_x,
            plot_area.y + plot_area.height,
            cross_style,
        );
    }

    let (title_line, value_line) = if let Some(custom) = custom_text {
        if let Some((first, rest)) = custom.split_once('\n') {
            (Some(first.to_string()), rest.replace('\n', " "))
        } else {
            (None, custom.to_string())
        }
    } else {
        let x_datum = event
            .label
            .clone()
            .unwrap_or_else(|| format_compact_number(event.x_value));
        let y_datum = format_compact_number(event.y_value);

        let title_axis = labels.title_axis.map(str::trim).filter(|s| !s.is_empty());
        let title = match title_axis {
            Some(axis) => format!("{axis}: {x_datum}"),
            None => x_datum,
        };

        let value_label = labels
            .value_axis
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| labels.dataset.map(str::trim).filter(|s| !s.is_empty()));
        let value = match value_label {
            Some(lbl) => format!("{lbl}: {y_datum}"),
            None => y_datum,
        };
        (Some(title), value)
    };

    let pad = config.padding.max(6.0);
    let font_size = config.font_size;
    let line_gap = 6.0;
    let tw = title_line
        .as_deref()
        .map(|t| measurer.measure_width(t, font_size))
        .unwrap_or(0.0)
        .max(measurer.measure_width(&value_line, font_size));
    let box_w = tw + pad * 2.0;
    let box_h = if title_line.is_some() {
        pad + font_size + line_gap + font_size + pad
    } else {
        font_size + pad * 2.0
    };

    let mut bx = event.screen_x + 10.0;
    if bx + box_w > chart_bounds.x + chart_bounds.width - 4.0 {
        bx = (event.screen_x - box_w - 10.0).max(chart_bounds.x + 4.0);
    }
    let mut by = event.screen_y - box_h - 10.0;
    if by < chart_bounds.y + 4.0 {
        by = (event.screen_y + 10.0).min(chart_bounds.y + chart_bounds.height - box_h - 4.0);
    }

    let bg = config
        .background_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.tooltip_bg);
    let border = config
        .border_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.tooltip_border);
    let text_color = config
        .text_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.tooltip_text);

    sink.create_round_rect(
        bx,
        by,
        box_w,
        box_h,
        config.border_radius,
        ShapeStyle {
            fill: bg,
            stroke: border,
            stroke_width: 1.0,
            opacity: 0.96,
            layer: LAYER_OVERLAY,
            material: None,
        },
    );

    if let Some(title) = title_line {
        let title_y = by + pad + font_size * 0.5;
        let divider_y = by + pad + font_size + line_gap * 0.5;
        let value_y = by + pad + font_size + line_gap + font_size * 0.5;

        sink.create_text(
            bx + pad,
            title_y,
            &title,
            font_size,
            text_color,
            HorizontalAlign::Left,
            LAYER_OVERLAY,
            0.0,
        );
        sink.create_line(
            bx + pad,
            divider_y,
            bx + box_w - pad,
            divider_y,
            ShapeStyle {
                stroke: border,
                stroke_width: 0.75,
                opacity: 0.4,
                layer: LAYER_OVERLAY,
                ..ShapeStyle::default()
            },
        );
        sink.create_text(
            bx + pad,
            value_y,
            &value_line,
            font_size,
            text_color,
            HorizontalAlign::Left,
            LAYER_OVERLAY,
            0.0,
        );
    } else {
        sink.create_text(
            bx + pad,
            by + box_h * 0.5,
            &value_line,
            font_size,
            text_color,
            HorizontalAlign::Left,
            LAYER_OVERLAY,
            0.0,
        );
    }
}
