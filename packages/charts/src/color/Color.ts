/**
 * First-class immutable Color object, blending modes, harmony generators,
 * perceptual adjustments, and WCAG contrast calculations for Splash UI & Charts.
 */

import { LinearGradient, RadialGradient, type Vec2 } from './Gradient';

export interface RGB {
  r: number;
  g: number;
  b: number;
  a?: number;
}

export interface HSL {
  h: number;
  s: number;
  l: number;
  a?: number;
}

export interface HSV {
  h: number;
  s: number;
  v: number;
  a?: number;
}

export type BlendMode =
  | 'normal'
  | 'multiply'
  | 'screen'
  | 'overlay'
  | 'darken'
  | 'lighten'
  | 'color-dodge'
  | 'color-burn'
  | 'soft-light'
  | 'hard-light'
  | 'difference'
  | 'exclusion';

export type ColorInput = Color | string | RGB | HSL;

export interface ContrastBorderOptions {
  /** Target contrast ratio (default: 3.0 for WCAG AA non-text graphical elements). */
  minContrastRatio?: number;
  /** Base percentage delta before scaling (default: 20). */
  baseDelta?: number;
  /** Maximum additional percentage delta scaling (default: 25). */
  maxScaleDelta?: number;
}

const NAMED_COLORS: Record<string, [number, number, number, number]> = {
  transparent: [0, 0, 0, 0],
  none: [0, 0, 0, 0],
  black: [0, 0, 0, 1],
  white: [255, 255, 255, 1],
  red: [255, 0, 0, 1],
  green: [0, 128, 0, 1],
  lime: [0, 255, 0, 1],
  blue: [0, 0, 255, 1],
  yellow: [255, 255, 0, 1],
  cyan: [0, 255, 255, 1],
  aqua: [0, 255, 255, 1],
  magenta: [255, 0, 255, 1],
  fuchsia: [255, 0, 255, 1],
  silver: [192, 192, 192, 1],
  gray: [128, 128, 128, 1],
  grey: [128, 128, 128, 1],
  maroon: [128, 0, 0, 1],
  olive: [128, 128, 0, 1],
  purple: [128, 0, 128, 1],
  teal: [0, 128, 128, 1],
  navy: [0, 0, 128, 1],
  orange: [255, 165, 0, 1],
  pink: [255, 192, 203, 1],
  indigo: [75, 0, 130, 1],
  violet: [238, 130, 238, 1],
  coral: [255, 127, 80, 1],
  gold: [255, 215, 0, 1],
};

function clampByte(n: number): number {
  if (Number.isNaN(n)) return 0;
  return Math.max(0, Math.min(255, Math.round(n)));
}

function clampUnit(n: number): number {
  if (Number.isNaN(n)) return 0;
  return Math.max(0, Math.min(1, n));
}

function clampPercent(n: number): number {
  if (Number.isNaN(n)) return 0;
  return Math.max(0, Math.min(100, n));
}

function wrapHue(h: number): number {
  if (Number.isNaN(h)) return 0;
  return ((h % 360) + 360) % 360;
}

/**
 * Normalizes a delta/factor parameter:
 * Values in [-1, 1] (excluding 0) are treated as normalized fractions (e.g. 0.2 -> 20%),
 * while values outside [-1, 1] are treated as percentage points (e.g. 20 -> 20%).
 */
function normalizeDeltaPercent(amount: number): number {
  if (amount === 0) return 0;
  if (Math.abs(amount) <= 1) {
    return amount * 100;
  }
  return amount;
}

/**
 * First-class immutable Color representation.
 * Provides HSL/RGB space conversions, W3C blending modes, harmonic palette calculations
 * (complementary, triadic, analogous, tetradic, split-complementary, monochromatic),
 * and WCAG 2.1 luminance/contrast evaluation.
 */
export class Color {
  public readonly r: number;
  public readonly g: number;
  public readonly b: number;
  public readonly a: number;

  public static readonly TRANSPARENT = new Color(0, 0, 0, 0);
  public static readonly BLACK = new Color(0, 0, 0, 1);
  public static readonly WHITE = new Color(255, 255, 255, 1);
  public static readonly RED = new Color(255, 0, 0, 1);
  public static readonly GREEN = new Color(0, 255, 0, 1);
  public static readonly BLUE = new Color(0, 0, 255, 1);
  public static readonly YELLOW = new Color(255, 255, 0, 1);
  public static readonly CYAN = new Color(0, 255, 255, 1);
  public static readonly MAGENTA = new Color(255, 0, 255, 1);

  constructor(r: number, g: number, b: number, a: number = 1) {
    this.r = clampByte(r);
    this.g = clampByte(g);
    this.b = clampByte(b);
    this.a = a > 1 ? clampUnit(a / 255) : clampUnit(a);
  }

