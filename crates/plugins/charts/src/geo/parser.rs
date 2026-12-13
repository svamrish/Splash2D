use serde_json::Value;

use crate::geo::{GeoFeature, GeoTopology};

/// Parses either a **TopoJSON v1 `Topology`** or a **GeoJSON `FeatureCollection`** into a
/// normalized [`GeoTopology`]. Keeps `splash2d-charts` 100% geometry-agnostic (0 KB embedded maps).
pub fn parse_topology(json_str: &str, topo_object: Option<&str>) -> Result<GeoTopology, String> {
    let root: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid geo JSON: {e}"))?;
    let kind = root
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();

    match kind {
        "Topology" => parse_topojson(&root, topo_object),
        "FeatureCollection" => parse_geojson(&root),
        other => Err(format!(
            "Unsupported geo JSON type '{other}' (expected 'Topology' or 'FeatureCollection')"
        )),
    }
}

fn parse_geojson(root: &Value) -> Result<GeoTopology, String> {
    let features_arr = root
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| "GeoJSON FeatureCollection missing 'features' array".to_string())?;

    let mut features = Vec::with_capacity(features_arr.len());
    for (idx, feat_val) in features_arr.iter().enumerate() {
        let Some(geom) = feat_val.get("geometry") else {
            continue;
        };
        let polygons = extract_geojson_polygons(geom);
        if polygons.is_empty() {
            continue;
        }
        let (id, iso2, name) = extract_feature_metadata(feat_val, idx);
        let centroid = compute_feature_centroid(&polygons);
        features.push(GeoFeature {
            id,
            iso2,
            name,
            centroid,
            polygons,
        });
    }

    Ok(GeoTopology::new(features))
}

