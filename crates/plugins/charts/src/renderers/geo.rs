use std::collections::HashMap;

use crate::config::{contrast_border, format_compact_number, parse_hex_rgba};
use crate::geo::{GeoTopology, GeoViewport};
use crate::renderers::{
    contrast_text_on_fill, AnimatedMark, HitShape, HitTarget, SeriesRenderContext,
    SeriesRenderOutput, SeriesRenderer,
};
use crate::scales::ScaleColor;
use crate::scene_sink::{ChartSceneSink, PathOp, ShapeStyle};
use crate::types::{
    ChartType, GeoConfig, HorizontalAlign, Rect, LAYER_SERIES, LAYER_SERIES_LABELS,
};

fn default_land_fill(is_light_surface: bool) -> [f32; 4] {
    if is_light_surface {
        parse_hex_rgba("#e2e8f0")
    } else {
        parse_hex_rgba("#1e293b")
    }
}

fn default_border_stroke(is_light_surface: bool) -> [f32; 4] {
    if is_light_surface {
        parse_hex_rgba("#94a3b8")
    } else {
        parse_hex_rgba("#475569")
    }
}

fn default_graticule_stroke(is_light_surface: bool) -> [f32; 4] {
    if is_light_surface {
        parse_hex_rgba("#cbd5e188")
    } else {
        parse_hex_rgba("#33415566")
    }
}

fn project_ring(ring: &[(f64, f64)], vp: &GeoViewport) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(ring.len());
    for &(lon, lat) in ring {
        if let Some(pt) = vp.project(lon, lat) {
            out.push(pt);
        }
    }
    out
}

fn rings_to_path_ops(rings: &[Vec<(f32, f32)>]) -> Vec<PathOp> {
    let mut ops = Vec::new();
    for ring in rings {
        if ring.len() < 3 {
            continue;
        }
        ops.push(PathOp::MoveTo(ring[0].0, ring[0].1));
        for &(x, y) in &ring[1..] {
            ops.push(PathOp::LineTo(x, y));
        }
        ops.push(PathOp::LineTo(ring[0].0, ring[0].1));
    }
    ops
}

