# `@splash2d/web`

WebAssembly bindings for the **Splash2D** graphics engine (dual WebGPU and Canvas2D backends).

## Installation

```bash
pnpm add @splash2d/web
```

## Quick Start

```ts
import { SplashCanvas } from '@splash2d/web';

// WASM initializes automatically on first SplashCanvas.create(...)
const canvas = await SplashCanvas.create('my-canvas', true); // true = prefer WebGPU, falls back to Canvas2D
canvas.resize(800, 600, window.devicePixelRatio);

const rect = canvas.rectangle(80, 80, 200, 120);
rect.fill('#38bdf8');
canvas.render_step();
```

For custom WASM asset URLs or buffers, call `await init(customUrlOrBuffer)` before creating a canvas.

## License

Dual-licensed under **MIT** or **Apache-2.0**.
