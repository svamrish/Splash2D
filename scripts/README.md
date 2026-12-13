# Splash Engine Build & Audit Scripts

This directory contains a unified, cross-platform **Python 3** (standard-library only) CLI for building, packaging, auditing, and locally testing the core **Splash** engine crates (`crates/*`) and SDK packages (`packages/*`). Every command runs identically on **Windows, macOS, Linux, WSL, and CI containers**.

---

## Layout

```text
scripts/
├── splash.py         # Unified Python 3 CLI: build | wasm | health | ci
├── lib/
│   ├── common.py     # Cross-platform runner, PATH/cargo-bin, colors, browser launcher
│   ├── build.py      # Native + WASM + extension + frontend package builder & stager
│   ├── health.py     # Audit, clippy, coverage, tech debt, fmt, machete + HTML dashboard
│   └── ci.py         # Local GitHub Actions simulation via 'act' + Docker
├── run.mjs           # Tiny cross-platform Python 3 resolver used by package.json scripts
└── build-wasm.mjs    # Thin backward-compatible shim -> delegates to splash.py wasm
```

---

## Usage

Run commands via `pnpm` (recommended — automatically resolves Python 3 on every OS) or directly with `python` (Windows) / `python3` (macOS/Linux):

### 1. `wasm` — WebAssembly Core & Extension Builder
Compiles `splash2d-web` via `wasm-pack` and runtime extension crates (`splash2d-modifiers`, `splash2d-plus`, `splash2d-physics`, `splash2d-remote`, `splash3d-remote`) into `packages/web/dist/`.

```bash
# Release build
pnpm run build:wasm
# Or directly:
python3 ./scripts/splash.py wasm

# Development build with debug symbols
pnpm run build:wasm:dev
python3 ./scripts/splash.py wasm --dev

# Skip rebuild if packages/web/dist/ already exists
python3 ./scripts/splash.py wasm --if-missing
```

> `node ./scripts/build-wasm.mjs [--dev] [--if-missing]` remains supported as a thin compatibility shim for `packages/web`, CI, and external callers.

### 2. `build` — Full Local Library Staging
Builds native shared libraries, dynamic plugins, WebAssembly packages, and TypeScript SDK libraries (`@splash2d/ui`, `@splash2d/charts`), staging all artifacts into `build/`.

```bash
pnpm run build:dist
python3 ./scripts/splash.py build --skip-native
python3 ./scripts/splash.py build --dev --out-dir dist
```

### 3. `health` — Health, Quality, Coverage & Security Audit Suite
Executes `cargo audit`, `cargo clippy`, `cargo llvm-cov`, technical debt scanning, `cargo fmt --check`, and `cargo machete`, generating an interactive HTML dashboard at `reports/health_report.html` (and optional `reports/health_report.json`).

```bash
pnpm run health
python3 ./scripts/splash.py health --skip-coverage --no-open
python3 ./scripts/splash.py health --tech-debt-only --no-open --no-install --json
```

### 4. `ci` — Local GitHub Actions Simulation (`act`)
Runs `.github/workflows/rust.yml` CI jobs locally inside Docker via `act`.

```bash
pnpm run ci:local
python3 ./scripts/splash.py ci --job splash-2d --dry-run
python3 ./scripts/splash.py ci --job all --verbose
```
