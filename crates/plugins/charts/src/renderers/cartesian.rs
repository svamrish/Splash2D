use crate::config::format_compact_number;
use crate::data::downsample_lttb_indices;
use crate::renderers::{
    compute_bar_slot_geometry, compute_bar_slot_span, contrast_text_on_fill, map_x_coord,
    resolve_mark_style, AnimatedMark, HitTarget, SeriesRenderContext, SeriesRenderOutput,
    SeriesRenderer,
};
use crate::scene_sink::{ChartSceneSink, PathOp, ShapeStyle};
use crate::types::{ChartOrientation, ChartType, HorizontalAlign, Rect, LAYER_SERIES, LAYER_SERIES_LABELS};

#[inline]
fn lerp_pt(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

#[inline]
fn eval_cubic_x(x0: f32, x1: f32, x2: f32, x3: f32, t: f32) -> f32 {
    let mt = 1.0 - t;
    mt * mt * mt * x0 + 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t * x3
}

/// Solves `B_x(t) == target_x` on `t in [0, 1]` for a left-to-right monotonic cubic segment.
fn solve_cubic_t_for_x(x0: f32, x1: f32, x2: f32, x3: f32, target_x: f32) -> f32 {
    if target_x <= x0 {
        return 0.0;
    }
    if target_x >= x3 {
        return 1.0;
    }
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if eval_cubic_x(x0, x1, x2, x3, mid) < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Splits cubic `(p0, p1, p2, p3)` at `t` using exact de Casteljau subdivision.
fn split_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t: f32,
) -> ([(f32, f32); 4], [(f32, f32); 4]) {
    let q0 = lerp_pt(p0, p1, t);
    let q1 = lerp_pt(p1, p2, t);
    let q2 = lerp_pt(p2, p3, t);
    let r0 = lerp_pt(q0, q1, t);
    let r1 = lerp_pt(q1, q2, t);
    let s = lerp_pt(r0, r1, t);
    ([p0, q0, r0, s], [s, r1, q2, p3])
}

/// Extracts the exact sub-cubic for parameter range `[t0, t1]` in `[0, 1]`.
fn sub_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t0: f32,
    t1: f32,
) -> [(f32, f32); 4] {
    let (left, _) = split_cubic(p0, p1, p2, p3, t1);
    if t0 <= 1e-6 {
        return left;
    }
    let u = (t0 / t1.max(1e-6)).clamp(0.0, 1.0);
    let (_, mid) = split_cubic(left[0], left[1], left[2], left[3], u);
    mid
}

struct ClippedSegment {
    start: (f32, f32),
    op: PathOp,
    t0: f32,
    t1: f32,
}

