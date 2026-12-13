use std::f64::consts::FRAC_PI_4;

use crate::geo::GeoTopology;
use crate::types::{GeoProjection, Rect};

/// Projects geographic `(lon_deg, lat_deg)` into unscaled planar `(x, y)` coordinates
/// where `+x` points East and `+y` points South (screen Y-down convention).
pub fn project_raw(lon_deg: f64, lat_deg: f64, projection: GeoProjection) -> Option<(f64, f64)> {
    if !lon_deg.is_finite() || !lat_deg.is_finite() {
        return None;
    }
    match projection {
        GeoProjection::Equirectangular => {
            Some((lon_deg.to_radians(), -lat_deg.to_radians()))
        }
        GeoProjection::Mercator => {
            let lat_clamped = lat_deg.clamp(-82.0, 82.0).to_radians();
            let x = lon_deg.to_radians();
            let y = -((FRAC_PI_4 + lat_clamped * 0.5).tan().ln());
            Some((x, y))
        }
        GeoProjection::NaturalEarth => {
            // Šavrič's Natural Earth 5th-order polynomial projection
            let lam = lon_deg.to_radians();
            let phi = lat_deg.clamp(-90.0, 90.0).to_radians();
            let phi2 = phi * phi;
            let phi4 = phi2 * phi2;
            let x = lam
                * (0.8707
                    + phi2
                        * (-0.131979
                            + phi2 * (-0.013791 + phi4 * (0.003971 * phi2 - 0.001529 * phi4))));
            let y = -(phi
                * (1.007226
                    + phi2
                        * (0.015085
                            + phi4 * (-0.044475 + 0.028874 * phi2 - 0.005916 * phi4))));
            Some((x, y))
        }
        GeoProjection::AlbersUsa => Some(project_albers_usa(lon_deg, lat_deg)),
    }
}

/// Albers Equal-Area Conic projection returning planar `(x, y)` with `+y` pointing South.
fn albers_conic(
    lon_deg: f64,
    lat_deg: f64,
    lon0_deg: f64,
    lat0_deg: f64,
    phi1_deg: f64,
    phi2_deg: f64,
) -> (f64, f64) {
    let lon = lon_deg.to_radians();
    let lat = lat_deg.to_radians();
    let lon0 = lon0_deg.to_radians();
    let lat0 = lat0_deg.to_radians();
    let phi1 = phi1_deg.to_radians();
    let phi2 = phi2_deg.to_radians();

    let n = 0.5 * (phi1.sin() + phi2.sin());
    let c = phi1.cos().powi(2) + 2.0 * n * phi1.sin();
    let rho0 = (c - 2.0 * n * lat0.sin()).max(0.0).sqrt() / n;
    let rho = (c - 2.0 * n * lat.sin()).max(0.0).sqrt() / n;
    let theta = n * (lon - lon0);

    let x = rho * theta.sin();
    let y = -(rho0 - rho * theta.cos());
    (x, y)
}

/// Composite Albers USA projection placing Alaska and Hawaii insets cleanly below CONUS.
fn project_albers_usa(lon_deg: f64, lat_deg: f64) -> (f64, f64) {
    if lat_deg > 50.0 && (lon_deg < -125.0 || lon_deg > 170.0) {
        // Alaska (wrap Aleutians across antimeridian)
        let adj_lon = if lon_deg > 0.0 { lon_deg - 360.0 } else { lon_deg };
        let (ax, ay) = albers_conic(adj_lon, lat_deg, -154.0, 50.0, 55.0, 65.0);
        (ax * 0.35 - 0.30, ay * 0.35 + 0.21)
    } else if lat_deg < 25.0 && lon_deg < -150.0 {
        // Hawaii
        let (hx, hy) = albers_conic(lon_deg, lat_deg, -157.0, 20.0, 8.0, 18.0);
        (hx * 1.0 - 0.12, hy * 1.0 + 0.24)
    } else {
        // Contiguous US (CONUS)
        albers_conic(lon_deg, lat_deg, -96.0, 37.5, 29.5, 45.5)
    }
}

/// Aspect-preserving viewport mapping projected planar coordinates into `plot_area`.
#[derive(Debug, Clone, Copy)]
pub struct GeoViewport {
    pub projection: GeoProjection,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub bounds_lon: (f64, f64),
    pub bounds_lat: (f64, f64),
}

