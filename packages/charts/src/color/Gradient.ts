/**
 * Multi-stop gradient system (Linear, Radial, and 2D Lattice) with color-stop
 * management across 1D axes and 2D normalized areas `[0, 1] x [0, 1]`.
 *
 * Designed for 1:1 parity with Rust `splash_common::color::gradient`.
 */

import { Color, type ColorInput } from './Color';

export type SpreadMode = 'pad' | 'repeat' | 'reflect';

export type GradientInterpolation = 'srgb' | 'linear-rgb' | 'hsl';

export type LatticeInterpolation = 'bilinear' | 'smooth';

export type Vec2 = [number, number];

export interface ColorStop {
  readonly offset: number;
  readonly color: Color;
}

export interface LatticeStop {
  readonly u: number;
  readonly v: number;
  readonly color: Color;
}

export interface ColorStopInput {
  offset: number;
  color: ColorInput;
}

export interface LatticeStopInput {
  u: number;
  v: number;
  color: ColorInput;
}

export type ColorGradient = LinearGradient | RadialGradient | LatticeGradient;

function clampUnit(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(1, value));
}

function smoothstep(t: number): number {
  const c = clampUnit(t);
  return c * c * (3 - 2 * c);
}

/**
 * Maps an arbitrary coordinate `t` into `[0, 1]` according to `SpreadMode`.
 */
export function applySpread(t: number, spread: SpreadMode = 'pad'): number {
  if (!Number.isFinite(t)) return 0;
  switch (spread) {
    case 'pad':
      return clampUnit(t);
    case 'repeat':
      return ((t % 1) + 1) % 1;
    case 'reflect': {
      const m = ((t % 2) + 2) % 2;
      return m > 1 ? 2 - m : m;
    }
  }
}

/**
 * Interpolates two colors by `alpha` (`[0, 1]`) in the chosen color space.
 */
export function mixGradientColors(
  c0: Color,
  c1: Color,
  alpha: number,
  interpolation: GradientInterpolation = 'srgb'
): Color {
  const a = clampUnit(alpha);
  switch (interpolation) {
    case 'srgb':
      return c0.mix(c1, a);
    case 'linear-rgb': {
      const toLin = (c: number) => Math.pow(c, 2.2);
      const toGam = (c: number) => Math.pow(Math.max(0, c), 1 / 2.2);
      const r = toGam(toLin(c0.rf) + (toLin(c1.rf) - toLin(c0.rf)) * a);
      const g = toGam(toLin(c0.gf) + (toLin(c1.gf) - toLin(c0.gf)) * a);
      const b = toGam(toLin(c0.bf) + (toLin(c1.bf) - toLin(c0.bf)) * a);
      const alphaOut = c0.a + (c1.a - c0.a) * a;
      return Color.fromFloat(r, g, b, alphaOut);
    }
    case 'hsl': {
      const h0 = c0.toHslObject();
      const h1 = c1.toHslObject();
      let diff = ((h1.h - h0.h) % 360 + 360) % 360;
      if (diff > 180) diff -= 360;
      const h = (((h0.h + diff * a) % 360) + 360) % 360;
      const s = h0.s + (h1.s - h0.s) * a;
      const l = h0.l + (h1.l - h0.l) * a;
      const alphaOut = c0.a + (c1.a - c0.a) * a;
      return Color.fromHSL(h, s, l, alphaOut);
    }
  }
}

/**
 * Interpolates across a sorted array of 1D color stops.
 */
export function interpolateStops(
  stops: readonly ColorStop[],
  t: number,
  spread: SpreadMode = 'pad',
  interpolation: GradientInterpolation = 'srgb'
): Color {
  if (stops.length === 0) return Color.BLACK;
  if (stops.length === 1) return stops[0].color;

  const tm = applySpread(t, spread);
  if (tm <= stops[0].offset) return stops[0].color;
  if (tm >= stops[stops.length - 1].offset) return stops[stops.length - 1].color;

  for (let i = 0; i < stops.length - 1; i++) {
    const s0 = stops[i];
    const s1 = stops[i + 1];
    if (tm >= s0.offset && tm <= s1.offset) {
      const span = s1.offset - s0.offset;
      const alpha = span <= 1e-6 ? 0 : (tm - s0.offset) / span;
      return mixGradientColors(s0.color, s1.color, alpha, interpolation);
    }
  }
  return stops[stops.length - 1].color;
}