fn compute_rings_bounds(rings: &[Vec<(f32, f32)>]) -> Rect {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for ring in rings {
        for &(x, y) in ring {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if !min_x.is_finite() {
        return Rect::default();
    }
    Rect::new(min_x, min_y, (max_x - min_x).max(1.0), (max_y - min_y).max(1.0))
}

fn render_graticule(
    sink: &mut dyn ChartSceneSink,
    vp: &GeoViewport,
    is_light_surface: bool,
    out: &mut SeriesRenderOutput,
) {
    let style = ShapeStyle {
        stroke: default_graticule_stroke(is_light_surface),
        stroke_width: 0.6,
        opacity: 0.55,
        layer: LAYER_SERIES,
        ..ShapeStyle::default()
    };
    for line in vp.graticule_lines() {
        if line.len() < 2 {
            continue;
        }
        let mut ops = Vec::with_capacity(line.len());
        ops.push(PathOp::MoveTo(line[0].0, line[0].1));
        for &(x, y) in &line[1..] {
            ops.push(PathOp::LineTo(x, y));
        }
        let slot = sink.create_path(&ops, false, style);
        out.slots.push(slot);
    }
}

fn render_base_map(
    sink: &mut dyn ChartSceneSink,
    topology: &GeoTopology,
    vp: &GeoViewport,
    geo: &GeoConfig,
    is_light_surface: bool,
    out: &mut SeriesRenderOutput,
) {
    if geo.show_graticule {
        render_graticule(sink, vp, is_light_surface, out);
    }
    let land = geo
        .land_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or_else(|| default_land_fill(is_light_surface));
    let border = geo
        .border_color
        .as_deref()
        .map(parse_hex_rgba)
        .unwrap_or_else(|| default_border_stroke(is_light_surface));

    let style = ShapeStyle {
        fill: land,
        stroke: border,
        stroke_width: geo.border_width.max(0.25),
        opacity: 1.0,
        layer: LAYER_SERIES,
        material: None,
    };

    for feat in &topology.features {
        let projected: Vec<Vec<(f32, f32)>> = feat
            .polygons
            .iter()
            .map(|r| project_ring(r, vp))
            .filter(|r| r.len() >= 3)
            .collect();
        if projected.is_empty() {
            continue;
        }
        let ops = rings_to_path_ops(&projected);
        if !ops.is_empty() {
            let slot = sink.create_path(&ops, true, style);
            out.slots.push(slot);
        }
    }
}

/// Returns `true` if `dataset_index` is the first visible dataset in `all_datasets`.
fn is_first_visible_dataset(ctx: &SeriesRenderContext<'_>) -> bool {
    ctx.all_datasets
        .iter()
        .enumerate()
        .find(|(_, d)| d.visible && !d.is_empty())
        .is_none_or(|(idx, _)| idx == ctx.dataset_index)
}

/// Choropleth map renderer: fills each matched region polygon via `ScaleColor`,
/// draws unmatched regions in theme-aware `land_color`, and emits exact polygon hit-targets.
pub struct ChoroplethSeriesRenderer;

impl SeriesRenderer for ChoroplethSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::Choropleth
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        // Choropleth aggregates on the first visible dataset
        if !is_first_visible_dataset(ctx) {
            return out;
        }
        let Some(topology) = ctx.geo_topology else {
            return out;
        };
        if topology.is_empty() {
            return out;
        }

        let default_geo = GeoConfig::default();
        let geo = ctx.geo.unwrap_or(&default_geo);
        let proj = geo.effective_projection();
        let vp = GeoViewport::fit(topology, proj, ctx.plot_area, 8.0);

        if geo.show_graticule {
            render_graticule(sink, &vp, ctx.is_light_surface, &mut out);
        }

        // Map feature_index -> (dataset_index, point_index, value, optional custom label, optional point color)
        let mut matched: HashMap<usize, (usize, usize, f64, Option<String>, Option<[f32; 4]>)> =
            HashMap::new();
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;

        for (ds_idx, ds) in ctx.all_datasets.iter().enumerate() {
            if !ds.visible {
                continue;
            }
            for i in 0..ds.len() {
                let val = ds.y[i];
                if !val.is_finite() {
                    continue;
                }
                let key = ds
                    .x_label(i)
                    .or_else(|| ds.point_label(i))
                    .unwrap_or("");
                if let Some(feat_idx) = topology.find_feature_index(key) {
                    let p_color = ds.point_colors.get(i).and_then(|c| *c);
                    let p_label = ds.point_label(i).map(|s| s.to_string());
                    matched.insert(feat_idx, (ds_idx, i, val, p_label, p_color));
                    min_v = min_v.min(val);
                    max_v = max_v.max(val);
                }
            }
        }

        if let Some((d0, d1)) = geo.color_domain {
            min_v = d0;
            max_v = d1;
        }
        if !min_v.is_finite() || !max_v.is_finite() {
            min_v = 0.0;
            max_v = 100.0;
        } else if (max_v - min_v).abs() <= 1e-9 {
            max_v = min_v + 1.0;
        }

        let color_scale = ScaleColor::from_hex_stops((min_v, max_v), ctx.color_scale);
        let land_fill = geo
            .land_color
            .as_deref()
            .map(parse_hex_rgba)
            .unwrap_or_else(|| default_land_fill(ctx.is_light_surface));
        let border_stroke = geo
            .border_color
            .as_deref()
            .map(parse_hex_rgba)
            .unwrap_or_else(|| default_border_stroke(ctx.is_light_surface));

        let total_feats = topology.features.len().max(1);
        for (feat_idx, feat) in topology.features.iter().enumerate() {
            let projected: Vec<Vec<(f32, f32)>> = feat
                .polygons
                .iter()
                .map(|r| project_ring(r, &vp))
                .filter(|r| r.len() >= 3)
                .collect();
            if projected.is_empty() {
                continue;
            }
            let ops = rings_to_path_ops(&projected);
            if ops.is_empty() {
                continue;
            }

            let entry = matched.get(&feat_idx);
            let fill = match entry {
                Some(&(_, _, _, _, Some(explicit))) => explicit,
                Some(&(_, _, val, _, None)) => color_scale.map(val),
                None => land_fill,
            };

            let style = ShapeStyle {
                fill,
                stroke: border_stroke,
                stroke_width: geo.border_width.max(0.35),
                opacity: ctx.dataset.opacity.clamp(0.0, 1.0),
                layer: LAYER_SERIES,
                material: ctx.dataset.material.or(ctx.series_material),
            };
            let slot = sink.create_path(&ops, true, style);
            out.slots.push(slot);

            let bounds = compute_rings_bounds(&projected);
            let centroid_px = vp
                .project(feat.centroid.0, feat.centroid.1)
                .unwrap_or((bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5));

            if let Some(&(ds_idx, pt_idx, val, ref custom_lbl, _)) = entry {
                let stagger = (feat_idx as f32 / total_feats as f32) * 0.35;
                out.animated_marks.push(AnimatedMark {
                    slot,
                    target_x: centroid_px.0,
                    target_y: centroid_px.1,
                    target_opacity: style.opacity,
                    stagger_delay: stagger,
                    duration_fraction: Some(0.5),
                    animate_scale_y: false,
                    animate_scale_x: false,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    pivot_px: None,
                });

                if ctx.show_values && bounds.width >= 24.0 && bounds.height >= 14.0 {
                    let lbl_text = if bounds.width >= 44.0 {
                        format!("{} {}", feat.id, format_compact_number(val))
                    } else {
                        feat.id.clone()
                    };
                    let txt_slot = sink.create_text(
                        centroid_px.0,
                        centroid_px.1,
                        &lbl_text,
                        9.0,
                        contrast_text_on_fill(fill),
                        HorizontalAlign::Center,
                        LAYER_SERIES_LABELS,
                        0.0,
                    );
                    out.slots.push(txt_slot);
                }

                let display_name = custom_lbl
                    .clone()
                    .unwrap_or_else(|| feat.name.clone());
                out.hit_targets.push(HitTarget {
                    dataset_index: ds_idx,
                    point_index: pt_idx,
                    x_value: feat_idx as f64,
                    y_value: val,
                    label: Some(display_name),
                    screen_x: centroid_px.0,
                    screen_y: centroid_px.1,
                    bounds,
                    wedge: None,
                    shape: Some(HitShape::Polygon { rings: projected }),
                });
            }
        }

        out
    }
}

