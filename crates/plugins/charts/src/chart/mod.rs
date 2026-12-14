mod axes;
mod chrome;
mod legend;
mod scales;
pub mod strategy;

use std::collections::HashSet;

use splash2d_core::engine::animation::easing::Easing;

use crate::config::resolve_theme_contrast_with_gradient;
use crate::data::{ChartDataset, SeriesStore, StackCache};
use crate::geo::{parse_topology, GeoTopology};
use crate::interaction::{render_tooltip_overlay, HitTester, TooltipLabels};
use crate::layout::{ChartLayout, ChartLayoutManager, DefaultTextMeasurer, TextMeasurer};
use crate::renderers::{AnimatedMark, SeriesRenderContext, SeriesRendererRegistry};
use crate::scales::Scale;
use crate::scene_sink::{ChartSceneSink, TransitionSpec};
use crate::types::{
    ChartHoverEvent, ChartOptions, ChartType, Rect, LAYER_OVERLAY, LAYER_SERIES,
    LAYER_SERIES_LABELS,
};

use self::chrome::render_chrome;
use self::scales::{compute_scales, ResolvedScales};
pub use self::strategy::{
    default_render_strategy, AxislessRenderStrategy, CartesianRenderStrategy, ChartComponent,
    ChartRenderStrategy, ChartRenderStrategyRegistry, GeoRenderStrategy, HeatmapRenderStrategy,
};

/// Core pure-Rust chart orchestrator.
///
/// Enforces 4-layer separation (`LAYER_CARD`, `LAYER_CHROME`, `LAYER_SERIES`, `LAYER_OVERLAY`),
/// transactional `begin_batch` / `commit_batch`, incremental dirty-flag rendering, and
/// native Splash one-shot transitions (`set_transition` + `play_once`).
pub struct ChartController {
    options: ChartOptions,
    store: SeriesStore,
    registry: SeriesRendererRegistry,
    strategy_registry: ChartRenderStrategyRegistry,
    hit_tester: HitTester,
    measurer: Box<dyn TextMeasurer>,
    layout: Option<ChartLayout>,
    last_x_domain: Option<(f64, f64)>,
    last_y_domain: Option<(f64, f64)>,
    chrome_dirty: bool,
    series_dirty: bool,
    sliding_window_active: bool,
    exploded_slices: HashSet<(usize, usize)>,
    toggled_slice: Option<(usize, usize, bool)>,
    legend_hit_targets: Vec<(String, Rect)>,
    cached_geo_key: Option<(Option<String>, Option<String>)>,
    cached_geo_topology: Option<GeoTopology>,
}

impl ChartController {
    pub fn new(options: ChartOptions) -> Self {
        Self {
            options,
            store: SeriesStore::new(),
            registry: SeriesRendererRegistry::with_defaults(),
            strategy_registry: ChartRenderStrategyRegistry::with_defaults(),
            hit_tester: HitTester::new(),
            measurer: Box::new(DefaultTextMeasurer),
            layout: None,
            last_x_domain: None,
            last_y_domain: None,
            chrome_dirty: true,
            series_dirty: true,
            sliding_window_active: false,
            exploded_slices: HashSet::new(),
            toggled_slice: None,
            legend_hit_targets: Vec::new(),
            cached_geo_key: None,
            cached_geo_topology: None,
        }
    }

    pub fn with_measurer(mut self, measurer: Box<dyn TextMeasurer>) -> Self {
        self.measurer = measurer;
        self.chrome_dirty = true;
        self
    }

    /// Registers a custom [`ChartRenderStrategy`] for the specified [`ChartType`].
    pub fn with_render_strategy(
        mut self,
        chart_type: ChartType,
        strategy: Box<dyn ChartRenderStrategy>,
    ) -> Self {
        self.register_render_strategy(chart_type, strategy);
        self
    }

