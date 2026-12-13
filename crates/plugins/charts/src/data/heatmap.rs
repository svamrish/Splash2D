use indexmap::IndexMap;

use crate::data::ChartDataset;

/// Single resolved cell in a 2D [`HeatmapMatrix`].
#[derive(Debug, Clone)]
pub struct HeatmapCell {
    pub col_index: usize,
    pub row_index: usize,
    pub col_label: String,
    pub row_label: String,
    pub display_label: String,
    pub value: f64,
    pub dataset_index: usize,
    pub point_index: usize,
    pub color_override: Option<[f32; 4]>,
}

/// Canonical 2D heatmap matrix computed entirely inside `splash2d-charts`.
///
/// Supports three input shapes automatically:
/// 1. Explicit 2D `(x, y_label, z/y)` points in one or more datasets.
/// 2. Multi-series datasets (columns = X categories, rows = dataset labels).
/// 3. Single 1D dataset without `y_label`s — folded into a balanced 2D grid so
///    it never degenerates into a single row of bar-like vertical strips.
#[derive(Debug, Clone)]
pub struct HeatmapMatrix {
    pub cols: Vec<String>,
    pub rows: Vec<String>,
    /// Row-major grid `cells[row][col]`.
    pub cells: Vec<Vec<Option<HeatmapCell>>>,
    pub min_val: f64,
    pub max_val: f64,
    pub metric_label: String,
    /// `true` when 1D input was auto-folded into a 2D tile grid (axis ticks suppressed).
    pub is_folded_grid: bool,
}

impl HeatmapMatrix {
    pub fn from_datasets(datasets: &[ChartDataset]) -> Self {
        let visible: Vec<(usize, &ChartDataset)> = datasets
            .iter()
            .enumerate()
            .filter(|(_, d)| d.visible && !d.is_empty())
            .collect();

        if visible.is_empty() {
            return Self {
                cols: vec!["A".into()],
                rows: vec!["Row 1".into()],
                cells: vec![vec![None]],
                min_val: 0.0,
                max_val: 1.0,
                metric_label: String::new(),
                is_folded_grid: false,
            };
        }

        let metric_label = visible
            .iter()
            .find_map(|(_, d)| {
                let trimmed = d.label.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_string())
            })
            .unwrap_or_default();

        let has_explicit_y_labels = visible
            .iter()
            .any(|(_, d)| (0..d.len()).any(|i| d.y_label(i).is_some()));

        // Case 3: Single 1D dataset without explicit y_labels -> fold into a balanced 2D tile grid
        if visible.len() == 1 && !has_explicit_y_labels {
            let (ds_idx, ds) = visible[0];
            let n = ds.len();
            if n >= 4 {
                return Self::from_1d_folded(ds_idx, ds, metric_label);
            }
        }

        // Cases 1 & 2: True 2D matrix (explicit y_labels or multi-series rows)
        let mut col_map: IndexMap<String, usize> = IndexMap::new();
        let mut row_map: IndexMap<String, usize> = IndexMap::new();

        for (_, ds) in &visible {
            for i in 0..ds.len() {
                let x_key = Self::point_x_key(ds, i);
                let next_c = col_map.len();
                col_map.entry(x_key).or_insert(next_c);

                let y_key = ds
                    .y_label(i)
                    .map(str::to_string)
                    .unwrap_or_else(|| ds.label.clone());
                let next_r = row_map.len();
                row_map.entry(y_key).or_insert(next_r);
            }
        }

        let cols: Vec<String> = col_map.keys().cloned().collect();
        let rows: Vec<String> = row_map.keys().cloned().collect();
        let mut cells: Vec<Vec<Option<HeatmapCell>>> = vec![vec![None; cols.len()]; rows.len()];

        // Accumulate duplicate (row, col) entries by summing intensity
        for &(ds_idx, ds) in &visible {
            for i in 0..ds.len() {
                let val = ds.z_or_y(i);
                if !val.is_finite() {
                    continue;
                }
                let x_key = Self::point_x_key(ds, i);
                let y_key = ds
                    .y_label(i)
                    .map(str::to_string)
                    .unwrap_or_else(|| ds.label.clone());
                let Some(&c_idx) = col_map.get(&x_key) else {
                    continue;
                };
                let Some(&r_idx) = row_map.get(&y_key) else {
                    continue;
                };

                let color_override = ds.point_colors.get(i).and_then(|c| *c);
                match &mut cells[r_idx][c_idx] {
                    Some(existing) => {
                        existing.value += val;
                        if color_override.is_some() {
                            existing.color_override = color_override;
                        }
                    }
                    slot @ None => {
                        let display_label = format!("{} × {}", x_key, y_key);
                        *slot = Some(HeatmapCell {
                            col_index: c_idx,
                            row_index: r_idx,
                            col_label: x_key,
                            row_label: y_key,
                            display_label,
                            value: val,
                            dataset_index: ds_idx,
                            point_index: i,
                            color_override,
                        });
                    }
                }
            }
        }

        let (min_val, max_val) = Self::compute_domain(&cells);

        Self {
            cols,
            rows,
            cells,
            min_val,
            max_val,
            metric_label,
            is_folded_grid: false,
        }
    }

    fn from_1d_folded(ds_idx: usize, ds: &ChartDataset, metric_label: String) -> Self {
        let n = ds.len();
        let n_cols = ((n as f32 * 1.5).sqrt().ceil() as usize).clamp(2, n);
        let n_rows = n.div_ceil(n_cols).max(1);

        let cols: Vec<String> = (1..=n_cols).map(|c| format!("C{c}")).collect();
        let rows: Vec<String> = (1..=n_rows).map(|r| format!("R{r}")).collect();
        let mut cells: Vec<Vec<Option<HeatmapCell>>> = vec![vec![None; n_cols]; n_rows];

        for i in 0..n {
            let val = ds.z_or_y(i);
            if !val.is_finite() {
                continue;
            }
            let r_idx = i / n_cols;
            let c_idx = i % n_cols;
            let item_label = ds
                .point_label(i)
                .or_else(|| ds.x_label(i))
                .map(str::to_string)
                .unwrap_or_else(|| format!("{}", ds.x[i]));
            cells[r_idx][c_idx] = Some(HeatmapCell {
                col_index: c_idx,
                row_index: r_idx,
                col_label: cols[c_idx].clone(),
                row_label: rows[r_idx].clone(),
                display_label: item_label,
                value: val,
                dataset_index: ds_idx,
                point_index: i,
                color_override: ds.point_colors.get(i).and_then(|c| *c),
            });
        }

        let (min_val, max_val) = Self::compute_domain(&cells);

        Self {
            cols,
            rows,
            cells,
            min_val,
            max_val,
            metric_label,
            is_folded_grid: true,
        }
    }

    #[inline]
    fn point_x_key(ds: &ChartDataset, idx: usize) -> String {
        ds.x_label(idx)
            .map(str::to_string)
            .unwrap_or_else(|| format!("{}", ds.x[idx]))
    }

    fn compute_domain(cells: &[Vec<Option<HeatmapCell>>]) -> (f64, f64) {
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for row in cells {
            for cell in row.iter().flatten() {
                if cell.value.is_finite() {
                    min_v = min_v.min(cell.value);
                    max_v = max_v.max(cell.value);
                }
            }
        }
        if !min_v.is_finite() || !max_v.is_finite() {
            (0.0, 1.0)
        } else {
            (min_v, max_v)
        }
    }
}
