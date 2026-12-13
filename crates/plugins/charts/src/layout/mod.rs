use crate::chart::{default_render_strategy, ChartComponent, ChartRenderStrategy};
use crate::data::ChartDataset;
use crate::types::{ChartOptions, ChartType, LegendPosition, Rect};

const X_TICK_ROTATION_CANDIDATES_DEG: [f32; 4] = [40.0, 55.0, 70.0, 90.0];
const X_TICK_ROTATED_MAX_CHARS: usize = 16;
const X_TICK_STAGGERED_MAX_CHARS: usize = 10;

/// Resolved x-axis tick label layout after progressive collision avoidance:
/// 0° horizontal -> progressive rotation up to 90° -> stagger alternate ticks below -> remove alternate ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XAxisTickLayout {
    pub rotation_deg: f32,
    pub stagger_alternate: bool,
    pub stagger_offset_y: f32,
    pub tick_step: usize,
    pub max_label_chars: usize,
}

pub fn truncate_tick_label(label: &str, max_chars: usize) -> String {
    if max_chars == usize::MAX || label.chars().count() <= max_chars {
        return label.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let truncated: String = label.chars().take(keep).collect();
    format!("{truncated}…")
}

fn measure_truncated_width(
    label: &str,
    max_chars: usize,
    font_size: f32,
    measurer: &dyn TextMeasurer,
) -> f32 {
    if max_chars == usize::MAX || label.chars().count() <= max_chars {
        measurer.measure_width(label, font_size)
    } else {
        let truncated = truncate_tick_label(label, max_chars);
        measurer.measure_width(&truncated, font_size)
    }
}

fn rotated_pair_collides(gap: f32, w_a: f32, w_b: f32, font_size: f32, angle_deg: f32) -> bool {
    let rad = angle_deg.to_radians();
    let perp_clearance = gap * rad.sin();
    if perp_clearance >= font_size + 3.0 {
        return false;
    }
    let along_clearance = gap * rad.cos();
    along_clearance < w_a.max(w_b) + 4.0
}

pub fn resolve_x_axis_tick_layout(
    tick_positions: &[f32],
    tick_labels: &[&str],
    font_size: f32,
    measurer: &dyn TextMeasurer,
) -> XAxisTickLayout {
    let n = tick_positions.len().min(tick_labels.len());
    if n < 2 {
        return XAxisTickLayout {
            rotation_deg: 0.0,
            stagger_alternate: false,
            stagger_offset_y: 0.0,
            tick_step: 1,
            max_label_chars: usize::MAX,
        };
    }

    // Stage 0: Horizontal (0°)
    let horiz_widths: Vec<f32> = tick_labels[..n]
        .iter()
        .map(|lbl| measurer.measure_width(lbl, font_size))
        .collect();
    let horiz_collides = (0..n - 1).any(|i| {
        let gap = (tick_positions[i + 1] - tick_positions[i]).abs();
        let needed = (horiz_widths[i] + horiz_widths[i + 1]) * 0.5 + 6.0;
        needed > gap
    });
    if !horiz_collides {
        return XAxisTickLayout {
            rotation_deg: 0.0,
            stagger_alternate: false,
            stagger_offset_y: 0.0,
            tick_step: 1,
            max_label_chars: usize::MAX,
        };
    }

    // Stage 1: Progressive rotation up to 90°
    let rot_widths: Vec<f32> = tick_labels[..n]
        .iter()
        .map(|lbl| measure_truncated_width(lbl, X_TICK_ROTATED_MAX_CHARS, font_size, measurer))
        .collect();
    for &deg in &X_TICK_ROTATION_CANDIDATES_DEG {
        let collides = (0..n - 1).any(|i| {
            let gap = (tick_positions[i + 1] - tick_positions[i]).abs();
            rotated_pair_collides(gap, rot_widths[i], rot_widths[i + 1], font_size, deg)
        });
        if !collides {
            return XAxisTickLayout {
                rotation_deg: deg,
                stagger_alternate: false,
                stagger_offset_y: 0.0,
                tick_step: 1,
                max_label_chars: X_TICK_ROTATED_MAX_CHARS,
            };
        }
    }

    // Stage 2: Align alternate tick labels below (two staggered tiers at 90°)
    let stagger_widths: Vec<f32> = tick_labels[..n]
        .iter()
        .map(|lbl| measure_truncated_width(lbl, X_TICK_STAGGERED_MAX_CHARS, font_size, measurer))
        .collect();
    let stagger_collides = (0..n.saturating_sub(2)).any(|i| {
        let gap2 = (tick_positions[i + 2] - tick_positions[i]).abs();
        rotated_pair_collides(gap2, stagger_widths[i], stagger_widths[i + 2], font_size, 90.0)
    });
    if !stagger_collides {
        let max_even_w = stagger_widths
            .iter()
            .step_by(2)
            .copied()
            .fold(0.0_f32, f32::max);
        return XAxisTickLayout {
            rotation_deg: 90.0,
            stagger_alternate: true,
            stagger_offset_y: max_even_w.min(64.0) + 5.0,
            tick_step: 1,
            max_label_chars: X_TICK_STAGGERED_MAX_CHARS,
        };
    }

    // Stage 3: Remove alternate ticks until remaining ticks no longer collide at 90°
    let mut step = 2usize;
    while step < n {
        let collides = (0..n)
            .step_by(step)
            .zip((step..n).step_by(step))
            .any(|(a, b)| {
                let gap = (tick_positions[b] - tick_positions[a]).abs();
                rotated_pair_collides(gap, rot_widths[a], rot_widths[b], font_size, 90.0)
            });
        if !collides {
            break;
        }
        step += 1;
    }

    XAxisTickLayout {
        rotation_deg: 90.0,
        stagger_alternate: false,
        stagger_offset_y: 0.0,
        tick_step: step,
        max_label_chars: X_TICK_ROTATED_MAX_CHARS,
    }
}

/// Interface-segregated text measurement abstraction (DIP / ISP).
/// Allows deterministic native/fontdue measurement or custom platform hooks.
pub trait TextMeasurer {
    fn measure_width(&self, text: &str, font_size: f32) -> f32;
}

/// Deterministic, zero-DOM monospace-weighted character width estimator.
/// Used by default in headless/native contexts and as a fast fallback.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultTextMeasurer;

impl TextMeasurer for DefaultTextMeasurer {
    fn measure_width(&self, text: &str, font_size: f32) -> f32 {
        let mut units = 0.0_f32;
        for ch in text.chars() {
            units += match ch {
                'i' | 'l' | 'I' | '!' | '|' | '.' | ',' | ':' | ';' => 0.32,
                'm' | 'w' | 'M' | 'W' => 0.85,
                ' ' => 0.30,
                '0'..='9' => 0.58,
                'A'..='Z' => 0.68,
                _ => 0.56,
            };
        }
        units * font_size
    }
}

/// Complete resolved 8-section chart layout matching `@splash2d/charts` box model.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartLayout {
    pub chart_area: Rect,
    pub title: Rect,
    pub title_visible: bool,
    pub y_axis_label: Rect,
    pub y_axis: Rect,
    pub plot_area: Rect,
    pub y_axis_right: Rect,
    pub x_axis: Rect,
    pub x_axis_label: Rect,
    pub legend: Rect,
    pub legend_visible: bool,
}

