use serde::Serialize;
use splash2d_charts::{
    ChartController, ChartDataset, ChartOptions, ChartOrientation, ChartType, GeoConfig,
    SplashCoreSceneSink,
};
use wasm_bindgen::prelude::*;

use crate::web::jsref::canvas::SplashCanvas;

fn to_js<T: Serialize>(value: &T) -> JsValue {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .unwrap_or(JsValue::NULL)
}

/// WebAssembly handle for the native-compatible `splash2d-charts` engine.
///
/// Writes directly into `SplashCanvas`'s `EntityStore` / `RenderableTrait` inside
/// atomic `begin_batch` / `commit_batch` transactions and schedules entry animations
/// via Splash's native `set_transition` + `play_once` SIMD transition engine.
#[wasm_bindgen]
pub struct SplashChart {
    controller: ChartController,
    sink: SplashCoreSceneSink,
}

#[wasm_bindgen]
impl SplashChart {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: &SplashCanvas, options_js: JsValue) -> Self {
        let options: ChartOptions = if options_js.is_undefined() || options_js.is_null() {
            ChartOptions::default()
        } else {
            serde_wasm_bindgen::from_value(options_js).unwrap_or_default()
        };
        Self {
            controller: ChartController::new(options),
            sink: SplashCoreSceneSink::new(canvas.viewport_id),
        }
    }

    #[wasm_bindgen]
    pub fn set_datasets(&mut self, datasets_js: JsValue, animate: bool) {
        let datasets: Vec<ChartDataset> =
            serde_wasm_bindgen::from_value(datasets_js).unwrap_or_default();
        self.controller.set_datasets(datasets);
        self.controller.render(&mut self.sink, animate);
    }

    /// High-throughput columnar ingestion path accepting raw `Float64Array` slices
    /// with zero per-point JS object serialization.
    #[wasm_bindgen]
    pub fn set_series_typed(
        &mut self,
        id: &str,
        xs: &[f64],
        ys: &[f64],
        animate: bool,
    ) -> bool {
        let updated = self.controller.set_series_typed(id, xs, ys);
        if updated {
            self.controller.render(&mut self.sink, animate);
        }
        updated
    }

    /// Incremental streaming update: only updates `LAYER_SERIES` unless axis domains change,
    /// keeping Canvas 2D `StaticLayerCache` warm on `LAYER_CARD` and `LAYER_CHROME`.
    #[wasm_bindgen]
    pub fn append_point(
        &mut self,
        id: &str,
        x: f64,
        y: f64,
        max_points: Option<usize>,
    ) -> bool {
        self.controller
            .append_point(&mut self.sink, id, x, y, max_points)
    }

    /// Appends a single numeric point without rendering immediately.
    /// Pair with `set_x_domain(...)` or `render(false)` to batch multi-series streaming ticks.
    #[wasm_bindgen]
    pub fn push_point(
        &mut self,
        id: &str,
        x: f64,
        y: f64,
        max_points: Option<usize>,
    ) -> bool {
        self.controller.push_point(id, x, y, max_points)
    }

    /// Sets the explicit X-axis domain (for smooth continuous sliding-window scrolling) and re-renders.
    #[wasm_bindgen]
    pub fn set_x_domain(&mut self, min: f64, max: f64) {
        if min.is_finite() && max.is_finite() && max > min {
            self.controller.set_x_domain(&mut self.sink, Some((min, max)));
        }
    }

    /// Clears any explicit X-axis domain override and returns to automatic bounds.
    #[wasm_bindgen]
    pub fn clear_x_domain(&mut self) {
        self.controller.set_x_domain(&mut self.sink, None);
    }

    #[wasm_bindgen]
    pub fn set_dimensions(&mut self, width: f32, height: f32) {
        self.controller.set_dimensions(width, height);
        self.controller.render(&mut self.sink, true);
    }

    #[wasm_bindgen]
    pub fn set_chart_type(&mut self, chart_type: &str) {
        let parsed = match chart_type.to_ascii_lowercase().as_str() {
            "bar" => ChartType::Bar,
            "area" => ChartType::Area,
            "scatter" => ChartType::Scatter,
            "pie" => ChartType::Pie,
            "donut" => ChartType::Donut,
            "combo" => ChartType::Combo,
            "heatmap" => ChartType::Heatmap,
            "funnel" => ChartType::Funnel,
            "waterfall" => ChartType::Waterfall,
            "histogram" => ChartType::Histogram,
            "choropleth" => ChartType::Choropleth,
            "geoscatter" => ChartType::GeoScatter,
            "geoflow" => ChartType::GeoFlow,
            _ => ChartType::Line,
        };
        self.controller.options_mut().chart_type = parsed;
        self.controller.render(&mut self.sink, true);
    }

    #[wasm_bindgen]
    pub fn set_stacked(&mut self, stacked: bool) {
        self.controller.options_mut().stacked = stacked;
        self.controller.render(&mut self.sink, true);
    }

    #[wasm_bindgen]
    pub fn set_show_values(&mut self, show_values: bool) {
        self.controller.options_mut().show_values = show_values;
        self.controller.render(&mut self.sink, false);
    }

    #[wasm_bindgen]
    pub fn set_border_radius(&mut self, border_radius: f32) {
        self.controller.options_mut().border_radius = border_radius.max(0.0);
        self.controller.render(&mut self.sink, false);
    }

    #[wasm_bindgen]
    pub fn set_orientation(&mut self, orientation: &str) {
        let parsed = if orientation.eq_ignore_ascii_case("horizontal") {
            ChartOrientation::Horizontal
        } else {
            ChartOrientation::Vertical
        };
        self.controller.options_mut().orientation = parsed;
        self.controller.render(&mut self.sink, true);
    }

    #[wasm_bindgen]
    pub fn set_geo_config(&mut self, geo_js: JsValue) {
        let parsed: Option<GeoConfig> = if geo_js.is_undefined() || geo_js.is_null() {
            None
        } else {
            serde_wasm_bindgen::from_value(geo_js).ok()
        };
        self.controller.options_mut().geo = parsed;
        self.controller.render(&mut self.sink, true);
    }

    #[wasm_bindgen]
    pub fn toggle_dataset(&mut self, id: &str) -> JsValue {
        match self.controller.toggle_dataset(&mut self.sink, id) {
            Some(visible) => JsValue::from_bool(visible),
            None => JsValue::NULL,
        }
    }

    #[wasm_bindgen]
    pub fn render(&mut self, animate: bool) {
        self.controller.render(&mut self.sink, animate);
    }

    /// Analytical hit-test. Returns hover event JSON only when the hovered datum
    /// changes; returns `null` otherwise.
    #[wasm_bindgen]
    pub fn pointer_move(&mut self, x: f32, y: f32, custom_tooltip: Option<String>) -> JsValue {
        match self
            .controller
            .pointer_move(&mut self.sink, x, y, custom_tooltip.as_deref())
        {
            Some(ev) => to_js(&ev),
            None => JsValue::NULL,
        }
    }

    /// Handles pointer click (e.g., exploding/collapsing Pie & Donut slices).
    #[wasm_bindgen]
    pub fn pointer_click(&mut self, x: f32, y: f32) -> JsValue {
        match self.controller.pointer_click(&mut self.sink, x, y) {
            Some(ev) => to_js(&ev),
            None => JsValue::NULL,
        }
    }

    #[wasm_bindgen]
    pub fn clear_overlay(&mut self) {
        self.controller.clear_overlay(&mut self.sink);
    }

    #[wasm_bindgen]
    pub fn destroy(&mut self) {
        self.controller.destroy(&mut self.sink);
    }
}