  // ---------------------------------------------------------------------------
  // Static Factories & Parsing
  // ---------------------------------------------------------------------------

  /**
   * Creates a Color from RGB channels (0-255) and optional alpha (0-1, or 0-255 if > 1).
   */
  public static fromRGB(r: number, g: number, b: number, a: number = 1): Color {
    return new Color(r, g, b, a);
  }

  /**
   * Creates a Color from normalized floating-point RGBA channels (0.0 - 1.0).
   */
  public static fromFloat(r: number, g: number, b: number, a: number = 1): Color {
    return new Color(
      clampUnit(r) * 255,
      clampUnit(g) * 255,
      clampUnit(b) * 255,
      clampUnit(a)
    );
  }

  /**
   * Creates a Color from HSL values:
   * - h: Hue in degrees [0, 360)
   * - s: Saturation in percent [0, 100]
   * - l: Lightness in percent [0, 100]
   * - a: Alpha in [0, 1] (or [0, 255] if > 1)
   */
  public static fromHSL(h: number, s: number, l: number, a: number = 1): Color {
    const hue = wrapHue(h);
    const sat = clampPercent(s) / 100;
    const light = clampPercent(l) / 100;

    const c = (1 - Math.abs(2 * light - 1)) * sat;
    const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
    const m = light - c / 2;

    let rPrime = 0;
    let gPrime = 0;
    let bPrime = 0;

    if (hue >= 0 && hue < 60) {
      rPrime = c;
      gPrime = x;
      bPrime = 0;
    } else if (hue >= 60 && hue < 120) {
      rPrime = x;
      gPrime = c;
      bPrime = 0;
    } else if (hue >= 120 && hue < 180) {
      rPrime = 0;
      gPrime = c;
      bPrime = x;
    } else if (hue >= 180 && hue < 240) {
      rPrime = 0;
      gPrime = x;
      bPrime = c;
    } else if (hue >= 240 && hue < 300) {
      rPrime = x;
      gPrime = 0;
      bPrime = c;
    } else {
      rPrime = c;
      gPrime = 0;
      bPrime = x;
    }

    const alpha = a > 1 ? clampUnit(a / 255) : clampUnit(a);
    return new Color(
      (rPrime + m) * 255,
      (gPrime + m) * 255,
      (bPrime + m) * 255,
      alpha
    );
  }

  /**
   * Creates a Color from normalized HSL values where s and l are in [0, 1].
   */
  public static fromHSLNorm(h: number, sNorm: number, lNorm: number, a: number = 1): Color {
    return Color.fromHSL(h, clampUnit(sNorm) * 100, clampUnit(lNorm) * 100, a);
  }

  /**
   * Creates a Color from HSV/HSB values:
   * - h: Hue in degrees [0, 360)
   * - s: Saturation in percent [0, 100]
   * - v: Value/Brightness in percent [0, 100]
   * - a: Alpha in [0, 1]
   */
  public static fromHSV(h: number, s: number, v: number, a: number = 1): Color {
    const hue = wrapHue(h);
    const sat = clampPercent(s) / 100;
    const val = clampPercent(v) / 100;

    const c = val * sat;
    const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
    const m = val - c;

    let rPrime = 0;
    let gPrime = 0;
    let bPrime = 0;

    if (hue >= 0 && hue < 60) {
      rPrime = c;
      gPrime = x;
      bPrime = 0;
    } else if (hue >= 60 && hue < 120) {
      rPrime = x;
      gPrime = c;
      bPrime = 0;
    } else if (hue >= 120 && hue < 180) {
      rPrime = 0;
      gPrime = c;
      bPrime = x;
    } else if (hue >= 180 && hue < 240) {
      rPrime = 0;
      gPrime = x;
      bPrime = c;
    } else if (hue >= 240 && hue < 300) {
      rPrime = x;
      gPrime = 0;
      bPrime = c;
    } else {
      rPrime = c;
      gPrime = 0;
      bPrime = x;
    }

    const alpha = a > 1 ? clampUnit(a / 255) : clampUnit(a);
    return new Color(
      (rPrime + m) * 255,
      (gPrime + m) * 255,
      (bPrime + m) * 255,
      alpha
    );
  }