/// Computes segment `i` (`pts[i] -> pts[i + 1]`) clipped horizontally to `[clip_left, clip_right]`.
fn clip_segment_x(
    points: &[(f32, f32)],
    i: usize,
    curved: bool,
    clip_left: f32,
    clip_right: f32,
) -> Option<ClippedSegment> {
    let p1 = points[i];
    let p2 = points[i + 1];
    if (p1.0 < clip_left && p2.0 < clip_left) || (p1.0 > clip_right && p2.0 > clip_right) {
        return None;
    }

    let needs_clip =
        p1.0 < clip_left || p1.0 > clip_right || p2.0 < clip_left || p2.0 > clip_right;

    if curved && points.len() > 2 {
        let p0 = points[i.saturating_sub(1)];
        let p3 = points[(i + 2).min(points.len() - 1)];
        let cp1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
        let cp2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
        if !needs_clip || p2.0 <= p1.0 + 1e-6 {
            return Some(ClippedSegment {
                start: p1,
                op: PathOp::CubicTo {
                    cp1_x: cp1.0,
                    cp1_y: cp1.1,
                    cp2_x: cp2.0,
                    cp2_y: cp2.1,
                    x: p2.0,
                    y: p2.1,
                },
                t0: 0.0,
                t1: 1.0,
            });
        }
        let t0 = if p1.0 < clip_left {
            solve_cubic_t_for_x(p1.0, cp1.0, cp2.0, p2.0, clip_left)
        } else {
            0.0
        };
        let t1 = if p2.0 > clip_right {
            solve_cubic_t_for_x(p1.0, cp1.0, cp2.0, p2.0, clip_right)
        } else {
            1.0
        };
        if t1 <= t0 + 1e-5 {
            return None;
        }
        let sub = sub_cubic(p1, cp1, cp2, p2, t0, t1);
        Some(ClippedSegment {
            start: sub[0],
            op: PathOp::CubicTo {
                cp1_x: sub[1].0,
                cp1_y: sub[1].1,
                cp2_x: sub[2].0,
                cp2_y: sub[2].1,
                x: sub[3].0,
                y: sub[3].1,
            },
            t0,
            t1,
        })
    } else {
        if !needs_clip || p2.0 <= p1.0 + 1e-6 {
            return Some(ClippedSegment {
                start: p1,
                op: PathOp::LineTo(p2.0, p2.1),
                t0: 0.0,
                t1: 1.0,
            });
        }
        let dx = p2.0 - p1.0;
        let t0 = if p1.0 < clip_left {
            ((clip_left - p1.0) / dx).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t1 = if p2.0 > clip_right {
            ((clip_right - p1.0) / dx).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if t1 <= t0 + 1e-5 {
            return None;
        }
        let q1 = lerp_pt(p1, p2, t0);
        let q2 = lerp_pt(p1, p2, t1);
        Some(ClippedSegment {
            start: q1,
            op: PathOp::LineTo(q2.0, q2.1),
            t0,
            t1,
        })
    }
}

/// Shared spline builder clipped cleanly to `[clip_left, clip_right]` (DRY between Line and Area).
fn build_clipped_polyline_ops(
    points: &[(f32, f32)],
    curved: bool,
    clip_left: f32,
    clip_right: f32,
) -> Vec<PathOp> {
    if points.len() < 2 {
        return Vec::new();
    }
    let mut ops = Vec::with_capacity(points.len());
    let mut last_end: Option<(f32, f32)> = None;
    for i in 0..(points.len() - 1) {
        let Some(seg) = clip_segment_x(points, i, curved, clip_left, clip_right) else {
            continue;
        };
        let needs_move = match last_end {
            None => true,
            Some((lx, ly)) => (lx - seg.start.0).abs() > 0.5 || (ly - seg.start.1).abs() > 0.5,
        };
        if needs_move {
            ops.push(PathOp::MoveTo(seg.start.0, seg.start.1));
        }
        last_end = Some(match seg.op {
            PathOp::LineTo(x, y) | PathOp::CubicTo { x, y, .. } | PathOp::MoveTo(x, y) => (x, y),
        });
        ops.push(seg.op);
    }
    ops
}

/// Line series renderer with automatic LTTB downsampling for large datasets.
pub struct LineSeriesRenderer;

impl SeriesRenderer for LineSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Line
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

        let clip_left = ctx.plot_area.x;
        let clip_right = ctx.plot_area.x + ctx.plot_area.width;

        let indices = downsample_lttb_indices(&ds.x[..n], &ds.y[..n], ctx.max_render_points);
        let mut pts = Vec::with_capacity(indices.len());
        for &idx in &indices {
            let px = map_x_coord(ds, idx, ctx.x_scale);
            let py = ctx.y_scale.map_numeric(ds.y[idx]);
            pts.push((px, py));
            if px >= clip_left - 0.5 && px <= clip_right + 0.5 {
                out.hit_targets.push(HitTarget {
                    dataset_index: ctx.dataset_index,
                    point_index: idx,
                    x_value: ds.x[idx],
                    y_value: ds.y[idx],
                    label: ds.point_label(idx).or_else(|| ds.x_label(idx)).map(str::to_string),
                    screen_x: px,
                    screen_y: py,
                    bounds: Rect::new(px - 20.0, ctx.plot_area.y, 40.0, ctx.plot_area.height),
                    wedge: None,
                    shape: None,
                });
            }
        }

        if pts.len() >= 2 {
            let line_style = ShapeStyle {
                fill: [0.0, 0.0, 0.0, 0.0],
                stroke: ds.border_color.unwrap_or(ds.color),
                stroke_width: ds.stroke_width.max(1.0),
                opacity: ds.opacity,
                layer: LAYER_SERIES,
                material: ds.material.or(ctx.series_material),
            };
            if ctx.animate && pts.len() <= 250 {
                let seg_count = pts.len() - 1;
                let seg_frac = 1.0 / seg_count as f32;
                for i in 0..seg_count {
                    let Some(seg) = clip_segment_x(&pts, i, ds.curved, clip_left, clip_right) else {
                        continue;
                    };
                    let seg_ops = [PathOp::MoveTo(seg.start.0, seg.start.1), seg.op];
                    let slot = sink.create_path(&seg_ops, false, line_style);
                    out.slots.push(slot);
                    out.animated_marks.push(AnimatedMark {
                        slot,
                        target_x: seg.start.0,
                        target_y: seg.start.1,
                        target_opacity: ds.opacity,
                        stagger_delay: i as f32 * seg_frac,
                        duration_fraction: Some(seg_frac),
                        animate_scale_y: true,
                        animate_scale_x: true,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: Some(seg.start),
                    });
                }
            } else {
                let ops = build_clipped_polyline_ops(&pts, ds.curved, clip_left, clip_right);
                if !ops.is_empty() {
                    let slot = sink.create_path(&ops, false, line_style);
                    out.slots.push(slot);
                    out.animated_marks.push(AnimatedMark {
                        slot,
                        target_x: 0.0,
                        target_y: 0.0,
                        target_opacity: ds.opacity,
                        stagger_delay: 0.0,
                        duration_fraction: None,
                        animate_scale_y: false,
                        animate_scale_x: true,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: None,
                    });
                }
            }
        }

        if ds.show_points && pts.len() <= 250 {
            let r = ds.point_radius.unwrap_or(3.5);
            let denom = pts.len().saturating_sub(1).max(1) as f32;
            for (k, &(px, py)) in pts.iter().enumerate() {
                if px < clip_left - 0.5 || px > clip_right + 0.5 {
                    continue;
                }
                let idx = indices[k];
                let style = resolve_mark_style(ds, idx, ctx.series_material, 1.2, 1.0);
                let slot = sink.create_ellipse(px, py, r, r, style);
                out.slots.push(slot);
                out.animated_marks.push(AnimatedMark {
                    slot,
                    target_x: px,
                    target_y: py,
                    target_opacity: ds.opacity,
                    stagger_delay: (k as f32 / denom) * 0.92,
                    duration_fraction: Some(0.14),
                    animate_scale_y: true,
                    animate_scale_x: true,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    pivot_px: None,
                });
            }
        }

        if ctx.show_values && pts.len() <= 60 {
            let font_size = 10.0;
            for (k, &(px, py)) in pts.iter().enumerate() {
                if px < clip_left - 0.5 || px > clip_right + 0.5 {
                    continue;
                }
                let idx = indices[k];
                let yv = ds.y[idx];
                if !yv.is_finite() {
                    continue;
                }
                let ly = (py - 10.0).max(ctx.plot_area.y + 6.0);
                let text_slot = sink.create_text(
                    px,
                    ly,
                    &format_compact_number(yv),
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

/// Area series renderer supporting stacked baselines and smooth curves.
pub struct AreaSeriesRenderer;

impl SeriesRenderer for AreaSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Area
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

        let clip_left = ctx.plot_area.x;
        let clip_right = ctx.plot_area.x + ctx.plot_area.width;

        let indices = downsample_lttb_indices(&ds.x[..n], &ds.y[..n], ctx.max_render_points);
        let baselines = ctx.stack_cache.baselines.get(ctx.dataset_index);
        let plot_bottom = ctx.plot_area.y + ctx.plot_area.height;

        let mut top_pts = Vec::with_capacity(indices.len());
        let mut base_pts = Vec::with_capacity(indices.len());

        for &idx in &indices {
            let px = map_x_coord(ds, idx, ctx.x_scale);
            let base_val = baselines.and_then(|b| b.get(idx)).copied().unwrap_or(0.0);
            let top_y = ctx.y_scale.map_numeric(base_val + ds.y[idx]);
            let base_y = ctx.y_scale.map_numeric(base_val).min(plot_bottom);
            top_pts.push((px, top_y));
            base_pts.push((px, base_y));
            if px >= clip_left - 0.5 && px <= clip_right + 0.5 {
                out.hit_targets.push(HitTarget {
                    dataset_index: ctx.dataset_index,
                    point_index: idx,
                    x_value: ds.x[idx],
                    y_value: ds.y[idx],
                    label: ds.point_label(idx).or_else(|| ds.x_label(idx)).map(str::to_string),
                    screen_x: px,
                    screen_y: top_y,
                    bounds: Rect::new(px - 20.0, ctx.plot_area.y, 40.0, ctx.plot_area.height),
                    wedge: None,
                    shape: None,
                });
            }
        }

        if top_pts.len() >= 2 {
            let fill_color = [ds.color[0], ds.color[1], ds.color[2], (ds.color[3] * 0.28).min(0.45)];
            let fill_style = ShapeStyle {
                fill: fill_color,
                stroke: [0.0, 0.0, 0.0, 0.0],
                stroke_width: 0.0,
                opacity: ds.opacity,
                layer: LAYER_SERIES,
                material: ds.material.or(ctx.series_material),
            };
            let stroke_style = ShapeStyle {
                fill: [0.0, 0.0, 0.0, 0.0],
                stroke: ds.border_color.unwrap_or(ds.color),
                stroke_width: ds.stroke_width.max(1.5),
                opacity: ds.opacity,
                layer: LAYER_SERIES,
                material: None,
            };

            if ctx.animate && top_pts.len() <= 250 {
                let seg_count = top_pts.len() - 1;
                let seg_frac = 1.0 / seg_count as f32;

                // Sweep area fill slices left-to-right in lockstep with the top stroke segments
                for i in 0..seg_count {
                    let Some(seg) = clip_segment_x(&top_pts, i, ds.curved, clip_left, clip_right) else {
                        continue;
                    };
                    let b1 = lerp_pt(base_pts[i], base_pts[i + 1], seg.t0);
                    let b2 = lerp_pt(base_pts[i], base_pts[i + 1], seg.t1);
                    let slice_ops = [
                        PathOp::MoveTo(seg.start.0, seg.start.1),
                        seg.op,
                        PathOp::LineTo(b2.0, b2.1),
                        PathOp::LineTo(b1.0, b1.1),
                    ];
                    let fill_slot = sink.create_path(&slice_ops, true, fill_style);
                    out.slots.push(fill_slot);
                    out.animated_marks.push(AnimatedMark {
                        slot: fill_slot,
                        target_x: seg.start.0,
                        target_y: seg.start.1,
                        target_opacity: ds.opacity,
                        stagger_delay: i as f32 * seg_frac,
                        duration_fraction: Some(seg_frac),
                        animate_scale_y: false,
                        animate_scale_x: true,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: Some(seg.start),
                    });
                }

                // Draw top line segments sequentially left-to-right (identical to LineSeriesRenderer)
                for i in 0..seg_count {
                    let Some(seg) = clip_segment_x(&top_pts, i, ds.curved, clip_left, clip_right) else {
                        continue;
                    };
                    let seg_ops = [PathOp::MoveTo(seg.start.0, seg.start.1), seg.op];
                    let stroke_slot = sink.create_path(&seg_ops, false, stroke_style);
                    out.slots.push(stroke_slot);
                    out.animated_marks.push(AnimatedMark {
                        slot: stroke_slot,
                        target_x: seg.start.0,
                        target_y: seg.start.1,
                        target_opacity: ds.opacity,
                        stagger_delay: i as f32 * seg_frac,
                        duration_fraction: Some(seg_frac),
                        animate_scale_y: true,
                        animate_scale_x: true,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: Some(seg.start),
                    });
                }
            } else {
                let mut stroke_ops = Vec::with_capacity(top_pts.len());
                let mut clipped_base = Vec::with_capacity(top_pts.len());
                let mut last_end: Option<(f32, f32)> = None;
                for i in 0..(top_pts.len() - 1) {
                    let Some(seg) = clip_segment_x(&top_pts, i, ds.curved, clip_left, clip_right) else {
                        continue;
                    };
                    let b1 = lerp_pt(base_pts[i], base_pts[i + 1], seg.t0);
                    let b2 = lerp_pt(base_pts[i], base_pts[i + 1], seg.t1);
                    let needs_move = match last_end {
                        None => true,
                        Some((lx, ly)) => {
                            (lx - seg.start.0).abs() > 0.5 || (ly - seg.start.1).abs() > 0.5
                        }
                    };
                    if needs_move {
                        stroke_ops.push(PathOp::MoveTo(seg.start.0, seg.start.1));
                        clipped_base.push(b1);
                    }
                    clipped_base.push(b2);
                    last_end = Some(match seg.op {
                        PathOp::LineTo(x, y)
                        | PathOp::CubicTo { x, y, .. }
                        | PathOp::MoveTo(x, y) => (x, y),
                    });
                    stroke_ops.push(seg.op);
                }

                if !stroke_ops.is_empty() {
                    let mut fill_ops = stroke_ops.clone();
                    for &(bx, by) in clipped_base.iter().rev() {
                        fill_ops.push(PathOp::LineTo(bx, by));
                    }
                    let fill_slot = sink.create_path(&fill_ops, true, fill_style);
                    out.slots.push(fill_slot);
                    out.animated_marks.push(AnimatedMark {
                        slot: fill_slot,
                        target_x: 0.0,
                        target_y: 0.0,
                        target_opacity: ds.opacity,
                        stagger_delay: 0.0,
                        duration_fraction: None,
                        animate_scale_y: false,
                        animate_scale_x: true,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: None,
                    });

                    let stroke_slot = sink.create_path(&stroke_ops, false, stroke_style);
                    out.slots.push(stroke_slot);
                    out.animated_marks.push(AnimatedMark {
                        slot: stroke_slot,
                        target_x: 0.0,
                        target_y: 0.0,
                        target_opacity: ds.opacity,
                        stagger_delay: 0.0,
                        duration_fraction: None,
                        animate_scale_y: false,
                        animate_scale_x: true,
                        anchor_x: 0.0,
                        anchor_y: 0.0,
                        pivot_px: None,
                    });
                }
            }
        }

        if ds.show_points && top_pts.len() <= 250 {
            let r = ds.point_radius.unwrap_or(3.5);
            let denom = top_pts.len().saturating_sub(1).max(1) as f32;
            for (k, &(px, py)) in top_pts.iter().enumerate() {
                if px < clip_left - 0.5 || px > clip_right + 0.5 {
                    continue;
                }
                let idx = indices[k];
                let style = resolve_mark_style(ds, idx, ctx.series_material, 1.2, 1.0);
                let slot = sink.create_ellipse(px, py, r, r, style);
                out.slots.push(slot);
                out.animated_marks.push(AnimatedMark {
                    slot,
                    target_x: px,
                    target_y: py,
                    target_opacity: ds.opacity,
                    stagger_delay: (k as f32 / denom) * 0.92,
                    duration_fraction: Some(0.14),
                    animate_scale_y: true,
                    animate_scale_x: true,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    pivot_px: None,
                });
            }
        }

        if ctx.show_values && top_pts.len() <= 60 {
            let font_size = 10.0;
            for (k, &(px, py)) in top_pts.iter().enumerate() {
                if px < clip_left - 0.5 || px > clip_right + 0.5 {
                    continue;
                }
                let idx = indices[k];
                let yv = ds.y[idx];
                if !yv.is_finite() {
                    continue;
                }
                let ly = (py - 10.0).max(ctx.plot_area.y + 6.0);
                let text_slot = sink.create_text(
                    px,
                    ly,
                    &format_compact_number(yv),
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

/// Bar series renderer supporting vertical/horizontal orientation, grouped bars,
/// and O(1)-lookup stacked baselines from [`StackCache`].
pub struct BarSeriesRenderer;

impl SeriesRenderer for BarSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Bar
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

        let bar_datasets: Vec<(usize, &crate::data::ChartDataset)> = ctx
            .all_datasets
            .iter()
            .enumerate()
            .filter(|(_, d)| d.visible && d.chart_type.unwrap_or(ctx.default_type) == ChartType::Bar)
            .collect();
        let is_stacked =
            (ctx.stacked || ds.stack_id.is_some()) && bar_datasets.len() > 1;

        let (group_count, group_index) = if is_stacked {
            let mut stack_keys: Vec<&str> = Vec::new();
            for &(_, d) in &bar_datasets {
                let k = d.stack_id.as_deref().unwrap_or("__default__");
                if !stack_keys.contains(&k) {
                    stack_keys.push(k);
                }
            }
            let my_key = ds.stack_id.as_deref().unwrap_or("__default__");
            let idx = stack_keys.iter().position(|&k| k == my_key).unwrap_or(0);
            (stack_keys.len().max(1), idx)
        } else {
            let idx = bar_datasets
                .iter()
                .position(|&(i, _)| i == ctx.dataset_index)
                .unwrap_or(0);
            (bar_datasets.len().max(1), idx)
        };

        let baselines = ctx.stack_cache.baselines.get(ctx.dataset_index);
        let horizontal = ctx.orientation == ChartOrientation::Horizontal;
        let index_scale = if horizontal { ctx.y_scale } else { ctx.x_scale };
        let value_scale = if horizontal { ctx.x_scale } else { ctx.y_scale };

        let span = if horizontal {
            ctx.plot_area.height
        } else {
            ctx.plot_area.width
        };
        let bar_refs: Vec<&crate::data::ChartDataset> =
            bar_datasets.iter().map(|&(_, d)| d).collect();
        let slot_span = compute_bar_slot_span(&bar_refs, index_scale, span);

        let (bar_w, gap, group_total) =
            compute_bar_slot_geometry(slot_span, group_count, ds.bar_width);
        let min_clearance = if group_count > 1 {
            gap.min((slot_span - group_total).max(0.0))
        } else {
            (slot_span - group_total).max(0.0)
        };

        for i in 0..n {
            let yv = ds.y[i];
            if !yv.is_finite() || yv == 0.0 {
                continue;
            }
            let base_val = baselines.and_then(|b| b.get(i)).copied().unwrap_or(0.0);
            let center_axis = map_x_coord(ds, i, index_scale);
            let bar_axis_start =
                center_axis - group_total * 0.5 + group_index as f32 * (bar_w + gap);

            let v0 = value_scale.map_numeric(base_val);
            let v1 = value_scale.map_numeric(base_val + yv);

            let (rx, ry, rw, rh) = if horizontal {
                let left = v0.min(v1).max(ctx.plot_area.x);
                let right = v0.max(v1).min(ctx.plot_area.x + ctx.plot_area.width);
                let full_w = (right - left).max(1.0);
                (left, bar_axis_start, full_w, bar_w)
            } else {
                let plot_left = ctx.plot_area.x;
                let plot_right = ctx.plot_area.x + ctx.plot_area.width;
                let bar_left = bar_axis_start;
                let bar_right = bar_axis_start + bar_w;
                if bar_right <= plot_left || bar_left >= plot_right {
                    continue;
                }
                let clipped_left = bar_left.max(plot_left);
                let clipped_right = bar_right.min(plot_right);
                let clipped_w = clipped_right - clipped_left;
                if clipped_w <= 0.25 {
                    continue;
                }
                let top = v0.min(v1).max(ctx.plot_area.y);
                let bottom = v0.max(v1).min(ctx.plot_area.y + ctx.plot_area.height);
                let full_h = (bottom - top).max(1.0);
                let cur_y = if yv >= 0.0 { bottom - full_h } else { top };
                (clipped_left, cur_y, clipped_w, full_h)
            };

            let radius = ds
                .border_radius
                .unwrap_or(ctx.default_border_radius.min(4.0))
                .min(rw * 0.5)
                .min(rh * 0.5)
                .max(0.0);
            let stroke_w = if bar_w < 6.0 || min_clearance < 1.5 {
                0.0
            } else {
                1.0
            };
            let style = resolve_mark_style(ds, i, ctx.series_material, stroke_w, 1.0);
            let slot = sink.create_round_rect(rx, ry, rw, rh, radius, style);
            out.slots.push(slot);

            let stagger = if n > 1 {
                (i as f32 / (n - 1) as f32) * 0.25
            } else {
                0.0
            };
            let (anchor_x, anchor_y) = if horizontal {
                (if yv >= 0.0 { -1.0 } else { 1.0 }, 0.0)
            } else {
                (0.0, if yv >= 0.0 { 1.0 } else { -1.0 })
            };
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: rx,
                target_y: ry,
                target_opacity: ds.opacity,
                stagger_delay: stagger,
                duration_fraction: None,
                animate_scale_y: !horizontal,
                animate_scale_x: horizontal,
                anchor_x,
                anchor_y,
                pivot_px: None,
            });
            let hit_w = rw.max(12.0);
            let hit_h = rh.max(12.0);
            let hit_x = rx - (hit_w - rw) * 0.5;
            let hit_y = ry - (hit_h - rh) * 0.5;
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: i,
                x_value: ds.x[i],
                y_value: yv,
                label: ds.point_label(i).or_else(|| ds.x_label(i)).map(str::to_string),
                screen_x: rx + rw * 0.5,
                screen_y: ry,
                bounds: Rect::new(hit_x, hit_y, hit_w, hit_h),
                wedge: None,
                shape: None,
            });

            if ctx.show_values {
                let font_size = 10.0;
                let text = format_compact_number(yv);
                if horizontal {
                    if is_stacked && rw >= 28.0 && rh >= 12.0 {
                        let text_slot = sink.create_text(
                            rx + rw * 0.5,
                            ry + rh * 0.5,
                            &text,
                            font_size,
                            contrast_text_on_fill(style.fill),
                            HorizontalAlign::Center,
                            LAYER_SERIES_LABELS,
                            0.0,
                        );
                        out.slots.push(text_slot);
                    } else if !is_stacked && rh >= 10.0 {
                        let plot_right = ctx.plot_area.x + ctx.plot_area.width;
                        let plot_left = ctx.plot_area.x;
                        let (tx, align, color) = if yv >= 0.0 {
                            let outside_x = rx + rw + 5.0;
                            if outside_x + 28.0 > plot_right && rw >= 28.0 {
                                (rx + rw - 5.0, HorizontalAlign::Right, contrast_text_on_fill(style.fill))
                            } else {
                                (outside_x.min(plot_right - 4.0), HorizontalAlign::Left, ctx.text_color)
                            }
                        } else {
                            let outside_x = rx - 5.0;
                            if outside_x - 28.0 < plot_left && rw >= 28.0 {
                                (rx + 5.0, HorizontalAlign::Left, contrast_text_on_fill(style.fill))
                            } else {
                                (outside_x.max(plot_left + 4.0), HorizontalAlign::Right, ctx.text_color)
                            }
                        };
                        let text_slot = sink.create_text(
                            tx,
                            ry + rh * 0.5,
                            &text,
                            font_size,
                            color,
                            align,
                            LAYER_SERIES_LABELS,
                            0.0,
                        );
                        out.slots.push(text_slot);
                    }
                } else if is_stacked && rh >= 16.0 && rw >= 16.0 {
                    let text_slot = sink.create_text(
                        rx + rw * 0.5,
                        ry + rh * 0.5,
                        &text,
                        font_size,
                        contrast_text_on_fill(style.fill),
                        HorizontalAlign::Center,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    out.slots.push(text_slot);
                } else if !is_stacked && rw >= 10.0 {
                    let ty = if yv >= 0.0 {
                        (ry - 8.0).max(ctx.plot_area.y + 6.0)
                    } else {
                        (ry + rh + 9.0).min(ctx.plot_area.y + ctx.plot_area.height - 6.0)
                    };
                    let text_slot = sink.create_text(
                        rx + rw * 0.5,
                        ty,
                        &text,
                        font_size,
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

/// Scatter plot series renderer supporting per-point bubble radius via `dataset.z`.
pub struct ScatterSeriesRenderer;

impl SeriesRenderer for ScatterSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Scatter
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

        let base_r = ds.point_radius.unwrap_or(4.5);

        for i in 0..n {
            let px = map_x_coord(ds, i, ctx.x_scale);
            let py = ctx.y_scale.map_numeric(ds.y[i]);
            if px < ctx.plot_area.x - 8.0
                || px > ctx.plot_area.x + ctx.plot_area.width + 8.0
                || py < ctx.plot_area.y - 8.0
                || py > ctx.plot_area.y + ctx.plot_area.height + 8.0
            {
                continue;
            }
            let r = ds
                .z
                .get(i)
                .copied()
                .filter(|&v| v.is_finite() && v > 0.0)
                .map(|v| (v as f32).clamp(2.0, 24.0))
                .unwrap_or(base_r);
            let style = resolve_mark_style(ds, i, ctx.series_material, 1.2, 1.0);
            let slot = sink.create_ellipse(px, py, r, r, style);
            out.slots.push(slot);
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: px,
                target_y: py,
                target_opacity: ds.opacity,
                stagger_delay: (i as f32 / n.max(1) as f32) * 0.2,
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
                y_value: ds.y[i],
                label: ds.point_label(i).or_else(|| ds.x_label(i)).map(str::to_string),
                screen_x: px,
                screen_y: py,
                bounds: Rect::new(px - r - 2.0, py - r - 2.0, (r + 2.0) * 2.0, (r + 2.0) * 2.0),
                wedge: None,
                shape: None,
            });

            if ctx.show_values && n <= 60 && ds.y[i].is_finite() {
                let ly = (py - r - 7.0).max(ctx.plot_area.y + 6.0);
                let text_slot = sink.create_text(
                    px,
                    ly,
                    &format_compact_number(ds.y[i]),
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