/// Geo Scatter / Bubble map renderer: draws a base map once, then projects `(lon, lat)`
/// markers with optional Z-scaled bubble radii and circular hit-testing.
pub struct GeoScatterSeriesRenderer;

impl SeriesRenderer for GeoScatterSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::GeoScatter
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        let Some(topology) = ctx.geo_topology else {
            return out;
        };

        let default_geo = GeoConfig::default();
        let geo = ctx.geo.unwrap_or(&default_geo);
        let proj = geo.effective_projection();
        let vp = GeoViewport::fit(topology, proj, ctx.plot_area, 8.0);

        if is_first_visible_dataset(ctx) {
            render_base_map(sink, topology, &vp, geo, ctx.is_light_surface, &mut out);
        }

        let ds = ctx.dataset;
        let n = ds.len();
        if n == 0 {
            return out;
        }

        // Compute global Z bounds across visible datasets for consistent bubble sizing
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for d in ctx.all_datasets.iter().filter(|d| d.visible) {
            for &zv in &d.z {
                if zv.is_finite() && zv > 0.0 {
                    min_z = min_z.min(zv);
                    max_z = max_z.max(zv);
                }
            }
        }
        let has_z = min_z.is_finite() && max_z.is_finite() && !ds.z.is_empty();
        let base_r = ds.point_radius.unwrap_or(5.5).clamp(2.5, 24.0);

        for i in 0..n {
            let lon = ds.x[i];
            let lat = ds.y[i];
            let Some((sx, sy)) = vp.project(lon, lat) else {
                continue;
            };

            let z_val = ds.z.get(i).copied().filter(|v| v.is_finite());
            let r = if has_z {
                if let Some(zv) = z_val {
                    let span = (max_z - min_z).max(1e-9);
                    let t = ((zv - min_z) / span).clamp(0.0, 1.0).sqrt() as f32;
                    5.0 + t * 14.0
                } else {
                    base_r
                }
            } else {
                base_r
            };

            let fill = ds
                .point_colors
                .get(i)
                .and_then(|c| *c)
                .unwrap_or(ds.color);
            let stroke = ds.border_color.unwrap_or_else(|| contrast_border(fill));
            let style = ShapeStyle {
                fill,
                stroke,
                stroke_width: 1.5,
                opacity: (ds.opacity * 0.88).clamp(0.0, 1.0),
                layer: LAYER_SERIES,
                material: ds.material.or(ctx.series_material),
            };

            let slot = sink.create_ellipse(sx, sy, r, r, style);
            out.slots.push(slot);
            out.animated_marks.push(AnimatedMark {
                slot,
                target_x: sx,
                target_y: sy,
                target_opacity: style.opacity,
                stagger_delay: (i as f32 / n.max(1) as f32) * 0.35,
                duration_fraction: Some(0.55),
                animate_scale_y: true,
                animate_scale_x: true,
                anchor_x: 0.0,
                anchor_y: 0.0,
                pivot_px: None,
            });

            let point_lbl = ds
                .point_label(i)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("{:.1}°, {:.1}°", lat, lon));

            if ctx.show_values {
                let txt = sink.create_text(
                    sx,
                    sy - r - 5.0,
                    &point_lbl,
                    9.5,
                    ctx.text_color,
                    HorizontalAlign::Center,
                    LAYER_SERIES_LABELS,
                    0.0,
                );
                out.slots.push(txt);
            }

            let hit_r = r.max(8.0);
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: i,
                x_value: lon,
                y_value: z_val.unwrap_or(lat),
                label: Some(point_lbl),
                screen_x: sx,
                screen_y: sy,
                bounds: Rect::new(sx - hit_r, sy - hit_r, hit_r * 2.0, hit_r * 2.0),
                wedge: None,
                shape: Some(HitShape::Circle {
                    cx: sx,
                    cy: sy,
                    radius: hit_r,
                }),
            });
        }

        out
    }
}

