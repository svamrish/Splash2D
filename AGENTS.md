# AGENTS.md — Splash2D Workspace Guide

## Repository Scope

**Splash2D** is a core 2D graphics engine repository with a pluggable extension architecture (`crates/plugins/*` and companion `packages/*`):

- **Core Engine (Rust):**
  - `crates/foundation/common` (`splash-common`: math, color/gradient, animation, events, plugin manifest/loader)
  - `crates/engine-2d/core` (`splash2d-core`)
  - `crates/engine-2d/gpu` (`splash2d-gpu`)
  - `crates/engine-2d/web` (`splash2d-web`, features: `canvas`, `gpu`, optional `charts`, `rayon`/`parallel`)
- **Plugins / Extensions (Rust — auto-discovered under `crates/plugins/*`):**
  - `crates/plugins/charts` (`splash2d-charts`)
- **TypeScript / pnpm Packages (`packages/*`):**
  - `packages/web` (`@splash2d/web`)
  - `packages/charts` (`@splash2d/charts`, includes standalone `src/color/{Color,Gradient}.ts`)

## Plugin Conventions

- `scripts/lib/build.py` (`discover_plugin_crates()`) and `.github/workflows/rust.yml` (`plugins` job) automatically discover every crate under `crates/plugins/*/Cargo.toml`.
- Keep core 2D engine crates (`splash-common`, `splash2d-core`, `splash2d-gpu`) free of dependencies on any plugin crate.
- Any `splash2d-web` binding for a plugin must remain gated behind an optional Cargo feature.

## Common Commands

- Rust checks: `cargo fmt --all -- --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`
- WASM + plugin WASM build: `pnpm run build:wasm` (or `pnpm run build:wasm:dev`)
- Package build: `pnpm run build:packages`
- TypeScript checks & tests: `pnpm run typecheck` && `pnpm run test`
- Full staged build: `pnpm run build:dist`
- Health audit: `pnpm run health`
