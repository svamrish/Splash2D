# AGENTS.md — Splash2D Workspace Guide

## Repository Scope

This repository contains **Splash 2D** and **Splash Charts** only:

- **Rust workspace (5 crates):**
  - `crates/foundation/common` (`splash-common`)
  - `crates/engine-2d/core` (`splash2d-core`)
  - `crates/engine-2d/gpu` (`splash2d-gpu`)
  - `crates/engine-2d/web` (`splash2d-web`, features: `canvas`, `gpu`, `charts`, `rayon`/`parallel`)
  - `crates/plugins/charts` (`splash2d-charts`)
- **pnpm workspace (2 packages):**
  - `packages/web` (`@splash2d/web`)
  - `packages/charts` (`@splash2d/charts`, includes standalone `src/color/{Color,Gradient}.ts`)

## Common Commands

- Rust checks: `cargo fmt --all -- --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`
- WASM build: `pnpm run build:wasm` (or `pnpm run build:wasm:dev`)
- Package build: `pnpm run build:packages`
- TypeScript checks & tests: `pnpm run typecheck` && `pnpm run test`
- Full staged build: `pnpm run build:dist`
- Health audit: `pnpm run health`
