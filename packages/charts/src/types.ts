import type { Color, ColorGradient } from './color';

export type ChartType =
  | 'line'
  | 'bar'
  | 'area'
  | 'scatter'
  | 'pie'
  | 'donut'
  | 'combo'
  | 'heatmap'
  | 'funnel'
  | 'waterfall'
  | 'histogram'
  | 'choropleth'
  | 'geoscatter'
  | 'geoflow';

export type GeoMapPreset = 'world' | 'india' | 'usa';

export type GeoProjection = 'naturalearth' | 'mercator' | 'equirectangular' | 'albersusa';

export interface GeoJsonFeatureCollection {
  type: 'FeatureCollection';
  features: unknown[];
}

export interface GeoConfig {
  /** Built-in lazy-loaded map preset (`'world'`, `'india'`, `'usa'`). Default `'world'`. */
  map?: GeoMapPreset;
  /** Optional CDN or custom URL to a GeoJSON or TopoJSON file (fetched & cached on demand). */
  url?: string;
  /** Optional inline GeoJSON `FeatureCollection` object or JSON string. */
  geojson?: GeoJsonFeatureCollection | string;
  /** Optional inline TopoJSON `Topology` object or JSON string. */
  topojson?: Record<string, unknown> | string;
  /** Optional TopoJSON object key inside `objects` (auto-detected when omitted). */
  topoObject?: string;
  /** Projection override (defaults: `'naturalearth'` for world, `'mercator'` for india, `'albersusa'` for usa). */
  projection?: GeoProjection;
  /** Draw latitude/longitude graticule gridlines (default `false`). */
  showGraticule?: boolean;
  /** Fill color for base landmass / unmatched regions. */
  landColor?: Color | string;
  /** Stroke color for region borders. */
  borderColor?: Color | string;
  /** Border stroke width in pixels (default `0.75`). */
  borderWidth?: number;
  /** Explicit `[min, max]` domain for Choropleth color scale & colorbar. */
  colorDomain?: [number, number];
}

export type ChartOrientation = 'vertical' | 'horizontal';

export type ChartRenderer = 'canvas' | 'webgpu' | 'webgl' | 'auto';

export type ChartBackend = 'WebGPU' | 'Canvas2D';

export type AxisType = 'linear' | 'category' | 'time' | 'cartesian' | 'auto';

export type LegendPosition = 'top' | 'bottom' | 'left' | 'right' | 'custom' | 'none';

export interface StructuredDataPoint {
  x: number | string | Date;
  y: number;
  yLabel?: string;
  z?: number;
  /** Destination longitude (`GeoFlow` routes). */
  toX?: number;
  /** Destination latitude (`GeoFlow` routes). */
  toY?: number;
  isTotal?: boolean;
  label?: string;
  color?: Color | string;
  borderColor?: Color | string;
}

export type DataPoint = number | StructuredDataPoint;

export interface ChartDataset {
  id: string;
  label: string;
  data: DataPoint[];
  type?: ChartType;
  color?: Color | string;
  borderColor?: Color | string;
  strokeWidth?: number;
  opacity?: number;
  visible?: boolean;
  curved?: boolean;
  showPoints?: boolean;
  pointRadius?: number;
  yAxisIndex?: number;
  stackId?: string;
  borderRadius?: number;
  barWidth?: number;
}

