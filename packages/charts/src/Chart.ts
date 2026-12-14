import { Color, type ColorGradient } from './color';
import initSplash, {
  loadWebGlRuntime,
  SplashCanvas,
  SplashChart as SplashChartWasm,
} from '@splash2d/web';
import { resolveGeoTopology } from './geo/loader';
import type {
  AxisConfig,
  ChartBackend,
  ChartCreateOptions,
  ChartDataset,
  ChartHoverEvent,
  ChartOptions,
  ChartOrientation,
  ChartType,
  DataPoint,
  GeoConfig,
  ISplashChartWasm,
  LegendConfig,
  StructuredDataPoint,
  TooltipConfig,
} from './types';

function isGeoChartType(type: ChartType | undefined): boolean {
  return type === 'choropleth' || type === 'geoscatter' || type === 'geoflow';
}

export const DEFAULT_PALETTE: readonly string[] = [
  '#38bdf8',
  '#818cf8',
  '#34d399',
  '#fbbf24',
  '#f472b6',
  '#fb923c',
  '#a78bfa',
  '#2dd4bf',
  '#f87171',
  '#60a5fa',
];

function normalizePoint(raw: DataPoint, index: number): StructuredDataPoint {
  if (typeof raw === 'number') {
    return { x: index, y: raw };
  }
  return raw;
}

function toRgbaArray(
  color: Color | string | undefined,
  fallback: Color | string
): [number, number, number, number] {
  const c = Color.parse(color ?? fallback);
  return [c.r / 255, c.g / 255, c.b / 255, c.a];
}

function parseTimeSeconds(raw: string): number | null {
  const s = raw.trim();
  const two = /^(-)?(\d{1,2}):(\d{2})$/.exec(s);
  if (two) {
    const sign = two[1] ? -1 : 1;
    return sign * (parseInt(two[2], 10) * 60 + parseInt(two[3], 10));
  }
  const three = /^(-)?(\d{1,2}):(\d{2}):(\d{2})$/.exec(s);
  if (three) {
    const sign = three[1] ? -1 : 1;
    return sign * (parseInt(three[2], 10) * 3600 + parseInt(three[3], 10) * 60 + parseInt(three[4], 10));
  }
  if (/^\d{4}-\d{2}-\d{2}/.test(s)) {
    const ms = Date.parse(s);
    if (!Number.isNaN(ms)) return ms;
  }
  return null;
}

/**
 * Converts JS `ChartDataset[]` into columnar `splash2d-charts` payloads once at the
 * WASM boundary, eliminating per-point JS object traversal during render/animation loops.
 */
