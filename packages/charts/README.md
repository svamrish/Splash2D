<p align="center">
  <img src="./assets/splash-charts-icon.svg" alt="Splash Charts" width="72" height="72" />
</p>

# Splash Charts (`@splash2d/charts`)

High-performance vector charts and data visualization engine for Splash 2D.

## Architecture & Features

- **Fluent Builder API**: `ChartBuilder`, `DatasetBuilder`, `AxisBuilder`, and `LegendBuilder` for ergonomic chart instantiation and serialization.
- **Physical Materials Integration**: Seamless WebGPU physical material presets (Glass, Acrylic, Neon, Crystal, Metallic, Claymorphic) applied to series and container cards.
- **Multi-Series Support**: Bar, Line, Area, Scatter, and Donut/Pie charts with real-time dynamic streaming and sliding window caps.
- **Scale Engines**: Robust `ScaleLinear` (continuous numeric domain) and `ScaleCategory` (discrete ordinal bands) with automated tick generation.
- **Extensible Renderers (OCP & LSP)**: Plug-and-play series renderer registry inheriting from `AbstractSeriesRenderer`.

## Testing

```bash
npm test --prefix packages/charts
```

