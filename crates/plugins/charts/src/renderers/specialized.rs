use std::f32::consts::PI;

use splash2d_core::engine::animation::easing::Easing;

use crate::config::{contrast_border, format_compact_number, palette_color, parse_hex_rgba};
use crate::data::HistogramData;
use crate::renderers::{
    compute_bar_slot_geometry, compute_bar_slot_span, contrast_text_on_fill, map_x_coord,
    resolve_mark_style, AnimatedMark, HitTarget, SeriesRenderContext, SeriesRenderOutput,
    SeriesRenderer, WedgeBounds,
};
use crate::scales::ScaleColor;
use crate::scene_sink::{ChartSceneSink, PathOp, ShapeStyle, TransitionSpec};
use crate::types::{ChartOrientation, ChartType, HorizontalAlign, Rect, LAYER_SERIES, LAYER_SERIES_LABELS};

/// Computes the `(cols, rows)` grid layout that maximizes the usable pie diameter
/// inside a plot area of `(width, height)` while reserving `label_h` per cell for
/// each sub-pie's dataset label.
fn compute_pie_grid(count: usize, width: f32, height: f32, label_h: f32) -> (usize, usize) {
    if count <= 1 {
        return (1, 1);
    }
    let mut best = (count, 1usize);
    let mut best_diameter = -1.0_f32;
    for cols in 1..=count {
        let rows = count.div_ceil(cols);
        let cell_w = width / cols as f32;
        let cell_h = height / rows as f32;
        let diameter = cell_w.min((cell_h - label_h).max(0.0));
        if diameter > best_diameter + 0.5
            || ((diameter - best_diameter).abs() <= 0.5 && cols * rows < best.0 * best.1)
        {
            best_diameter = diameter;
            best = (cols, rows);
        }
    }
    best
}

fn truncate_caption(label: &str, max_width: f32, font_size: f32) -> String {
    let avg_char_w = (font_size * 0.58).max(4.0);
    let max_chars = ((max_width / avg_char_w).floor() as usize).max(3);
    if label.chars().count() <= max_chars {
        return label.to_string();
    }
    let truncated: String = label.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{truncated}…")
}

/// Pie & Donut series renderer using polygon-approximated wedge paths (works identically
/// across Canvas 2D, WebGPU Lyon tessellation, and native targets).
///
/// When multiple datasets are visible, automatically splits `plot_area` into an optimal
/// grid of sub-pies/donuts with per-dataset captions inside the same chart.
pub struct PieSeriesRenderer {
    chart_type: ChartType,
}

impl PieSeriesRenderer {
    pub fn new(chart_type: ChartType) -> Self {
        Self { chart_type }
    }
}