export function serializeDatasetsForSplash(datasets: readonly ChartDataset[]) {
  return datasets.map((ds, dsIdx) => {
    const n = ds.data?.length ?? 0;
    const x: number[] = new Array(n);
    const y: number[] = new Array(n);
    const z: number[] = new Array(n).fill(0);
    const x2: number[] = new Array(n).fill(0);
    const y2: number[] = new Array(n).fill(0);
    const x_labels: string[] = new Array(n).fill('');
    const y_labels: string[] = new Array(n).fill('');
    const point_labels: string[] = new Array(n).fill('');
    const point_colors: ([number, number, number, number] | null)[] = new Array(n).fill(null);
    const is_total: boolean[] = new Array(n).fill(false);
    let hasZ = false;
    let hasDest = false;
    let hasXLabels = false;
    let hasYLabels = false;
    let hasPointLabels = false;
    let hasPointColors = false;
    let hasIsTotal = false;

    for (let i = 0; i < n; i++) {
      const pt = normalizePoint(ds.data[i], i);
      if (typeof pt.x === 'number') {
        x[i] = Number.isFinite(pt.x) ? pt.x : i;
        x_labels[i] = String(pt.x);
      } else if (pt.x instanceof Date) {
        x[i] = pt.x.getTime();
        x_labels[i] = pt.x.toISOString();
      } else {
        const str = String(pt.x ?? '');
        x_labels[i] = str;
        const num = Number(str);
        if (!Number.isNaN(num) && str.trim() !== '') {
          x[i] = num;
        } else {
          const parsedTime = parseTimeSeconds(str);
          if (parsedTime !== null) {
            x[i] = parsedTime;
          } else {
            x[i] = i;
            hasXLabels = true;
          }
        }
      }
      y[i] = Number.isFinite(pt.y) ? pt.y : 0;
      if (pt.z !== undefined && Number.isFinite(pt.z)) {
        z[i] = pt.z;
        hasZ = true;
      }
      if (pt.toX !== undefined && pt.toY !== undefined && Number.isFinite(pt.toX) && Number.isFinite(pt.toY)) {
        x2[i] = pt.toX;
        y2[i] = pt.toY;
        hasDest = true;
      }
      if (pt.yLabel !== undefined) {
        y_labels[i] = String(pt.yLabel);
        hasYLabels = true;
      }
      if (pt.label !== undefined) {
        point_labels[i] = String(pt.label);
        hasPointLabels = true;
      }
      if (pt.color !== undefined) {
        point_colors[i] = toRgbaArray(pt.color, DEFAULT_PALETTE[i % DEFAULT_PALETTE.length]);
        hasPointColors = true;
      }
      if (pt.isTotal) {
        is_total[i] = true;
        hasIsTotal = true;
      }
    }

    const fallbackHex = DEFAULT_PALETTE[dsIdx % DEFAULT_PALETTE.length];
    return {
      id: ds.id,
      label: ds.label,
      x,
      y,
      z: hasZ ? z : [],
      x2: hasDest ? x2 : [],
      y2: hasDest ? y2 : [],
      x_labels: hasXLabels ? x_labels : [],
      y_labels: hasYLabels ? y_labels : [],
      point_labels: hasPointLabels ? point_labels : [],
      point_colors: hasPointColors ? point_colors : [],
      is_total: hasIsTotal ? is_total : [],
      chart_type: ds.type ?? null,
      color: toRgbaArray(ds.color, fallbackHex),
      border_color: ds.borderColor ? toRgbaArray(ds.borderColor, fallbackHex) : null,
      stroke_width: ds.strokeWidth ?? 2.5,
      opacity: ds.opacity ?? 1.0,
      visible: ds.visible !== false,
      curved: ds.curved ?? false,
      show_points: ds.showPoints ?? true,
      point_radius: ds.pointRadius ?? null,
      y_axis_index: ds.yAxisIndex ?? 0,
      stack_id: ds.stackId ?? null,
      material: null,
      border_radius: ds.borderRadius ?? null,
      bar_width: ds.barWidth ?? null,
    };
  });
}

function serializeSpreadMode(mode: 'pad' | 'repeat' | 'reflect'): 'Pad' | 'Repeat' | 'Reflect' {
  switch (mode) {
    case 'repeat':
      return 'Repeat';
    case 'reflect':
      return 'Reflect';
    default:
      return 'Pad';
  }
}

function serializeInterpolation(
  interp: 'srgb' | 'linear-rgb' | 'hsl'
): 'Srgb' | 'LinearRgb' | 'Hsl' {
  switch (interp) {
    case 'linear-rgb':
      return 'LinearRgb';
    case 'hsl':
      return 'Hsl';
    default:
      return 'Srgb';
  }
}

function serializeColorForSplash(c: Color) {
  return { r: c.r, g: c.g, b: c.b, a: c.a255 };
}

/**
 * Serializes a `ColorGradient` into Rust `splash_common::color::ColorGradient` serde format.
 */
export function serializeGradientForSplash(grad: ColorGradient) {
  switch (grad.kind) {
    case 'linear':
      return {
        Linear: {
          start: grad.start,
          end: grad.end,
          stops: grad.stops.map((s) => ({
            offset: s.offset,
            color: serializeColorForSplash(s.color),
          })),
          spread: serializeSpreadMode(grad.spread),
          interpolation: serializeInterpolation(grad.interpolation),
        },
      };
    case 'radial':
      return {
        Radial: {
          center: grad.center,
          radius: grad.radius,
          focal_point: grad.focalPoint,
          stops: grad.stops.map((s) => ({
            offset: s.offset,
            color: serializeColorForSplash(s.color),
          })),
          spread: serializeSpreadMode(grad.spread),
          interpolation: serializeInterpolation(grad.interpolation),
        },
      };
    case 'lattice':
      return {
        Lattice: {
          cols: grad.cols,
          rows: grad.rows,
          x_stops: grad.xStops,
          y_stops: grad.yStops,
          stops: grad.stops.map((s) => ({
            u: s.u,
            v: s.v,
            color: serializeColorForSplash(s.color),
          })),
          spread: serializeSpreadMode(grad.spread),
          interpolation: serializeInterpolation(grad.interpolation),
          lattice_interpolation:
            grad.latticeInterpolation === 'bilinear' ? 'Bilinear' : 'Smooth',
        },
      };
  }
}