export interface Margin {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface ChartDimensions {
  width: number;
  height: number;
  margin: Margin;
}

export interface AxisConfig {
  title?: string;
  type?: AxisType;
  domain?: [number, number];
  categories?: string[];
  autoDomain?: boolean;
  tickCount?: number;
  tickInterval?: number;
  padTicks?: boolean;
  showGridlines?: boolean;
  showAxisLine?: boolean;
  showTicks?: boolean;
  gridColor?: Color | string;
  axisColor?: Color | string;
  textColor?: Color | string;
  fontSize?: number;
  tickLength?: number;
  tickPadding?: number;
}

export interface LegendConfig {
  show?: boolean;
  position?: LegendPosition;
  orientation?: 'horizontal' | 'vertical';
  overlay?: boolean;
  fontSize?: number;
  itemGap?: number;
  textColor?: Color | string;
}

export interface TooltipConfig {
  enabled?: boolean;
  showCrosshair?: boolean;
  backgroundColor?: Color | string;
  textColor?: Color | string;
  borderColor?: Color | string;
  borderRadius?: number;
  padding?: number;
  fontSize?: number;
}

export interface ChartOptions {
  x?: number;
  y?: number;
  title?: string;
  subtitle?: string;
  type?: ChartType;
  orientation?: ChartOrientation;
  stacked?: boolean;
  showValues?: boolean;
  preserveDataOrder?: boolean;
  dimensions?: Partial<ChartDimensions>;
  xAxis?: AxisConfig;
  yAxis?: AxisConfig;
  yAxisRight?: AxisConfig;
  datasets?: ChartDataset[];
  legend?: LegendConfig;
  tooltip?: TooltipConfig;
  backgroundColor?: Color | string | null;
  backgroundGradient?: ColorGradient | null;
  borderRadius?: number;
  animated?: boolean;
  animationDuration?: number;
  maxRenderPoints?: number;
  binCount?: number;
  /** Optional color stops for continuous color scales (e.g. heatmap / choropleth gradients). */
  colorScale?: (Color | string)[];
  geo?: GeoConfig;
}

export interface ChartCreateOptions extends ChartOptions {
  /** Rendering backend: `'canvas'` (Canvas 2D), `'webgpu'`, `'webgl'` (loaded on demand), or `'auto'` (default `'canvas'`). */
  renderer?: ChartRenderer;
  /** Render loop mode (`'on-demand'` by default). */
  renderLoopMode?: 'on-demand' | 'continuous';
  /** Automatically attach pointermove/click/pointerleave listeners on the canvas (default `true`). */
  interactive?: boolean;
  /** Invoked when hovering a datum, or `null` when pointer leaves the canvas. */
  onHover?: (event: ChartHoverEvent | null) => void;
  /** Invoked when clicking a datum (e.g., exploding/collapsing pie/donut slices). */
  onClick?: (event: ChartHoverEvent | null) => void;
}

export interface ChartHoverEvent {
  dataset_id: string;
  dataset_index: number;
  point_index: number;
  x_value: number;
  y_value: number;
  label?: string | null;
  screen_x: number;
  screen_y: number;
  hovered: boolean;
}

/**
 * Structural contract matching `SplashCanvas`'s animation-frame event registry API.
 */
export interface IAnimationFrameHost {
  register_animation_frame(
    callback: (timestamp: number, delta: number, frameIndex: number) => void
  ): number;
  register_post_animation_frame?(
    callback: (timestamp: number, delta: number, frameIndex: number) => void
  ): number;
  request_animation_frame(
    callback: (timestamp: number, delta: number, frameIndex: number) => void
  ): number;
  unregister_animation_frame(id: number): boolean;
  clear_animation_frames?(): void;
}

/**
 * Structural contract matching the Rust `SplashChart` WASM handle in `@splash2d/web`.
 */
export interface ISplashChartWasm {
  set_datasets(datasets: unknown, animate: boolean): void;
  set_series_typed(id: string, xs: Float64Array, ys: Float64Array, animate: boolean): boolean;
  append_point(id: string, x: number, y: number, maxPoints?: number): boolean;
  set_dimensions(width: number, height: number): void;
  set_chart_type(chartType: string): void;
  push_point?(id: string, x: number, y: number, maxPoints?: number): boolean;
  set_x_domain?(min: number, max: number): void;
  clear_x_domain?(): void;
  set_stacked(stacked: boolean): void;
  set_show_values?(showValues: boolean): void;
  set_border_radius?(borderRadius: number): void;
  set_orientation(orientation: string): void;
  set_geo_config?(geo: unknown): void;
  toggle_dataset(id: string): boolean | null;
  render(animate: boolean): void;
  pointer_move(x: number, y: number, customTooltip?: string): ChartHoverEvent | null;
  pointer_click?(x: number, y: number): ChartHoverEvent | null;
  clear_overlay(): void;
  destroy(): void;
}