impl SeriesRenderer for PieSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        self.chart_type
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        let ds = ctx.dataset;
        let n = ds.len();
        if n == 0 {
            return out;
        }

        let total: f64 = ds.y[..n].iter().filter(|v| v.is_finite() && **v > 0.0).sum();
        if total <= 0.0 {
            return out;
        }

        let pie_indices: Vec<usize> = ctx
            .all_datasets
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                if !d.visible || d.is_empty() {
                    return false;
                }
                let eff = match ctx.default_type {
                    ChartType::Pie | ChartType::Donut => match d.chart_type {
                        Some(ct @ (ChartType::Pie | ChartType::Donut)) => ct,
                        _ => ctx.default_type,
                    },
                    _ => d.chart_type.unwrap_or(ctx.default_type),
                };
                matches!(eff, ChartType::Pie | ChartType::Donut)
                    && d.y[..d.len()].iter().any(|v| v.is_finite() && *v > 0.0)
            })
            .map(|(idx, _)| idx)
            .collect();

        let pie_count = pie_indices.len();
        let is_multi_pie = pie_count > 1;
        let (cx, cy, outer_r, explode_dist, caption_rect) = if is_multi_pie {
            let slot_idx = pie_indices
                .iter()
                .position(|&idx| idx == ctx.dataset_index)
                .unwrap_or(0);
            let label_h = 20.0_f32;
            let (cols, rows) =
                compute_pie_grid(pie_count, ctx.plot_area.width, ctx.plot_area.height, label_h);
            let cell_w = ctx.plot_area.width / cols as f32;
            let cell_h = ctx.plot_area.height / rows as f32;
            let row = slot_idx / cols;
            let col = slot_idx % cols;
            let items_in_row = if row == rows - 1 {
                pie_count - row * cols
            } else {
                cols
            };
            let row_offset_x = (cols - items_in_row) as f32 * cell_w * 0.5;
            let cell_x = ctx.plot_area.x + row_offset_x + col as f32 * cell_w;
            let cell_y = ctx.plot_area.y + row as f32 * cell_h;
            let pie_h = (cell_h - label_h).max(24.0);
            let cx = cell_x + cell_w * 0.5;
            let cy = cell_y + pie_h * 0.5;
            let outer_r = (cell_w.min(pie_h) * 0.40).max(12.0);
            let explode_dist = (outer_r * 0.11).clamp(5.0, 14.0);
            let caption_y = (cy + outer_r + 12.0).min(cell_y + cell_h - 6.0);
            (cx, cy, outer_r, explode_dist, Some((cx, caption_y, cell_w - 8.0)))
        } else {
            let cx = ctx.plot_area.x + ctx.plot_area.width * 0.5;
            let cy = ctx.plot_area.y + ctx.plot_area.height * 0.5;
            let outer_r = (ctx.plot_area.width.min(ctx.plot_area.height) * 0.42).max(16.0);
            let explode_dist = (outer_r * 0.11).clamp(10.0, 18.0);
            (cx, cy, outer_r, explode_dist, None)
        };

        let inner_r = if self.chart_type == ChartType::Donut {
            outer_r * 0.55
        } else {
            0.0
        };
        let sweep_total = 2.0 * PI;

        let mut angle = -PI * 0.5;
        for i in 0..n {
            let val = ds.y[i];
            if !val.is_finite() || val <= 0.0 {
                continue;
            }
            let frac = (val / total) as f32;
            let sweep = frac * sweep_total;
            let end_angle = angle + sweep;
            let mid_angle = angle + sweep * 0.5;
            let is_exploded = ctx.exploded_slices.contains(&(ctx.dataset_index, i));
            let offset = if is_exploded { explode_dist } else { 0.0 };
            let scx = cx + mid_angle.cos() * offset;
            let scy = cy + mid_angle.sin() * offset;
            let steps = ((sweep * 24.0).ceil() as usize).clamp(4, 64);

            let mut ops = Vec::with_capacity(steps * 2 + 3);
            if inner_r > 0.0 {
                let ix0 = scx + inner_r * angle.cos();
                let iy0 = scy + inner_r * angle.sin();
                ops.push(PathOp::MoveTo(ix0, iy0));
            } else {
                ops.push(PathOp::MoveTo(scx, scy));
            }

            for s in 0..=steps {
                let a = angle + (s as f32 / steps as f32) * sweep;
                ops.push(PathOp::LineTo(scx + outer_r * a.cos(), scy + outer_r * a.sin()));
            }

            if inner_r > 0.0 {
                for s in (0..=steps).rev() {
                    let a = angle + (s as f32 / steps as f32) * sweep;
                    ops.push(PathOp::LineTo(scx + inner_r * a.cos(), scy + inner_r * a.sin()));
                }
            }

            let fill = ds
                .point_colors
                .get(i)
                .and_then(|c| *c)
                .unwrap_or_else(|| palette_color(i));
            let style = ShapeStyle {
                fill,
                stroke: contrast_border(fill),
                stroke_width: if is_exploded { 1.75 } else { 1.0 },
                opacity: ds.opacity,
                layer: LAYER_SERIES,
                material: ds.material.or(ctx.series_material),
            };
            let slot = sink.create_path(&ops, true, style);
            out.slots.push(slot);

            if let Some((t_ds, t_pt, now_exploded)) = ctx.toggled_slice {
                if t_ds == ctx.dataset_index && t_pt == i {
                    let dx = mid_angle.cos() * explode_dist;
                    let dy = mid_angle.sin() * explode_dist;
                    let from_offset_px = if now_exploded { (-dx, -dy) } else { (dx, dy) };
                    sink.animate_once(
                        slot,
                        TransitionSpec {
                            delay_ms: 0,
                            duration_ms: 220,
                            from_scale: (1.0, 1.0),
                            to_scale: (1.0, 1.0),
                            from_opacity: ds.opacity,
                            to_opacity: ds.opacity,
                            easing: Easing::EaseOut,
                            anchor: (0.0, 0.0),
                            from_offset_px,
                            pivot_px: None,
                        },
                    );
                }
            }

            let mid_r = (outer_r + inner_r) * 0.5;
            let mx = scx + mid_r * mid_angle.cos();
            let my = scy + mid_r * mid_angle.sin();
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: 0.0,
                target_y: 0.0,
                target_opacity: ds.opacity,
                stagger_delay: (i as f32 / n.max(1) as f32) * 0.25,
                duration_fraction: None,
                animate_scale_y: true,
                animate_scale_x: true,
                anchor_x: 0.0,
                anchor_y: 0.0,
                pivot_px: None,
            });
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: i,
                x_value: ds.x[i],
                y_value: val,
                label: ds.point_label(i).or_else(|| ds.x_label(i)).map(str::to_string),
                screen_x: mx,
                screen_y: my,
                bounds: Rect::new(scx - outer_r, scy - outer_r, outer_r * 2.0, outer_r * 2.0),
                wedge: Some(WedgeBounds {
                    cx: scx,
                    cy: scy,
                    inner_r,
                    outer_r,
                    start_angle: angle,
                    end_angle,
                }),
                shape: None,
            });

            if ctx.show_values && sweep >= 0.24 && (outer_r - inner_r) >= 18.0 {
                let text_slot = sink.create_text(
                    mx,
                    my,
                    &format_compact_number(val),
                    if is_multi_pie { 9.5 } else { 10.5 },
                    contrast_text_on_fill(fill),
                    HorizontalAlign::Center,
                    LAYER_SERIES_LABELS,
                    0.0,
                );
                out.slots.push(text_slot);
            }

            angle = end_angle;
        }

        if let Some((cap_x, cap_y, max_w)) = caption_rect {
            if !ds.label.trim().is_empty() && max_w > 16.0 {
                let font_size = 11.5;
                let caption = truncate_caption(ds.label.trim(), max_w, font_size);
                let text_slot = sink.create_text(
                    cap_x,
                    cap_y,
                    &caption,
                    font_size,
                    ctx.text_color,
                    HorizontalAlign::Center,
                    LAYER_SERIES_LABELS,
                    0.0,
                );
                out.slots.push(text_slot);
            }
        }

        out
    }
}

