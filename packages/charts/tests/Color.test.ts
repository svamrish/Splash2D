import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  Color,
  normalizeToHex,
  parseHex,
  toHex,
  lighten,
  darken,
  withAlpha,
  getHoverColor,
  getPressedColor,
  getBorderColor,
  getHoverBorderColor,
  getShadowColor,
  getHoverShadowColor,
  hslToRgbaHex,
  isLightColor,
  getContrastBorderColor,
} from '../src/color/Color';

describe('Color Object & Color Space Engine', () => {
  it('constructs and parses from hex (3, 4, 6, 8 digits), rgb, rgba, hsl, hsla, and named colors', () => {
    const c3 = Color.fromHex('#f0a');
    assert.equal(c3.r, 255);
    assert.equal(c3.g, 0);
    assert.equal(c3.b, 170);
    assert.equal(c3.a, 1);

    const c4 = Color.fromHex('#f0a8');
    assert.equal(c4.r, 255);
    assert.equal(c4.g, 0);
    assert.equal(c4.b, 170);
    assert.ok(Math.abs(c4.a - 0x88 / 255) < 1e-3);

    const c6 = Color.parse('#3b82f6');
    assert.equal(c6.r, 59);
    assert.equal(c6.g, 130);
    assert.equal(c6.b, 246);
    assert.equal(c6.a, 1);

    const c8 = Color.parse('#3b82f680');
    assert.equal(c8.r, 59);
    assert.equal(c8.g, 130);
    assert.equal(c8.b, 246);
    assert.ok(Math.abs(c8.a - 128 / 255) < 1e-3);

    const cRgb = Color.parse('rgb(16, 185, 129)');
    assert.equal(cRgb.toHex(), '#10b981');

    const cRgba = Color.parse('rgba(245, 158, 11, 0.5)');
    assert.equal(cRgba.r, 245);
    assert.equal(cRgba.g, 158);
    assert.equal(cRgba.b, 11);
    assert.equal(cRgba.a, 0.5);

    const cHsl = Color.parse('hsl(0, 100%, 50%)');
    assert.equal(cHsl.r, 255);
    assert.equal(cHsl.g, 0);
    assert.equal(cHsl.b, 0);

    const cHsla = Color.parse('hsla(120, 100%, 50%, 0.25)');
    assert.equal(cHsla.r, 0);
    assert.equal(cHsla.g, 255);
    assert.equal(cHsla.b, 0);
    assert.equal(cHsla.a, 0.25);

    const cNamed = Color.parse('transparent');
    assert.equal(cNamed.a, 0);
    assert.equal(cNamed.toHex8(), '#00000000');

    const cFromObj = Color.parse({ r: 100, g: 150, b: 200, a: 0.8 });
    assert.equal(cFromObj.r, 100);
    assert.equal(cFromObj.g, 150);
    assert.equal(cFromObj.b, 200);
    assert.equal(cFromObj.a, 0.8);

    const cFromHslObj = Color.parse({ h: 240, s: 100, l: 50 });
    assert.equal(cFromHslObj.r, 0);
    assert.equal(cFromHslObj.g, 0);
    assert.equal(cFromHslObj.b, 255);
  });

  it('maintains immutability across all channel setters and adjustments', () => {
    const original = Color.fromHex('#3b82f6');
    const modRed = original.withRed(200);
    const modAlpha = original.withAlpha(0.4);
    const modHue = original.rotateHue(90);
    const modSat = original.saturate(10);
    const modLight = original.lighten(15);

    // Original must remain untouched
    assert.equal(original.r, 59);
    assert.equal(original.g, 130);
    assert.equal(original.b, 246);
    assert.equal(original.a, 1);

    assert.equal(modRed.r, 200);
    assert.equal(modAlpha.a, 0.4);
    assert.notEqual(modHue.toHex(), original.toHex());
    assert.ok(modSat.saturation >= original.saturation);
    assert.ok(modLight.lightness > original.lightness);
  });

  it('exposes accurate HSL properties (0-100 scale and 0-1 normalized helpers)', () => {
    const pureRed = Color.fromRGB(255, 0, 0);
    assert.equal(Math.round(pureRed.hue), 0);
    assert.equal(Math.round(pureRed.saturation), 100);
    assert.equal(Math.round(pureRed.lightness), 50);
    assert.equal(pureRed.saturationNorm, 1);
    assert.equal(pureRed.lightnessNorm, 0.5);

    const adjusted = pureRed.withHue(120).withSaturation(50).withLightness(40);
    assert.equal(Math.round(adjusted.hue), 120);
    assert.ok(Math.abs(adjusted.saturation - 50) <= 2);
    assert.ok(Math.abs(adjusted.lightness - 40) <= 2);

    const normAdjusted = pureRed.withSaturationNorm(0.5).withLightnessNorm(0.4);
    assert.ok(Math.abs(normAdjusted.saturation - 50) <= 2);
    assert.ok(Math.abs(normAdjusted.lightness - 40) <= 2);
  });

  it('adjusts hue, saturation, lightness, grayscale, and inversion accurately', () => {
    const red = Color.fromHSL(0, 100, 50);
    const green = red.rotateHue(120);
    assert.equal(green.toHex(), '#00ff00');

    const blue = red.adjustHue(-120);
    assert.equal(blue.toHex(), '#0000ff');

    const desaturated = red.desaturate(50);
    assert.ok(Math.abs(desaturated.saturation - 50) <= 2);

    const desaturatedFrac = red.desaturate(0.5);
    assert.ok(Math.abs(desaturatedFrac.saturation - 50) <= 2);

    const gray = red.grayscale();
    assert.equal(gray.saturation, 0);
    assert.equal(gray.r, gray.g);
    assert.equal(gray.g, gray.b);

    const inverted = Color.fromRGB(255, 0, 128).invert();
    assert.equal(inverted.r, 0);
    assert.equal(inverted.g, 255);
    assert.equal(inverted.b, 127);
  });

  it('calculates color harmonies: complementary, triadic, tetradic, analogous, splitComplementary, monochromatic', () => {
    const base = Color.fromHSL(30, 80, 50);

    // Complementary (+180°)
    const comp = base.complementary();
    assert.equal(Math.round(comp.hue), 210);

    // Triadic ([this, +120°, +240°])
    const triad = base.triadic();
    assert.equal(triad.length, 3);
    assert.equal(Math.round(triad[0].hue), 30);
    assert.equal(Math.round(triad[1].hue), 150);
    assert.equal(Math.round(triad[2].hue), 270);

    // Tetradic ([this, +90°, +180°, +270°])
    const tetrad = base.tetradic();
    assert.equal(tetrad.length, 4);
    assert.equal(Math.round(tetrad[0].hue), 30);
    assert.equal(Math.round(tetrad[1].hue), 120);
    assert.equal(Math.round(tetrad[2].hue), 210);
    assert.equal(Math.round(tetrad[3].hue), 300);

    // Analogous ([-30°, this, +30°])
    const analogous = base.analogous(30, 3);
    assert.equal(analogous.length, 3);
    assert.equal(Math.round(analogous[0].hue), 0);
    assert.equal(Math.round(analogous[1].hue), 30);
    assert.equal(Math.round(analogous[2].hue), 60);

    // Split-complementary ([this, +150°, +210°])
    const split = base.splitComplementary(30);
    assert.equal(split.length, 3);
    assert.equal(Math.round(split[0].hue), 30);
    assert.equal(Math.round(split[1].hue), 180);
    assert.equal(Math.round(split[2].hue), 240);

    // Monochromatic (5 steps of increasing lightness)
    const mono = base.monochromatic(5);
    assert.equal(mono.length, 5);
    for (let i = 1; i < mono.length; i++) {
      assert.ok(mono[i].lightness > mono[i - 1].lightness);
    }
  });

  it('executes blending modes and linear interpolation accurately', () => {
    const c1 = Color.fromRGB(200, 100, 50, 1);
    const c2 = Color.fromRGB(100, 200, 150, 1);

    // Mix (50%)
    const mixed = c1.mix(c2, 0.5);
    assert.equal(mixed.r, 150);
    assert.equal(mixed.g, 150);
    assert.equal(mixed.b, 100);

    // Normal blend replaces RGB with source
    const normal = c1.blend(c2, 'normal');
    assert.equal(normal.toHex(), c2.toHex());

    // Multiply darkens channels: (200/255)*(100/255)*255 = 78
    const mult = c1.blend(c2, 'multiply');
    assert.equal(mult.r, Math.round((200 * 100) / 255));
    assert.equal(mult.g, Math.round((100 * 200) / 255));

    // Screen lightens channels
    const screen = c1.blend(c2, 'screen');
    assert.ok(screen.r > c1.r && screen.g > c1.g);

    // Darken & Lighten
    const darkened = c1.blend(c2, 'darken');
    assert.equal(darkened.r, 100);
    assert.equal(darkened.g, 100);
    assert.equal(darkened.b, 50);

    const lightened = c1.blend(c2, 'lighten');
    assert.equal(lightened.r, 200);
    assert.equal(lightened.g, 200);
    assert.equal(lightened.b, 150);

    // Difference
    const diff = c1.blend(c2, 'difference');
    assert.equal(diff.r, 100);
    assert.equal(diff.g, 100);
    assert.equal(diff.b, 100);

    // Overlay, Color-Dodge, Color-Burn, Soft-Light, Hard-Light, Exclusion execute cleanly
    assert.ok(c1.blend(c2, 'overlay') instanceof Color);
    assert.ok(c1.blend(c2, 'color-dodge') instanceof Color);
    assert.ok(c1.blend(c2, 'color-burn') instanceof Color);
    assert.ok(c1.blend(c2, 'soft-light') instanceof Color);
    assert.ok(c1.blend(c2, 'hard-light') instanceof Color);
    assert.ok(c1.blend(c2, 'exclusion') instanceof Color);
  });

  it('evaluates WCAG 2.1 relative luminance, contrast ratio, and AA/AAA readability', () => {
    const black = Color.BLACK;
    const white = Color.WHITE;

    assert.equal(black.relativeLuminance(), 0);
    assert.equal(white.relativeLuminance(), 1);
    assert.equal(white.contrastRatio(black), 21);

    assert.equal(white.isLight(), true);
    assert.equal(black.isDark(), true);
    assert.equal(white.isReadableOn(black, 'AAA'), true);
    assert.equal(Color.fromHex('#777777').isReadableOn('#888888', 'AA'), false);
  });

  it('serializes to hex, hex8, rgb, rgba, hsl, hsla, float array, and string', () => {
    const c = new Color(59, 130, 246, 0.5);
    assert.equal(c.toHex(), '#3b82f6');
    assert.equal(c.toHex8(), '#3b82f680');
    assert.equal(c.toRgb(), 'rgb(59, 130, 246)');
    assert.equal(c.toRgba(), 'rgba(59, 130, 246, 0.5)');
    assert.equal(String(c), '#3b82f680');

    const floats = c.toFloatArray();
    assert.equal(floats.length, 4);
    assert.ok(Math.abs(floats[0] - 59 / 255) < 1e-4);
    assert.equal(floats[3], 0.5);
  });

  it('supports module helper functions seamlessly with both strings and Color objects', () => {
    const blue = Color.fromHex('#3b82f6');
    assert.equal(normalizeToHex(blue), '#3b82f6ff');
    assert.equal(normalizeToHex('transparent'), '#00000000');
    assert.deepEqual(parseHex(blue), [59, 130, 246]);
    assert.equal(toHex(59, 130, 246), '#3b82f6');
    assert.ok(lighten(blue, 0.2).startsWith('#'));
    assert.ok(darken(blue, 0.2).startsWith('#'));
    assert.equal(withAlpha(blue, 128), '#3b82f680');
    assert.ok(getHoverColor(blue).startsWith('#'));
    assert.ok(getPressedColor(blue).startsWith('#'));
    assert.ok(getBorderColor(blue).startsWith('#'));
    assert.ok(getHoverBorderColor(blue).startsWith('#'));
    assert.ok(getShadowColor(blue).startsWith('#'));
    assert.ok(getHoverShadowColor(blue).startsWith('#'));
    assert.ok(hslToRgbaHex(210, 0.8, 0.5, 1.0).startsWith('#'));
    assert.equal(isLightColor(Color.WHITE), true);
    assert.equal(isLightColor(Color.BLACK), false);
  });

  it('calculates continuous perceptual light and dark percentages accurately', () => {
    const white = Color.WHITE;
    const black = Color.BLACK;
    const yellow = Color.fromHex('#fef08a');
    const blue = Color.fromHex('#3b82f6');
    const darkNavy = Color.fromHex('#1e293b');

    assert.equal(Math.round(white.lightPercentage), 100);
    assert.equal(Math.round(white.darkPercentage), 0);

    assert.equal(Math.round(black.lightPercentage), 0);
    assert.equal(Math.round(black.darkPercentage), 100);

    // Sum of light and dark percentage must always equal 100
    for (const c of [white, black, yellow, blue, darkNavy]) {
      assert.ok(Math.abs(c.lightPercentage + c.darkPercentage - 100) < 1e-4);
    }

    // Yellow is perceptually high lightness
    assert.ok(yellow.lightPercentage > 90);
    assert.ok(yellow.darkPercentage < 10);

    // Navy is perceptually dark
    assert.ok(darkNavy.darkPercentage > 80);
    assert.ok(darkNavy.lightPercentage < 20);
  });

  it('generates continuous adaptive contrast borders satisfying WCAG AA (>= 3.0:1)', () => {
    const testCases = [
      '#ffffff', // 100% white
      '#fef08a', // light yellow
      '#f59e0b', // amber
      '#10b981', // emerald
      '#3b82f6', // electric blue
      '#3c6dbc', // dark blue
      '#1e293b', // navy
      '#000000', // black
    ];

    for (const hex of testCases) {
      const fill = Color.fromHex(hex);
      const border = fill.getContrastBorder({ minContrastRatio: 3.0 });
      const contrast = fill.contrastRatio(border);

      // Must meet WCAG AA non-text graphical component requirement
      assert.ok(
        contrast >= 3.0,
        `Color ${hex} border ${border.toHex()} must have contrast >= 3.0, got ${contrast}`
      );

      // Light colors must have darker border; dark colors must have lighter border
      if (fill.lightPercentage >= 50) {
        assert.ok(
          border.relativeLuminance() < fill.relativeLuminance(),
          `Light color ${hex} must have darker border, got ${border.toHex()}`
        );
      } else {
        assert.ok(
          border.relativeLuminance() > fill.relativeLuminance(),
          `Dark color ${hex} must have lighter border, got ${border.toHex()}`
        );
      }
    }

    // Module helper function test
    const helperBorder = getContrastBorderColor('#fef08a');
    assert.ok(Color.fromHex('#fef08a').contrastRatio(helperBorder) >= 3.0);
  });
});

