use crate::config::{parse_hex_rgba, ThemeContrast};
use crate::layout::{resolve_x_axis_tick_layout, truncate_tick_label, TextMeasurer};
use crate::scales::Scale;
use crate::scene_sink::{ChartSceneSink, ShapeStyle};
use crate::types::{AxisConfig, HorizontalAlign, Rect, LAYER_CHROME};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_x_axis(
    sink: &mut dyn ChartSceneSink,
    pa: Rect,
    label_rect: Rect,
    cfg: &AxisConfig,
    scale: &dyn Scale,
    contrast: &ThemeContrast,
    measurer: &dyn TextMeasurer,
) {
    let (axis_color, grid_color, text_color) = resolve_axis_colors(cfg, contrast);

    let y_line = pa.y + pa.height;
    if cfg.show_axis_line {
        sink.create_line(
            pa.x,
            y_line,
            pa.x + pa.width,
            y_line,
            ShapeStyle {
                stroke: axis_color,
                stroke_width: 1.0,
                layer: LAYER_CHROME,
                ..ShapeStyle::default()
            },
        );
    }

    let ticks: Vec<_> = scale
        .ticks(cfg.tick_count.unwrap_or(6))
        .into_iter()
        .filter(|t| t.pixel >= pa.x - 0.5 && t.pixel <= pa.x + pa.width + 0.5)
        .collect();

    // Progressive x-axis tick collision avoidance:
    // 0° -> rotate up to 90° -> stagger alternate ticks below -> remove alternate ticks
    let tick_positions: Vec<f32> = ticks.iter().map(|t| t.pixel).collect();
    let tick_labels: Vec<&str> = ticks.iter().map(|t| t.label.as_str()).collect();
    let tick_layout =
        resolve_x_axis_tick_layout(&tick_positions, &tick_labels, cfg.font_size, measurer);

    let is_rotated = tick_layout.rotation_deg > 0.0;
    let rotation_rad = if is_rotated {
        -tick_layout.rotation_deg.to_radians()
    } else {
        0.0
    };
    let label_align = if is_rotated {
        HorizontalAlign::Right
    } else {
        HorizontalAlign::Center
    };
    let base_label_y = if is_rotated {
        y_line + cfg.tick_length + cfg.tick_padding + 2.0
    } else {
        y_line + cfg.tick_length + cfg.tick_padding + cfg.font_size * 0.45
    };

    for (idx, tick) in ticks.iter().enumerate() {
        if tick_layout.tick_step > 1 && idx % tick_layout.tick_step != 0 {
            continue;
        }
        if cfg.show_gridlines && (tick.pixel - pa.x).abs() >= 0.75 {
            sink.create_line(
                tick.pixel,
                pa.y,
                tick.pixel,
                y_line,
                ShapeStyle {
                    stroke: grid_color,
                    stroke_width: 1.0,
                    layer: LAYER_CHROME,
                    ..ShapeStyle::default()
                },
            );
        }
        if cfg.show_ticks {
            let is_staggered_row = tick_layout.stagger_alternate && idx % 2 == 1;
            let label_y = if is_staggered_row {
                base_label_y + tick_layout.stagger_offset_y
            } else {
                base_label_y
            };
            let tick_end_y = if is_staggered_row {
                (label_y - 2.0).max(y_line + cfg.tick_length)
            } else {
                y_line + cfg.tick_length
            };
            let tick_stroke = if is_staggered_row {
                [
                    axis_color[0],
                    axis_color[1],
                    axis_color[2],
                    axis_color[3] * 0.55,
                ]
            } else {
                axis_color
            };
            sink.create_line(
                tick.pixel,
                y_line,
                tick.pixel,
                tick_end_y,
                ShapeStyle {
                    stroke: tick_stroke,
                    stroke_width: 1.0,
                    layer: LAYER_CHROME,
                    ..ShapeStyle::default()
                },
            );
            let display_label = truncate_tick_label(&tick.label, tick_layout.max_label_chars);
            sink.create_text(
                tick.pixel,
                label_y,
                &display_label,
                cfg.font_size,
                text_color,
                label_align,
                LAYER_CHROME,
                rotation_rad,
            );
        }
    }

    if let Some(ref title) = cfg.title {
        let trimmed = title.trim();
        if !trimmed.is_empty() && label_rect.height > 0.0 {
            sink.create_text(
                label_rect.x + label_rect.width * 0.5,
                label_rect.y + label_rect.height * 0.5,
                trimmed,
                (cfg.font_size + 1.0).max(12.0),
                text_color,
                HorizontalAlign::Center,
                LAYER_CHROME,
                0.0,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_y_axis(
    sink: &mut dyn ChartSceneSink,
    pa: Rect,
    label_rect: Rect,
    cfg: &AxisConfig,
    scale: &dyn Scale,
    contrast: &ThemeContrast,
    measurer: &dyn TextMeasurer,
    is_right: bool,
) {
    let (axis_color, grid_color, text_color) = resolve_axis_colors(cfg, contrast);

    let x_line = if is_right { pa.x + pa.width } else { pa.x };
    if cfg.show_axis_line {
        sink.create_line(
            x_line,
            pa.y,
            x_line,
            pa.y + pa.height,
            ShapeStyle {
                stroke: axis_color,
                stroke_width: 1.0,
                layer: LAYER_CHROME,
                ..ShapeStyle::default()
            },
        );
    }

    let ticks: Vec<_> = scale
        .ticks(cfg.tick_count.unwrap_or(6))
        .into_iter()
        .filter(|t| t.pixel >= pa.y - 2.0 && t.pixel <= pa.y + pa.height + 2.0)
        .collect();
    let min_y_gap = cfg.font_size + 2.0;
    let mut y_step = 1usize;
    if ticks.len() >= 2 {
        while y_step < ticks.len() {
            let collides = (0..ticks.len())
                .step_by(y_step)
                .zip((y_step..ticks.len()).step_by(y_step))
                .any(|(a, b)| (ticks[b].pixel - ticks[a].pixel).abs() < min_y_gap);
            if !collides {
                break;
            }
            y_step += 1;
        }
    }

    let mut max_tick_w = 0.0_f32;
    for (idx, tick) in ticks.iter().enumerate() {
        if y_step > 1 && idx % y_step != 0 {
            continue;
        }
        if cfg.show_gridlines && !is_right && (tick.pixel - (pa.y + pa.height)).abs() >= 0.75 {
            sink.create_line(
                pa.x,
                tick.pixel,
                pa.x + pa.width,
                tick.pixel,
                ShapeStyle {
                    stroke: grid_color,
                    stroke_width: 1.0,
                    layer: LAYER_CHROME,
                    ..ShapeStyle::default()
                },
            );
        }
        if cfg.show_ticks {
            max_tick_w = max_tick_w.max(measurer.measure_width(&tick.label, cfg.font_size));
            let tick_x2 = if is_right {
                x_line + cfg.tick_length
            } else {
                x_line - cfg.tick_length
            };
            sink.create_line(
                x_line,
                tick.pixel,
                tick_x2,
                tick.pixel,
                ShapeStyle {
                    stroke: axis_color,
                    stroke_width: 1.0,
                    layer: LAYER_CHROME,
                    ..ShapeStyle::default()
                },
            );
            let (label_x, align) = if is_right {
                (
                    x_line + cfg.tick_length + cfg.tick_padding,
                    HorizontalAlign::Left,
                )
            } else {
                (
                    x_line - cfg.tick_length - cfg.tick_padding,
                    HorizontalAlign::Right,
                )
            };
            sink.create_text(
                label_x,
                tick.pixel,
                &tick.label,
                cfg.font_size,
                text_color,
                align,
                LAYER_CHROME,
                0.0,
            );
        }
    }

    if let Some(ref title) = cfg.title {
        let trimmed = title.trim();
        if !trimmed.is_empty() && label_rect.width > 0.0 {
            let title_font = (cfg.font_size + 1.0).max(12.0);
            let (tx, rot) = if is_right {
                let ticks_right_edge = x_line + cfg.tick_length + cfg.tick_padding + max_tick_w;
                let min_title_x = ticks_right_edge + 6.0 + title_font * 0.5;
                let default_title_x = label_rect.x + label_rect.width - (title_font * 0.5).max(8.0);
                (default_title_x.max(min_title_x), std::f32::consts::FRAC_PI_2)
            } else {
                (
                    label_rect.x + label_rect.width * 0.5,
                    -std::f32::consts::FRAC_PI_2,
                )
            };
            sink.create_text(
                tx,
                label_rect.y + label_rect.height * 0.5,
                trimmed,
                title_font,
                text_color,
                HorizontalAlign::Center,
                LAYER_CHROME,
                rot,
            );
        }
    }
}

fn resolve_axis_colors(cfg: &AxisConfig, contrast: &ThemeContrast) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let axis_color = cfg
        .axis_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.axis);
    let grid_color = cfg
        .grid_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.grid);
    let text_color = cfg
        .text_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or(contrast.axis_text);
    (axis_color, grid_color, text_color)
}
