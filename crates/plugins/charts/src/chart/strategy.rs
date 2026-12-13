use std::collections::HashMap;

use crate::data::{ChartDataset, HeatmapMatrix};
use crate::types::{AxisConfig, ChartOptions, ChartOrientation, ChartType};

/// Distinct visual components that can be composed to render a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartComponent {
    /// Background card container (`LAYER_CARD`).
    Card,
    /// Title and subtitle header (`LAYER_CHROME`).
    Header,
    /// Bottom horizontal axis (`LAYER_CHROME`).
    XAxis,
    /// Left vertical axis (`LAYER_CHROME`).
    YAxis,
    /// Secondary right vertical axis (`LAYER_CHROME`).
    YAxisRight,
    /// Interactive series legend (`LAYER_CHROME`).
    Legend,
    /// Continuous color-scale bar for matrix/heatmap charts (`LAYER_CHROME`).
    Colorbar,
    /// Data series marks (`LAYER_SERIES`).
    Series,
}

/// Strategy defining which components are rendered for a chart type and how
/// chart-type-specific rendering behaviors (axis orientation, axis styling,
/// crosshair eligibility) are resolved.
pub trait ChartRenderStrategy {
    /// Determines the ordered list of [`ChartComponent`]s to render for the
    /// given chart options and datasets.
    fn components(&self, options: &ChartOptions, datasets: &[ChartDataset]) -> Vec<ChartComponent>;

    /// Whether this chart type supports swapping X/Y axes when
    /// `options.orientation == ChartOrientation::Horizontal`.
    fn supports_horizontal_orientation(&self) -> bool {
        false
    }

    /// Returns `true` when this chart is effectively rendered horizontally.
    fn is_horizontal(&self, options: &ChartOptions) -> bool {
        self.supports_horizontal_orientation() && options.orientation == ChartOrientation::Horizontal
    }

    /// Whether hover overlays should draw axis crosshairs for this chart type.
    fn allows_crosshair(&self) -> bool {
        false
    }

    /// Resolves the effective bottom (X) and left (Y) [`AxisConfig`] used when
    /// rendering `ChartComponent::XAxis` and `ChartComponent::YAxis`.
    fn resolve_axis_configs(&self, options: &ChartOptions) -> (AxisConfig, AxisConfig) {
        if self.is_horizontal(options) {
            (options.y_axis.clone(), options.x_axis.clone())
        } else {
            (options.x_axis.clone(), options.y_axis.clone())
        }
    }
}

/// Render strategy for standard Cartesian charts (`Line`, `Area`, `Scatter`,
/// `Combo`, `Waterfall`) and orientable Cartesian charts (`Bar`, `Histogram`).
#[derive(Debug, Clone, Copy)]
pub struct CartesianRenderStrategy {
    supports_horizontal: bool,
}

impl CartesianRenderStrategy {
    /// Standard vertical-only Cartesian strategy (`Line`, `Area`, `Scatter`, `Combo`, `Waterfall`).
    pub const fn standard() -> Self {
        Self {
            supports_horizontal: false,
        }
    }

    /// Orientable Cartesian strategy supporting horizontal bar/histogram layouts (`Bar`, `Histogram`).
    pub const fn orientable() -> Self {
        Self {
            supports_horizontal: true,
        }
    }
}

impl ChartRenderStrategy for CartesianRenderStrategy {
    fn components(&self, options: &ChartOptions, datasets: &[ChartDataset]) -> Vec<ChartComponent> {
        let mut components = vec![
            ChartComponent::Card,
            ChartComponent::Header,
            ChartComponent::XAxis,
            ChartComponent::YAxis,
        ];
        let has_right_y =
            !self.is_horizontal(options) && datasets.iter().any(|d| d.visible && d.y_axis_index == 1);
        if has_right_y {
            components.push(ChartComponent::YAxisRight);
        }
        components.push(ChartComponent::Legend);
        components.push(ChartComponent::Series);
        components
    }

    fn supports_horizontal_orientation(&self) -> bool {
        self.supports_horizontal
    }

    fn allows_crosshair(&self) -> bool {
        true
    }
}

/// Render strategy for axisless proportional charts (`Pie`, `Donut`, `Funnel`).
#[derive(Debug, Default, Clone, Copy)]
pub struct AxislessRenderStrategy;

impl ChartRenderStrategy for AxislessRenderStrategy {
    fn components(&self, _options: &ChartOptions, _datasets: &[ChartDataset]) -> Vec<ChartComponent> {
        vec![
            ChartComponent::Card,
            ChartComponent::Header,
            ChartComponent::Legend,
            ChartComponent::Series,
        ]
    }
}

/// Render strategy for matrix/heatmap charts (`Heatmap`).
///
/// Renders a continuous `Colorbar` instead of a series `Legend`, and omits
/// axes for folded 1D grids while using clean tick-only axes for 2D matrices.
#[derive(Debug, Default, Clone, Copy)]
pub struct HeatmapRenderStrategy;

impl ChartRenderStrategy for HeatmapRenderStrategy {
    fn components(&self, _options: &ChartOptions, datasets: &[ChartDataset]) -> Vec<ChartComponent> {
        let mut components = vec![ChartComponent::Card, ChartComponent::Header];
        let hm = HeatmapMatrix::from_datasets(datasets);
        if !hm.is_folded_grid {
            components.push(ChartComponent::XAxis);
            components.push(ChartComponent::YAxis);
        }
        components.push(ChartComponent::Colorbar);
        components.push(ChartComponent::Series);
        components
    }