function serializeOptionalColor(color: Color | string | undefined): string | null {
  if (color === undefined) return null;
  return typeof color === 'string' ? color : color.toString();
}

function serializeAxisConfigForSplash(axis: AxisConfig | undefined) {
  if (!axis) return undefined;
  return {
    title: axis.title ?? null,
    axis_type: axis.type ?? 'auto',
    domain: axis.domain ?? null,
    categories: axis.categories ?? null,
    auto_domain: axis.autoDomain !== false,
    tick_count: axis.tickCount ?? null,
    tick_interval: axis.tickInterval ?? null,
    pad_ticks: Boolean(axis.padTicks),
    show_gridlines: Boolean(axis.showGridlines),
    show_axis_line: axis.showAxisLine !== false,
    show_ticks: axis.showTicks !== false,
    grid_color: serializeOptionalColor(axis.gridColor),
    axis_color: serializeOptionalColor(axis.axisColor),
    text_color: serializeOptionalColor(axis.textColor),
    font_size: axis.fontSize ?? 11,
    tick_length: axis.tickLength ?? 4,
    tick_padding: axis.tickPadding ?? 6,
  };
}

function serializeLegendConfigForSplash(legend: LegendConfig | undefined) {
  if (!legend) return undefined;
  return {
    show: legend.show !== false,
    position: legend.position ?? 'bottom',
    orientation: legend.orientation ?? 'horizontal',
    overlay: Boolean(legend.overlay),
    font_size: legend.fontSize ?? 12,
    item_gap: legend.itemGap ?? 16,
    text_color: serializeOptionalColor(legend.textColor),
  };
}

function serializeTooltipConfigForSplash(tooltip: TooltipConfig | undefined) {
  if (!tooltip) return undefined;
  return {
    enabled: tooltip.enabled !== false,
    show_crosshair: tooltip.showCrosshair !== false,
    background_color: serializeOptionalColor(tooltip.backgroundColor),
    text_color: serializeOptionalColor(tooltip.textColor),
    border_color: serializeOptionalColor(tooltip.borderColor),
    border_radius: tooltip.borderRadius ?? 6,
    padding: tooltip.padding ?? 8,
    font_size: tooltip.fontSize ?? 12,
  };
}

export function serializeGeoConfigForSplash(
  geo: GeoConfig | undefined,
  resolvedTopologyJson?: string
) {
  if (!geo && !resolvedTopologyJson) return undefined;
  const inlineJson =
    resolvedTopologyJson ??
    (geo?.geojson !== undefined
      ? typeof geo.geojson === 'string'
        ? geo.geojson
        : JSON.stringify(geo.geojson)
      : geo?.topojson !== undefined
        ? typeof geo.topojson === 'string'
          ? geo.topojson
          : JSON.stringify(geo.topojson)
        : null);

  return {
    map: geo?.map ?? 'world',
    topology_json: inlineJson,
    topo_object: geo?.topoObject ?? null,
    projection: geo?.projection ?? null,
    show_graticule: Boolean(geo?.showGraticule),
    land_color: serializeOptionalColor(geo?.landColor),
    border_color: serializeOptionalColor(geo?.borderColor),
    border_width: geo?.borderWidth ?? 0.75,
    color_domain: geo?.colorDomain ?? null,
  };
}

/**
 * Converts JS `ChartOptions` into the Rust `splash2d-charts` `ChartOptions` shape.
 */
