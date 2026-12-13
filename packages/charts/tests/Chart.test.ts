import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  Chart,
  clearGeoTopologyCache,
  resolveGeoTopology,
  serializeChartOptionsForSplash,
  serializeDatasetsForSplash,
  type ChartHoverEvent,
  type ISplashChartWasm,
} from '../src/index';

function createMockWasmChart() {
  const calls: { method: string; args: unknown[] }[] = [];
  const hoverResult: ChartHoverEvent = {
    dataset_id: 'rev',
    dataset_index: 0,
    point_index: 1,
    x_value: 1,
    y_value: 75,
    label: 'Q2',
    screen_x: 120,
    screen_y: 80,
    hovered: true,
  };

  const wasm: ISplashChartWasm = {
    set_datasets(datasets, animate) {
      calls.push({ method: 'set_datasets', args: [datasets, animate] });
    },
    set_series_typed(id, xs, ys, animate) {
      calls.push({ method: 'set_series_typed', args: [id, xs.length, ys.length, animate] });
      return true;
    },
    append_point(id, x, y, maxPoints) {
      calls.push({ method: 'append_point', args: [id, x, y, maxPoints] });
      return true;
    },
    set_dimensions(width, height) {
      calls.push({ method: 'set_dimensions', args: [width, height] });
    },
    set_chart_type(chartType) {
      calls.push({ method: 'set_chart_type', args: [chartType] });
    },
    set_stacked(stacked) {
      calls.push({ method: 'set_stacked', args: [stacked] });
    },
    set_border_radius(borderRadius) {
      calls.push({ method: 'set_border_radius', args: [borderRadius] });
    },
    set_orientation(orientation) {
      calls.push({ method: 'set_orientation', args: [orientation] });
    },
    toggle_dataset(id) {
      calls.push({ method: 'toggle_dataset', args: [id] });
      return false;
    },
    render(animate) {
      calls.push({ method: 'render', args: [animate] });
    },
    pointer_move(x, y, customTooltip) {
      calls.push({ method: 'pointer_move', args: [x, y, customTooltip] });
      return hoverResult;
    },
    clear_overlay() {
      calls.push({ method: 'clear_overlay', args: [] });
    },
    destroy() {
      calls.push({ method: 'destroy', args: [] });
    },
  };

  return { wasm, calls, hoverResult };
}