/// 2D Heatmap / Matrix renderer using [`ScaleColor`].
pub struct HeatmapSeriesRenderer;

impl SeriesRenderer for HeatmapSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Heatmap
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        // Render the unified 2D heatmap matrix once (on the first visible dataset)
        let first_visible = ctx
            .all_datasets
            .iter()
            .position(|d| d.visible && !d.is_empty());
        if first_visible != Some(ctx.dataset_index) {
            return out;
        }

        let matrix = crate::data::HeatmapMatrix::from_datasets(ctx.all_datasets);
        let n_cols = matrix.cols.len().max(1);
        let n_rows = matrix.rows.len().max(1);
        let total_cells = n_cols * n_rows;

        let color_scale =
            ScaleColor::from_hex_stops((matrix.min_val, matrix.max_val), ctx.color_scale);
        let x_band = ctx
            .x_scale
            .bandwidth()
            .unwrap_or_else(|| ctx.plot_area.width / n_cols as f32);
        let y_band = ctx
            .y_scale
            .bandwidth()
            .unwrap_or_else(|| ctx.plot_area.height / n_rows as f32);
        let gap = 2.0_f32.min(x_band * 0.2).min(y_band * 0.2).max(1.0);
        let cell_w = (x_band - gap).max(3.0);
        let cell_h = (y_band - gap).max(3.0);
        let radius = (cell_w.min(cell_h) * 0.12).min(2.0);
        let ds_opacity = ctx.dataset.opacity;

        for (r_idx, row_cells) in matrix.cells.iter().enumerate() {
            let row_y = ctx.y_scale.map_category(&matrix.rows[r_idx]) + gap * 0.5;
            for (c_idx, cell_opt) in row_cells.iter().enumerate() {
                let col_x = ctx.x_scale.map_category(&matrix.cols[c_idx]) + gap * 0.5;
                let linear_idx = r_idx * n_cols + c_idx;
                let stagger = (linear_idx as f32 / total_cells.max(1) as f32) * 0.22;

                let Some(cell) = cell_opt else {
                    // Subtle empty matrix cell so sparse heatmaps keep a complete grid
                    let empty_style = ShapeStyle {
                        fill: [0.5, 0.55, 0.65, 0.08],
                        stroke: [0.5, 0.55, 0.65, 0.14],
                        stroke_width: 0.75,
                        opacity: 1.0,
                        layer: LAYER_SERIES,
                        material: None,
                    };
                    let slot =
                        sink.create_round_rect(col_x, row_y, cell_w, cell_h, radius, empty_style);
                    out.slots.push(slot);
                    continue;
                };

                let fill = cell
                    .color_override
                    .unwrap_or_else(|| color_scale.map(cell.value));
                let style = ShapeStyle {
                    fill,
                    stroke: contrast_border(fill),
                    stroke_width: 1.0,
                    opacity: (ds_opacity * 0.94).clamp(0.0, 1.0),
                    layer: LAYER_SERIES,
                    material: ctx.dataset.material.or(ctx.series_material),
                };
                let slot = sink.create_round_rect(col_x, row_y, cell_w, cell_h, radius, style);
                out.slots.push(slot);

                out.animated_marks.push(AnimatedMark {
                    slot,
                    target_x: col_x,
                    target_y: row_y,
                    target_opacity: (ds_opacity * 0.94).clamp(0.0, 1.0),
                    stagger_delay: stagger,
                    duration_fraction: None,
                    animate_scale_y: true,
                    animate_scale_x: true,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    pivot_px: None,
                });

                let text_color = color_scale.contrast_text(cell.value);
                if matrix.is_folded_grid && cell_w >= 48.0 && cell_h >= 34.0 {
                    let short_lbl = if cell.display_label.chars().count() > 12 {
                        let s: String = cell.display_label.chars().take(11).collect();
                        format!("{s}…")
                    } else {
                        cell.display_label.clone()
                    };
                    let lbl_slot = sink.create_text(
                        col_x + cell_w * 0.5,
                        row_y + cell_h * 0.5 - 7.0,
                        &short_lbl,
                        9.5,
                        text_color,
                        HorizontalAlign::Center,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    let val_slot = sink.create_text(
                        col_x + cell_w * 0.5,
                        row_y + cell_h * 0.5 + 7.0,
                        &format_compact_number(cell.value),
                        10.5,
                        text_color,
                        HorizontalAlign::Center,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    for ts in [lbl_slot, val_slot] {
                        out.slots.push(ts);
                        out.animated_marks.push(AnimatedMark {
                            slot: ts,
                            target_x: col_x + cell_w * 0.5,
                            target_y: row_y + cell_h * 0.5,
                            target_opacity: 1.0,
                            stagger_delay: stagger,
                            duration_fraction: None,
                            animate_scale_y: false,
                            animate_scale_x: false,
                            anchor_x: 0.0,
                            anchor_y: 0.0,
                            pivot_px: None,
                        });
                    }
                } else if cell_w >= 32.0 && cell_h >= 18.0 {
                    let text_slot = sink.create_text(
                        col_x + cell_w * 0.5,
                        row_y + cell_h * 0.5,
                        &format_compact_number(cell.value),
                        10.0,
                        text_color,
                        HorizontalAlign::Center,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    out.slots.push(text_slot);
                    out.animated_marks.push(AnimatedMark {
                        slot: text_slot,
                        target_x: col_x + cell_w * 0.5,
                        target_y: row_y + cell_h * 0.5,
                        target_opacity: 1.0,
                        stagger_delay: stagger,
                        duration_fraction: None,
                        animate_scale_y: false,
                        animate_scale_x: false,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: None,
                    });
                }

                out.hit_targets.push(HitTarget {
                    dataset_index: cell.dataset_index,
                    point_index: cell.point_index,
                    x_value: c_idx as f64,
                    y_value: cell.value,
                    label: Some(cell.display_label.clone()),
                    screen_x: col_x + cell_w * 0.5,
                    screen_y: row_y + cell_h * 0.5,
                    bounds: Rect::new(col_x, row_y, cell_w, cell_h),
                    wedge: None,
                shape: None,
                });
            }
        }

        out
    }
}

/// Funnel series renderer drawing centered tapered stage trapezoids.
pub struct FunnelSeriesRenderer;

impl SeriesRenderer for FunnelSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Funnel
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        let ds = ctx.dataset;
        let n = ds.len();
        if n == 0 {
            return out;
        }

        let max_v = ds.y[..n]
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .fold(0.0_f64, f64::max);
        if max_v <= 0.0 {
            return out;
        }

        let gap = 4.0;
        let stage_h = ((ctx.plot_area.height - gap * (n.saturating_sub(1)) as f32) / n as f32)
            .max(10.0);
        let cx = ctx.plot_area.x + ctx.plot_area.width * 0.5;
        let max_w = ctx.plot_area.width * 0.88;

        for i in 0..n {
            let v0 = ds.y[i].max(0.0);
            let v1 = if i + 1 < n {
                ds.y[i + 1].max(0.0)
            } else {
                v0 * 0.72
            };
            let top_w = ((v0 / max_v) as f32 * max_w).max(12.0);
            let bot_w = ((v1 / max_v) as f32 * max_w).max(10.0);
            let y0 = ctx.plot_area.y + i as f32 * (stage_h + gap);
            let y1 = y0 + stage_h;

            let ops = [
                PathOp::MoveTo(cx - top_w * 0.5, y0),
                PathOp::LineTo(cx + top_w * 0.5, y0),
                PathOp::LineTo(cx + bot_w * 0.5, y1),
                PathOp::LineTo(cx - bot_w * 0.5, y1),
            ];
            let fill = ds
                .point_colors
                .get(i)
                .and_then(|c| *c)
                .unwrap_or_else(|| palette_color(i));
            let style = ShapeStyle {
                fill,
                stroke: contrast_border(fill),
                stroke_width: 1.0,
                opacity: ds.opacity,
                layer: LAYER_SERIES,
                material: ds.material.or(ctx.series_material),
            };
            let slot = sink.create_path(&ops, true, style);
            out.slots.push(slot);
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: 0.0,
                target_y: 0.0,
                target_opacity: ds.opacity,
                stagger_delay: (i as f32 / n as f32) * 0.2,
                duration_fraction: None,
                animate_scale_y: false,
                animate_scale_x: true,
                anchor_x: 0.0,
                anchor_y: 0.0,
                pivot_px: None,
            });
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: i,
                x_value: i as f64,
                y_value: v0,
                label: ds.point_label(i).or_else(|| ds.x_label(i)).map(str::to_string),
                screen_x: cx,
                screen_y: (y0 + y1) * 0.5,
                bounds: Rect::new(cx - top_w * 0.5, y0, top_w, stage_h),
                wedge: None,
                shape: None,
            });

            if ctx.show_values && stage_h >= 14.0 {
                let text_slot = sink.create_text(
                    cx,
                    (y0 + y1) * 0.5,
                    &format_compact_number(v0),
                    10.5,
                    contrast_text_on_fill(fill),
                    HorizontalAlign::Center,
                    LAYER_SERIES_LABELS,
                    0.0,
                );
                out.slots.push(text_slot);
            }
        }

        out
    }
}