export function serializeChartOptionsForSplash(
  options: ChartOptions = {},
  resolvedGeoTopologyJson?: string
) {
  const result: Record<string, unknown> = {
    x: options.x ?? 0,
    y: options.y ?? 0,
    title: options.title ?? null,
    subtitle: options.subtitle ?? null,
    chart_type: options.type ?? 'line',
    orientation: options.orientation ?? 'vertical',
    stacked: Boolean(options.stacked),
    show_values: Boolean(options.showValues),
    preserve_data_order: Boolean(options.preserveDataOrder),
    dimensions: {
      width: options.dimensions?.width ?? 600,
      height: options.dimensions?.height ?? 380,
      margin: {
        top: options.dimensions?.margin?.top ?? 20,
        right: options.dimensions?.margin?.right ?? 20,
        bottom: options.dimensions?.margin?.bottom ?? 24,
        left: options.dimensions?.margin?.left ?? 24,
      },
    },
    background_color:
      typeof options.backgroundColor === 'string'
        ? options.backgroundColor
        : options.backgroundColor?.toString() ?? null,
    background_gradient: options.backgroundGradient
      ? serializeGradientForSplash(options.backgroundGradient)
      : null,
    border_radius: Math.max(0, options.borderRadius ?? 0),
    animated: options.animated !== false,
    animation_duration_ms: options.animationDuration ?? 650,
    max_render_points: options.maxRenderPoints ?? 2000,
    bin_count: options.binCount ?? null,
    color_scale:
      options.colorScale && options.colorScale.length > 0
        ? options.colorScale.map((c) => (typeof c === 'string' ? c : c.toString()))
        : null,
  };

  if (options.xAxis) result['x_axis'] = serializeAxisConfigForSplash(options.xAxis);
  if (options.yAxis) result['y_axis'] = serializeAxisConfigForSplash(options.yAxis);
  if (options.yAxisRight) result['y_axis_right'] = serializeAxisConfigForSplash(options.yAxisRight);
  if (options.legend) result['legend'] = serializeLegendConfigForSplash(options.legend);
  if (options.tooltip) result['tooltip'] = serializeTooltipConfigForSplash(options.tooltip);
  if (options.geo || resolvedGeoTopologyJson) {
    result['geo'] = serializeGeoConfigForSplash(options.geo, resolvedGeoTopologyJson);
  }

  return result;
}

let autoCanvasCounter = 0;

interface OwnedChartResources {
  canvas: SplashCanvas;
  htmlCanvas: HTMLCanvasElement;
  wasmHandle: SplashChartWasm;
  backend: ChartBackend;
  width: number;
  height: number;
  cleanupListeners?: () => void;
}

/**
 * High-level TypeScript facade over the Rust `SplashChart` WASM engine (`crates/plugins/charts`).
 * All scales, layout, LTTB downsampling, rendering, hit-testing, and native one-shot
 * transitions execute inside Rust across Canvas 2D, WebGPU, and native targets.
 */
export class Chart {
  private readonly wasm: ISplashChartWasm;
  private readonly owned?: OwnedChartResources;
  private destroyed = false;

  public readonly backend: ChartBackend;

  constructor(wasmChart: ISplashChartWasm, owned?: OwnedChartResources) {
    this.wasm = wasmChart;
    this.owned = owned;
    this.backend = owned?.backend ?? 'Canvas2D';
  }

