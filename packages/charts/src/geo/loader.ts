import type { GeoConfig, GeoMapPreset } from '../types';

const topologyCache = new Map<string, Promise<string>>();

async function loadPresetChunk(preset: GeoMapPreset): Promise<string> {
  switch (preset) {
    case 'india': {
      const mod = await import('./maps/india');
      return mod.INDIA_TOPO_JSON;
    }
    case 'usa': {
      const mod = await import('./maps/usa');
      return mod.USA_TOPO_JSON;
    }
    case 'world':
    default: {
      const mod = await import('./maps/world');
      return mod.WORLD_TOPO_JSON;
    }
  }
}

async function fetchTopologyUrl(url: string): Promise<string> {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`[@splash2d/charts] Failed to fetch map topology from "${url}": ${response.status} ${response.statusText}`);
  }
  return response.text();
}

/**
 * Lazily resolves a TopoJSON or GeoJSON topology string for a geographical chart.
 *
 * - Inline `geojson` or `topojson` returns immediately with zero network or chunk load.
 * - `url` fetches from a CDN or custom endpoint once and caches the result in memory.
 * - Built-in presets (`'world'`, `'india'`, `'usa'`) dynamically import their code-split
 *   TopoJSON chunk only when requested, so non-geo charts pay 0 KB of map data.
 */
export async function resolveGeoTopology(geo?: GeoConfig): Promise<string> {
  if (geo?.geojson !== undefined) {
    return typeof geo.geojson === 'string' ? geo.geojson : JSON.stringify(geo.geojson);
  }
  if (geo?.topojson !== undefined) {
    return typeof geo.topojson === 'string' ? geo.topojson : JSON.stringify(geo.topojson);
  }
  if (geo?.url) {
    const cacheKey = `url:${geo.url}`;
    let pending = topologyCache.get(cacheKey);
    if (!pending) {
      pending = fetchTopologyUrl(geo.url).catch((err) => {
        topologyCache.delete(cacheKey);
        throw err;
      });
      topologyCache.set(cacheKey, pending);
    }
    return pending;
  }

  const preset: GeoMapPreset = geo?.map ?? 'world';
  const cacheKey = `preset:${preset}`;
  let pending = topologyCache.get(cacheKey);
  if (!pending) {
    pending = loadPresetChunk(preset).catch((err) => {
      topologyCache.delete(cacheKey);
      throw err;
    });
    topologyCache.set(cacheKey, pending);
  }
  return pending;
}

/** Clears the in-memory geo topology cache (useful for testing). */
export function clearGeoTopologyCache(): void {
  topologyCache.clear();
}