    /// Replaces the [`ChartRenderStrategy`] used for `chart_type` and marks the chart dirty.
    pub fn register_render_strategy(
        &mut self,
        chart_type: ChartType,
        strategy: Box<dyn ChartRenderStrategy>,
    ) {
        self.strategy_registry.register(chart_type, strategy);
        self.chrome_dirty = true;
        self.series_dirty = true;
    }

    /// Returns the active [`ChartRenderStrategy`] for the current `options.chart_type`.
    pub fn render_strategy(&self) -> &dyn ChartRenderStrategy {
        self.strategy_registry.resolve(self.options.chart_type)
    }

    /// Returns the ordered list of [`ChartComponent`]s the active strategy will render.
    pub fn active_components(&self) -> Vec<ChartComponent> {
        self.render_strategy()
            .components(&self.options, self.store.datasets())
    }

    pub fn options(&self) -> &ChartOptions {
        &self.options
    }

    pub fn options_mut(&mut self) -> &mut ChartOptions {
        self.chrome_dirty = true;
        self.series_dirty = true;
        &mut self.options
    }

    pub fn store(&self) -> &SeriesStore {
        &self.store
    }

    pub fn layout(&self) -> Option<&ChartLayout> {
        self.layout.as_ref()
    }

    pub fn set_datasets(&mut self, datasets: Vec<ChartDataset>) {
        self.store.set_datasets(datasets);
        self.sliding_window_active = false;
        self.chrome_dirty = true;
        self.series_dirty = true;
    }

    pub fn set_series_typed(&mut self, id: &str, xs: &[f64], ys: &[f64]) -> bool {
        if self.store.set_series_typed(id, xs, ys) {
            self.series_dirty = true;
            true
        } else {
            false
        }
    }

    /// Appends a single numeric point without rendering immediately.
    /// Useful for batching multi-series streaming ticks before a single `render(sink, false)`
    /// or `set_x_domain(...)` call.
    pub fn push_point(
        &mut self,
        id: &str,
        x: f64,
        y: f64,
        max_points: Option<usize>,
    ) -> bool {
        if !self.store.append_point(id, x, y, max_points) {
            return false;
        }
        if max_points.is_some() {
            self.sliding_window_active = true;
        }
        self.series_dirty = true;
        true
    }

    /// Updates the explicit X-axis domain (e.g., for smooth 60fps sliding-window scrolling)
    /// and re-renders without entry animation.
    pub fn set_x_domain(&mut self, sink: &mut dyn ChartSceneSink, domain: Option<(f64, f64)>) {
        if self.options.x_axis.domain == domain && !self.series_dirty && !self.chrome_dirty {
            return;
        }
        self.options.x_axis.domain = domain;
        self.chrome_dirty = true;
        self.series_dirty = true;
        self.render(sink, false);
    }

    /// Incremental streaming update: only rebuilds `LAYER_CHROME` if the resolved axis domains change!
    pub fn append_point(
        &mut self,
        sink: &mut dyn ChartSceneSink,
        id: &str,
        x: f64,
        y: f64,
        max_points: Option<usize>,
    ) -> bool {
        if !self.push_point(id, x, y, max_points) {
            return false;
        }
        self.render(sink, false);
        true
    }

    pub fn toggle_dataset(&mut self, sink: &mut dyn ChartSceneSink, id: &str) -> Option<bool> {
        let visible = self.store.toggle_visibility(id)?;
        self.hit_tester.clear_hover();
        sink.clear_layer(LAYER_OVERLAY);
        self.chrome_dirty = true;
        self.series_dirty = true;
        self.render(sink, true);
        Some(visible)
    }

    pub fn set_dimensions(&mut self, width: f32, height: f32) {
        self.options.dimensions.width = width.max(120.0);
        self.options.dimensions.height = height.max(80.0);
        self.chrome_dirty = true;
        self.series_dirty = true;
    }