  /**
   * Creates and mounts a Splash Chart directly on a `<canvas>` element or element ID.
   * Handles WASM initialization, `SplashCanvas` creation (Canvas 2D or WebGPU),
   * render loop startup, and optional pointer interactivity internally.
   */
  public static async create(
    target: string | HTMLCanvasElement,
    options: ChartCreateOptions = {}
  ): Promise<Chart> {
    let htmlCanvas: HTMLCanvasElement | null;
    if (typeof target === 'string') {
      htmlCanvas =
        typeof document !== 'undefined'
          ? (document.getElementById(target) as HTMLCanvasElement | null)
          : null;
      if (!htmlCanvas) {
        throw new Error(`[@splash2d/charts] Canvas element with id "${target}" not found.`);
      }
    } else {
      htmlCanvas = target;
      if (!htmlCanvas.id) {
        htmlCanvas.id = `splash-chart-canvas-${++autoCanvasCounter}`;
      }
    }

    const width = Math.max(
      1,
      Math.floor(options.dimensions?.width ?? (htmlCanvas.width || htmlCanvas.clientWidth || 600))
    );
    const height = Math.max(
      1,
      Math.floor(options.dimensions?.height ?? (htmlCanvas.height || htmlCanvas.clientHeight || 380))
    );
    htmlCanvas.width = width;
    htmlCanvas.height = height;

    const nav =
      typeof navigator !== 'undefined'
        ? (navigator as Navigator & { gpu?: unknown })
        : undefined;
    const supportsWebGpu = Boolean(nav && 'gpu' in nav && nav.gpu);
    const renderer = options.renderer ?? 'canvas';

    let splashCanvas: SplashCanvas;
    let wantGpu: boolean;
    if (renderer === 'webgl') {
      wantGpu = true;
      const gl = await loadWebGlRuntime();
      splashCanvas = await gl.SplashCanvas.create(htmlCanvas.id, true);
      Object.defineProperty(splashCanvas, Symbol.for('@splash2d/web.runtime'), {
        value: gl,
        enumerable: false,
        configurable: true,
      });
    } else {
      wantGpu =
        renderer === 'webgpu' ? supportsWebGpu : renderer === 'auto' ? supportsWebGpu : false;
      await initSplash();
      splashCanvas = await SplashCanvas.create(htmlCanvas.id, wantGpu);
    }

    const actualGpu =
      typeof (splashCanvas as unknown as { is_gpu?: () => boolean }).is_gpu === 'function'
        ? (splashCanvas as unknown as { is_gpu: () => boolean }).is_gpu()
        : wantGpu;
    const backend: ChartBackend = actualGpu ? 'WebGPU' : 'Canvas2D';

    if (options.backgroundColor) {
      const bg =
        typeof options.backgroundColor === 'string'
          ? options.backgroundColor
          : options.backgroundColor.toString();
      splashCanvas.setBackgroundColor(bg);
    }

    splashCanvas.set_render_loop_mode(options.renderLoopMode ?? 'on-demand');
    splashCanvas.start_render_loop();

    const resolvedGeoTopologyJson = isGeoChartType(options.type)
      ? await resolveGeoTopology(options.geo)
      : undefined;

    const serializedOptions = serializeChartOptionsForSplash(
      {
        ...options,
        dimensions: {
          ...options.dimensions,
          width,
          height,
        },
      },
      resolvedGeoTopologyJson
    );
    const wasmHandle = new SplashChartWasm(splashCanvas, serializedOptions);

    const owned: OwnedChartResources = {
      canvas: splashCanvas,
      htmlCanvas,
      wasmHandle,
      backend,
      width,
      height,
    };

    const chart = new Chart(wasmHandle, owned);

    if (options.interactive !== false) {
      const toCanvasCoords = (event: MouseEvent): [number, number] | null => {
        const rect = htmlCanvas.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) return null;
        return [
          ((event.clientX - rect.left) / rect.width) * owned.width,
          ((event.clientY - rect.top) / rect.height) * owned.height,
        ];
      };

      const onPointerMove = (event: PointerEvent): void => {
        const coords = toCanvasCoords(event);
        if (!coords) return;
        const hover = chart.pointerMove(coords[0], coords[1]);
        if (hover) {
          options.onHover?.(hover);
        }
      };

      const onClick = (event: MouseEvent): void => {
        const coords = toCanvasCoords(event);
        if (!coords) return;
        const clicked = chart.pointerClick(coords[0], coords[1]);
        options.onClick?.(clicked);
      };

      const onPointerLeave = (): void => {
        chart.clearOverlay();
        options.onHover?.(null);
      };

      htmlCanvas.addEventListener('pointermove', onPointerMove);
      htmlCanvas.addEventListener('click', onClick);
      htmlCanvas.addEventListener('pointerleave', onPointerLeave);
      owned.cleanupListeners = () => {
        htmlCanvas.removeEventListener('pointermove', onPointerMove);
        htmlCanvas.removeEventListener('click', onClick);
        htmlCanvas.removeEventListener('pointerleave', onPointerLeave);
      };
    }

    if (options.datasets) {
      chart.setDatasets(options.datasets, options.animated !== false);
    }