function normalizeStops(inputs: readonly ColorStopInput[]): ColorStop[] {
  return inputs
    .map((s) => ({ offset: s.offset, color: Color.parse(s.color) }))
    .sort((a, b) => a.offset - b.offset);
}

function rasterizeArea(
  width: number,
  height: number,
  sampler: (u: number, v: number) => Color
): Color[] {
  const w = Math.max(1, Math.floor(width));
  const h = Math.max(1, Math.floor(height));
  const out: Color[] = new Array(w * h);
  const denomX = w > 1 ? w - 1 : 1;
  const denomY = h > 1 ? h - 1 : 1;
  let idx = 0;
  for (let row = 0; row < h; row++) {
    const v = h > 1 ? row / denomY : 0.5;
    for (let col = 0; col < w; col++) {
      const u = w > 1 ? col / denomX : 0.5;
      out[idx++] = sampler(u, v);
    }
  }
  return out;
}

function colorsToRgbaBytes(colors: readonly Color[]): Uint8Array {
  const bytes = new Uint8Array(colors.length * 4);
  for (let i = 0; i < colors.length; i++) {
    const c = colors[i];
    const base = i * 4;
    bytes[base] = c.r;
    bytes[base + 1] = c.g;
    bytes[base + 2] = c.b;
    bytes[base + 3] = c.a255;
  }
  return bytes;
}

function locateAxisSegment(stops: readonly number[], coord: number): [number, number, number] {
  const last = stops.length - 1;
  if (coord <= stops[0]) return [0, 0, 0];
  if (coord >= stops[last]) return [last, last, 0];
  for (let i = 0; i < last; i++) {
    const a = stops[i];
    const b = stops[i + 1];
    if (coord >= a && coord <= b) {
      const span = b - a;
      const t = span <= 1e-6 ? 0 : (coord - a) / span;
      return [i, i + 1, t];
    }
  }
  return [last, last, 0];
}

// ---------------------------------------------------------------------------
// LinearGradient
// ---------------------------------------------------------------------------

export class LinearGradient {
  public readonly kind = 'linear' as const;
  public readonly start: Vec2;
  public readonly end: Vec2;
  public readonly stops: readonly ColorStop[];
  public readonly spread: SpreadMode;
  public readonly interpolation: GradientInterpolation;

  constructor(
    start: Vec2 = [0, 0],
    end: Vec2 = [1, 0],
    stops: readonly ColorStopInput[] = [],
    spread: SpreadMode = 'pad',
    interpolation: GradientInterpolation = 'srgb'
  ) {
    this.start = [start[0], start[1]];
    this.end = [end[0], end[1]];
    this.stops = normalizeStops(stops);
    this.spread = spread;
    this.interpolation = interpolation;
  }

  /**
   * Creates a linear gradient spanning `[0, 1] x [0, 1]` at `angleDeg`
   * (`0°` = left-to-right, `90°` = top-to-bottom, `45°` = top-left to bottom-right).
   */
  public static fromAngle(
    angleDeg: number,
    stops: readonly ColorStopInput[] = [],
    spread: SpreadMode = 'pad',
    interpolation: GradientInterpolation = 'srgb'
  ): LinearGradient {
    const rad = (angleDeg * Math.PI) / 180;
    const dx = Math.cos(rad) * 0.5;
    const dy = Math.sin(rad) * 0.5;
    return new LinearGradient(
      [0.5 - dx, 0.5 - dy],
      [0.5 + dx, 0.5 + dy],
      stops,
      spread,
      interpolation
    );
  }