    fn ensure_geo_topology(&mut self) {
        let is_geo = matches!(
            self.options.chart_type,
            ChartType::Choropleth | ChartType::GeoScatter | ChartType::GeoFlow
        );
        if !is_geo {
            return;
        }
        let key = self
            .options
            .geo
            .as_ref()
            .map(|g| (g.topology_json.clone(), g.topo_object.clone()));
        if self.cached_geo_key == key {
            return;
        }
        self.cached_geo_topology = key.as_ref().and_then(|(json_opt, obj_opt)| {
            let json = json_opt.as_deref()?;
            parse_topology(json, obj_opt.as_deref()).ok()
        });
        self.cached_geo_key = key;
    }

    /// Renders the chart inside a single atomic `begin_batch` / `commit_batch` transaction.
    pub fn render(&mut self, sink: &mut dyn ChartSceneSink, animate: bool) {
        self.ensure_geo_topology();
        let datasets = self.store.datasets();
        let strategy = self.strategy_registry.resolve(self.options.chart_type);
        let components = strategy.components(&self.options, datasets);
        let layout = ChartLayoutManager::compute_with_strategy(
            &self.options,
            datasets,
            self.measurer.as_ref(),
            strategy,
        );
        let contrast = resolve_theme_contrast_with_gradient(
            self.options.background_color.as_deref(),
            self.options.background_gradient.as_ref(),
        );
        let stack_cache =
            StackCache::compute(datasets, self.options.chart_type, self.options.stacked);
        let allow_x_nice = !self.sliding_window_active;
        let scales = compute_scales(
            &self.options,
            &self.store,
            &layout.plot_area,
            &stack_cache,
            allow_x_nice,
        );

        let should_animate = animate
            && self.options.animated
            && self.options.animation_duration_ms > 0.0
            && datasets.iter().any(|d| d.visible && !d.is_empty());

        let estimated = 32
            + datasets
                .iter()
                .map(|d| d.len().min(self.options.max_render_points))
                .sum::<usize>();
        sink.begin_batch(estimated);

        let domains_changed = self.last_x_domain != Some(scales.x_domain)
            || self.last_y_domain != Some(scales.y_domain);
        let mut updated_legend_hits: Option<Vec<(String, Rect)>> = None;
        if self.chrome_dirty || domains_changed || self.layout.as_ref() != Some(&layout) {
            updated_legend_hits = Some(render_chrome(
                sink,
                &self.options,
                datasets,
                &layout,
                &scales,
                &contrast,
                self.measurer.as_ref(),
                strategy,
                &components,
            ));
            self.chrome_dirty = false;
        }

        let render_series_component = components.contains(&ChartComponent::Series);
        if self.series_dirty || should_animate {
            if render_series_component {
                self.render_series(
                    sink,
                    &layout,
                    &scales,
                    &stack_cache,
                    &contrast,
                    should_animate,
                );
            } else {
                sink.clear_layer(LAYER_SERIES);
                sink.clear_layer(LAYER_SERIES_LABELS);
                self.hit_tester.set_targets(Vec::new());
            }
            self.series_dirty = false;
        }

        sink.commit_batch();

        if let Some(hits) = updated_legend_hits {
            self.legend_hit_targets = hits;
        }
        self.last_x_domain = Some(scales.x_domain);
        self.last_y_domain = Some(scales.y_domain);
        self.layout = Some(layout);
    }