    fn resolve_axis_configs(&self, options: &ChartOptions) -> (AxisConfig, AxisConfig) {
        let mut clean_x = options.x_axis.clone();
        clean_x.show_axis_line = false;
        clean_x.show_gridlines = false;
        clean_x.tick_length = 0.0;
        clean_x.tick_padding = 4.0;

        let mut clean_y = options.y_axis.clone();
        clean_y.show_axis_line = false;
        clean_y.show_gridlines = false;
        clean_y.tick_length = 0.0;
        clean_y.tick_padding = 6.0;

        (clean_x, clean_y)
    }
}

/// Render strategy for geographical charts (`Choropleth`, `GeoScatter`, `GeoFlow`).
///
/// `Choropleth` renders a continuous `Colorbar`; `GeoScatter` and `GeoFlow` render
/// a standard series `Legend`. None of them draw Cartesian axes or crosshairs.
#[derive(Debug, Default, Clone, Copy)]
pub struct GeoRenderStrategy;

impl ChartRenderStrategy for GeoRenderStrategy {
    fn components(&self, options: &ChartOptions, _datasets: &[ChartDataset]) -> Vec<ChartComponent> {
        let mut components = vec![ChartComponent::Card, ChartComponent::Header];
        if options.chart_type == ChartType::Choropleth {
            components.push(ChartComponent::Colorbar);
        } else {
            components.push(ChartComponent::Legend);
        }
        components.push(ChartComponent::Series);
        components
    }
}

/// Registry mapping [`ChartType`] to its [`ChartRenderStrategy`].
pub struct ChartRenderStrategyRegistry {
    strategies: HashMap<ChartType, Box<dyn ChartRenderStrategy>>,
    fallback: Box<dyn ChartRenderStrategy>,
}

impl Default for ChartRenderStrategyRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl ChartRenderStrategyRegistry {
    pub fn with_defaults() -> Self {
        let mut reg = Self {
            strategies: HashMap::new(),
            fallback: Box::new(CartesianRenderStrategy::standard()),
        };
        reg.register(ChartType::Line, Box::new(CartesianRenderStrategy::standard()));
        reg.register(ChartType::Area, Box::new(CartesianRenderStrategy::standard()));
        reg.register(ChartType::Scatter, Box::new(CartesianRenderStrategy::standard()));
        reg.register(ChartType::Combo, Box::new(CartesianRenderStrategy::standard()));
        reg.register(ChartType::Waterfall, Box::new(CartesianRenderStrategy::standard()));
        reg.register(ChartType::Bar, Box::new(CartesianRenderStrategy::orientable()));
        reg.register(ChartType::Histogram, Box::new(CartesianRenderStrategy::orientable()));
        reg.register(ChartType::Pie, Box::new(AxislessRenderStrategy));
        reg.register(ChartType::Donut, Box::new(AxislessRenderStrategy));
        reg.register(ChartType::Funnel, Box::new(AxislessRenderStrategy));
        reg.register(ChartType::Heatmap, Box::new(HeatmapRenderStrategy));
        reg.register(ChartType::Choropleth, Box::new(GeoRenderStrategy));
        reg.register(ChartType::GeoScatter, Box::new(GeoRenderStrategy));
        reg.register(ChartType::GeoFlow, Box::new(GeoRenderStrategy));
        reg
    }

    pub fn register(&mut self, chart_type: ChartType, strategy: Box<dyn ChartRenderStrategy>) {
        self.strategies.insert(chart_type, strategy);
    }

    pub fn get(&self, chart_type: ChartType) -> Option<&dyn ChartRenderStrategy> {
        self.strategies.get(&chart_type).map(|s| s.as_ref())
    }

    pub fn resolve(&self, chart_type: ChartType) -> &dyn ChartRenderStrategy {
        self.get(chart_type).unwrap_or(self.fallback.as_ref())
    }
}

/// Returns the built-in default [`ChartRenderStrategy`] for a [`ChartType`].
pub fn default_render_strategy(chart_type: ChartType) -> &'static dyn ChartRenderStrategy {
    static CARTESIAN: CartesianRenderStrategy = CartesianRenderStrategy::standard();
    static ORIENTABLE_CARTESIAN: CartesianRenderStrategy = CartesianRenderStrategy::orientable();
    static AXISLESS: AxislessRenderStrategy = AxislessRenderStrategy;
    static HEATMAP: HeatmapRenderStrategy = HeatmapRenderStrategy;
    static GEO: GeoRenderStrategy = GeoRenderStrategy;

    match chart_type {
        ChartType::Line
        | ChartType::Area
        | ChartType::Scatter
        | ChartType::Combo
        | ChartType::Waterfall => &CARTESIAN,
        ChartType::Bar | ChartType::Histogram => &ORIENTABLE_CARTESIAN,
        ChartType::Pie | ChartType::Donut | ChartType::Funnel => &AXISLESS,
        ChartType::Heatmap => &HEATMAP,
        ChartType::Choropleth | ChartType::GeoScatter | ChartType::GeoFlow => &GEO,
    }
}