  public addStop(offset: number, color: ColorInput): LinearGradient {
    return new LinearGradient(
      this.start,
      this.end,
      [...this.stops, { offset, color: Color.parse(color) }],
      this.spread,
      this.interpolation
    );
  }

  public withStops(stops: readonly ColorStopInput[]): LinearGradient {
    return new LinearGradient(this.start, this.end, stops, this.spread, this.interpolation);
  }

  public setStop(index: number, offset: number, color: ColorInput): LinearGradient {
    if (index < 0 || index >= this.stops.length) return this;
    const next = this.stops.map((s, i) =>
      i === index ? { offset, color: Color.parse(color) } : s
    );
    return new LinearGradient(this.start, this.end, next, this.spread, this.interpolation);
  }

  public removeStop(index: number): LinearGradient {
    if (index < 0 || index >= this.stops.length) return this;
    const next = this.stops.filter((_, i) => i !== index);
    return new LinearGradient(this.start, this.end, next, this.spread, this.interpolation);
  }

  public withSpread(spread: SpreadMode): LinearGradient {
    return new LinearGradient(this.start, this.end, this.stops, spread, this.interpolation);
  }

  public withInterpolation(interpolation: GradientInterpolation): LinearGradient {
    return new LinearGradient(this.start, this.end, this.stops, this.spread, interpolation);
  }

  public sample(t: number): Color {
    return interpolateStops(this.stops, t, this.spread, this.interpolation);
  }

  public sampleAt(x: number, y: number): Color {
    const dx = this.end[0] - this.start[0];
    const dy = this.end[1] - this.start[1];
    const lenSq = dx * dx + dy * dy;
    const t =
      lenSq <= 1e-8 ? 0 : ((x - this.start[0]) * dx + (y - this.start[1]) * dy) / lenSq;
    return this.sample(t);
  }

  public generateLut(size: number): Color[] {
    const count = Math.max(2, Math.floor(size));
    const lut: Color[] = new Array(count);
    for (let i = 0; i < count; i++) {
      lut[i] = this.sample(i / (count - 1));
    }
    return lut;
  }

  public sampleArea(width: number, height: number): Color[] {
    return rasterizeArea(width, height, (u, v) => this.sampleAt(u, v));
  }

  public toRgbaBytes(width: number, height: number): Uint8Array {
    return colorsToRgbaBytes(this.sampleArea(width, height));
  }

  public toJSON() {
    return {
      kind: this.kind,
      start: this.start,
      end: this.end,
      stops: this.stops.map((s) => ({ offset: s.offset, color: s.color.toHex8() })),
      spread: this.spread,
      interpolation: this.interpolation,
    };
  }
}

// ---------------------------------------------------------------------------
// RadialGradient
// ---------------------------------------------------------------------------

export class RadialGradient {
  public readonly kind = 'radial' as const;
  public readonly center: Vec2;
  public readonly radius: number;
  public readonly focalPoint: Vec2 | null;
  public readonly stops: readonly ColorStop[];
  public readonly spread: SpreadMode;
  public readonly interpolation: GradientInterpolation;

  constructor(
    center: Vec2 = [0.5, 0.5],
    radius: number = 0.5,
    stops: readonly ColorStopInput[] = [],
    focalPoint: Vec2 | null = null,
    spread: SpreadMode = 'pad',
    interpolation: GradientInterpolation = 'srgb'
  ) {
    this.center = [center[0], center[1]];
    this.radius = radius;
    this.focalPoint = focalPoint ? [focalPoint[0], focalPoint[1]] : null;
    this.stops = normalizeStops(stops);
    this.spread = spread;
    this.interpolation = interpolation;
  }

  public withFocal(focal: Vec2 | null): RadialGradient {
    return new RadialGradient(
      this.center,
      this.radius,
      this.stops,
      focal,
      this.spread,
      this.interpolation
    );
  }

  public addStop(offset: number, color: ColorInput): RadialGradient {
    return new RadialGradient(
      this.center,
      this.radius,
      [...this.stops, { offset, color: Color.parse(color) }],
      this.focalPoint,
      this.spread,
      this.interpolation
    );
  }