    return chart;
  }

  /**
   * Resizes the underlying canvas and chart layout together.
   */
  public resize(width: number, height: number): void {
    if (this.destroyed) return;
    const w = Math.max(1, Math.floor(width));
    const h = Math.max(1, Math.floor(height));
    if (this.owned) {
      this.owned.width = w;
      this.owned.height = h;
      this.owned.htmlCanvas.width = w;
      this.owned.htmlCanvas.height = h;
      this.owned.canvas.resize(w, h);
    }
    this.wasm.set_dimensions(w, h);
  }

  public setBackgroundColor(color: Color | string): void {
    if (this.destroyed || !this.owned) return;
    const hex = typeof color === 'string' ? color : color.toString();
    this.owned.canvas.setBackgroundColor(hex);
  }

  public setDatasets(datasets: readonly ChartDataset[], animate = true): void {
    if (this.destroyed) return;
    this.wasm.set_datasets(serializeDatasetsForSplash(datasets), animate);
  }

  /**
   * Columnar typed-array fast path for high-density datasets (1k-100k+ points).
   */
  public setSeriesTyped(
    id: string,
    xs: Float64Array,
    ys: Float64Array,
    animate = false
  ): boolean {
    if (this.destroyed) return false;
    return this.wasm.set_series_typed(id, xs, ys, animate);
  }

  /**
   * Incremental streaming update keeping Canvas 2D `StaticLayerCache` warm on static chrome.
   */
  public appendPoint(id: string, x: number, y: number, maxPoints?: number): boolean {
    if (this.destroyed) return false;
    return this.wasm.append_point(id, x, y, maxPoints);
  }

  /**
   * Appends a single numeric point without rendering immediately.
   * Pair with `setXDomain(min, max)` or `render(false)` for atomic multi-series streaming frames.
   */
  public pushPoint(id: string, x: number, y: number, maxPoints?: number): boolean {
    if (this.destroyed) return false;
    if (this.wasm.push_point) {
      return this.wasm.push_point(id, x, y, maxPoints);
    }
    return this.wasm.append_point(id, x, y, maxPoints);
  }

  /**
   * Updates the visible X-axis domain `[min, max]` and re-renders without entry animation.
   * Enables continuous 60fps right-to-left sliding-window scrolling across ticks, gridlines, and series.
   */
  public setXDomain(min: number, max: number): void {
    if (this.destroyed) return;
    if (!Number.isFinite(min) || !Number.isFinite(max) || max <= min) return;
    this.wasm.set_x_domain?.(min, max);
  }

  /**
   * Clears any explicit X-axis domain override and returns to automatic bounds.
   */
  public clearXDomain(): void {
    if (this.destroyed) return;
    this.wasm.clear_x_domain?.();
  }

  public setDimensions(width: number, height: number): void {
    if (this.destroyed) return;
    this.wasm.set_dimensions(width, height);
  }

  public setChartType(type: ChartType): void {
    if (this.destroyed) return;
    this.wasm.set_chart_type(type);
  }

  public setStacked(stacked: boolean): void {
    if (this.destroyed) return;
    this.wasm.set_stacked(stacked);
  }

  public setShowValues(showValues: boolean): void {
    if (this.destroyed) return;
    this.wasm.set_show_values?.(showValues);
  }

  public setBorderRadius(borderRadius: number): void {
    if (this.destroyed) return;
    this.wasm.set_border_radius?.(Math.max(0, borderRadius));
  }

  public setOrientation(orientation: ChartOrientation): void {
    if (this.destroyed) return;
    this.wasm.set_orientation(orientation);
  }

  /**
   * Lazily resolves the requested map topology (preset chunk, CDN URL, or inline GeoJSON/TopoJSON)
   * and updates the geographical chart configuration in WASM.
   */
  public async setGeoConfig(geo: GeoConfig): Promise<void> {
    if (this.destroyed) return;
    const topologyJson = await resolveGeoTopology(geo);
    if (this.destroyed) return;
    this.wasm.set_geo_config?.(serializeGeoConfigForSplash(geo, topologyJson));
  }

  public toggleDataset(id: string): boolean | null {
    if (this.destroyed) return null;
    return this.wasm.toggle_dataset(id);
  }

  public render(animate = true): void {
    if (this.destroyed) return;
    this.wasm.render(animate);
  }

  public pointerMove(x: number, y: number, customTooltip?: string): ChartHoverEvent | null {
    if (this.destroyed) return null;
    return this.wasm.pointer_move(x, y, customTooltip);
  }

  public pointerClick(x: number, y: number): ChartHoverEvent | null {
    if (this.destroyed) return null;
    return this.wasm.pointer_click?.(x, y) ?? null;
  }

  public clearOverlay(): void {
    if (this.destroyed) return;
    this.wasm.clear_overlay();
  }

  public destroy(): void {
    if (this.destroyed) return;
    this.destroyed = true;
    this.owned?.cleanupListeners?.();
    try {
      this.wasm.destroy();
    } catch {
      // Ignore WASM teardown errors
    }
    if (this.owned) {
      try {
        this.owned.wasmHandle.free();
      } catch {
        // Ignore already-freed handle
      }
      try {
        this.owned.canvas.stop_render_loop();
        this.owned.canvas.destroy();
      } catch {
        // Ignore canvas teardown errors
      }
    }
  }
}

export { Chart as SplashChart };