    /// Handles pointer movement using analytical hit-testing and updates `LAYER_OVERLAY`
    /// only when the hovered datum changes.
    pub fn pointer_move(
        &mut self,
        sink: &mut dyn ChartSceneSink,
        px: f32,
        py: f32,
        custom_tooltip: Option<&str>,
    ) -> Option<ChartHoverEvent> {
        let ev = self.hit_tester.hit_test(px, py, self.store.datasets())?;
        if let Some(ref layout) = self.layout {
            let contrast = resolve_theme_contrast_with_gradient(
            self.options.background_color.as_deref(),
            self.options.background_gradient.as_ref(),
        );
            let strategy = self.strategy_registry.resolve(self.options.chart_type);
            let allow_crosshair = strategy.allows_crosshair();
            let horizontal = strategy.is_horizontal(&self.options);
            let ds = self.store.datasets().get(ev.dataset_index);
            let is_right_y = !horizontal && ds.is_some_and(|d| d.y_axis_index == 1);

            let visual_x_title = if horizontal {
                self.options.y_axis.title.as_deref()
            } else {
                self.options.x_axis.title.as_deref()
            };
            let visual_y_title = if horizontal {
                self.options.x_axis.title.as_deref()
            } else if is_right_y {
                self.options
                    .y_axis_right
                    .title
                    .as_deref()
                    .or(self.options.y_axis.title.as_deref())
            } else {
                self.options.y_axis.title.as_deref()
            };
            let is_polar_or_geo = matches!(
                self.options.chart_type,
                ChartType::Pie
                    | ChartType::Donut
                    | ChartType::Choropleth
                    | ChartType::GeoScatter
                    | ChartType::GeoFlow
            );
            let ds_label = ds
                .map(|d| d.label.as_str())
                .filter(|s| !s.trim().is_empty());
            let labels = TooltipLabels {
                title_axis: if is_polar_or_geo {
                    None
                } else if horizontal {
                    visual_y_title
                } else {
                    visual_x_title
                },
                value_axis: if is_polar_or_geo && ds_label.is_some() {
                    None
                } else if horizontal {
                    visual_x_title
                } else {
                    visual_y_title
                },
                dataset: ds_label,
            };

            let highlight = self.hit_tester.active_shape().cloned();
            sink.begin_batch(8);
            render_tooltip_overlay(
                sink,
                &ev,
                &self.options.tooltip,
                labels,
                allow_crosshair,
                layout.plot_area,
                layout.chart_area,
                &contrast,
                self.measurer.as_ref(),
                custom_tooltip,
                highlight.as_ref(),
            );
            sink.commit_batch();
        }
        Some(ev)
    }

    /// Handles pointer click: toggles dataset visibility on legend click, or toggles
    /// exploded state for Pie/Donut slices and re-renders.
    pub fn pointer_click(
        &mut self,
        sink: &mut dyn ChartSceneSink,
        px: f32,
        py: f32,
    ) -> Option<ChartHoverEvent> {
        if let Some(ds_id) = self
            .legend_hit_targets
            .iter()
            .find(|(_, rect)| rect.contains(px, py))
            .map(|(id, _)| id.clone())
        {
            self.toggle_dataset(sink, &ds_id);
            return None;
        }

        let ev = self.hit_tester.hit_test_click(px, py, self.store.datasets())?;
        if matches!(self.options.chart_type, ChartType::Pie | ChartType::Donut) {
            let key = (ev.dataset_index, ev.point_index);
            let now_exploded = if self.exploded_slices.remove(&key) {
                false
            } else {
                self.exploded_slices.insert(key);
                true
            };
            self.toggled_slice = Some((ev.dataset_index, ev.point_index, now_exploded));
            self.series_dirty = true;
            self.render(sink, false);
            self.toggled_slice = None;
            // Refresh hover tooltip position for the newly shifted slice
            self.hit_tester.clear_hover();
            let _ = self.pointer_move(sink, px, py, None);
        }
        Some(ev)
    }

    pub fn clear_overlay(&mut self, sink: &mut dyn ChartSceneSink) {
        self.hit_tester.clear_hover();
        sink.begin_batch(0);
        sink.clear_layer(LAYER_OVERLAY);
        sink.commit_batch();
    }

    pub fn destroy(&mut self, sink: &mut dyn ChartSceneSink) {
        self.hit_tester.clear();
        sink.clear_all();
    }

