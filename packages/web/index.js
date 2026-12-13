import rawInit, * as raw from './dist/splash_web.js';

export * from './dist/splash_web.js';

const RUNTIME_SYMBOL = Symbol.for('@splash2d/web.runtime');

let initPromise = null;
let webglModulePromise = null;

function hasNativeWebGpu() {
  return typeof navigator !== 'undefined' && 'gpu' in navigator && Boolean(navigator.gpu);
}

/**
 * Initializes the slim default Splash WASM runtime (WebGPU + Canvas 2D) once.
 * Called automatically by `SplashCanvas.create(...)`, so consumers do not need
 * to invoke `init()` manually unless supplying a custom WASM URL or buffer.
 */
export function init(moduleOrPath) {
  if (!initPromise) {
    initPromise = (async () => {
      if (moduleOrPath !== undefined) {
        return rawInit(moduleOrPath);
      }
      try {
        return await rawInit();
      } catch {
        return await rawInit({ module_or_path: '/wasm/splash_web_bg.wasm' });
      }
    })().catch((err) => {
      initPromise = null;
      throw err;
    });
  }
  return initPromise;
}

/**
 * Lazily loads and initializes the on-demand WebGL-enabled Splash WASM runtime.
 * Zero WebGL bytes are fetched unless this function is called (or `SplashCanvas.create(id, true)`
 * is invoked on a browser without native WebGPU).
 */
export function loadWebGlRuntime(moduleOrPath) {
  if (!webglModulePromise) {
    webglModulePromise = (async () => {
      const mod = await import('./dist/webgl/splash_web_webgl.js');
      const webglInit = mod.default;
      if (moduleOrPath !== undefined) {
        await webglInit(moduleOrPath);
      } else {
        try {
          await webglInit();
        } catch {
          try {
            await webglInit({ module_or_path: '/webgl/splash_web_webgl_bg.wasm' });
          } catch {
            await webglInit({ module_or_path: '/wasm/webgl/splash_web_webgl_bg.wasm' });
          }
        }
      }
      return mod;
    })().catch((err) => {
      webglModulePromise = null;
      throw err;
    });
  }
  return webglModulePromise;
}

function tagCanvas(canvas, runtime) {
  if (canvas && typeof canvas === 'object') {
    Object.defineProperty(canvas, RUNTIME_SYMBOL, {
      value: runtime,
      enumerable: false,
      configurable: true,
    });
  }
  return canvas;
}

const originalCreate = raw.SplashCanvas.create.bind(raw.SplashCanvas);
raw.SplashCanvas.create = async function create(canvas_id, use_gpu) {
  if (use_gpu && !hasNativeWebGpu()) {
    const gl = await loadWebGlRuntime();
    const canvas = await gl.SplashCanvas.create(canvas_id, true);
    return tagCanvas(canvas, gl);
  }
  await init();
  const canvas = await originalCreate(canvas_id, use_gpu);
  return tagCanvas(canvas, raw);
};

/**
 * Runtime-aware `SplashChart` wrapper so canvases created via the on-demand
 * WebGL WASM bundle bind to the matching WASM linear memory.
 */
export class SplashChart {
  constructor(canvas, ...rest) {
    const runtime = canvas && canvas[RUNTIME_SYMBOL] ? canvas[RUNTIME_SYMBOL] : raw;
    return new runtime.SplashChart(canvas, ...rest);
  }
}

export default init;
