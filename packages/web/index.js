import rawInit, * as raw from './dist/splash_web.js';

export * from './dist/splash_web.js';

let initPromise = null;

/**
 * Initializes the Splash WASM runtime once (idempotent and concurrency-safe).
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

const originalCreate = raw.SplashCanvas.create.bind(raw.SplashCanvas);
raw.SplashCanvas.create = async function create(canvas_id, use_gpu) {
  await init();
  return originalCreate(canvas_id, use_gpu);
};

export default init;