impl GeoViewport {
    /// Fits `topology` uniformly inside `plot_area` with `padding` px on each side.
    pub fn fit(
        topology: &GeoTopology,
        projection: GeoProjection,
        plot_area: Rect,
        padding: f32,
    ) -> Self {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut min_lon = f64::INFINITY;
        let mut max_lon = f64::NEG_INFINITY;
        let mut min_lat = f64::INFINITY;
        let mut max_lat = f64::NEG_INFINITY;

        for feat in &topology.features {
            for ring in &feat.polygons {
                for &(lon, lat) in ring {
                    if let Some((px, py)) = project_raw(lon, lat, projection) {
                        min_x = min_x.min(px);
                        max_x = max_x.max(px);
                        min_y = min_y.min(py);
                        max_y = max_y.max(py);
                        min_lon = min_lon.min(lon);
                        max_lon = max_lon.max(lon);
                        min_lat = min_lat.min(lat);
                        max_lat = max_lat.max(lat);
                    }
                }
            }
        }

        if !min_x.is_finite() || !max_x.is_finite() {
            // Fallback to world bounds when topology is empty
            let (x0, y0) = project_raw(-180.0, 80.0, projection).unwrap_or((-3.0, -1.5));
            let (x1, y1) = project_raw(180.0, -60.0, projection).unwrap_or((3.0, 1.5));
            min_x = x0.min(x1);
            max_x = x0.max(x1);
            min_y = y0.min(y1);
            max_y = y0.max(y1);
            min_lon = -180.0;
            max_lon = 180.0;
            min_lat = -60.0;
            max_lat = 80.0;
        }

        let span_x = (max_x - min_x).max(1e-6);
        let span_y = (max_y - min_y).max(1e-6);
        let pad = padding.max(0.0) as f64;
        let avail_w = (plot_area.width as f64 - pad * 2.0).max(8.0);
        let avail_h = (plot_area.height as f64 - pad * 2.0).max(8.0);
        let scale = (avail_w / span_x).min(avail_h / span_y);

        let drawn_w = span_x * scale;
        let drawn_h = span_y * scale;
        let offset_x = plot_area.x as f64 + (plot_area.width as f64 - drawn_w) * 0.5 - min_x * scale;
        let offset_y =
            plot_area.y as f64 + (plot_area.height as f64 - drawn_h) * 0.5 - min_y * scale;

        Self {
            projection,
            scale,
            offset_x,
            offset_y,
            bounds_lon: (min_lon, max_lon),
            bounds_lat: (min_lat, max_lat),
        }
    }

    #[inline]
    pub fn project(&self, lon_deg: f64, lat_deg: f64) -> Option<(f32, f32)> {
        let (px, py) = project_raw(lon_deg, lat_deg, self.projection)?;
        let sx = (px * self.scale + self.offset_x) as f32;
        let sy = (py * self.scale + self.offset_y) as f32;
        if sx.is_finite() && sy.is_finite() {
            Some((sx, sy))
        } else {
            None
        }
    }

    /// Generates graticule polylines (meridians & parallels) clipped to the viewport's geographic extent.
    pub fn graticule_lines(&self) -> Vec<Vec<(f32, f32)>> {
        let lon_span = (self.bounds_lon.1 - self.bounds_lon.0).abs();
        let step = if lon_span > 180.0 {
            30.0
        } else if lon_span > 60.0 {
            10.0
        } else {
            5.0
        };

        let lon_min = (self.bounds_lon.0 / step).floor() * step;
        let lon_max = (self.bounds_lon.1 / step).ceil() * step;
        let lat_min = ((self.bounds_lat.0 / step).floor() * step).max(-80.0);
        let lat_max = ((self.bounds_lat.1 / step).ceil() * step).min(80.0);

        let mut lines = Vec::new();

        // Meridians (constant longitude)
        let mut lon = lon_min;
        while lon <= lon_max + 1e-6 {
            let mut pts = Vec::new();
            let samples = 24;
            for i in 0..=samples {
                let lat = lat_min + (lat_max - lat_min) * (i as f64 / samples as f64);
                if let Some(p) = self.project(lon, lat) {
                    pts.push(p);
                }
            }
            if pts.len() >= 2 {
                lines.push(pts);
            }
            lon += step;
        }

        // Parallels (constant latitude)
        let mut lat = lat_min;
        while lat <= lat_max + 1e-6 {
            let mut pts = Vec::new();
            let samples = 36;
            for i in 0..=samples {
                let lon_s = lon_min + (lon_max - lon_min) * (i as f64 / samples as f64);
                if let Some(p) = self.project(lon_s, lat) {
                    pts.push(p);
                }
            }
            if pts.len() >= 2 {
                lines.push(pts);
            }
            lat += step;
        }

        lines
    }
}