pub struct ChartLayoutManager;

impl ChartLayoutManager {
    pub fn compute(
        options: &ChartOptions,
        datasets: &[ChartDataset],
        measurer: &dyn TextMeasurer,
    ) -> ChartLayout {
        let strategy = default_render_strategy(options.chart_type);
        Self::compute_with_strategy(options, datasets, measurer, strategy)
    }

    pub fn compute_with_strategy(
        options: &ChartOptions,
        datasets: &[ChartDataset],
        measurer: &dyn TextMeasurer,
        strategy: &dyn ChartRenderStrategy,
    ) -> ChartLayout {
        let components = strategy.components(options, datasets);
        let has_header = components.contains(&ChartComponent::Header);
        let has_legend = components.contains(&ChartComponent::Legend);
        let has_colorbar = components.contains(&ChartComponent::Colorbar);
        let has_x_axis = components.contains(&ChartComponent::XAxis);
        let has_y_axis = components.contains(&ChartComponent::YAxis);
        let has_y_axis_right = components.contains(&ChartComponent::YAxisRight);

        let chart_area = Rect::new(
            options.x,
            options.y,
            options.dimensions.width.max(120.0),
            options.dimensions.height.max(80.0),
        );
        let mut inner = chart_area.inset(options.dimensions.margin);

        // 1. Title section (top)
        let has_title =
            has_header && options.title.as_deref().is_some_and(|s| !s.trim().is_empty());
        let has_subtitle = has_header
            && options
                .subtitle
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
        let title_visible = has_title || has_subtitle;
        let title_h = match (has_title, has_subtitle) {
            (true, true) => 46.0,
            (true, false) => 28.0,
            (false, true) => 22.0,
            (false, false) => 0.0,
        };
        let title = Rect::new(inner.x, inner.y, inner.width, title_h);
        if title_visible {
            inner.y += title_h + 6.0;
            inner.height = (inner.height - title_h - 6.0).max(24.0);
        }

        // 2. Legend section (top / bottom / left / right)
        let legend_visible = has_legend
            && options.legend.show
            && options.legend.position != LegendPosition::None
            && !datasets.is_empty();
        let mut legend = Rect::default();
        if legend_visible && !options.legend.overlay {
            let legend_h = options.legend.font_size + 14.0;
            let legend_w = datasets
                .iter()
                .map(|d| measurer.measure_width(&d.label, options.legend.font_size) + 28.0)
                .fold(80.0_f32, f32::max)
                .min(inner.width * 0.35);

            match options.legend.position {
                LegendPosition::Top => {
                    legend = Rect::new(inner.x, inner.y, inner.width, legend_h);
                    inner.y += legend_h + 6.0;
                    inner.height = (inner.height - legend_h - 6.0).max(24.0);
                }
                LegendPosition::Bottom => {
                    legend = Rect::new(
                        inner.x,
                        inner.y + inner.height - legend_h,
                        inner.width,
                        legend_h,
                    );
                    inner.height = (inner.height - legend_h - 6.0).max(24.0);
                }
                LegendPosition::Left => {
                    legend = Rect::new(inner.x, inner.y, legend_w, inner.height);
                    inner.x += legend_w + 8.0;
                    inner.width = (inner.width - legend_w - 8.0).max(32.0);
                }
                LegendPosition::Right => {
                    legend = Rect::new(
                        inner.x + inner.width - legend_w,
                        inner.y,
                        legend_w,
                        inner.height,
                    );
                    inner.width = (inner.width - legend_w - 8.0).max(32.0);
                }
                LegendPosition::Custom | LegendPosition::None => {}
            }
        } else if legend_visible {
            legend = Rect::new(inner.x, inner.y, inner.width, options.legend.font_size + 14.0);
        }

        // 2b. Colorbar reservation at top of inner area when requested by strategy
        if has_colorbar {
            let colorbar_h = 30.0;
            legend = Rect::new(inner.x, inner.y, inner.width, colorbar_h);
            inner.y += colorbar_h + 6.0;
            inner.height = (inner.height - colorbar_h - 6.0).max(32.0);
        }

        // 3. Axisless charts (no XAxis, YAxis, or YAxisRight) get the full remaining inner rect
        if !has_x_axis && !has_y_axis && !has_y_axis_right {
            return ChartLayout {
                chart_area,
                title,
                title_visible,
                y_axis_label: Rect::default(),
                y_axis: Rect::default(),
                plot_area: inner,
                y_axis_right: Rect::default(),
                x_axis: Rect::default(),
                x_axis_label: Rect::default(),
                legend,
                legend_visible,
            };
        }

        // 4. Cartesian axes reservations
        let horizontal = strategy.is_horizontal(options);
        let left_cfg = if horizontal {
            &options.x_axis
        } else {
            &options.y_axis
        };
        let bottom_cfg = if horizontal {
            &options.y_axis
        } else {
            &options.x_axis
        };
        let has_y_label = left_cfg
            .title
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let has_x_label = bottom_cfg
            .title
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());

