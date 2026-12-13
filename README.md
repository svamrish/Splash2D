<div align="center">

  <img src="assets/splash-icon.svg" alt="Splash2D" width="84" />
  <img src="assets/splash-charts-icon.svg" alt="Splash Charts" width="84" />

  <h1>Splash2D</h1>

  <strong>High-performance Rust / WebAssembly / WebGPU 2D graphics & charting engine</strong>

</div>

---

## Overview

**Splash2D** is a standalone polyglot monorepo focused on the **Splash 2D rendering engine** and **Splash Charts** data visualization stack. It compiles to both native Rust libraries (`wgpu`) and WebAssembly (`@splash2d/web`, `@splash2d/charts`) with dual WebGPU / Canvas2D backends.

## Repository Structure

```text
Splash2D/
├── crates/
│   ├── foundation/
│   │   └── common/       # splash-common: math, color/gradient, animation & event primitives
│   ├── engine-2d/
│   │   ├── core/         # splash2d-core: 2D scene graph, shapes, SVG/text, layout, animation
│   │   ├── gpu/          # splash2d-gpu: wgpu hardware-accelerated 2D renderer
│   │   └── web/          # splash2d-web: wasm-bindgen bindings (Canvas2D, WebGPU, Charts)
│   └── plugins/
│       └── charts/       # splash2d-charts: pure Rust 2D & geographic charting engine
├── packages/
│   ├── web/              # @splash2d/web: TypeScript/ESM wrapper around splash2d-web WASM
│   └── charts/           # @splash2d/charts: TypeScript charting SDK + Color/Gradient utilities
├── scripts/              # Cross-platform build, WASM, health audit, and local CI CLI
└── assets/               # Brand icons and embedded font assets
```

## Quick Start

### Prerequisites

- **Rust** toolchain with `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
- **[wasm-pack](https://rustwasm.github.io/wasm-pack/installer/)**
- **Node.js** (20+) & **[pnpm](https://pnpm.io/)**
- **Python 3** (used by `scripts/splash.py`)

### Build & Test

```bash
# Install JS/TS workspace dependencies
pnpm install

# Run Rust tests
cargo test --workspace

# Build Splash2D WebAssembly (@splash2d/web) and TypeScript packages (@splash2d/charts)
pnpm run build:all

# Typecheck and run TypeScript unit tests
pnpm run typecheck
pnpm run test

# Full staged native + WASM + package build into build/
pnpm run build:dist
```

## License

Dual-licensed under **MIT** or **Apache-2.0**, at your option.
