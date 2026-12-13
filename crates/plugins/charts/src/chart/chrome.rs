use crate::config::{
    default_card_background_gradient, derive_card_background_gradient, ThemeContrast,
};
use crate::data::ChartDataset;
use crate::layout::{ChartLayout, TextMeasurer};
use crate::scene_sink::{ChartSceneSink, ShapeStyle};
use crate::types::{ChartOptions, HorizontalAlign, Rect, LAYER_CARD, LAYER_CHROME};

use super::axes::{render_x_axis, render_y_axis};
use super::legend::{render_heatmap_colorbar, render_series_legend};
use super::scales::ResolvedScales;
use super::strategy::{ChartComponent, ChartRenderStrategy};

/// Rebuilds static chart chrome (`LAYER_CARD` and `LAYER_CHROME`) by rendering
/// only the components selected by the active [`ChartRenderStrategy`].
#[allow(clippy::too_many_arguments)]
pub(super) fn render_chrome(
    sink: &mut dyn ChartSceneSink,
    options: &ChartOptions,
    datasets: &[ChartDataset],
    layout: &ChartLayout,
    scales: &ResolvedScales,
    contrast: &ThemeContrast,
    measurer: &dyn TextMeasurer,
    strategy: &dyn ChartRenderStrategy,
    components: &[ChartComponent],
) -> Vec<(String, Rect)> {
    sink.clear_layer(LAYER_CARD);
    sink.clear_layer(LAYER_CHROME);

    let (bottom_axis_cfg, left_axis_cfg) = strategy.resolve_axis_configs(options);
    let mut legend_hits = Vec::new();

    for &component in components {
        match component {
            ChartComponent::Card => render_card(sink, options, layout, contrast),
            ChartComponent::Header => render_header(sink, options, layout, contrast),
            ChartComponent::XAxis => render_x_axis(
                sink,
                layout.plot_area,
                layout.x_axis_label,
                &bottom_axis_cfg,
                scales.x.as_ref(),
                contrast,
                measurer,
            ),
            ChartComponent::YAxis => render_y_axis(
                sink,
                layout.plot_area,
                layout.y_axis_label,
                &left_axis_cfg,
                scales.y.as_ref(),
                contrast,
                measurer,
                false,
            ),
            ChartComponent::YAxisRight => {
                if let Some(ref right_scale) = scales.y_right {
                    render_y_axis(
                        sink,
                        layout.plot_area,
                        layout.y_axis_right,
                        &options.y_axis_right,
                        right_scale.as_ref(),
                        contrast,
                        measurer,
                        true,
                    );
                }
            }
            ChartComponent::Legend => {
                legend_hits =
                    render_series_legend(sink, options, datasets, layout, contrast, measurer);
            }
            ChartComponent::Colorbar => {
                render_heatmap_colorbar(sink, options, datasets, layout, contrast, measurer);
            }
            ChartComponent::Series => {}
        }
    }

    legend_hits
}

fn render_card(
    sink: &mut dyn ChartSceneSink,
    options: &ChartOptions,
    layout: &ChartLayout,
    contrast: &ThemeContrast,
) {
    let r = layout.chart_area;
    let card_gradient = if let Some(ref grad) = options.background_gradient {
        Some(grad.clone())
    } else if options.background_color.is_some() {
        derive_card_background_gradient(contrast.card_bg, contrast.is_light_surface)
    } else {
        Some(default_card_background_gradient())
    };

    let fill = if card_gradient.is_some() {
        // Keep alpha at 1.0 when a fill gradient is attached so GPU texture alpha
        // is not double-attenuated while still providing a fallback RGB fill.
        [contrast.card_bg[0], contrast.card_bg[1], contrast.card_bg[2], 1.0]
    } else {
        contrast.card_bg
    };

    let slot = sink.create_round_rect(
        r.x,
        r.y,
        r.width,
        r.height,
        options.border_radius,
        ShapeStyle {
            fill,
            stroke: contrast.grid,
            stroke_width: 1.0,
            opacity: 1.0,
            layer: LAYER_CARD,
            material: options.card_material,
        },
    );

    if let Some(grad) = card_gradient {
        sink.set_fill_gradient(slot, grad);
    }
}

fn render_header(
    sink: &mut dyn ChartSceneSink,
    options: &ChartOptions,
    layout: &ChartLayout,
    contrast: &ThemeContrast,
) {
    if !layout.title_visible {
        return;
    }
    let cx = layout.title.x + layout.title.width * 0.5;
    let mut y = layout.title.y + 4.0;
    if let Some(ref title) = options.title {
        if !title.trim().is_empty() {
            sink.create_text(
                cx,
                y,
                title,
                16.0,
                contrast.title,
                HorizontalAlign::Center,
                LAYER_CHROME,
                0.0,
            );
            y += 22.0;
        }
    }
    if let Some(ref sub) = options.subtitle {
        if !sub.trim().is_empty() {
            sink.create_text(
                cx,
                y,
                sub,
                12.0,
                contrast.subtitle,
                HorizontalAlign::Center,
                LAYER_CHROME,
                0.0,
            );
        }
    }
}
