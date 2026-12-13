#!/usr/bin/env node
// Backward-compatible shim for packages/web, CI, and external callers.
// Delegates all WASM build & extension staging logic to scripts/splash.py wasm.
import { runSplash } from './run.mjs';

runSplash(['wasm', ...process.argv.slice(2)]);