  public withStops(stops: readonly ColorStopInput[]): RadialGradient {
    return new RadialGradient(
      this.center,
      this.radius,
      stops,
      this.focalPoint,
      this.spread,
      this.interpolation
    );
  }

  public setStop(index: number, offset: number, color: ColorInput): RadialGradient {
    if (index < 0 || index >= this.stops.length) return this;
    const next = this.stops.map((s, i) =>
      i === index ? { offset, color: Color.parse(color) } : s
    );
    return new RadialGradient(
      this.center,
      this.radius,
      next,
      this.focalPoint,
      this.spread,
      this.interpolation
    );
  }

  public removeStop(index: number): RadialGradient {
    if (index < 0 || index >= this.stops.length) return this;
    const next = this.stops.filter((_, i) => i !== index);
    return new RadialGradient(
      this.center,
      this.radius,
      next,
      this.focalPoint,
      this.spread,
      this.interpolation
    );
  }

  public withSpread(spread: SpreadMode): RadialGradient {
    return new RadialGradient(
      this.center,
      this.radius,
      this.stops,
      this.focalPoint,
      spread,
      this.interpolation
    );
  }

  public withInterpolation(interpolation: GradientInterpolation): RadialGradient {
    return new RadialGradient(
      this.center,
      this.radius,
      this.stops,
      this.focalPoint,
      this.spread,
      interpolation
    );
  }

  public sample(t: number): Color {
    return interpolateStops(this.stops, t, this.spread, this.interpolation);
  }

  public sampleAt(x: number, y: number): Color {
    if (this.radius <= 1e-8) return this.sample(0);

    let t: number;
    if (this.focalPoint) {
      const [cx, cy] = this.center;
      const [fx, fy] = this.focalPoint;
      const fdx = fx - cx;
      const fdy = fy - cy;
      const fDistSq = fdx * fdx + fdy * fdy;
      if (fDistSq <= 1e-10) {
        t = Math.hypot(x - cx, y - cy) / this.radius;
      } else {
        const maxF = this.radius * 0.999;
        let efx = fx;
        let efy = fy;
        if (fDistSq > maxF * maxF) {
          const scale = maxF / Math.sqrt(fDistSq);
          efx = cx + fdx * scale;
          efy = cy + fdy * scale;
        }
        const px = x - efx;
        const py = y - efy;
        const pLenSq = px * px + py * py;
        if (pLenSq <= 1e-10) {
          t = 0;
        } else {
          const ox = efx - cx;
          const oy = efy - cy;
          const b = ox * px + oy * py;
          const c = ox * ox + oy * oy - this.radius * this.radius;
          const disc = Math.max(0, b * b - pLenSq * c);
          const s = (-b + Math.sqrt(disc)) / pLenSq;
          t = s > 1e-8 ? 1 / s : 1;
        }
      }
    } else {
      t = Math.hypot(x - this.center[0], y - this.center[1]) / this.radius;
    }
    return this.sample(t);
  }

  public generateLut(size: number): Color[] {
    const count = Math.max(2, Math.floor(size));
    const lut: Color[] = new Array(count);
    for (let i = 0; i < count; i++) {
      lut[i] = this.sample(i / (count - 1));
    }
    return lut;
  }

  public sampleArea(width: number, height: number): Color[] {
    return rasterizeArea(width, height, (u, v) => this.sampleAt(u, v));
  }

  public toRgbaBytes(width: number, height: number): Uint8Array {
    return colorsToRgbaBytes(this.sampleArea(width, height));
  }

  public toJSON() {
    return {
      kind: this.kind,
      center: this.center,
      radius: this.radius,
      focalPoint: this.focalPoint,
      stops: this.stops.map((s) => ({ offset: s.offset, color: s.color.toHex8() })),
      spread: this.spread,
      interpolation: this.interpolation,
    };
  }
}

// ---------------------------------------------------------------------------
// LatticeGradient (2D Area Mesh / Lattice Gradient)
// ---------------------------------------------------------------------------