        let heatmap_matrix = if options.chart_type == ChartType::Heatmap {
            Some(crate::data::HeatmapMatrix::from_datasets(datasets))
        } else {
            None
        };

        let y_label_w = if has_y_axis && has_y_label { 20.0 } else { 0.0 };
        let y_axis_w = if has_y_axis && (left_cfg.show_ticks || left_cfg.show_axis_line) {
            let mut sample_w = measurer.measure_width("100.0K", left_cfg.font_size);
            if let Some(ref hm) = heatmap_matrix {
                for lbl in &hm.rows {
                    sample_w = sample_w.max(measurer.measure_width(lbl, left_cfg.font_size));
                }
            } else if horizontal && options.chart_type != ChartType::Histogram {
                for ds in datasets.iter().filter(|d| d.visible) {
                    for i in 0..ds.len() {
                        if let Some(lbl) = ds.x_label(i) {
                            sample_w = sample_w.max(measurer.measure_width(lbl, left_cfg.font_size));
                        }
                    }
                }
            }
            (sample_w + left_cfg.tick_length + left_cfg.tick_padding + 6.0)
                .clamp(36.0, inner.width * 0.30)
        } else {
            0.0
        };
        let right_cfg = &options.y_axis_right;
        let has_right_y_label = right_cfg
            .title
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
        let right_y_label_w = if has_y_axis_right && has_right_y_label {
            20.0
        } else {
            0.0
        };
        let right_y_ticks_w =
            if has_y_axis_right && (right_cfg.show_ticks || right_cfg.show_axis_line) {
                let mut sample_w = measurer.measure_width("100.0K", right_cfg.font_size);
                for ds in datasets
                    .iter()
                    .filter(|d| d.visible && d.y_axis_index == 1)
                {
                    if let Some((_, (y0, y1))) = ds.bounds() {
                        for v in [y0, y1] {
                            let s = crate::config::format_compact_number(v);
                            sample_w =
                                sample_w.max(measurer.measure_width(&s, right_cfg.font_size));
                        }
                    }
                }
                (sample_w + right_cfg.tick_length + right_cfg.tick_padding + 6.0)
                    .clamp(36.0, inner.width * 0.25)
            } else {
                0.0
            };
        let right_y_w = right_y_ticks_w + right_y_label_w;
        let x_label_h = if has_x_axis && has_x_label { 20.0 } else { 0.0 };
        let est_plot_w = (inner.width - y_label_w - y_axis_w - right_y_w).max(32.0);
        let x_axis_h = if has_x_axis && (bottom_cfg.show_ticks || bottom_cfg.show_axis_line) {
            let base_h =
                bottom_cfg.font_size + bottom_cfg.tick_length + bottom_cfg.tick_padding + 6.0;
            if !horizontal && bottom_cfg.show_ticks {
                // Estimate whether category tick labels will collide and need -40° rotation
                let mut labels: Vec<&str> = Vec::new();
                if let Some(ref hm) = heatmap_matrix {
                    labels.extend(hm.cols.iter().map(String::as_str));
                } else if let Some(ref cats) = bottom_cfg.categories {
                    labels.extend(cats.iter().map(String::as_str));
                } else if options.chart_type != ChartType::Histogram {
                    for ds in datasets.iter().filter(|d| d.visible) {
                        for i in 0..ds.len() {
                            if let Some(lbl) = ds.x_label(i) {
                                if !labels.contains(&lbl) {
                                    labels.push(lbl);
                                }
                            }
                        }
                    }
                }
                if labels.len() >= 2 {
                    let slot_w = est_plot_w / labels.len() as f32;
                    let positions: Vec<f32> = (0..labels.len())
                        .map(|i| (i as f32 + 0.5) * slot_w)
                        .collect();
                    let tick_layout = resolve_x_axis_tick_layout(
                        &positions,
                        &labels,
                        bottom_cfg.font_size,
                        measurer,
                    );
                    if tick_layout.rotation_deg > 0.0 {
                        let angle = tick_layout.rotation_deg.to_radians();
                        let max_w = labels
                            .iter()
                            .map(|s| {
                                measure_truncated_width(
                                    s,
                                    tick_layout.max_label_chars,
                                    bottom_cfg.font_size,
                                    measurer,
                                )
                            })
                            .fold(0.0_f32, f32::max);
                        let cap_w = if tick_layout.stagger_alternate {
                            64.0
                        } else {
                            96.0
                        };
                        let extra_stagger = if tick_layout.stagger_alternate {
                            tick_layout.stagger_offset_y
                        } else {
                            0.0
                        };
                        let rot_h = max_w.min(cap_w) * angle.sin()
                            + bottom_cfg.font_size * angle.cos()
                            + extra_stagger
                            + bottom_cfg.tick_length
                            + bottom_cfg.tick_padding
                            + 6.0;
                        let max_ratio = if tick_layout.stagger_alternate {
                            0.44
                        } else {
                            0.36
                        };
                        rot_h
                            .max(base_h)
                            .min((inner.height * max_ratio).max(base_h))
                    } else {
                        base_h
                    }
                } else {
                    base_h
                }
            } else {
                base_h
            }
        } else {
            0.0
        };