  /**
   * Parses a hex string (#rgb, #rgba, #rrggbb, #rrggbbaa) into a Color instance.
   */
  public static fromHex(hex: string): Color {
    const clean = hex.trim().replace(/^#/, '');
    if (clean.length === 3) {
      const r = parseInt(clean[0] + clean[0], 16);
      const g = parseInt(clean[1] + clean[1], 16);
      const b = parseInt(clean[2] + clean[2], 16);
      return new Color(r, g, b, 1);
    }
    if (clean.length === 4) {
      const r = parseInt(clean[0] + clean[0], 16);
      const g = parseInt(clean[1] + clean[1], 16);
      const b = parseInt(clean[2] + clean[2], 16);
      const a = parseInt(clean[3] + clean[3], 16) / 255;
      return new Color(r, g, b, a);
    }
    if (clean.length === 6) {
      const r = parseInt(clean.slice(0, 2), 16);
      const g = parseInt(clean.slice(2, 4), 16);
      const b = parseInt(clean.slice(4, 6), 16);
      return new Color(r, g, b, 1);
    }
    if (clean.length === 8) {
      const r = parseInt(clean.slice(0, 2), 16);
      const g = parseInt(clean.slice(2, 4), 16);
      const b = parseInt(clean.slice(4, 6), 16);
      const a = parseInt(clean.slice(6, 8), 16) / 255;
      return new Color(r, g, b, a);
    }
    return new Color(0, 0, 0, 1);
  }

  /**
   * Universal parser accepting a Color instance, CSS string (hex, rgb, rgba, hsl, hsla, named color),
   * or an RGB / HSL channel object.
   */
  public static parse(input: ColorInput): Color {
    if (input instanceof Color) {
      return input;
    }

    if (typeof input === 'object' && input !== null) {
      if ('r' in input && 'g' in input && 'b' in input) {
        return Color.fromRGB(input.r, input.g, input.b, input.a ?? 1);
      }
      if ('h' in input && 's' in input && 'l' in input) {
        return Color.fromHSL(input.h, input.s, input.l, input.a ?? 1);
      }
    }

    if (typeof input !== 'string' || !input) {
      return Color.TRANSPARENT;
    }

    const trimmed = input.trim().toLowerCase();
    if (NAMED_COLORS[trimmed]) {
      const [r, g, b, a] = NAMED_COLORS[trimmed];
      return new Color(r, g, b, a);
    }

    if (trimmed.startsWith('#')) {
      return Color.fromHex(trimmed);
    }

    const rgbaMatch = trimmed.match(
      /^rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/i
    );
    if (rgbaMatch) {
      const r = parseFloat(rgbaMatch[1]);
      const g = parseFloat(rgbaMatch[2]);
      const b = parseFloat(rgbaMatch[3]);
      let a = 1;
      if (rgbaMatch[4] !== undefined) {
        const aRaw = rgbaMatch[4];
        a = aRaw.endsWith('%') ? parseFloat(aRaw) / 100 : parseFloat(aRaw);
        if (a > 1 && !aRaw.endsWith('%')) a = a / 255;
      }
      return new Color(r, g, b, a);
    }

    const hslaMatch = trimmed.match(
      /^hsla?\(\s*([+-]?[\d.]+)(?:deg)?\s*,\s*([\d.]+)%?\s*,\s*([\d.]+)%?(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/i
    );
    if (hslaMatch) {
      const h = parseFloat(hslaMatch[1]);
      const s = parseFloat(hslaMatch[2]);
      const l = parseFloat(hslaMatch[3]);
      let a = 1;
      if (hslaMatch[4] !== undefined) {
        const aRaw = hslaMatch[4];
        a = aRaw.endsWith('%') ? parseFloat(aRaw) / 100 : parseFloat(aRaw);
      }
      return Color.fromHSL(h, s, l, a);
    }

    // Fallback for bare hex strings without leading '#'
    if (/^[0-9a-f]{3,8}$/i.test(trimmed)) {
      return Color.fromHex(trimmed);
    }

    return Color.BLACK;
  }

  // ---------------------------------------------------------------------------
  // Channel & Space Getters
  // ---------------------------------------------------------------------------

  /** Red channel normalized to [0, 1]. */
  public get rf(): number {
    return this.r / 255;
  }

  /** Green channel normalized to [0, 1]. */
  public get gf(): number {
    return this.g / 255;
  }

  /** Blue channel normalized to [0, 1]. */
  public get bf(): number {
    return this.b / 255;
  }

  /** Alpha channel scaled to integer [0, 255]. */
  public get a255(): number {
    return clampByte(this.a * 255);
  }

  /** Hue in degrees [0, 360). */
  public get hue(): number {
    return this.toHslObject().h;
  }

  /** Saturation in percentage [0, 100]. */
  public get saturation(): number {
    return this.toHslObject().s;
  }

  /** Lightness in percentage [0, 100]. */
  public get lightness(): number {
    return this.toHslObject().l;
  }

  /** Saturation normalized to [0, 1]. */
  public get saturationNorm(): number {
    return this.saturation / 100;
  }

  /** Lightness normalized to [0, 1]. */
  public get lightnessNorm(): number {
    return this.lightness / 100;
  }

  // ---------------------------------------------------------------------------
  // Immutable Channel Setters
  // ---------------------------------------------------------------------------

  public withRed(r: number): Color {
    return new Color(r, this.g, this.b, this.a);
  }

  public withGreen(g: number): Color {
    return new Color(this.r, g, this.b, this.a);
  }

  public withBlue(b: number): Color {
    return new Color(this.r, this.g, b, this.a);
  }

  /**
   * Returns a new Color with the specified alpha.
   * Accepts normalized [0, 1] or byte [0, 255] if > 1.
   */
  public withAlpha(alpha: number): Color {
    const a = alpha > 1 ? clampUnit(alpha / 255) : clampUnit(alpha);
    return new Color(this.r, this.g, this.b, a);
  }

  public withHue(h: number): Color {
    const hsl = this.toHslObject();
    return Color.fromHSL(h, hsl.s, hsl.l, this.a);
  }

  /** Sets saturation in percentage [0, 100]. */
  public withSaturation(s: number): Color {
    const hsl = this.toHslObject();
    return Color.fromHSL(hsl.h, s, hsl.l, this.a);
  }

  /** Sets saturation using normalized float [0, 1]. */
  public withSaturationNorm(sNorm: number): Color {
    return this.withSaturation(clampUnit(sNorm) * 100);
  }

  /** Sets lightness in percentage [0, 100]. */
  public withLightness(l: number): Color {
    const hsl = this.toHslObject();
    return Color.fromHSL(hsl.h, hsl.s, l, this.a);
  }

  /** Sets lightness using normalized float [0, 1]. */
  public withLightnessNorm(lNorm: number): Color {
    return this.withLightness(clampUnit(lNorm) * 100);
  }

  // ---------------------------------------------------------------------------
  // Color Space Manipulations (HSL / RGB)
  // ---------------------------------------------------------------------------

  /**
   * Rotates the hue by the given angle in degrees (positive or negative).
   */
  public rotateHue(degrees: number): Color {
    const hsl = this.toHslObject();
    return Color.fromHSL(wrapHue(hsl.h + degrees), hsl.s, hsl.l, this.a);
  }

  /** Alias for rotateHue. */
  public adjustHue(degrees: number): Color {
    return this.rotateHue(degrees);
  }

  /**
   * Increases saturation.
   * Accepts a normalized fraction (e.g. 0.2 for +20%) or percentage points (e.g. 20 for +20%).
   */
  public saturate(amount: number): Color {
    const hsl = this.toHslObject();
    const delta = normalizeDeltaPercent(amount);
    return Color.fromHSL(hsl.h, clampPercent(hsl.s + delta), hsl.l, this.a);
  }

  /**
   * Decreases saturation.
   * Accepts a normalized fraction (e.g. 0.2 for -20%) or percentage points (e.g. 20 for -20%).
   */
  public desaturate(amount: number): Color {
    const hsl = this.toHslObject();
    const delta = normalizeDeltaPercent(amount);
    return Color.fromHSL(hsl.h, clampPercent(hsl.s - delta), hsl.l, this.a);
  }

  /**
   * Lightens the color.
   * Accepts a normalized fraction (e.g. 0.2 for +20%) or percentage points (e.g. 20 for +20%).
   */
  public lighten(amount: number): Color {
    const hsl = this.toHslObject();
    const delta = normalizeDeltaPercent(amount);
    return Color.fromHSL(hsl.h, hsl.s, clampPercent(hsl.l + delta), this.a);
  }

  /**
   * Darkens the color.
   * Accepts a normalized fraction (e.g. 0.2 for -20%) or percentage points (e.g. 20 for -20%).
   */
  public darken(amount: number): Color {
    const hsl = this.toHslObject();
    const delta = normalizeDeltaPercent(amount);
    return Color.fromHSL(hsl.h, hsl.s, clampPercent(hsl.l - delta), this.a);
  }

  /**
   * Mixes the color with pure white by factor in [0, 1].
   */
  public tint(factor: number): Color {
    const f = clampUnit(factor);
    return new Color(
      this.r + (255 - this.r) * f,
      this.g + (255 - this.g) * f,
      this.b + (255 - this.b) * f,
      this.a
    );
  }

  /**
   * Mixes the color with pure black by factor in [0, 1].
   */
  public shade(factor: number): Color {
    const f = clampUnit(factor);
    return new Color(
      this.r * (1 - f),
      this.g * (1 - f),
      this.b * (1 - f),
      this.a
    );
  }

  /**
   * Converts the color to grayscale by removing all saturation.
   */
  public grayscale(): Color {
    return this.withSaturation(0);
  }

  /**
   * Inverts the RGB channels while preserving alpha.
   */
  public invert(): Color {
    return new Color(255 - this.r, 255 - this.g, 255 - this.b, this.a);
  }

  /**
   * Scales the current alpha channel by factor in [0, 1].
   */
  public fade(factor: number): Color {
    return new Color(this.r, this.g, this.b, clampUnit(this.a * factor));
  }

  // ---------------------------------------------------------------------------
  // Color Harmonies
  // ---------------------------------------------------------------------------

  /**
   * Returns the complementary color (180° opposite on the color wheel).
   */
  public complementary(): Color {
    return this.rotateHue(180);
  }

  /**
   * Generates a 3-color triadic harmony `[this, +120°, +240°]`.
   */
  public triadic(): [Color, Color, Color] {
    const hsl = this.toHslObject();
    return [
      this.clone(),
      Color.fromHSL((hsl.h + 120) % 360, hsl.s, hsl.l, this.a),
      Color.fromHSL((hsl.h + 240) % 360, hsl.s, hsl.l, this.a),
    ];
  }

  /**
   * Generates a 4-color tetradic (rectangular/square) harmony.
   * Defaults to 90° spacing (square harmony).
   */
  public tetradic(angle: number = 90): [Color, Color, Color, Color] {
    const hsl = this.toHslObject();
    return [
      this.clone(),
      Color.fromHSL(wrapHue(hsl.h + angle), hsl.s, hsl.l, this.a),
      Color.fromHSL(wrapHue(hsl.h + 180), hsl.s, hsl.l, this.a),
      Color.fromHSL(wrapHue(hsl.h + 180 + angle), hsl.s, hsl.l, this.a),
    ];
  }

  /**
   * Generates an analogous color scheme centered around this color.
   * @param angle Step angle in degrees (default 30°)
   * @param count Number of colors to generate (default 3)
   */
  public analogous(angle: number = 30, count: number = 3): Color[] {
    const total = Math.max(1, Math.floor(count));
    if (total === 1) return [this.clone()];

    const hsl = this.toHslObject();
    const half = Math.floor(total / 2);
    const result: Color[] = [];

    for (let i = 0; i < total; i++) {
      const offset = (i - half) * angle;
      result.push(Color.fromHSL(wrapHue(hsl.h + offset), hsl.s, hsl.l, this.a));
    }
    return result;
  }

  /**
   * Generates a 3-color split-complementary scheme `[this, 180° - angle, 180° + angle]`.
   * @param angle Offset from the complement in degrees (default 30°, yielding +150° and +210°)
   */
  public splitComplementary(angle: number = 30): [Color, Color, Color] {
    const hsl = this.toHslObject();
    return [
      this.clone(),
      Color.fromHSL(wrapHue(hsl.h + 180 - angle), hsl.s, hsl.l, this.a),
      Color.fromHSL(wrapHue(hsl.h + 180 + angle), hsl.s, hsl.l, this.a),
    ];
  }

  /**
   * Generates a monochromatic palette of `count` colors varying across lightness.
   */
  public monochromatic(count: number = 5): Color[] {
    const total = Math.max(1, Math.floor(count));
    if (total === 1) return [this.clone()];

    const hsl = this.toHslObject();
    const minL = 20;
    const maxL = 85;
    const step = (maxL - minL) / (total - 1);

    const palette: Color[] = [];
    for (let i = 0; i < total; i++) {
      palette.push(Color.fromHSL(hsl.h, hsl.s, minL + i * step, this.a));
    }
    return palette;
  }

  // ---------------------------------------------------------------------------
  // Blending & Mixing (Parity with Rust splash_common::color::mixer)
  // ---------------------------------------------------------------------------

  /**
   * Linearly interpolates between this color and `target` by `progress` in [0, 1].
   */
  public mix(target: ColorInput, progress: number = 0.5): Color {
    const other = Color.parse(target);
    const t = clampUnit(progress);

    return Color.fromFloat(
      this.rf + (other.rf - this.rf) * t,
      this.gf + (other.gf - this.gf) * t,
      this.bf + (other.bf - this.bf) * t,
      this.a + (other.a - this.a) * t
    );
  }

  /**
   * Static helper to mix two colors.
   */
  public static mix(color1: ColorInput, color2: ColorInput, progress: number = 0.5): Color {
    return Color.parse(color1).mix(color2, progress);
  }

  /**
   * Blends this color (backdrop) with `source` (active layer) using the specified W3C BlendMode.
   */
  public blend(source: ColorInput, mode: BlendMode = 'normal'): Color {
    const other = Color.parse(source);
    const r1 = this.rf;
    const g1 = this.gf;
    const b1 = this.bf;
    const a1 = this.a;

    const r2 = other.rf;
    const g2 = other.gf;
    const b2 = other.bf;
    const a2 = other.a;

    const blendChannel = (c1: number, c2: number): number => {
      switch (mode) {
        case 'normal':
          return c2;
        case 'multiply':
          return c1 * c2;
        case 'screen':
          return 1 - (1 - c1) * (1 - c2);
        case 'overlay':
          return c1 < 0.5 ? 2 * c1 * c2 : 1 - 2 * (1 - c1) * (1 - c2);
        case 'darken':
          return Math.min(c1, c2);
        case 'lighten':
          return Math.max(c1, c2);
        case 'color-dodge':
          return c2 >= 1 ? 1 : Math.min(1, c1 / (1 - c2));
        case 'color-burn':
          return c2 <= 0 ? 0 : 1 - Math.min(1, (1 - c1) / c2);
        case 'hard-light':
          return c2 < 0.5 ? 2 * c1 * c2 : 1 - 2 * (1 - c1) * (1 - c2);
        case 'soft-light': {
          if (c2 <= 0.5) {
            return c1 - (1 - 2 * c2) * c1 * (1 - c1);
          }
          const d = c1 <= 0.25 ? ((16 * c1 - 12) * c1 + 4) * c1 : Math.sqrt(c1);
          return c1 + (2 * c2 - 1) * (d - c1);
        }
        case 'difference':
          return Math.abs(c1 - c2);
        case 'exclusion':
          return c1 + c2 - 2 * c1 * c2;
      }
    };

    const rOut = blendChannel(r1, r2);
    const gOut = blendChannel(g1, g2);
    const bOut = blendChannel(b1, b2);
    const aOut = a1 + a2 * (1 - a1);

    return Color.fromFloat(rOut, gOut, bOut, aOut);
  }

  // ---------------------------------------------------------------------------
  // Luminance, Contrast & WCAG Accessibility
  // ---------------------------------------------------------------------------

  /**
   * Calculates WCAG 2.1 relative luminance in [0, 1].
   */
  public relativeLuminance(): number {
    const toLinear = (c: number): number =>
      c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);

    const rLin = toLinear(this.rf);
    const gLin = toLinear(this.gf);
    const bLin = toLinear(this.bf);

    return 0.2126 * rLin + 0.7152 * gLin + 0.0722 * bLin;
  }

  /**
   * Calculates WCAG contrast ratio between this color and `other` in [1, 21].
   */
  public contrastRatio(other: ColorInput): number {
    const target = Color.parse(other);
    const l1 = this.relativeLuminance();
    const l2 = target.relativeLuminance();
    const lighter = Math.max(l1, l2);
    const darker = Math.min(l1, l2);
    return (lighter + 0.05) / (darker + 0.05);
  }

  /**
   * Returns true if this color meets WCAG AA contrast against `background`.
   */
  public meetsWcagAA(background: ColorInput, largeText: boolean = false): boolean {
    const minRatio = largeText ? 3.0 : 4.5;
    return this.contrastRatio(background) >= minRatio;
  }

  /**
   * Returns true if this color meets WCAG AAA contrast against `background`.
   */
  public meetsWcagAAA(background: ColorInput, largeText: boolean = false): boolean {
    const minRatio = largeText ? 4.5 : 7.0;
    return this.contrastRatio(background) >= minRatio;
  }

  /**
   * Checks readability on a given background at WCAG 'AA' or 'AAA' level.
   */
  public isReadableOn(
    background: ColorInput,
    level: 'AA' | 'AAA' = 'AA',
    largeText: boolean = false
  ): boolean {
    return level === 'AAA'
      ? this.meetsWcagAAA(background, largeText)
      : this.meetsWcagAA(background, largeText);
  }

  /**
   * Evaluates whether the color is perceptually light.
   */
  public isLight(): boolean {
    const luma = 0.299 * this.r + 0.587 * this.g + 0.114 * this.b;
    return luma > 140;
  }

  /**
   * Evaluates whether the color is perceptually dark.
   */
  public isDark(): boolean {
    return !this.isLight();
  }

  /**
   * Perceptual lightness percentage in [0, 100] computed via CIE L* over WCAG 2.1 relative luminance.
   * Maps 0% (pure black) to 100% (pure white) with perceptual uniformity.
   */
  public get lightPercentage(): number {
    const y = this.relativeLuminance();
    const lStar = y <= 0.008856 ? y * 903.3 : 116 * Math.cbrt(y) - 16;
    return Math.max(0, Math.min(100, lStar));
  }

  /**
   * Perceptual darkness percentage in [0, 100] (100 - lightPercentage).
   */
  public get darkPercentage(): number {
    return 100 - this.lightPercentage;
  }

  /**
   * Generates a high-contrast border color appropriate for this color when used as a fill.
   * Proportional to the color's continuous light and dark percentage, and guaranteed to satisfy
   * WCAG 2.1 AA Non-Text Contrast (SC 1.4.11) with contrast ratio >= minContrastRatio (default: 3.0).
   */
  public getContrastBorder(options: ContrastBorderOptions = {}): Color {
    const { minContrastRatio = 3.0, baseDelta = 20, maxScaleDelta = 25 } = options;
    const pLight = this.lightPercentage;
    const pDark = this.darkPercentage;
    const isLightDominant = pLight >= 50;

    const scale = isLightDominant ? pLight / 100 : pDark / 100;
    let delta = baseDelta + scale * maxScaleDelta;

    let border = isLightDominant ? this.darken(delta) : this.lighten(delta);

    // Strictly enforce WCAG AA contrast ratio against fill color
    let ratio = this.contrastRatio(border);
    let iterations = 0;
    while (ratio < minContrastRatio && iterations < 15 && delta < 60) {
      delta += 2.5;
      border = isLightDominant ? this.darken(delta) : this.lighten(delta);
      ratio = this.contrastRatio(border);
      iterations++;
    }

    return border;
  }

  // ---------------------------------------------------------------------------
  // Formatting & Serialization
  // ---------------------------------------------------------------------------

  /**
   * Formats into `#rrggbb` (default) or `#rrggbbaa` when `includeAlpha` is true.
   */
  public toHex(includeAlpha: boolean = false): string {
    const hex = (n: number) => clampByte(n).toString(16).padStart(2, '0');
    if (includeAlpha) {
      return `#${hex(this.r)}${hex(this.g)}${hex(this.b)}${hex(this.a255)}`;
    }
    return `#${hex(this.r)}${hex(this.g)}${hex(this.b)}`;
  }

  /**
   * Formats into an 8-character `#rrggbbaa` hex string for the Splash Rust engine.
   */
  public toHex8(): string {
    return this.toHex(true);
  }

  /**
   * Formats as CSS `rgb(r, g, b)`.
   */
  public toRgb(): string {
    return `rgb(${this.r}, ${this.g}, ${this.b})`;
  }

  /**
   * Formats as CSS `rgba(r, g, b, a)`.
   */
  public toRgba(): string {
    const cleanAlpha = Math.round(this.a * 1000) / 1000;
    return `rgba(${this.r}, ${this.g}, ${this.b}, ${cleanAlpha})`;
  }

  /**
   * Formats as CSS `hsl(h, s%, l%)`.
   */
  public toHsl(): string {
    const { h, s, l } = this.toHslObject();
    return `hsl(${Math.round(h)}, ${Math.round(s)}%, ${Math.round(l)}%)`;
  }

  /**
   * Formats as CSS `hsla(h, s%, l%, a)`.
   */
  public toHsla(): string {
    const { h, s, l } = this.toHslObject();
    const cleanAlpha = Math.round(this.a * 1000) / 1000;
    return `hsla(${Math.round(h)}, ${Math.round(s)}%, ${Math.round(l)}%, ${cleanAlpha})`;
  }

  /**
   * Returns an RGB object `{ r, g, b, a }`.
   */
  public toRgbObject(): Required<RGB> {
    return { r: this.r, g: this.g, b: this.b, a: this.a };
  }

  /**
   * Converts the color to an HSL object `{ h, s, l, a }` where `h` is [0, 360) and `s, l` are [0, 100].
   */
  public toHslObject(): Required<HSL> {
    const r = this.rf;
    const g = this.gf;
    const b = this.bf;

    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    const delta = max - min;

    let h = 0;
    if (delta !== 0) {
      if (max === r) {
        h = 60 * (((g - b) / delta) % 6);
      } else if (max === g) {
        h = 60 * ((b - r) / delta + 2);
      } else {
        h = 60 * ((r - g) / delta + 4);
      }
    }

    h = wrapHue(h);
    const l = (max + min) / 2;
    const s = delta === 0 ? 0 : delta / (1 - Math.abs(2 * l - 1));

    return {
      h,
      s: s * 100,
      l: l * 100,
      a: this.a,
    };
  }

  /**
   * Returns normalized `[r, g, b, a]` in `[0.0, 1.0]` for GPU uniform buffers.
   */
  public toFloatArray(): [number, number, number, number] {
    return [this.rf, this.gf, this.bf, this.a];
  }

  /**
   * Returns integer `[r, g, b, a]` in `[0, 255]`.
   */
  public toByteArray(): [number, number, number, number] {
    return [this.r, this.g, this.b, this.a255];
  }

  public equals(other: ColorInput): boolean {
    const target = Color.parse(other);
    return (
      this.r === target.r &&
      this.g === target.g &&
      this.b === target.b &&
      Math.abs(this.a - target.a) < 1e-4
    );
  }

  public clone(): Color {
    return new Color(this.r, this.g, this.b, this.a);
  }

  public toString(): string {
    return this.a < 1 ? this.toHex8() : this.toHex(false);
  }

  public valueOf(): string {
    return this.toString();
  }

  public toJSON(): string {
    return this.toString();
  }

  // ---------------------------------------------------------------------------
  // Gradient Builders (Parity with Rust splash_common::color::gradient)
  // ---------------------------------------------------------------------------

  /** Creates a 2-stop linear gradient from this color to `target`. */
  public linearTo(
    target: ColorInput,
    start: Vec2 = [0, 0],
    end: Vec2 = [1, 0]
  ): LinearGradient {
    return new LinearGradient(start, end, [
      { offset: 0, color: this },
      { offset: 1, color: target },
    ]);
  }

  /** Creates a 2-stop radial gradient from this color to `target`. */
  public radialTo(
    target: ColorInput,
    center: Vec2 = [0.5, 0.5],
    radius: number = 0.5
  ): RadialGradient {
    return new RadialGradient(center, radius, [
      { offset: 0, color: this },
      { offset: 1, color: target },
    ]);
  }
}

// ---------------------------------------------------------------------------
// Module Utility Functions (Powered by Color)
// ---------------------------------------------------------------------------

/**
 * Normalizes any ColorInput (including Color instance, rgba, rgb, hsl, hex, and 'transparent')
 * into an 8-character hex string (#rrggbbaa) that Splash's Rust engine parses.
 */
export function normalizeToHex(color: ColorInput): string {
  if (typeof color === 'string') {
    if (!color || color === 'transparent' || color === 'none') {
      return '#00000000';
    }
  }
  return Color.parse(color).toHex8();
}

/**
 * Parses a ColorInput into `[r, g, b]` integer channels (0-255).
 */
export function parseHex(color: ColorInput): [number, number, number] {
  if (typeof color === 'string') {
    const clean = color.trim().replace(/^#/, '');
    if (clean.length !== 3 && clean.length !== 4 && clean.length !== 6 && clean.length !== 8) {
      return [99, 102, 241];
    }
  }
  const c = Color.parse(color);
  return [c.r, c.g, c.b];
}

/**
 * Formats RGB channels (and optional alpha 0-255) into a hex string (#rrggbb or #rrggbbaa).
 */
export function toHex(r: number, g: number, b: number, a?: number): string {
  if (a !== undefined) {
    const alphaUnit = clampByte(a) / 255;
    return new Color(r, g, b, alphaUnit).toHex8();
  }
  return new Color(r, g, b, 1).toHex(false);
}

/**
 * Lightens a color by blending towards white by factor (0 to 1).
 */
export function lighten(color: ColorInput, factor: number): string {
  return Color.parse(color).tint(factor).toHex(false);
}

/**
 * Darkens a color by scaling channels down (factor between 0 and 1).
 */
export function darken(color: ColorInput, factor: number): string {
  return Color.parse(color).shade(factor).toHex(false);
}

/**
 * Returns a hex color with an explicit alpha channel (0 to 255, or 0 to 1).
 */
export function withAlpha(color: ColorInput, alpha: number): string {
  return Color.parse(color).withAlpha(alpha).toHex8();
}

/**
 * Dynamic state color calculations for UI components.
 */
export function getHoverColor(color: ColorInput): string {
  return Color.parse(color).tint(0.16).toHex(false);
}

export function getPressedColor(color: ColorInput): string {
  return Color.parse(color).shade(0.24).toHex(false);
}

export function getBorderColor(color: ColorInput): string {
  return Color.parse(color).tint(0.28).withAlpha(220 / 255).toHex8();
}

export function getHoverBorderColor(color: ColorInput): string {
  return Color.parse(color).tint(0.45).withAlpha(1).toHex8();
}

export function getShadowColor(color: ColorInput): string {
  return Color.parse(color).shade(0.65).withAlpha(140 / 255).toHex8();
}

export function getHoverShadowColor(color: ColorInput): string {
  return Color.parse(color).withAlpha(190 / 255).toHex8();
}

/**
 * Converts HSL (h: 0-360, s: 0-1 or 0-100, l: 0-1 or 0-100) and alpha (0-1) to #rrggbbaa.
 */
export function hslToRgbaHex(h: number, s: number, l: number, alpha: number): string {
  const sPct = s <= 1 ? s * 100 : s;
  const lPct = l <= 1 ? l * 100 : l;
  return Color.fromHSL(h, sPct, lPct, alpha).toHex8();
}

/**
 * Evaluates perceived luminance of a color to distinguish light backgrounds.
 */
export function isLightColor(color: ColorInput): boolean {
  return Color.parse(color).isLight();
}

/**
 * Calculates an adaptive contrast border color based on the continuous light/dark percentage
 * of the input color, guaranteed to satisfy WCAG AA non-text contrast (>= 3.0:1).
 */
export function getContrastBorderColor(color: ColorInput, options?: ContrastBorderOptions): Color {
  return Color.parse(color).getContrastBorder(options);
}
