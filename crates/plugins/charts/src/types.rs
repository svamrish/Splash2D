use serde::{Deserialize, Serialize};
use splash2d_core::gfx::gradient::ColorGradient;

/// Canonical 5-layer z-ordering contract shared across all chart sections and renderers.
/// Enforcing this split keeps Canvas 2D `StaticLayerCache` warm on Layers 0-1 during
/// animations, streaming, and tooltip hover, and guarantees series value labels always
/// render above filled series geometry in both Canvas 2D and WebGPU.
pub const LAYER_CARD: i32 = 0;
pub const LAYER_CHROME: i32 = 1;
pub const LAYER_SERIES: i32 = 2;
pub const LAYER_SERIES_LABELS: i32 = 3;
pub const LAYER_OVERLAY: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartType {
    #[default]
    Line,
    Bar,
    Area,
    Scatter,
    Pie,
    Donut,
    Combo,
    Heatmap,
    Funnel,
    Waterfall,
    Histogram,
    Choropleth,
    GeoScatter,
    GeoFlow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeoMapPreset {
    #[default]
    World,
    India,
    Usa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeoProjection {
    #[default]
    NaturalEarth,
    Mercator,
    Equirectangular,
    AlbersUsa,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeoConfig {
    #[serde(default)]
    pub map: GeoMapPreset,
    /// GeoJSON `FeatureCollection` or TopoJSON `Topology` JSON string supplied lazily by the host.
    #[serde(default)]
    pub topology_json: Option<String>,
    /// Optional object key inside TopoJSON `objects` (auto-selects first collection if omitted).
    #[serde(default)]
    pub topo_object: Option<String>,
    /// Map projection override (defaults to NaturalEarth for World, Mercator for India, AlbersUsa for USA).
    #[serde(default)]
    pub projection: Option<GeoProjection>,
    #[serde(default)]
    pub show_graticule: bool,
    #[serde(default)]
    pub land_color: Option<String>,
    #[serde(default)]
    pub border_color: Option<String>,
    #[serde(default = "default_geo_border_width")]
    pub border_width: f32,
    #[serde(default)]
    pub color_domain: Option<(f64, f64)>,
}

fn default_geo_border_width() -> f32 {
    0.75
}

impl Default for GeoConfig {
    fn default() -> Self {
        Self {
            map: GeoMapPreset::World,
            topology_json: None,
            topo_object: None,
            projection: None,
            show_graticule: false,
            land_color: None,
            border_color: None,
            border_width: default_geo_border_width(),
            color_domain: None,
        }
    }
}

impl GeoConfig {
    pub fn effective_projection(&self) -> GeoProjection {
        self.projection.unwrap_or(match self.map {
            GeoMapPreset::World => GeoProjection::NaturalEarth,
            GeoMapPreset::India => GeoProjection::Mercator,
            GeoMapPreset::Usa => GeoProjection::AlbersUsa,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartOrientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AxisType {
    #[default]
    Auto,
    Linear,
    Category,
    Time,
    Cartesian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeriesDataType {
    Time,
    Cartesian,
    Category,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HorizontalAlign {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerticalAlign {
    Top,
    #[default]
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegendPosition {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
    Custom,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegendOrientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BoxSpacing {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl BoxSpacing {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    pub const fn uniform(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[inline]
    pub fn inset(self, spacing: BoxSpacing) -> Self {
        Self {
            x: self.x + spacing.left,
            y: self.y + spacing.top,
            width: (self.width - spacing.left - spacing.right).max(0.0),
            height: (self.height - spacing.top - spacing.bottom).max(0.0),
        }
    }

    #[inline]
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChartDimensions {
    pub width: f32,
    pub height: f32,
    #[serde(default = "default_margin")]
    pub margin: BoxSpacing,
}

fn default_margin() -> BoxSpacing {
    BoxSpacing::new(20.0, 20.0, 24.0, 24.0)
}

impl Default for ChartDimensions {
    fn default() -> Self {
        Self {
            width: 600.0,
            height: 380.0,
            margin: default_margin(),
        }
    }
}

/// Physical material parameters matching Splash's Dual-Pipeline Gating Invariant.
/// Pipeline A (Albedo fast-path) is used when `transmission == 0.0 && ior <= 1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct MaterialSpec {
    pub transmission: f32,
    pub ior: f32,
    pub dispersion: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    pub glow_spread: f32,
    pub glow_color: Option<[f32; 4]>,
}

impl MaterialSpec {
    #[inline]
    pub fn is_physical(&self) -> bool {
        self.transmission > 0.0 || self.ior > 1.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AxisConfig {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub axis_type: AxisType,
    #[serde(default)]
    pub domain: Option<(f64, f64)>,
    #[serde(default)]
    pub categories: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub auto_domain: bool,
    #[serde(default)]
    pub tick_count: Option<usize>,
    #[serde(default)]
    pub tick_interval: Option<f64>,
    #[serde(default)]
    pub pad_ticks: bool,
    #[serde(default)]
    pub show_gridlines: bool,
    #[serde(default = "default_true")]
    pub show_axis_line: bool,
    #[serde(default = "default_true")]
    pub show_ticks: bool,
    #[serde(default)]
    pub grid_color: Option<String>,
    #[serde(default)]
    pub axis_color: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default = "default_axis_font_size")]
    pub font_size: f32,
    #[serde(default = "default_tick_length")]
    pub tick_length: f32,
    #[serde(default = "default_tick_padding")]
    pub tick_padding: f32,
}

fn default_true() -> bool {
    true
}

fn default_axis_font_size() -> f32 {
    11.0
}

fn default_tick_length() -> f32 {
    4.0
}

fn default_tick_padding() -> f32 {
    6.0
}

impl Default for AxisConfig {
    fn default() -> Self {
        Self {
            title: None,
            axis_type: AxisType::Auto,
            domain: None,
            categories: None,
            auto_domain: true,
            tick_count: Some(6),
            tick_interval: None,
            pad_ticks: false,
            show_gridlines: false,
            show_axis_line: true,
            show_ticks: true,
            grid_color: None,
            axis_color: None,
            text_color: None,
            font_size: default_axis_font_size(),
            tick_length: default_tick_length(),
            tick_padding: default_tick_padding(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegendConfig {
    #[serde(default = "default_true")]
    pub show: bool,
    #[serde(default)]
    pub position: LegendPosition,
    #[serde(default)]
    pub orientation: LegendOrientation,
    #[serde(default)]
    pub overlay: bool,
    #[serde(default = "default_legend_font_size")]
    pub font_size: f32,
    #[serde(default = "default_legend_gap")]
    pub item_gap: f32,
    #[serde(default)]
    pub text_color: Option<String>,
}

fn default_legend_font_size() -> f32 {
    12.0
}

fn default_legend_gap() -> f32 {
    16.0
}

impl Default for LegendConfig {
    fn default() -> Self {
        Self {
            show: true,
            position: LegendPosition::Bottom,
            orientation: LegendOrientation::Horizontal,
            overlay: false,
            font_size: default_legend_font_size(),
            item_gap: default_legend_gap(),
            text_color: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TooltipConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub show_crosshair: bool,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub border_color: Option<String>,
    #[serde(default = "default_tooltip_radius")]
    pub border_radius: f32,
    #[serde(default = "default_tooltip_padding")]
    pub padding: f32,
    #[serde(default = "default_tooltip_font_size")]
    pub font_size: f32,
}

fn default_tooltip_radius() -> f32 {
    6.0
}

fn default_tooltip_padding() -> f32 {
    8.0
}

fn default_tooltip_font_size() -> f32 {
    12.0
}

impl Default for TooltipConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_crosshair: true,
            background_color: None,
            text_color: None,
            border_color: None,
            border_radius: default_tooltip_radius(),
            padding: default_tooltip_padding(),
            font_size: default_tooltip_font_size(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartOptions {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub chart_type: ChartType,
    #[serde(default)]
    pub orientation: ChartOrientation,
    #[serde(default)]
    pub stacked: bool,
    #[serde(default)]
    pub show_values: bool,
    #[serde(default)]
    pub preserve_data_order: bool,
    #[serde(default)]
    pub dimensions: ChartDimensions,
    #[serde(default)]
    pub x_axis: AxisConfig,
    #[serde(default = "default_y_axis")]
    pub y_axis: AxisConfig,
    #[serde(default)]
    pub y_axis_right: AxisConfig,
    #[serde(default)]
    pub legend: LegendConfig,
    #[serde(default)]
    pub tooltip: TooltipConfig,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub background_gradient: Option<ColorGradient>,
    #[serde(default)]
    pub border_radius: f32,
    #[serde(default = "default_true")]
    pub animated: bool,
    #[serde(default = "default_anim_duration")]
    pub animation_duration_ms: f64,
    #[serde(default)]
    pub card_material: Option<MaterialSpec>,
    #[serde(default)]
    pub series_material: Option<MaterialSpec>,
    /// Maximum rendered vertices per line/area series before LTTB downsampling activates.
    #[serde(default = "default_max_render_points")]
    pub max_render_points: usize,
    /// Optional explicit bin count for histogram charts (auto-computed via Sturges' rule when `None`).
    #[serde(default)]
    pub bin_count: Option<usize>,
    /// Optional hex color stops for continuous color scales (e.g. heatmap / choropleth gradients).
    #[serde(default)]
    pub color_scale: Option<Vec<String>>,
    /// Optional geographical configuration for `Choropleth`, `GeoScatter`, and `GeoFlow` charts.
    #[serde(default)]
    pub geo: Option<GeoConfig>,
}

fn default_y_axis() -> AxisConfig {
    AxisConfig {
        axis_type: AxisType::Linear,
        show_gridlines: true,
        ..AxisConfig::default()
    }
}

fn default_anim_duration() -> f64 {
    650.0
}

fn default_max_render_points() -> usize {
    2000
}

impl Default for ChartOptions {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            title: None,
            subtitle: None,
            chart_type: ChartType::Line,
            orientation: ChartOrientation::Vertical,
            stacked: false,
            show_values: false,
            preserve_data_order: false,
            dimensions: ChartDimensions::default(),
            x_axis: AxisConfig::default(),
            y_axis: default_y_axis(),
            y_axis_right: AxisConfig::default(),
            legend: LegendConfig::default(),
            tooltip: TooltipConfig::default(),
            background_color: None,
            background_gradient: None,
            border_radius: 0.0,
            animated: true,
            animation_duration_ms: default_anim_duration(),
            card_material: None,
            series_material: None,
            max_render_points: default_max_render_points(),
            bin_count: None,
            color_scale: None,
            geo: None,
        }
    }
}

/// Emitted when pointer hover changes to a new data point (or leaves).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartHoverEvent {
    pub dataset_id: String,
    pub dataset_index: usize,
    pub point_index: usize,
    pub x_value: f64,
    pub y_value: f64,
    pub label: Option<String>,
    pub screen_x: f32,
    pub screen_y: f32,
    pub hovered: bool,
}