export class LatticeGradient {
  public readonly kind = 'lattice' as const;
  public readonly cols: number;
  public readonly rows: number;
  public readonly xStops: readonly number[];
  public readonly yStops: readonly number[];
  public readonly stops: readonly LatticeStop[];
  public readonly spread: SpreadMode;
  public readonly interpolation: GradientInterpolation;
  public readonly latticeInterpolation: LatticeInterpolation;

  private constructor(
    cols: number,
    rows: number,
    xStops: readonly number[],
    yStops: readonly number[],
    stops: readonly LatticeStop[],
    spread: SpreadMode = 'pad',
    interpolation: GradientInterpolation = 'srgb',
    latticeInterpolation: LatticeInterpolation = 'smooth'
  ) {
    this.cols = cols;
    this.rows = rows;
    this.xStops = [...xStops];
    this.yStops = [...yStops];
    this.stops = [...stops];
    this.spread = spread;
    this.interpolation = interpolation;
    this.latticeInterpolation = latticeInterpolation;
  }

  /**
   * Creates a uniform `cols x rows` lattice gradient across `[0, 1] x [0, 1]`.
   * `colors` is row-major (`row * cols + col`).
   */
  public static fromGrid(
    cols: number,
    rows: number,
    colors: readonly ColorInput[],
    options?: {
      spread?: SpreadMode;
      interpolation?: GradientInterpolation;
      latticeInterpolation?: LatticeInterpolation;
    }
  ): LatticeGradient {
    const c = Math.max(2, Math.floor(cols));
    const r = Math.max(2, Math.floor(rows));
    const xStops = Array.from({ length: c }, (_, i) => i / (c - 1));
    const yStops = Array.from({ length: r }, (_, i) => i / (r - 1));
    return LatticeGradient.fromAxes(xStops, yStops, colors, options);
  }

