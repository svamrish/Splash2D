<div align="center">

  <img src="assets/splash-icon.svg" alt="Splash2D" width="96" />

  <h1>Splash2D</h1>

  <strong>High-performance Rust / WebAssembly / WebGPU 2D graphics engine with a pluggable extension architecture</strong>

</div>

---

## Overview

**Splash2D** is a standalone 2D graphics engine compiling to native Rust (`wgpu`) and WebAssembly (`@splash2d/web`) with dual WebGPU and Canvas2D backends. Higher-level capabilities—starting with **Charts** (`splash2d-charts` / `@splash2d/charts`)—live as modular plugins and extensions built on top of the core 2D engine.

## Repository Structure

```text
Splash2D/
├── crates/
│   ├── foundation/
│   │   └── common/       # splash-common: math, color/gradient, animation, events & plugin manifest/loader
│   ├── engine-2d/
│   │   ├── core/         # splash2d-core: 2D scene graph, shapes, SVG/text, layout, animation
│   │   ├── gpu/          # splash2d-gpu: wgpu hardware-accelerated 2D renderer
│   │   └── web/          # splash2d-web: wasm-bindgen bindings (Canvas2D, WebGPU, optional plugin features)
│   └── plugins/
│       └── charts/       # splash2d-charts: 2D & geographic charting plugin (first-party extension)
├── packages/
│   ├── web/              # @splash2d/web: TypeScript/ESM wrapper around splash2d-web WASM
│   └── charts/           # @splash2d/charts: TypeScript SDK for the charts plugin
├── scripts/              # Cross-platform build, WASM, plugin staging, health audit & local CI CLI
└── assets/               # Brand icons and embedded font assets
```

## Plugin & Extension Architecture

Splash2D separates the **core 2D engine** (`crates/foundation/common`, `crates/engine-2d/*`, `packages/web`) from **plugins/extensions** (`crates/plugins/*`, companion `packages/*`):

- **Auto-discovered plugin builds:** Any Rust crate placed under `crates/plugins/<name>/Cargo.toml` is automatically discovered by `scripts/lib/build.py` and `.github/workflows/rust.yml` (`plugins` job), built as both a native library and a `wasm32-unknown-unknown` module, and staged into `build/extensions/{native,web}/` and `packages/web/dist/extensions/`.
- **Optional WASM feature gating:** Plugins that need zero-overhead direct scene-graph access (like `splash2d-charts`) can also be wired as optional Cargo features on `crates/engine-2d/web` (e.g., `charts = ["dep:splash2d-charts"]`).
- **Adding a new plugin:**
  1. Create `crates/plugins/<plugin-name>/` with `crate-type = ["cdylib", "rlib"]` and add it to `[workspace].members` in root `Cargo.toml`.
  2. Optionally add a companion TypeScript package under `packages/<plugin-name>/` (auto-included by `pnpm-workspace.yaml`).
  3. Run `pnpm run build:all` or `pnpm run build:dist`—the build and CI pipelines will discover and stage the new plugin automatically.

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

# Build Splash2D WebAssembly (@splash2d/web), plugin WASM modules, and TypeScript packages
pnpm run build:all

# Typecheck and run TypeScript unit tests
pnpm run typecheck
pnpm run test

# Full staged native + WASM + plugin + SDK build into build/
pnpm run build:dist

# Validate manifests and run Cargo + npm publish dry-runs
pnpm run release:dry-run
```

## Release Process (`release/{major,minor,patch}/**` → `master`)

Releases are published to **crates.io** (`splash-common`, `splash2d-core`, `splash2d-gpu`, `splash2d-charts`) and **npm** (`@splash2d/web`, `@splash2d/charts`) directly from `release/{major,minor,patch}/**` branches via [`.github/workflows/release.yml`](.github/workflows/release.yml):

1. Day-to-day changes merge into `main`.
2. When ready to publish, create and push a release branch from `main` matching one of the three SemVer bump patterns:
   - `release/patch/**` → increments **patch** (`X.Y.Z` → `X.Y.(Z+1)`)
   - `release/minor/**` → increments **minor** (`X.Y.Z` → `X.(Y+1).0`)
   - `release/major/**` → increments **major** (`X.Y.Z` → `(X+1).0.0`)
3. Pushing the release branch runs `Release Preflight` (validates the branch name, previews the target version, runs tests, builds WASM/plugins/SDKs, and runs `cargo package` + `pnpm publish --dry-run`).
4. Once `Release Preflight` passes, the workflow stamps the bumped lockstep version in the runner workspace, publishes to crates.io and npm (`--provenance`), tags `vX.Y.Z` + creates a GitHub Release, **merges the successful release branch into `master`** (falling back to opening a PR if `master` blocks direct bot pushes), and opens a version-sync PR back to `main`.

### One-Time GitHub & npm Setup
- **GitHub Environment (`release`)**: Add `CARGO_REGISTRY_TOKEN` (no `NPM_TOKEN` needed — npm uses OIDC Trusted Publishing), and allow `release/*` (or all branches) in deployment branches if branch restrictions are enabled.
- **GitHub Branch Rules (`master`)**: If you want the workflow to auto-merge directly into `master` on release success, allow `github-actions[bot]` (or leave direct pushes allowed for the bot); otherwise the workflow will automatically open a PR from the published release branch into `master`.
- **npm Trusted Publishing (OIDC)** on [npmjs.com](https://www.npmjs.com) for each package (`@splash2d/web`, `@splash2d/charts`, and any future plugin package):
  1. For brand-new packages, publish the initial placeholder/v0.1.0 once locally (`pnpm run build:all && pnpm run publish:all`) so the package exists on npmjs.com.
  2. In each package's **Settings → Trusted Publisher → GitHub Actions**, enter:
     - **Organization or user:** `svamrish`
     - **Repository:** `Splash2D`
     - **Workflow filename:** `release.yml`
     - **Environment name:** `release`

## License

Dual-licensed under **MIT** or **Apache-2.0**, at your option.