describe('@splash2d/charts Splash Facade', () => {
  it('serializes categorical, numeric, and time datasets into columnar arrays', () => {
    const serialized = serializeDatasetsForSplash([
      {
        id: 'cats',
        label: 'Sales',
        data: [
          { x: 'Q1', y: 40 },
          { x: 'Q2', y: 75 },
        ],
      },
      {
        id: 'time',
        label: 'Latency',
        data: [
          { x: '01:30', y: 12 },
          { x: '02:00', y: 18 },
        ],
      },
    ]);

    assert.equal(serialized.length, 2);
    assert.deepEqual(serialized[0].x, [0, 1]);
    assert.deepEqual(serialized[0].x_labels, ['Q1', 'Q2']);
    assert.deepEqual(serialized[0].y, [40, 75]);
    assert.deepEqual(serialized[1].x, [90, 120]);
    assert.deepEqual(serialized[1].y, [12, 18]);
  });

  it('serializes chart options with sensible defaults', () => {
    const opts = serializeChartOptionsForSplash({
      title: 'Revenue',
      type: 'bar',
      stacked: true,
      dimensions: { width: 800, height: 420 },
    });

    assert.equal(opts.title, 'Revenue');
    assert.equal(opts.chart_type, 'bar');
    assert.equal(opts.stacked, true);
    assert.equal(opts.dimensions.width, 800);
    assert.equal(opts.dimensions.height, 420);
    assert.equal(opts.border_radius, 0);
    assert.equal(opts.animated, true);
    assert.equal(opts.bin_count, null);
  });

  it('allows configuring chart borderRadius via options and setter', () => {
    const opts = serializeChartOptionsForSplash({ borderRadius: 16 });
    assert.equal(opts.border_radius, 16);

    const clamped = serializeChartOptionsForSplash({ borderRadius: -4 });
    assert.equal(clamped.border_radius, 0);

    const { wasm, calls } = createMockWasmChart();
    const chart = new Chart(wasm);
    chart.setBorderRadius(8);
    chart.setBorderRadius(-2);
    assert.deepEqual(
      calls.filter((c) => c.method === 'set_border_radius'),
      [
        { method: 'set_border_radius', args: [8] },
        { method: 'set_border_radius', args: [0] },
      ]
    );
  });

  it('serializes histogram chart type and binCount option', () => {
    const opts = serializeChartOptionsForSplash({
      title: 'Distribution',
      type: 'histogram',
      binCount: 12,
    });

    assert.equal(opts.chart_type, 'histogram');
    assert.equal(opts.bin_count, 12);
  });

  it('never produces sparse arrays for mixed numeric and string categories', () => {
    const serialized = serializeDatasetsForSplash([
      {
        id: 'ratings',
        label: 'Netflix',
        data: [
          { x: '13', y: 12 },
          { x: 'PG-13', y: 45, label: 'PG-13' },
          { x: '18', y: 30 },
          { x: 'TV-MA', y: 80 },
        ],
      },
    ]);

    assert.deepEqual(serialized[0].x_labels, ['13', 'PG-13', '18', 'TV-MA']);
    assert.deepEqual(serialized[0].point_labels, ['', 'PG-13', '', '']);
    assert.equal(serialized[0].x_labels.every((v) => typeof v === 'string'), true);
    assert.equal(serialized[0].point_labels.every((v) => typeof v === 'string'), true);
  });

  it('delegates typed arrays, streaming, hover, and destroy cleanly to WASM', () => {
    const { wasm, calls, hoverResult } = createMockWasmChart();
    const chart = new Chart(wasm);

    const xs = new Float64Array([0, 1, 2, 3]);
    const ys = new Float64Array([10, 20, 15, 30]);
    assert.equal(chart.setSeriesTyped('s1', xs, ys, false), true);
    assert.equal(chart.appendPoint('s1', 4, 35, 100), true);
    assert.deepEqual(chart.pointerMove(120, 80), hoverResult);

    chart.destroy();
    // Calls after destroy are safely ignored
    chart.render(true);
    assert.equal(calls.filter((c) => c.method === 'render').length, 0);
    assert.equal(calls.filter((c) => c.method === 'destroy').length, 1);
  });

  it('serializes geo options and GeoFlow destination coordinates (toX/toY)', () => {
    const datasets = serializeDatasetsForSplash([
      {
        id: 'routes',
        label: 'Aviation',
        data: [
          { x: 77.2, y: 28.6, toX: 72.88, toY: 19.08, z: 420, label: 'DEL → BOM' },
          { x: 77.59, y: 12.97, toX: 72.88, toY: 19.08, z: 310, label: 'BLR → BOM' },
        ],
      },
    ]);
    assert.deepEqual(datasets[0].x2, [72.88, 72.88]);
    assert.deepEqual(datasets[0].y2, [19.08, 19.08]);
    assert.deepEqual(datasets[0].z, [420, 310]);

    const opts = serializeChartOptionsForSplash(
      {
        type: 'choropleth',
        geo: { map: 'india', projection: 'mercator', showGraticule: true },
      },
      '{"type":"Topology"}'
    );
    assert.equal(opts.chart_type, 'choropleth');
    const geo = opts.geo as Record<string, unknown>;
    assert.equal(geo.map, 'india');
    assert.equal(geo.projection, 'mercator');
    assert.equal(geo.show_graticule, true);
    assert.equal(geo.topology_json, '{"type":"Topology"}');
  });

  it('lazily loads official India (36 states/UTs), USA (51), and World (177) TopoJSON presets', async () => {
    clearGeoTopologyCache();

    const indiaRaw = await resolveGeoTopology({ map: 'india' });
    const india = JSON.parse(indiaRaw);
    assert.equal(india.type, 'Topology');
    assert.equal(india.objects.states.geometries.length, 36);
    const indiaIds = new Set(india.objects.states.geometries.map((g: { id: string }) => g.id));
    assert.equal(indiaIds.has('JK'), true);
    assert.equal(indiaIds.has('LA'), true);
    assert.equal(indiaIds.has('MH'), true);
    assert.equal(indiaIds.has('KA'), true);
    assert.equal(indiaIds.has('TN'), true);

    const usaRaw = await resolveGeoTopology({ map: 'usa' });
    const usa = JSON.parse(usaRaw);
    assert.equal(usa.objects.states.geometries.length, 51);

    const worldRaw = await resolveGeoTopology({ map: 'world' });
    const world = JSON.parse(worldRaw);
    assert.equal(world.objects.countries.geometries.length, 177);
  });
});
