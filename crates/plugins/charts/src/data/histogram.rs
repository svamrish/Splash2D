use crate::data::ChartDataset;
use crate::types::ChartType;

/// Single bin within a [`HistogramSeries`].
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramBin {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub count: usize,
}

impl HistogramBin {
    #[inline]
    pub fn midpoint(&self) -> f64 {
        (self.start + self.end) * 0.5
    }
}

/// Binned frequency distribution for one visible dataset.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramSeries {
    pub dataset_index: usize,
    pub bins: Vec<HistogramBin>,
}

/// Shared-edge histogram binning computed across all visible histogram datasets.
///
/// Using unified bin edges across series allows both overlaid (semi-transparent)
/// and stacked multi-series histograms to align cleanly on the same value axis.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramData {
    pub bin_edges: Vec<f64>,
    pub series: Vec<HistogramSeries>,
    pub domain_x: (f64, f64),
    pub max_count: f64,
}

impl HistogramData {
    /// Computes equal-width histogram bins over finite `y` values from all visible
    /// datasets whose effective chart type matches `ChartType::Histogram` (or all
    /// visible datasets when `default_type == ChartType::Histogram`).
    pub fn from_datasets(
        datasets: &[ChartDataset],
        default_type: ChartType,
        explicit_bins: Option<usize>,
        explicit_domain: Option<(f64, f64)>,
        stacked: bool,
    ) -> Self {
        let visible: Vec<(usize, &ChartDataset)> = datasets
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                d.visible
                    && !d.is_empty()
                    && d.chart_type.unwrap_or(default_type) == ChartType::Histogram
            })
            .collect();

        if visible.is_empty() {
            return Self {
                bin_edges: vec![0.0, 1.0],
                series: Vec::new(),
                domain_x: explicit_domain.unwrap_or((0.0, 1.0)),
                max_count: 1.0,
            };
        }

        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        let mut max_series_len = 0usize;

        for (_, ds) in &visible {
            let mut finite_count = 0usize;
            for &v in ds.y.iter().take(ds.len()) {
                if v.is_finite() {
                    if v < min_v {
                        min_v = v;
                    }
                    if v > max_v {
                        max_v = v;
                    }
                    finite_count += 1;
                }
            }
            if finite_count > max_series_len {
                max_series_len = finite_count;
            }
        }

        if !min_v.is_finite() || !max_v.is_finite() || max_series_len == 0 {
            return Self {
                bin_edges: vec![0.0, 1.0],
                series: Vec::new(),
                domain_x: explicit_domain.unwrap_or((0.0, 1.0)),
                max_count: 1.0,
            };
        }

        let (dom_lo, dom_hi) = match explicit_domain {
            Some((lo, hi)) if lo.is_finite() && hi.is_finite() && (hi - lo).abs() > 1e-12 => {
                (lo.min(hi), lo.max(hi))
            }
            _ => {
                if (max_v - min_v).abs() <= 1e-12 {
                    let half = if min_v.abs() > 1e-9 {
                        (min_v.abs() * 0.1).max(0.5)
                    } else {
                        0.5
                    };
                    (min_v - half, max_v + half)
                } else {
                    (min_v, max_v)
                }
            }
        };

        let bin_count = match explicit_bins.filter(|&b| b > 0) {
            Some(b) => b.clamp(1, 256),
            None => {
                if (max_v - min_v).abs() <= 1e-12 && explicit_domain.is_none() {
                    1
                } else {
                    // Sturges' formula: ceil(log2(n) + 1), clamped to [1, 50]
                    let sturges = ((max_series_len as f64).log2() + 1.0).ceil() as usize;
                    sturges.clamp(1, 50)
                }
            }
        };

        let span = (dom_hi - dom_lo).max(1e-12);
        let bin_width = span / bin_count as f64;
        let mut bin_edges = Vec::with_capacity(bin_count + 1);
        for i in 0..=bin_count {
            if i == bin_count {
                bin_edges.push(dom_hi);
            } else {
                bin_edges.push(dom_lo + i as f64 * bin_width);
            }
        }

        let mut series = Vec::with_capacity(visible.len());
        let mut stacked_totals = vec![0usize; bin_count];
        let mut max_single = 0usize;

        for (ds_idx, ds) in visible {
            let mut counts = vec![0usize; bin_count];
            for &v in ds.y.iter().take(ds.len()) {
                if !v.is_finite() || v < dom_lo || v > dom_hi {
                    continue;
                }
                let raw = ((v - dom_lo) / bin_width).floor() as isize;
                let idx = (raw.max(0) as usize).min(bin_count - 1);
                counts[idx] += 1;
            }

            let mut bins = Vec::with_capacity(bin_count);
            for (b_idx, &count) in counts.iter().enumerate() {
                if count > max_single {
                    max_single = count;
                }
                stacked_totals[b_idx] += count;
                bins.push(HistogramBin {
                    index: b_idx,
                    start: bin_edges[b_idx],
                    end: bin_edges[b_idx + 1],
                    count,
                });
            }

            series.push(HistogramSeries {
                dataset_index: ds_idx,
                bins,
            });
        }

        let is_stacked = stacked && series.len() > 1;
        let max_count_u = if is_stacked {
            stacked_totals.into_iter().max().unwrap_or(0)
        } else {
            max_single
        };

        Self {
            bin_edges,
            series,
            domain_x: (dom_lo, dom_hi),
            max_count: (max_count_u.max(1)) as f64,
        }
    }

    /// Returns the binned series for a specific `dataset_index`, if present.
    pub fn series_for(&self, dataset_index: usize) -> Option<&HistogramSeries> {
        self.series.iter().find(|s| s.dataset_index == dataset_index)
    }

    /// Computes cumulative stacked baseline count for `dataset_index` at `bin_index`.
    pub fn stacked_baseline(&self, dataset_index: usize, bin_index: usize) -> f64 {
        let mut acc = 0usize;
        for s in &self.series {
            if s.dataset_index == dataset_index {
                break;
            }
            if let Some(bin) = s.bins.get(bin_index) {
                acc += bin.count;
            }
        }
        acc as f64
    }
}