fn extract_geojson_polygons(geom: &Value) -> Vec<Vec<(f64, f64)>> {
    let gtype = geom.get("type").and_then(Value::as_str).unwrap_or_default();
    let Some(coords) = geom.get("coordinates").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut rings = Vec::new();
    match gtype {
        "Polygon" => {
            if let Some(outer) = coords.first().and_then(Value::as_array) {
                let ring = parse_ring_coords(outer);
                if ring.len() >= 3 {
                    rings.extend(split_antimeridian_ring(ring));
                }
            }
        }
        "MultiPolygon" => {
            for poly in coords {
                if let Some(poly_rings) = poly.as_array() {
                    if let Some(outer) = poly_rings.first().and_then(Value::as_array) {
                        let ring = parse_ring_coords(outer);
                        if ring.len() >= 3 {
                            rings.extend(split_antimeridian_ring(ring));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    rings
}

fn parse_ring_coords(arr: &[Value]) -> Vec<(f64, f64)> {
    let mut pts = Vec::with_capacity(arr.len());
    for pt in arr {
        if let Some(pair) = pt.as_array() {
            if pair.len() >= 2 {
                if let (Some(lon), Some(lat)) = (pair[0].as_f64(), pair[1].as_f64()) {
                    if lon.is_finite() && lat.is_finite() {
                        pts.push((lon, lat));
                    }
                }
            }
        }
    }
    pts
}

fn parse_topojson(root: &Value, topo_object: Option<&str>) -> Result<GeoTopology, String> {
    let (scale, translate) = if let Some(tf) = root.get("transform") {
        let s = tf.get("scale").and_then(Value::as_array);
        let t = tf.get("translate").and_then(Value::as_array);
        let sx = s.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(1.0);
        let sy = s.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(1.0);
        let tx = t.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
        let ty = t.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0);
        ((sx, sy), (tx, ty))
    } else {
        ((1.0, 1.0), (0.0, 0.0))
    };

    let has_transform = root.get("transform").is_some();
    let arcs_val = root
        .get("arcs")
        .and_then(Value::as_array)
        .ok_or_else(|| "TopoJSON missing 'arcs' array".to_string())?;

    // Decode all arcs once into (lon, lat) polylines
    let mut decoded_arcs: Vec<Vec<(f64, f64)>> = Vec::with_capacity(arcs_val.len());
    for arc_val in arcs_val {
        let mut pts = Vec::new();
        if let Some(arc_pts) = arc_val.as_array() {
            let mut acc_x = 0.0_f64;
            let mut acc_y = 0.0_f64;
            for pt in arc_pts {
                if let Some(pair) = pt.as_array() {
                    if pair.len() >= 2 {
                        let px = pair[0].as_f64().unwrap_or(0.0);
                        let py = pair[1].as_f64().unwrap_or(0.0);
                        if has_transform {
                            acc_x += px;
                            acc_y += py;
                            pts.push((acc_x * scale.0 + translate.0, acc_y * scale.1 + translate.1));
                        } else {
                            pts.push((px, py));
                        }
                    }
                }
            }
        }
        decoded_arcs.push(pts);
    }

    let objects = root
        .get("objects")
        .and_then(Value::as_object)
        .ok_or_else(|| "TopoJSON missing 'objects' map".to_string())?;

    let target_obj = if let Some(key) = topo_object {
        objects.get(key)
    } else {
        objects
            .values()
            .find(|v| v.get("type").and_then(Value::as_str) == Some("GeometryCollection"))
            .or_else(|| objects.values().next())
    }
    .ok_or_else(|| "TopoJSON 'objects' is empty".to_string())?;

    let geoms = target_obj
        .get("geometries")
        .and_then(Value::as_array)
        .ok_or_else(|| "TopoJSON object missing 'geometries' array".to_string())?;

    let mut features = Vec::with_capacity(geoms.len());
    for (idx, geom) in geoms.iter().enumerate() {
        let gtype = geom.get("type").and_then(Value::as_str).unwrap_or_default();
        let Some(arc_refs) = geom.get("arcs").and_then(Value::as_array) else {
            continue;
        };

        let mut polygons = Vec::new();
        match gtype {
            "Polygon" => {
                if let Some(outer_refs) = arc_refs.first().and_then(Value::as_array) {
                    let ring = stitch_topo_ring(outer_refs, &decoded_arcs);
                    if ring.len() >= 3 {
                        polygons.extend(split_antimeridian_ring(ring));
                    }
                }
            }
            "MultiPolygon" => {
                for poly in arc_refs {
                    if let Some(poly_rings) = poly.as_array() {
                        if let Some(outer_refs) = poly_rings.first().and_then(Value::as_array) {
                            let ring = stitch_topo_ring(outer_refs, &decoded_arcs);
                            if ring.len() >= 3 {
                                polygons.extend(split_antimeridian_ring(ring));
                            }
                        }
                    }
                }
            }
            _ => continue,
        }

        if polygons.is_empty() {
            continue;
        }
        let (id, iso2, name) = extract_feature_metadata(geom, idx);
        let centroid = compute_feature_centroid(&polygons);
        features.push(GeoFeature {
            id,
            iso2,
            name,
            centroid,
            polygons,
        });
    }

    Ok(GeoTopology::new(features))
}

fn stitch_topo_ring(arc_indices: &[Value], decoded_arcs: &[Vec<(f64, f64)>]) -> Vec<(f64, f64)> {
    let mut ring = Vec::new();
    for idx_val in arc_indices {
        let Some(raw) = idx_val.as_i64() else {
            continue;
        };
        let (arc_idx, reversed) = if raw < 0 {
            ((-raw - 1) as usize, true)
        } else {
            (raw as usize, false)
        };
        let Some(arc) = decoded_arcs.get(arc_idx) else {
            continue;
        };
        if reversed {
            for (i, &pt) in arc.iter().rev().enumerate() {
                if i == 0 && !ring.is_empty() {
                    continue;
                }
                ring.push(pt);
            }
        } else {
            for (i, &pt) in arc.iter().enumerate() {
                if i == 0 && !ring.is_empty() {
                    continue;
                }
                ring.push(pt);
            }
        }
    }
    ring
}

/// Splits a geographic polygon ring that crosses the antimeridian (±180° longitude)
/// into separate rings clipped cleanly to `[-180°, +180°]`, preventing horizontal
/// wraparound artifacts across 2D world projections (e.g. Fiji, Russia's Chukotka
/// peninsula, and Wrangel Island).
///
/// Pole-encircling rings (such as Antarctica, whose unwrapped net longitude delta
/// is ±360°) are left intact.
fn split_antimeridian_ring(ring: Vec<(f64, f64)>) -> Vec<Vec<(f64, f64)>> {
    let mut pts = ring.clone();
    if pts.len() >= 2 {
        let first = pts[0];
        let last = *pts.last().unwrap();
        if (first.0 - last.0).abs() < 1e-9 && (first.1 - last.1).abs() < 1e-9 {
            pts.pop();
        }
    }
    let n = pts.len();
    if n < 3 {
        return vec![ring];
    }

    let has_jump = (0..n).any(|i| (pts[(i + 1) % n].0 - pts[i].0).abs() > 180.0);
    if !has_jump {
        return vec![ring];
    }

    // Unwrap consecutive longitudes so every edge takes the shortest longitudinal path
    let mut unwrapped = Vec::with_capacity(n);
    unwrapped.push(pts[0]);
    for &(lon, lat) in &pts[1..] {
        let prev_lon = unwrapped.last().unwrap().0;
        let mut delta = lon - prev_lon;
        while delta > 180.0 {
            delta -= 360.0;
        }
        while delta < -180.0 {
            delta += 360.0;
        }
        unwrapped.push((prev_lon + delta, lat));
    }

    // Check net longitude winding around the closed ring to detect pole-encircling polygons
    let last_lon = unwrapped[n - 1].0;
    let mut close_delta = pts[0].0 - last_lon;
    while close_delta > 180.0 {
        close_delta -= 360.0;
    }
    while close_delta < -180.0 {
        close_delta += 360.0;
    }
    let net_lon = (last_lon + close_delta) - unwrapped[0].0;
    if net_lon.abs() > 180.0 {
        return vec![ring];
    }

    let mut min_lon = f64::INFINITY;
    let mut max_lon = f64::NEG_INFINITY;
    for &(lon, _) in &unwrapped {
        min_lon = min_lon.min(lon);
        max_lon = max_lon.max(lon);
    }

    let k_min = ((min_lon + 1e-9 + 180.0) / 360.0).floor() as i32;
    let k_max = ((max_lon - 1e-9 + 180.0) / 360.0).floor() as i32;

    let mut result = Vec::new();
    for k in k_min..=k_max {
        let shift = (k as f64) * 360.0;
        let x_min = shift - 180.0;
        let x_max = shift + 180.0;
        let clipped = clip_lon_half_plane(&unwrapped, x_min, true);
        let clipped = clip_lon_half_plane(&clipped, x_max, false);

        let mut shifted: Vec<(f64, f64)> = Vec::with_capacity(clipped.len());
        for (x, y) in clipped {
            let sx = (x - shift).clamp(-180.0, 180.0);
            if let Some(&(px, py)) = shifted.last() {
                if (px - sx).abs() < 1e-9 && (py - y).abs() < 1e-9 {
                    continue;
                }
            }
            shifted.push((sx, y));
        }
        if shifted.len() >= 2 {
            let first = shifted[0];
            let last = *shifted.last().unwrap();
            if (first.0 - last.0).abs() < 1e-9 && (first.1 - last.1).abs() < 1e-9 {
                shifted.pop();
            }
        }
        if shifted.len() >= 3 {
            let (mut lo_x, mut hi_x) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut lo_y, mut hi_y) = (f64::INFINITY, f64::NEG_INFINITY);
            for &(x, y) in &shifted {
                lo_x = lo_x.min(x);
                hi_x = hi_x.max(x);
                lo_y = lo_y.min(y);
                hi_y = hi_y.max(y);
            }
            if (hi_x - lo_x) > 1e-6 && (hi_y - lo_y) > 1e-6 {
                result.push(shifted);
            }
        }
    }

    if result.is_empty() {
        vec![ring]
    } else {
        result
    }
}

/// Sutherland-Hodgman half-plane clip against `x >= bound` (`keep_ge = true`) or `x <= bound`.
fn clip_lon_half_plane(poly: &[(f64, f64)], bound: f64, keep_ge: bool) -> Vec<(f64, f64)> {
    let n = poly.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let in_a = if keep_ge { a.0 >= bound } else { a.0 <= bound };
        let in_b = if keep_ge { b.0 >= bound } else { b.0 <= bound };
        match (in_a, in_b) {
            (true, true) => out.push(b),
            (true, false) => {
                let dx = b.0 - a.0;
                let t = if dx.abs() > 1e-12 { (bound - a.0) / dx } else { 0.0 };
                out.push((bound, a.1 + t * (b.1 - a.1)));
            }
            (false, true) => {
                let dx = b.0 - a.0;
                let t = if dx.abs() > 1e-12 { (bound - a.0) / dx } else { 0.0 };
                out.push((bound, a.1 + t * (b.1 - a.1)));
                out.push(b);
            }
            (false, false) => {}
        }
    }
    out
}

fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn extract_feature_metadata(obj: &Value, idx: usize) -> (String, Option<String>, String) {
    let props = obj.get("properties");
    let prop_str = |keys: &[&str]| -> Option<String> {
        let p = props?;
        for &k in keys {
            if let Some(s) = p.get(k).and_then(value_to_string) {
                return Some(s);
            }
        }
        None
    };

    let id = obj
        .get("id")
        .and_then(value_to_string)
        .or_else(|| prop_str(&["id", "iso_a3", "ISO_A3", "code", "ST_CODE", "postal"]))
        .unwrap_or_else(|| format!("R{}", idx + 1));

    let iso2 = prop_str(&["iso2", "iso_a2", "ISO_A2", "postal", "ST_CODE"]);

    let name = prop_str(&["name", "NAME", "st_nm", "ST_NM", "ADMIN", "label"])
        .unwrap_or_else(|| id.clone());

    (id, iso2, name)
}

/// Computes a visual centroid `(lon, lat)` from the largest polygon ring using the
/// signed-area shoelace formula, falling back to bounding-box center if degenerate.
fn compute_feature_centroid(polygons: &[Vec<(f64, f64)>]) -> (f64, f64) {
    let mut best_area = -1.0_f64;
    let mut best_centroid = (0.0, 0.0);

    for ring in polygons {
        if ring.len() < 3 {
            continue;
        }
        let mut signed_area = 0.0_f64;
        let mut cx = 0.0_f64;
        let mut cy = 0.0_f64;
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        let n = ring.len();
        for i in 0..n {
            let (x0, y0) = ring[i];
            let (x1, y1) = ring[(i + 1) % n];
            let cross = x0 * y1 - x1 * y0;
            signed_area += cross;
            cx += (x0 + x1) * cross;
            cy += (y0 + y1) * cross;
            min_x = min_x.min(x0);
            max_x = max_x.max(x0);
            min_y = min_y.min(y0);
            max_y = max_y.max(y0);
        }

        let abs_area = signed_area.abs() * 0.5;
        let candidate = if abs_area > 1e-9 {
            (cx / (3.0 * signed_area), cy / (3.0 * signed_area))
        } else {
            ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5)
        };

        let weight = if abs_area > 1e-9 {
            abs_area
        } else {
            (max_x - min_x) * (max_y - min_y)
        };
        if weight > best_area {
            best_area = weight;
            best_centroid = candidate;
        }
    }

    best_centroid
}