    fn render_series(
        &mut self,
        sink: &mut dyn ChartSceneSink,
        layout: &ChartLayout,
        scales: &ResolvedScales,
        stack_cache: &StackCache,
        contrast: &crate::config::ThemeContrast,
        should_animate: bool,
    ) {
        sink.clear_layer(LAYER_SERIES);
        sink.clear_layer(LAYER_SERIES_LABELS);
        let datasets = self.store.datasets();
        let mut all_hits = Vec::new();
        let total_ms = self.options.animation_duration_ms.max(0.0);

        for (ds_idx, ds) in datasets.iter().enumerate() {
            if !ds.visible || ds.is_empty() {
                continue;
            }
            let effective_type = match self.options.chart_type {
                ChartType::Pie | ChartType::Donut => match ds.chart_type {
                    Some(ct @ (ChartType::Pie | ChartType::Donut)) => ct,
                    _ => self.options.chart_type,
                },
                _ => ds.chart_type.unwrap_or(self.options.chart_type),
            };
            let Some(renderer) = self.registry.get(effective_type) else {
                continue;
            };
            let y_scale_ref: &dyn Scale = if ds.y_axis_index == 1 {
                scales
                    .y_right
                    .as_deref()
                    .unwrap_or_else(|| scales.y.as_ref())
            } else {
                scales.y.as_ref()
            };
            let ctx = SeriesRenderContext {
                dataset: ds,
                all_datasets: datasets,
                dataset_index: ds_idx,
                default_type: self.options.chart_type,
                orientation: self.options.orientation,
                stacked: self.options.stacked,
                show_values: self.options.show_values,
                animate: should_animate,
                plot_area: layout.plot_area,
                x_scale: scales.x.as_ref(),
                y_scale: y_scale_ref,
                stack_cache,
                series_material: self.options.series_material,
                default_border_radius: self.options.border_radius,
                max_render_points: self.options.max_render_points,
                bin_count: self.options.bin_count,
                x_axis_domain: self.options.x_axis.domain,
                exploded_slices: &self.exploded_slices,
                toggled_slice: self.toggled_slice,
                text_color: contrast.legend_text,
                is_light_surface: contrast.is_light_surface,
                color_scale: self.options.color_scale.as_deref(),
                geo: self.options.geo.as_ref(),
                geo_topology: self.cached_geo_topology.as_ref(),
            };
            let out = renderer.render(sink, &ctx);
            if should_animate {
                schedule_entry_animations(sink, &out.animated_marks, total_ms);
            }
            all_hits.extend(out.hit_targets);
        }
        self.hit_tester.set_targets(all_hits);
    }
}

fn schedule_entry_animations(
    sink: &mut dyn ChartSceneSink,
    marks: &[AnimatedMark],
    total_ms: f64,
) {
    for mark in marks {
        let delay_ms = (mark.stagger_delay as f64 * total_ms).round() as u64;
        let dur_frac = mark
            .duration_fraction
            .map(|f| f as f64)
            .unwrap_or_else(|| (1.0 - mark.stagger_delay as f64).max(0.1));
        let dur_ms = (dur_frac * total_ms).round() as u64;
        let easing = if mark.pivot_px.is_some() {
            Easing::Linear
        } else {
            Easing::EaseOut
        };
        sink.animate_once(
            mark.slot,
            TransitionSpec {
                delay_ms,
                duration_ms: dur_ms.max(1),
                from_scale: (
                    if mark.animate_scale_x { 0.01 } else { 1.0 },
                    if mark.animate_scale_y { 0.01 } else { 1.0 },
                ),
                to_scale: (1.0, 1.0),
                from_opacity: if mark.pivot_px.is_some() && delay_ms == 0 {
                    mark.target_opacity
                } else {
                    0.0
                },
                to_opacity: mark.target_opacity,
                easing,
                anchor: (mark.anchor_x, mark.anchor_y),
                from_offset_px: (0.0, 0.0),
                pivot_px: mark.pivot_px,
            },
        );
    }
}
