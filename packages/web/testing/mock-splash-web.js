export class ShapeRef {}

export class SplashCanvas {
  static async create() {
    return new SplashCanvas();
  }
  is_gpu() {
    return false;
  }
  setBackgroundColor() {}
  set_render_loop_mode() {}
  start_render_loop() {}
  stop_render_loop() {}
  resize() {}
  destroy() {}
}

export class SplashChart {
  set_datasets() {}
  set_series_typed() {
    return true;
  }
  append_point() {
    return true;
  }
  set_dimensions() {}
  set_chart_type() {}
  set_stacked() {}
  set_show_values() {}
  set_border_radius() {}
  set_orientation() {}
  set_geo_config() {}
  toggle_dataset() {
    return true;
  }
  render() {}
  pointer_move() {
    return null;
  }
  pointer_click() {
    return null;
  }
  clear_overlay() {}
  destroy() {}
  free() {}
}

export async function loadWebGlRuntime() {
  return { SplashCanvas, SplashChart, ShapeRef, default: init };
}

export default async function init() {}
