import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  Color,
  LinearGradient,
  RadialGradient,
  LatticeGradient,
} from '../src/color/index';

describe('Gradient system (Linear, Radial, Lattice)', () => {
  it('supports LinearGradient angle, multi-stop management, and spread modes', () => {
    const red = Color.RED;
    const green = Color.GREEN;
    const blue = Color.BLUE;

    let grad = LinearGradient.fromAngle(90).addStop(0, red).addStop(1, blue);
    assert.equal(grad.sampleAt(0.5, 0).toHex(), '#ff0000');
    assert.equal(grad.sampleAt(0.5, 1).toHex(), '#0000ff');

    grad = grad.addStop(0.5, green);
    assert.equal(grad.stops.length, 3);
    assert.equal(grad.sampleAt(0.5, 0.5).toHex(), '#00ff00');

    grad = grad.setStop(1, 0.25, green);
    assert.equal(grad.sampleAt(0.5, 0.25).toHex(), '#00ff00');

    grad = grad.removeStop(1);
    assert.equal(grad.stops.length, 2);

    const repeat = red.linearTo(blue, [0, 0], [1, 0]).withSpread('repeat');
    assert.equal(repeat.sample(1.25).toHex(), repeat.sample(0.25).toHex());
  });

  it('supports RadialGradient with center and focal point', () => {
    const radial = new RadialGradient([0.5, 0.5], 0.5)
      .withFocal([0.25, 0.5])
      .addStop(0, Color.WHITE)
      .addStop(1, Color.BLACK);

    assert.equal(radial.sampleAt(0.25, 0.5).toHex(), '#ffffff');
    assert.equal(radial.sampleAt(1, 0.5).toHex(), '#000000');
    assert.equal(radial.sampleAt(0, 0.5).toHex(), '#000000');

    const mid = radial.sampleAt(0.625, 0.5);
    assert.ok(Math.abs(mid.r - 128) <= 2);
  });

  it('supports structured 2x2 and non-uniform 3x3 LatticeGradient', () => {
    const lattice = LatticeGradient.fromGrid(
      2,
      2,
      [Color.RED, Color.GREEN, Color.BLUE, Color.WHITE],
      { latticeInterpolation: 'bilinear' }
    );
    assert.equal(lattice.isStructured, true);
    assert.equal(lattice.sampleAt(0, 0).toHex(), '#ff0000');
    assert.equal(lattice.sampleAt(1, 0).toHex(), '#00ff00');
    assert.equal(lattice.sampleAt(0, 1).toHex(), '#0000ff');
    assert.equal(lattice.sampleAt(1, 1).toHex(), '#ffffff');

    const center = lattice.sampleAt(0.5, 0.5);
    assert.ok(Math.abs(center.r - 128) <= 2);
    assert.ok(Math.abs(center.g - 128) <= 2);
    assert.ok(Math.abs(center.b - 128) <= 2);

    const updated = lattice.setNode(1, 1, Color.RED);
    assert.equal(updated.sampleAt(1, 1).toHex(), '#ff0000');

    const grid3x3 = LatticeGradient.fromAxes(
      [0, 0.3, 1],
      [0, 0.7, 1],
      [
        Color.RED,
        Color.GREEN,
        Color.BLUE,
        Color.WHITE,
        Color.RED,
        Color.GREEN,
        Color.BLUE,
        Color.WHITE,
        Color.RED,
      ],
      { latticeInterpolation: 'smooth' }
    );
    assert.equal(grid3x3.sampleAt(0.3, 0.7).toHex(), '#ff0000');
    assert.equal(grid3x3.sampleAt(0.3, 0).toHex(), '#00ff00');
    assert.equal(grid3x3.toRgbaBytes(8, 8).length, 8 * 8 * 4);
  });

  it('supports freeform 2D area stops in LatticeGradient', () => {
    const scattered = LatticeGradient.fromStops([
      { u: 0.2, v: 0.2, color: '#ff0000' },
      { u: 0.5, v: 0.5, color: '#00ff00' },
      { u: 0.8, v: 0.8, color: '#0000ff' },
    ]);
    assert.equal(scattered.isStructured, false);
    assert.equal(scattered.sampleAt(0.2, 0.2).toHex(), '#ff0000');
    assert.equal(scattered.sampleAt(0.5, 0.5).toHex(), '#00ff00');
    assert.equal(scattered.sampleAt(0.8, 0.8).toHex(), '#0000ff');
  });
});