/// Geo Flow / Lines renderer: draws a base map once, then renders curved Bezier arcs
/// connecting `(x[i], y[i]) -> (x2[i], y2[i])` with value-scaled thickness and endpoint markers.
pub struct GeoFlowSeriesRenderer;

impl SeriesRenderer for GeoFlowSeriesRenderer {
    fn chart_type(&self) -> ChartType {
        ChartType::GeoFlow
    }

    fn render(
        &self,
        sink: &mut dyn ChartSceneSink,
        ctx: &SeriesRenderContext<'_>,
    ) -> SeriesRenderOutput {
        let mut out = SeriesRenderOutput::default();
        let Some(topology) = ctx.geo_topology else {
            return out;
        };

        let default_geo = GeoConfig::default();
        let geo = ctx.geo.unwrap_or(&default_geo);
        let proj = geo.effective_projection();
        let vp = GeoViewport::fit(topology, proj, ctx.plot_area, 8.0);

        if is_first_visible_dataset(ctx) {
            render_base_map(sink, topology, &vp, geo, ctx.is_light_surface, &mut out);
        }

        let ds = ctx.dataset;
        let n = ds.len().min(ds.x2.len()).min(ds.y2.len());
        if n == 0 {
            return out;
        }

        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for d in ctx.all_datasets.iter().filter(|d| d.visible) {
            for &zv in &d.z {
                if zv.is_finite() && zv > 0.0 {
                    min_z = min_z.min(zv);
                    max_z = max_z.max(zv);
                }
            }
        }
        let has_z = min_z.is_finite() && max_z.is_finite() && !ds.z.is_empty();

        for i in 0..n {
            let Some((x1, y1)) = vp.project(ds.x[i], ds.y[i]) else {
                continue;
            };
            let Some((x2, y2)) = vp.project(ds.x2[i], ds.y2[i]) else {
                continue;
            };

            let dx = x2 - x1;
            let dy = y2 - y1;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 1.0 {
                continue;
            }

            // Bow the arc upward/perpendicular to the chord proportional to distance
            let mx = (x1 + x2) * 0.5;
            let my = (y1 + y2) * 0.5;
            let mut nx = -dy / dist;
            let mut ny = dx / dist;
            // Prefer bowing visually upward (-y in screen coordinates)
            if ny > 0.0 {
                nx = -nx;
                ny = -ny;
            }
            let bow = (dist * 0.22).clamp(12.0, 72.0);
            let cx = mx + nx * bow;
            let cy = my + ny * bow;

            // Convert quadratic Bezier (P0, Q, P2) to cubic Bezier (P0, C1, C2, P2)
            let cp1_x = x1 + (2.0 / 3.0) * (cx - x1);
            let cp1_y = y1 + (2.0 / 3.0) * (cy - y1);
            let cp2_x = x2 + (2.0 / 3.0) * (cx - x2);
            let cp2_y = y2 + (2.0 / 3.0) * (cy - y2);

            let z_val = ds.z.get(i).copied().filter(|v| v.is_finite());
            let stroke_w = if has_z {
                if let Some(zv) = z_val {
                    let span = (max_z - min_z).max(1e-9);
                    let t = ((zv - min_z) / span).clamp(0.0, 1.0) as f32;
                    1.5 + t * 4.0
                } else {
                    ds.stroke_width.clamp(1.2, 5.0)
                }
            } else {
                ds.stroke_width.clamp(1.2, 5.0)
            };

            let color = ds
                .point_colors
                .get(i)
                .and_then(|c| *c)
                .unwrap_or(ds.color);

            let arc_style = ShapeStyle {
                fill: [0.0, 0.0, 0.0, 0.0],
                stroke: color,
                stroke_width: stroke_w,
                opacity: (ds.opacity * 0.85).clamp(0.0, 1.0),
                layer: LAYER_SERIES,
                material: ds.material.or(ctx.series_material),
            };
            let ops = [
                PathOp::MoveTo(x1, y1),
                PathOp::CubicTo {
                    cp1_x,
                    cp1_y,
                    cp2_x,
                    cp2_y,
                    x: x2,
                    y: y2,
                },
            ];
            let arc_slot = sink.create_path(&ops, false, arc_style);
            out.slots.push(arc_slot);

            // Origin & destination endpoint dots
            let dot_style = ShapeStyle {
                fill: color,
                stroke: contrast_border(color),
                stroke_width: 1.0,
                opacity: ds.opacity.clamp(0.0, 1.0),
                layer: LAYER_SERIES,
                material: None,
            };
            let origin_dot = sink.create_ellipse(x1, y1, 3.2, 3.2, dot_style);
            let dest_dot = sink.create_ellipse(x2, y2, 4.2, 4.2, dot_style);
            out.slots.push(origin_dot);
            out.slots.push(dest_dot);

            out.animated_marks.push(AnimatedMark {
                slot: arc_slot,
                target_x: mx,
                target_y: my,
                target_opacity: arc_style.opacity,
                stagger_delay: (i as f32 / n.max(1) as f32) * 0.4,
                duration_fraction: Some(0.55),
                animate_scale_y: false,
                animate_scale_x: false,
                anchor_x: 0.0,
                anchor_y: 0.0,
                pivot_px: None,
            });

            // Sample polyline points along the quadratic Bezier for accurate hover hit-testing
            let samples = 12usize;
            let mut poly = Vec::with_capacity(samples + 1);
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for s in 0..=samples {
                let t = s as f32 / samples as f32;
                let omt = 1.0 - t;
                let px = omt * omt * x1 + 2.0 * omt * t * cx + t * t * x2;
                let py = omt * omt * y1 + 2.0 * omt * t * cy + t * t * y2;
                min_x = min_x.min(px);
                max_x = max_x.max(px);
                min_y = min_y.min(py);
                max_y = max_y.max(py);
                poly.push((px, py));
            }

            let mid_pt = poly[samples / 2];
            let route_lbl = ds
                .point_label(i)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("Route {}", i + 1));

            if ctx.show_values {
                let val_txt = z_val
                    .map(format_compact_number)
                    .unwrap_or_else(|| route_lbl.clone());
                let txt_slot = sink.create_text(
                    mid_pt.0,
                    mid_pt.1 - 6.0,
                    &val_txt,
                    9.5,
                    ctx.text_color,
                    HorizontalAlign::Center,
                    LAYER_SERIES_LABELS,
                    0.0,
                );
                out.slots.push(txt_slot);
            }

            let tol = (stroke_w * 0.5 + 6.0).max(7.0);
            out.hit_targets.push(HitTarget {
                dataset_index: ctx.dataset_index,
                point_index: i,
                x_value: i as f64,
                y_value: z_val.unwrap_or(dist as f64),
                label: Some(route_lbl),
                screen_x: mid_pt.0,
                screen_y: mid_pt.1,
                bounds: Rect::new(
                    min_x - tol,
                    min_y - tol,
                    (max_x - min_x) + tol * 2.0,
                    (max_y - min_y) + tol * 2.0,
                ),
                wedge: None,
                shape: Some(HitShape::Polyline {
                    points: poly,
                    tolerance: tol,
                }),
            });
        }

        out
    }
}