  /**
   * Creates a structured lattice gradient with explicit non-uniform `xStops` and `yStops`.
   */
  public static fromAxes(
    xStops: readonly number[],
    yStops: readonly number[],
    colors: readonly ColorInput[],
    options?: {
      spread?: SpreadMode;
      interpolation?: GradientInterpolation;
      latticeInterpolation?: LatticeInterpolation;
    }
  ): LatticeGradient {
    const xs = (xStops.length >= 2 ? [...xStops] : [0, 1]).sort((a, b) => a - b);
    const ys = (yStops.length >= 2 ? [...yStops] : [0, 1]).sort((a, b) => a - b);
    const cols = xs.length;
    const rows = ys.length;
    const parsed = colors.map((c) => Color.parse(c));
    const fallback = parsed.length > 0 ? parsed[parsed.length - 1] : Color.BLACK;

    const stops: LatticeStop[] = [];
    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < cols; c++) {
        stops.push({
          u: xs[c],
          v: ys[r],
          color: parsed[r * cols + c] ?? fallback,
        });
      }
    }

    return new LatticeGradient(
      cols,
      rows,
      xs,
      ys,
      stops,
      options?.spread ?? 'pad',
      options?.interpolation ?? 'srgb',
      options?.latticeInterpolation ?? 'smooth'
    );
  }

  /**
   * Creates a freeform 2D area gradient from arbitrary `(u, v, color)` stops.
   */
  public static fromStops(
    stops: readonly LatticeStopInput[],
    options?: {
      spread?: SpreadMode;
      interpolation?: GradientInterpolation;
      latticeInterpolation?: LatticeInterpolation;
    }
  ): LatticeGradient {
    const normalized: LatticeStop[] = stops.map((s) => ({
      u: clampUnit(s.u),
      v: clampUnit(s.v),
      color: Color.parse(s.color),
    }));
    return new LatticeGradient(
      0,
      0,
      [],
      [],
      normalized,
      options?.spread ?? 'pad',
      options?.interpolation ?? 'srgb',
      options?.latticeInterpolation ?? 'smooth'
    );
  }

  public get isStructured(): boolean {
    return (
      this.cols >= 2 &&
      this.rows >= 2 &&
      this.xStops.length === this.cols &&
      this.yStops.length === this.rows &&
      this.stops.length === this.cols * this.rows
    );
  }

  public getNode(col: number, row: number): LatticeStop | undefined {
    if (!this.isStructured || col < 0 || col >= this.cols || row < 0 || row >= this.rows) {
      return undefined;
    }
    return this.stops[row * this.cols + col];
  }

  public setNode(col: number, row: number, color: ColorInput): LatticeGradient {
    if (!this.isStructured || col < 0 || col >= this.cols || row < 0 || row >= this.rows) {
      return this;
    }
    const idx = row * this.cols + col;
    const nextColor = Color.parse(color);
    const nextStops = this.stops.map((s, i) => (i === idx ? { ...s, color: nextColor } : s));
    return new LatticeGradient(
      this.cols,
      this.rows,
      this.xStops,
      this.yStops,
      nextStops,
      this.spread,
      this.interpolation,
      this.latticeInterpolation
    );
  }

  public setColumnOffset(col: number, u: number): LatticeGradient {
    if (!this.isStructured || col < 0 || col >= this.cols) return this;
    const uClamped = clampUnit(u);
    const nextXs = this.xStops.map((x, i) => (i === col ? uClamped : x));
    const nextStops = this.stops.map((s, i) =>
      i % this.cols === col ? { ...s, u: uClamped } : s
    );
    return new LatticeGradient(
      this.cols,
      this.rows,
      nextXs,
      this.yStops,
      nextStops,
      this.spread,
      this.interpolation,
      this.latticeInterpolation
    );
  }

  public setRowOffset(row: number, v: number): LatticeGradient {
    if (!this.isStructured || row < 0 || row >= this.rows) return this;
    const vClamped = clampUnit(v);
    const nextYs = this.yStops.map((y, i) => (i === row ? vClamped : y));
    const nextStops = this.stops.map((s, i) =>
      Math.floor(i / this.cols) === row ? { ...s, v: vClamped } : s
    );
    return new LatticeGradient(
      this.cols,
      this.rows,
      this.xStops,
      nextYs,
      nextStops,
      this.spread,
      this.interpolation,
      this.latticeInterpolation
    );
  }

  public addStop(u: number, v: number, color: ColorInput): LatticeGradient {
    const uClamped = clampUnit(u);
    const vClamped = clampUnit(v);
    const parsed = Color.parse(color);
    const existingIdx = this.stops.findIndex(
      (s) => Math.abs(s.u - uClamped) <= 1e-5 && Math.abs(s.v - vClamped) <= 1e-5
    );
    if (existingIdx >= 0) {
      const nextStops = this.stops.map((s, i) =>
        i === existingIdx ? { ...s, color: parsed } : s
      );
      return new LatticeGradient(
        this.cols,
        this.rows,
        this.xStops,
        this.yStops,
        nextStops,
        this.spread,
        this.interpolation,
        this.latticeInterpolation
      );
    }
    return new LatticeGradient(
      0,
      0,
      [],
      [],
      [...this.stops, { u: uClamped, v: vClamped, color: parsed }],
      this.spread,
      this.interpolation,
      this.latticeInterpolation
    );
  }

  public removeStop(index: number): LatticeGradient {
    if (index < 0 || index >= this.stops.length) return this;
    const nextStops = this.stops.filter((_, i) => i !== index);
    return new LatticeGradient(
      0,
      0,
      [],
      [],
      nextStops,
      this.spread,
      this.interpolation,
      this.latticeInterpolation
    );
  }

  public withSpread(spread: SpreadMode): LatticeGradient {
    return new LatticeGradient(
      this.cols,
      this.rows,
      this.xStops,
      this.yStops,
      this.stops,
      spread,
      this.interpolation,
      this.latticeInterpolation
    );
  }

  public withInterpolation(interpolation: GradientInterpolation): LatticeGradient {
    return new LatticeGradient(
      this.cols,
      this.rows,
      this.xStops,
      this.yStops,
      this.stops,
      this.spread,
      interpolation,
      this.latticeInterpolation
    );
  }

  public withLatticeInterpolation(mode: LatticeInterpolation): LatticeGradient {
    return new LatticeGradient(
      this.cols,
      this.rows,
      this.xStops,
      this.yStops,
      this.stops,
      this.spread,
      this.interpolation,
      mode
    );
  }

  public sample(t: number): Color {
    return this.sampleAt(t, t);
  }

  public sampleAt(u: number, v: number): Color {
    if (this.stops.length === 0) return Color.BLACK;
    if (this.stops.length === 1) return this.stops[0].color;

    const um = applySpread(u, this.spread);
    const vm = applySpread(v, this.spread);

    if (this.isStructured) {
      return this.sampleStructured(um, vm);
    }
    return this.sampleScattered(um, vm);
  }

  private sampleStructured(u: number, v: number): Color {
    const [c0, c1, rawTx] = locateAxisSegment(this.xStops, u);
    const [r0, r1, rawTy] = locateAxisSegment(this.yStops, v);

    const tx = this.latticeInterpolation === 'smooth' ? smoothstep(rawTx) : rawTx;
    const ty = this.latticeInterpolation === 'smooth' ? smoothstep(rawTy) : rawTy;

    const c00 = this.stops[r0 * this.cols + c0].color;
    const c10 = this.stops[r0 * this.cols + c1].color;
    const c01 = this.stops[r1 * this.cols + c0].color;
    const c11 = this.stops[r1 * this.cols + c1].color;

    const top = mixGradientColors(c00, c10, tx, this.interpolation);
    const bot = mixGradientColors(c01, c11, tx, this.interpolation);
    return mixGradientColors(top, bot, ty, this.interpolation);
  }

  private sampleScattered(u: number, v: number): Color {
    const power = this.latticeInterpolation === 'smooth' ? 3 : 2;
    const toLin = (c: number) => Math.pow(c, 2.2);
    const toGam = (c: number) => Math.pow(Math.max(0, c), 1 / 2.2);

    let wSum = 0;
    let rAcc = 0;
    let gAcc = 0;
    let bAcc = 0;
    let aAcc = 0;

    for (const stop of this.stops) {
      const du = u - stop.u;
      const dv = v - stop.v;
      const distSq = du * du + dv * dv;
      if (distSq <= 1e-10) return stop.color;
      const w = 1 / Math.pow(distSq, power * 0.5);
      if (this.interpolation === 'linear-rgb') {
        rAcc += toLin(stop.color.rf) * w;
        gAcc += toLin(stop.color.gf) * w;
        bAcc += toLin(stop.color.bf) * w;
      } else {
        rAcc += stop.color.rf * w;
        gAcc += stop.color.gf * w;
        bAcc += stop.color.bf * w;
      }
      aAcc += stop.color.a * w;
      wSum += w;
    }

    if (wSum <= 1e-12) return Color.BLACK;
    const inv = 1 / wSum;
    if (this.interpolation === 'linear-rgb') {
      return Color.fromFloat(
        toGam(rAcc * inv),
        toGam(gAcc * inv),
        toGam(bAcc * inv),
        aAcc * inv
      );
    }
    return Color.fromFloat(rAcc * inv, gAcc * inv, bAcc * inv, aAcc * inv);
  }

  public sampleArea(width: number, height: number): Color[] {
    return rasterizeArea(width, height, (u, v) => this.sampleAt(u, v));
  }

  public toRgbaBytes(width: number, height: number): Uint8Array {
    return colorsToRgbaBytes(this.sampleArea(width, height));
  }

  public toJSON() {
    return {
      kind: this.kind,
      cols: this.cols,
      rows: this.rows,
      xStops: this.xStops,
      yStops: this.yStops,
      stops: this.stops.map((s) => ({ u: s.u, v: s.v, color: s.color.toHex8() })),
      spread: this.spread,
      interpolation: this.interpolation,
      latticeInterpolation: this.latticeInterpolation,
    };
  }
}