/// Waterfall series renderer drawing cumulative running deltas and total columns.
pub struct WaterfallSeriesRenderer;

impl SeriesRenderer for WaterfallSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Waterfall
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        let ds = ctx.dataset;
        let n = ds.len();
        if n == 0 {
            return out;
        }

        let slot_span = compute_bar_slot_span(&[ds], ctx.x_scale, ctx.plot_area.width);
        let (raw_bar_w, _, _) = compute_bar_slot_geometry(slot_span, 1, ds.bar_width);
        let bar_w = if ds.bar_width.is_some() {
            raw_bar_w
        } else {
            raw_bar_w.min(56.0)
        };
        let stroke_w = if bar_w < 6.0 || (slot_span - bar_w) < 1.5 {
            0.0
        } else {
            1.0
        };
        let pos_color = parse_hex_rgba("#34d399");
        let neg_color = parse_hex_rgba("#f87171");
        let tot_color = parse_hex_rgba("#38bdf8");

        let mut running = 0.0_f64;
        for i in 0..n {
            let val = ds.y[i];
            if !val.is_finite() {
                continue;
            }
            let is_total = ds.is_total.get(i).copied().unwrap_or(false)
                || ds
                    .point_label(i)
                    .or_else(|| ds.x_label(i))
                    .is_some_and(|l| l.eq_ignore_ascii_case("total"));

            let (start_v, end_v, fill) = if is_total {
                let target = if val != 0.0 { val } else { running };
                running = target;
                (0.0, target, tot_color)
            } else {
                let s = running;
                running += val;
                let c = if val >= 0.0 { pos_color } else { neg_color };
                (s, running, c)
            };

            let cx = map_x_coord(ds, i, ctx.x_scale);
            let x = cx - bar_w * 0.5;
            let y_start = ctx.y_scale.map_numeric(start_v);
            let y_end = ctx.y_scale.map_numeric(end_v);
            let top = y_start.min(y_end);
            let h = (y_start - y_end).abs().max(2.0);
            let mut style = resolve_mark_style(ds, i, ctx.series_material, stroke_w, 1.0);
            if ds.point_colors.get(i).and_then(|c| *c).is_none() {
                style.fill = fill;
                style.stroke = contrast_border(fill);
            }
            let slot = sink.create_round_rect(x, top, bar_w, h, 3.0, style);
            out.slots.push(slot);
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: x,
                target_y: top,
                target_opacity: ds.opacity,
                stagger_delay: (i as f32 / n.max(1) as f32) * 0.2,
                duration_fraction: None,
                animate_scale_y: true,
                animate_scale_x: false,
                anchor_x: 0.0,
                anchor_y: if end_v >= start_v { 1.0 } else { -1.0 },
                pivot_px: None,
            });
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: i,
                x_value: ds.x[i],
                y_value: val,
                label: ds.point_label(i).or_else(|| ds.x_label(i)).map(str::to_string),
                screen_x: cx,
                screen_y: top,
                bounds: Rect::new(x, top, bar_w, h),
                wedge: None,
                shape: None,
            });

            if ctx.show_values && bar_w >= 10.0 {
                let ty = if end_v >= start_v {
                    (top - 8.0).max(ctx.plot_area.y + 6.0)
                } else {
                    (top + h + 9.0).min(ctx.plot_area.y + ctx.plot_area.height - 6.0)
                };
                let text_slot = sink.create_text(
                    cx,
                    ty,
                    &format_compact_number(val),
                    10.0,
                    ctx.text_color,
                    HorizontalAlign::Center,
                    LAYER_SERIES_LABELS,
                    0.0,
                );
                out.slots.push(text_slot);
            }
        }

        out
    }
}