        let plot_x = inner.x + y_label_w + y_axis_w;
        let plot_w = (inner.width - y_label_w - y_axis_w - right_y_w).max(32.0);
        let plot_h = (inner.height - x_axis_h - x_label_h).max(32.0);
        let plot_area = Rect::new(plot_x, inner.y, plot_w, plot_h);

        let y_axis_label = Rect::new(inner.x, plot_area.y, y_label_w, plot_area.height);
        let y_axis = Rect::new(inner.x + y_label_w, plot_area.y, y_axis_w, plot_area.height);
        let y_axis_right = Rect::new(
            plot_area.x + plot_area.width,
            plot_area.y,
            right_y_w,
            plot_area.height,
        );
        let x_axis = Rect::new(plot_area.x, plot_area.y + plot_area.height, plot_area.width, x_axis_h);
        let x_axis_label = Rect::new(
            plot_area.x,
            plot_area.y + plot_area.height + x_axis_h,
            plot_area.width,
            x_label_h,
        );

        ChartLayout {
            chart_area,
            title,
            title_visible,
            y_axis_label,
            y_axis,
            plot_area,
            y_axis_right,
            x_axis,
            x_axis_label,
            legend,
            legend_visible,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_layout_stays_horizontal_when_labels_fit() {
        let m = DefaultTextMeasurer;
        let positions = [50.0, 150.0, 250.0, 350.0];
        let labels = ["Q1", "Q2", "Q3", "Q4"];
        let layout = resolve_x_axis_tick_layout(&positions, &labels, 11.0, &m);
        assert_eq!(layout.rotation_deg, 0.0);
        assert!(!layout.stagger_alternate);
        assert_eq!(layout.tick_step, 1);
    }

    #[test]
    fn tick_layout_rotates_progressively_up_to_90_degrees() {
        let m = DefaultTextMeasurer;
        // Gap 40px: collides horizontally for long labels, clears at 40° (40 * sin(40°) ≈ 25.7 >= 14)
        let pos_40 = [20.0, 60.0, 100.0, 140.0];
        let labels = ["Category Alpha", "Category Beta", "Category Gamma", "Category Delta"];
        let l40 = resolve_x_axis_tick_layout(&pos_40, &labels, 11.0, &m);
        assert_eq!(l40.rotation_deg, 40.0);
        assert!(!l40.stagger_alternate);
        assert_eq!(l40.tick_step, 1);

        // Gap 18px: fails 40° (11.6 < 14), clears at 55° (14.7 >= 14)
        let pos_55 = [10.0, 28.0, 46.0, 64.0];
        let l55 = resolve_x_axis_tick_layout(&pos_55, &labels, 11.0, &m);
        assert_eq!(l55.rotation_deg, 55.0);
        assert!(!l55.stagger_alternate);

        // Gap 14.5px: fails 40°, 55°, 70° (13.6 < 14), clears at 90° (14.5 >= 14)
        let pos_90 = [10.0, 24.5, 39.0, 53.5];
        let l90 = resolve_x_axis_tick_layout(&pos_90, &labels, 11.0, &m);
        assert_eq!(l90.rotation_deg, 90.0);
        assert!(!l90.stagger_alternate);
        assert_eq!(l90.tick_step, 1);
    }

    #[test]
    fn tick_layout_staggers_alternate_labels_below_when_90_deg_collides() {
        let m = DefaultTextMeasurer;
        // Gap 10px: fails 90° (10 < 14), but alternate gap is 20px (>= 14)
        let positions = [10.0, 20.0, 30.0, 40.0, 50.0];
        let labels = ["Item 1", "Item 2", "Item 3", "Item 4", "Item 5"];
        let layout = resolve_x_axis_tick_layout(&positions, &labels, 11.0, &m);
        assert_eq!(layout.rotation_deg, 90.0);
        assert!(layout.stagger_alternate);
        assert!(layout.stagger_offset_y > 0.0);
        assert_eq!(layout.tick_step, 1);
    }

    #[test]
    fn tick_layout_removes_alternate_ticks_when_staggered_still_collides() {
        let m = DefaultTextMeasurer;
        // Gap 5px: even alternate gap is 10px (< 14), so step must advance to 3 (15px >= 14)
        let positions: Vec<f32> = (0..12).map(|i| i as f32 * 5.0).collect();
        let labels = vec!["Item"; 12];
        let layout = resolve_x_axis_tick_layout(&positions, &labels, 11.0, &m);
        assert_eq!(layout.rotation_deg, 90.0);
        assert!(!layout.stagger_alternate);
        assert_eq!(layout.tick_step, 3);
    }
}
