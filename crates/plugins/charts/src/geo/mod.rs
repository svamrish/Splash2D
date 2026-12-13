pub mod parser;
pub mod projection;

use std::collections::HashMap;

pub use parser::parse_topology;
pub use projection::{project_raw, GeoViewport};

/// A single geographic region (country, state, union territory, or custom polygon feature).
#[derive(Debug, Clone, PartialEq)]
pub struct GeoFeature {
    pub id: String,
    pub iso2: Option<String>,
    pub name: String,
    pub centroid: (f64, f64),
    /// Outer polygon rings in `(lon_deg, lat_deg)` coordinates.
    pub polygons: Vec<Vec<(f64, f64)>>,
}

/// Parsed geographic topology with O(1) case-insensitive lookup by ID, ISO-2 code, or name.
#[derive(Debug, Clone, Default)]
pub struct GeoTopology {
    pub features: Vec<GeoFeature>,
    lookup: HashMap<String, usize>,
}

impl GeoTopology {
    pub fn new(features: Vec<GeoFeature>) -> Self {
        let mut lookup = HashMap::with_capacity(features.len() * 3);
        for (idx, feat) in features.iter().enumerate() {
            lookup.entry(normalize_key(&feat.id)).or_insert(idx);
            if let Some(ref iso2) = feat.iso2 {
                lookup.entry(normalize_key(iso2)).or_insert(idx);
            }
            lookup.entry(normalize_key(&feat.name)).or_insert(idx);
        }
        Self { features, lookup }
    }

    pub fn is_empty(&self) -> bool {
        self.features.is_empty()
    }

    /// Resolves a region identifier (ISO-A3, ISO-A2, state postal code, or full name) to its feature index.
    pub fn find_feature_index(&self, key: &str) -> Option<usize> {
        self.lookup.get(&normalize_key(key)).copied()
    }
}

#[inline]
fn normalize_key(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}