/// Histogram series renderer binning continuous numeric `y` observations into
/// contiguous equal-width intervals with support for vertical/horizontal
/// orientation and multi-series overlay or stacking.
pub struct HistogramSeriesRenderer;

impl SeriesRenderer for HistogramSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Histogram
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        let ds = ctx.dataset;
        if ds.is_empty() {
            return out;
        }

        let hist = HistogramData::from_datasets(
            ctx.all_datasets,
            ctx.default_type,
            ctx.bin_count,
            ctx.x_axis_domain,
            ctx.stacked,
        );
        let Some(series) = hist.series_for(ctx.dataset_index) else {
            return out;
        };

        let bin_count = series.bins.len();
        if bin_count == 0 {
            return out;
        }

        let horizontal = ctx.orientation == ChartOrientation::Horizontal;
        let is_stacked = ctx.stacked && hist.series.len() > 1;
        let is_overlaid = !is_stacked && hist.series.len() > 1;
        let opacity_scale = if is_overlaid { 0.65 } else { 1.0 };

        let bin_scale = if horizontal { ctx.y_scale } else { ctx.x_scale };
        let freq_scale = if horizontal { ctx.x_scale } else { ctx.y_scale };
        let pa = ctx.plot_area;

        for bin in &series.bins {
            if bin.count == 0 {
                continue;
            }
            let base_val = if is_stacked {
                hist.stacked_baseline(ctx.dataset_index, bin.index)
            } else {
                0.0
            };
            let top_val = base_val + bin.count as f64;

            let b0 = bin_scale.map_numeric(bin.start);
            let b1 = bin_scale.map_numeric(bin.end);
            let f0 = freq_scale.map_numeric(base_val);
            let f1 = freq_scale.map_numeric(top_val);

            let (rx, ry, rw, rh, bin_span) = if horizontal {
                let top = b0.min(b1).clamp(pa.y, pa.y + pa.height);
                let bottom = b0.max(b1).clamp(pa.y, pa.y + pa.height);
                let bh = (bottom - top).max(1.0);
                let left = f0.min(f1).max(pa.x);
                let right = f0.max(f1).min(pa.x + pa.width);
                let bw = (right - left).max(1.0);
                (left, top, bw, bh, bh)
            } else {
                let left = b0.min(b1).clamp(pa.x, pa.x + pa.width);
                let right = b0.max(b1).clamp(pa.x, pa.x + pa.width);
                let bw = (right - left).max(1.0);
                let top = f0.min(f1).max(pa.y);
                let bottom = f0.max(f1).min(pa.y + pa.height);
                let bh = (bottom - top).max(1.0);
                (left, top, bw, bh, bw)
            };

            let radius = ds
                .border_radius
                .unwrap_or(1.5)
                .min(rw * 0.5)
                .min(rh * 0.5)
                .max(0.0);
            let stroke_w = if bin_span < 4.0 { 0.0 } else { 1.0 };
            let style = resolve_mark_style(ds, bin.index, ctx.series_material, stroke_w, opacity_scale);
            let slot = sink.create_round_rect(rx, ry, rw, rh, radius, style);
            out.slots.push(slot);

            let stagger = if bin_count > 1 {
                (bin.index as f32 / (bin_count - 1) as f32) * 0.25
            } else {
                0.0
            };
            let (anchor_x, anchor_y) = if horizontal { (-1.0, 0.0) } else { (0.0, 1.0) };
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: rx,
                target_y: ry,
                target_opacity: (ds.opacity * opacity_scale).clamp(0.0, 1.0),
                stagger_delay: stagger,
                duration_fraction: None,
                animate_scale_y: !horizontal,
                animate_scale_x: horizontal,
                anchor_x,
                anchor_y,
                pivot_px: None,
            });

            let closing = if bin.index + 1 == bin_count { "]" } else { ")" };
            let range_label = format!(
                "[{}, {}{}",
                format_compact_number(bin.start),
                format_compact_number(bin.end),
                closing
            );
            let hit_w = rw.max(12.0);
            let hit_h = rh.max(12.0);
            let hit_x = rx - (hit_w - rw) * 0.5;
            let hit_y = ry - (hit_h - rh) * 0.5;
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: bin.index,
                x_value: bin.midpoint(),
                y_value: bin.count as f64,
                label: Some(range_label),
                screen_x: if horizontal { rx + rw } else { rx + rw * 0.5 },
                screen_y: if horizontal { ry + rh * 0.5 } else { ry },
                bounds: Rect::new(hit_x, hit_y, hit_w, hit_h),
                wedge: None,
                shape: None,
            });

            if ctx.show_values {
                let text = format_compact_number(bin.count as f64);
                if horizontal && rh >= 10.0 {
                    let tx = (rx + rw + 5.0).min(pa.x + pa.width - 4.0);
                    let text_slot = sink.create_text(
                        tx,
                        ry + rh * 0.5,
                        &text,
                        10.0,
                        ctx.text_color,
                        HorizontalAlign::Left,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    out.slots.push(text_slot);
                } else if !horizontal && rw >= 10.0 {
                    let ty = (ry - 8.0).max(pa.y + 6.0);
                    let text_slot = sink.create_text(
                        rx + rw * 0.5,
                        ty,
                        &text,
                        10.0,
                        ctx.text_color,
                        HorizontalAlign::Center,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    out.slots.push(text_slot);
                }
            }
        }

        out
    }
}
