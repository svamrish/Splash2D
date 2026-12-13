import type { InitInput } from './dist/splash_web';

export * from './dist/splash_web';
export { default, default as init } from './dist/splash_web';

/**
 * Lazily loads and initializes the on-demand WebGL-enabled Splash WASM runtime.
 */
export function loadWebGlRuntime(
  moduleOrPath?: InitInput | Promise<InitInput>
): Promise<typeof import('./dist/splash_web')>;
