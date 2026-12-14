use splash2d_charts::{
    downsample_lttb_indices, ChartComponent, ChartController, ChartDataset, ChartDimensions,
    ChartLayoutManager, ChartOptions, ChartOrientation, ChartRenderStrategy, ChartSceneSink,
    ChartType, DefaultTextMeasurer, HistogramData, HorizontalAlign, PathOp, RecordingSceneSink,
    Rect, Scale, ScaleCategory, ScaleColor, ScaleLinear, ScaleTime, ShapeStyle, SlotId, StackCache,
    TransitionSpec, LAYER_CARD, LAYER_CHROME, LAYER_OVERLAY, LAYER_SERIES,
};

#[test]
fn linear_time_category_and_color_scales_map_accurately() {
    let mut lin = ScaleLinear::new((0.0, 93.0), (100.0, 0.0));
    lin.nice(5);
    assert!(lin.domain.1 >= 100.0);
    assert!((lin.map_numeric(0.0) - 100.0).abs() < 1e-4);
    assert!(!lin.ticks(5).is_empty());

    let ts = ScaleTime::new((0.0, 120.0), (0.0, 400.0));
    assert_eq!(ts.format_time(75.0), "01:15");
    assert!((ts.map_numeric(60.0) - 200.0).abs() < 1e-3);

    let cat = ScaleCategory::new(vec!["Jan".into(), "Feb".into(), "Mar".into()], (0.0, 300.0));
    assert!(cat.map_category("Feb") > cat.map_category("Jan"));
    assert!(cat.bandwidth().unwrap() > 0.0);

    let clr = ScaleColor::new((0.0, 100.0));
    let low = clr.map(0.0);
    let high = clr.map(100.0);
    assert_ne!(low, high);
}

#[test]
fn lttb_downsampler_and_large_dataset_bounds_scale_cleanly() {
    let n = 100_000usize;
    let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let ys: Vec<f64> = (0..n).map(|i| (i as f64 * 0.01).sin() * 50.0).collect();

    let ds = ChartDataset::from_xy("big", "Big Series", xs.clone(), ys.clone(), 0);
    let ((min_x, max_x), (min_y, max_y)) = ds.bounds().expect("bounds");
    assert_eq!(min_x, 0.0);
    assert_eq!(max_x, (n - 1) as f64);
    assert!(min_y < -49.0 && max_y > 49.0);

    let sampled = downsample_lttb_indices(&xs, &ys, 500);
    assert_eq!(sampled.len(), 500);
    assert_eq!(sampled[0], 0);
    assert_eq!(*sampled.last().unwrap(), n - 1);
}

#[test]
fn stack_cache_computes_cumulative_baselines_in_linear_time() {
    let mut d1 = ChartDataset::from_xy("a", "A", vec![0.0, 1.0], vec![10.0, 20.0], 0);
    let mut d2 = ChartDataset::from_xy("b", "B", vec![0.0, 1.0], vec![15.0, 5.0], 1);
    d1.chart_type = Some(ChartType::Bar);
    d2.chart_type = Some(ChartType::Bar);

    let cache = StackCache::compute(&[d1, d2], ChartType::Bar, true);
    assert_eq!(cache.baselines[0], vec![0.0, 0.0]);
    assert_eq!(cache.baselines[1], vec![10.0, 20.0]);
    assert_eq!(cache.max_positive, 25.0);
}

#[test]
fn chart_controller_enforces_four_layers_atomic_batching_and_inplace_animation() {
    let opts = ChartOptions {
        title: Some("Quarterly Revenue".into()),
        chart_type: ChartType::Bar,
        animated: true,
        animation_duration_ms: 500.0,
        ..Default::default()
    };

    let mut ctrl = ChartController::new(opts);
    ctrl.set_datasets(vec![ChartDataset::from_xy(
        "rev",
        "Revenue",
        vec![0.0, 1.0, 2.0, 3.0],
        vec![40.0, 75.0, 55.0, 90.0],
        0,
    )]);

    let mut sink = RecordingSceneSink::new();
    ctrl.render(&mut sink, true);

    assert_eq!(sink.batch_begins, 1);
    assert_eq!(sink.batch_commits, 1);
    assert_eq!(sink.count_on_layer(LAYER_CARD), 1);
    assert!(sink.count_on_layer(LAYER_CHROME) > 0);
    assert_eq!(sink.count_on_layer(LAYER_SERIES), 4);
    assert_eq!(sink.count_on_layer(LAYER_OVERLAY), 0);

    // Scheduled 4 native Splash one-shot transitions (1 per bar) with zero custom animator loop
    assert_eq!(sink.transitions_scheduled, 4);
}

#[test]
fn streaming_within_domain_keeps_static_chrome_untouched() {
    let mut opts = ChartOptions {
        chart_type: ChartType::Line,
        animated: false,
        ..Default::default()
    };
    opts.x_axis.domain = Some((0.0, 100.0));
    opts.y_axis.domain = Some((0.0, 100.0));

    let mut ctrl = ChartController::new(opts);
    ctrl.set_datasets(vec![ChartDataset::from_xy(
        "stream",
        "Telemetry",
        vec![0.0, 10.0, 20.0],
        vec![20.0, 30.0, 25.0],
        0,
    )]);

    let mut sink = RecordingSceneSink::new();
    ctrl.render(&mut sink, false);
    let initial_card_slots: Vec<_> = sink
        .active_slots
        .iter()
        .filter(|(_, &(l, _))| l == LAYER_CARD || l == LAYER_CHROME)
        .map(|(&id, _)| id)
        .collect();

    assert!(ctrl.append_point(&mut sink, "stream", 30.0, 40.0, Some(50)));

    let after_card_slots: Vec<_> = sink
        .active_slots
        .iter()
        .filter(|(_, &(l, _))| l == LAYER_CARD || l == LAYER_CHROME)
        .map(|(&id, _)| id)
        .collect();

    // Exact same static chrome slot IDs preserved -> Canvas 2D StaticLayerCache stays warm!
    assert_eq!(initial_card_slots, after_card_slots);
}

#[test]
fn all_chart_types_render_and_hit_test_cleanly() {
    let types = [
        ChartType::Line,
        ChartType::Bar,
        ChartType::Area,
        ChartType::Scatter,
        ChartType::Pie,
        ChartType::Donut,
        ChartType::Heatmap,
        ChartType::Funnel,
        ChartType::Waterfall,
        ChartType::Histogram,
    ];

    for ct in types {
        let opts = ChartOptions {
            chart_type: ct,
            animated: false,
            ..Default::default()
        };
        let mut ctrl = ChartController::new(opts);
        let mut ds = ChartDataset::from_xy("s1", "Series 1", vec![0.0, 1.0, 2.0], vec![30.0, 50.0, 20.0], 0);
        ds.x_labels = vec!["A".into(), "B".into(), "C".into()];
        ctrl.set_datasets(vec![ds]);

        let mut sink = RecordingSceneSink::new();
        ctrl.render(&mut sink, false);
        assert!(
            sink.count_on_layer(LAYER_SERIES) > 0,
            "chart type {:?} should emit series marks",
            ct
        );
    }

    // Verify layout manager computes positive plot area
    let layout = ChartLayoutManager::compute(
        &ChartOptions::default(),
        &[],
        &DefaultTextMeasurer,
    );
    assert!(layout.plot_area.width > 100.0 && layout.plot_area.height > 100.0);
}

#[test]
fn histogram_binning_handles_explicit_auto_identical_and_stacked_series() {
    let values = vec![10.0, 12.0, 14.0, 21.0, 25.0, 29.0, 30.0, 35.0, 40.0];
    let xs: Vec<f64> = (0..values.len()).map(|i| i as f64).collect();
    let ds = ChartDataset::from_xy("samples", "Latency", xs, values, 0);

    // Explicit 3 bins over [10, 40] -> edges [10, 20, 30, 40]
    let hist = HistogramData::from_datasets(
        std::slice::from_ref(&ds),
        ChartType::Histogram,
        Some(3),
        None,
        false,
    );
    assert_eq!(hist.bin_edges, vec![10.0, 20.0, 30.0, 40.0]);
    assert_eq!(hist.series.len(), 1);
    let counts: Vec<usize> = hist.series[0].bins.iter().map(|b| b.count).collect();
    // [10,20): 10,12,14 (3); [20,30): 21,25,29 (3); [30,40]: 30,35,40 (3)
    assert_eq!(counts, vec![3, 3, 3]);
    assert_eq!(hist.max_count, 3.0);

    // Constant values produce a single well-formed bin with positive span
    let flat = ChartDataset::from_xy("flat", "Flat", vec![0.0, 1.0, 2.0], vec![5.0, 5.0, 5.0], 0);
    let flat_hist = HistogramData::from_datasets(&[flat], ChartType::Histogram, None, None, false);
    assert_eq!(flat_hist.series[0].bins.len(), 1);
    assert_eq!(flat_hist.series[0].bins[0].count, 3);
    assert!(flat_hist.domain_x.1 > flat_hist.domain_x.0);

    // Multi-series stacked histogram shares edges and accumulates max_count
    let ds2 = ChartDataset::from_xy("samples2", "Baseline", vec![0.0, 1.0, 2.0], vec![11.0, 15.0, 38.0], 1);
    let stacked = HistogramData::from_datasets(&[ds, ds2], ChartType::Histogram, Some(3), None, true);
    assert_eq!(stacked.series.len(), 2);
    assert_eq!(stacked.stacked_baseline(1, 0), 3.0);
    assert_eq!(stacked.max_count, 5.0);
}

#[test]
fn histogram_renders_vertical_and_horizontal_and_emits_interval_tooltips() {
    for orientation in [ChartOrientation::Vertical, ChartOrientation::Horizontal] {
        let opts = ChartOptions {
            title: Some("Response Distribution".into()),
            chart_type: ChartType::Histogram,
            orientation,
            bin_count: Some(4),
            animated: true,
            ..Default::default()
        };
        let mut ctrl = ChartController::new(opts);
        let ys = vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0];
        let xs: Vec<f64> = (0..ys.len()).map(|i| i as f64).collect();
        ctrl.set_datasets(vec![ChartDataset::from_xy("h", "Latency", xs, ys, 0)]);

        let mut sink = RecordingSceneSink::new();
        ctrl.render(&mut sink, true);

        // All 4 bins are populated -> 4 series bars + 4 entry animations
        assert_eq!(sink.count_on_layer(LAYER_SERIES), 4);
        assert_eq!(sink.transitions_scheduled, 4);

        // Hit-testing inside the plot area returns a hover event with an interval label
        let pa = ctrl.layout().expect("layout").plot_area;
        let probe_x = pa.x + pa.width * 0.12;
        let probe_y = pa.y + pa.height * 0.85;
        let ev = ctrl
            .pointer_move(&mut sink, probe_x, probe_y, None)
            .expect("should hit first histogram bin");
        assert!(ev.hovered);
        assert!(
            ev.label.as_deref().is_some_and(|l| l.starts_with('[')),
            "expected interval label, got {:?}",
            ev.label
        );
    }
}

#[derive(Default)]
struct RectCaptureSink {
    next_slot: u32,
    series_rects: Vec<Rect>,
    overlay_texts: Vec<String>,
    chrome_texts: Vec<(f32, f32, String, f32, f32)>,
}

impl ChartSceneSink for RectCaptureSink {
    fn begin_batch(&mut self, _expected_count: usize) {}
    fn commit_batch(&mut self) {}

    fn create_round_rect(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        _radius: f32,
        style: ShapeStyle,
    ) -> SlotId {
        self.next_slot += 1;
        if style.layer == LAYER_SERIES {
            self.series_rects.push(Rect::new(x, y, width, height));
        }
        SlotId(self.next_slot)
    }

    fn create_ellipse(&mut self, _cx: f32, _cy: f32, _rx: f32, _ry: f32, _style: ShapeStyle) -> SlotId {
        self.next_slot += 1;
        SlotId(self.next_slot)
    }

    fn create_line(&mut self, _x1: f32, _y1: f32, _x2: f32, _y2: f32, _style: ShapeStyle) -> SlotId {
        self.next_slot += 1;
        SlotId(self.next_slot)
    }

    fn create_path(&mut self, _ops: &[PathOp], _closed: bool, _style: ShapeStyle) -> SlotId {
        self.next_slot += 1;
        SlotId(self.next_slot)
    }

    fn create_text(
        &mut self,
        x: f32,
        y: f32,
        content: &str,
        font_size: f32,
        _color: [f32; 4],
        _align: HorizontalAlign,
        layer: i32,
        rotation_rad: f32,
    ) -> SlotId {
        self.next_slot += 1;
        if layer == LAYER_OVERLAY {
            self.overlay_texts.push(content.to_string());
        } else if layer == LAYER_CHROME {
            self.chrome_texts
                .push((x, y, content.to_string(), font_size, rotation_rad));
        }
        SlotId(self.next_slot)
    }

    fn animate_once(&mut self, _slot: SlotId, _spec: TransitionSpec) {}
    fn remove_slot(&mut self, _slot: SlotId) {}
    fn clear_layer(&mut self, layer: i32) {
        if layer == LAYER_SERIES {
            self.series_rects.clear();
        } else if layer == LAYER_OVERLAY {
            self.overlay_texts.clear();
        } else if layer == LAYER_CHROME {
            self.chrome_texts.clear();
        }
    }
    fn clear_all(&mut self) {
        self.series_rects.clear();
        self.overlay_texts.clear();
        self.chrome_texts.clear();
    }
}

fn assert_bars_do_not_overlap_horizontally(rects: &[Rect]) {
    assert!(rects.len() >= 2, "expected at least 2 bars");
    let mut sorted = rects.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x));
    for pair in sorted.windows(2) {
        let right = pair[0].x + pair[0].width;
        assert!(
            right <= pair[1].x + 1e-3,
            "bars collided: left={:?} (right={}) overlaps right={:?}",
            pair[0],
            right,
            pair[1]
        );
    }
}

#[test]
fn closely_spaced_continuous_bars_do_not_collide() {
    let opts = ChartOptions {
        chart_type: ChartType::Bar,
        animated: false,
        dimensions: ChartDimensions {
            width: 500.0,
            height: 320.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut ctrl = ChartController::new(opts);
    // Clustered points at x = 1, 2, 3 with a far point at x = 100
    ctrl.set_datasets(vec![ChartDataset::from_xy(
        "s1",
        "Clustered",
        vec![1.0, 2.0, 3.0, 100.0],
        vec![20.0, 45.0, 30.0, 60.0],
        0,
    )]);

    let mut sink = RectCaptureSink::default();
    ctrl.render(&mut sink, false);
    assert_eq!(sink.series_rects.len(), 4);
    assert_bars_do_not_overlap_horizontally(&sink.series_rects);
}

#[test]
fn dense_grouped_and_explicit_width_bars_do_not_collide() {
    // 1. Tightly packed grouped bars (4 series x 25 categories in 360px width)
    let opts = ChartOptions {
        chart_type: ChartType::Bar,
        animated: false,
        dimensions: ChartDimensions {
            width: 360.0,
            height: 280.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut ctrl = ChartController::new(opts);
    let cats: Vec<String> = (0..25).map(|i| format!("C{i}")).collect();
    let xs: Vec<f64> = (0..25).map(|i| i as f64).collect();
    let datasets: Vec<ChartDataset> = (0..4)
        .map(|s| {
            let ys: Vec<f64> = (0..25).map(|i| ((i + s) % 10 + 1) as f64 * 5.0).collect();
            let mut ds = ChartDataset::from_xy(format!("s{s}"), format!("S{s}"), xs.clone(), ys, s);
            ds.x_labels = cats.clone();
            ds
        })
        .collect();
    ctrl.set_datasets(datasets);

    let mut sink = RectCaptureSink::default();
    ctrl.render(&mut sink, false);
    assert_eq!(sink.series_rects.len(), 100);
    assert_bars_do_not_overlap_horizontally(&sink.series_rects);

    // 2. Explicit bar_width larger than available slot spacing gets clamped
    let mut explicit_ds = ChartDataset::from_xy("e", "Explicit", xs, vec![10.0; 25], 0);
    explicit_ds.x_labels = cats;
    explicit_ds.bar_width = Some(40.0);
    ctrl.set_datasets(vec![explicit_ds]);

    let mut sink2 = RectCaptureSink::default();
    ctrl.render(&mut sink2, false);
    assert_eq!(sink2.series_rects.len(), 25);
    assert_bars_do_not_overlap_horizontally(&sink2.series_rects);
}

#[test]
fn dense_waterfall_bars_do_not_collide() {
    let opts = ChartOptions {
        chart_type: ChartType::Waterfall,
        animated: false,
        dimensions: ChartDimensions {
            width: 320.0,
            height: 260.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut ctrl = ChartController::new(opts);
    let n = 40;
    let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let ys: Vec<f64> = (0..n).map(|i| if i % 2 == 0 { 5.0 } else { -2.0 }).collect();
    let mut ds = ChartDataset::from_xy("wf", "Waterfall", xs, ys, 0);
    ds.x_labels = (0..n).map(|i| format!("S{i}")).collect();
    ctrl.set_datasets(vec![ds]);

    let mut sink = RectCaptureSink::default();
    ctrl.render(&mut sink, false);
    assert_eq!(sink.series_rects.len(), n);
    assert_bars_do_not_overlap_horizontally(&sink.series_rects);
}

#[test]
fn tooltip_renders_axis_title_and_value_label_for_vertical_and_horizontal() {
    for orientation in [ChartOrientation::Vertical, ChartOrientation::Horizontal] {
        let mut opts = ChartOptions {
            chart_type: ChartType::Bar,
            orientation,
            animated: false,
            ..Default::default()
        };
        opts.x_axis.title = Some("Month".into());
        opts.y_axis.title = Some("Revenue".into());

        let mut ctrl = ChartController::new(opts);
        let mut ds = ChartDataset::from_xy(
            "rev",
            "Series",
            vec![0.0, 1.0, 2.0],
            vec![40.0, 75.0, 55.0],
            0,
        );
        ds.x_labels = vec!["Jan".into(), "Feb".into(), "Mar".into()];
        ctrl.set_datasets(vec![ds]);

        let mut sink = RectCaptureSink::default();
        ctrl.render(&mut sink, false);
        assert_eq!(sink.series_rects.len(), 3);

        // Hover over the center of the first bar ("Jan", 40)
        let first_bar = sink.series_rects[0];
        let cx = first_bar.x + first_bar.width * 0.5;
        let cy = first_bar.y + first_bar.height * 0.5;
        let ev = ctrl
            .pointer_move(&mut sink, cx, cy, None)
            .expect("should hit first bar");
        assert!(ev.hovered);
        assert_eq!(
            sink.overlay_texts,
            vec!["Month: Jan".to_string(), "Revenue: 40".to_string()],
            "orientation={:?}",
            orientation
        );
    }
}

#[test]
fn right_y_axis_title_does_not_collide_with_right_ticks() {
    use splash2d_charts::TextMeasurer;

    let mut opts = ChartOptions {
        chart_type: ChartType::Bar,
        animated: false,
        dimensions: ChartDimensions {
            width: 560.0,
            height: 320.0,
            ..Default::default()
        },
        ..Default::default()
    };
    opts.x_axis.title = Some("Month".into());
    opts.y_axis.title = Some("Revenue".into());
    opts.y_axis_right.title = Some("Secondary Metric".into());

    let mut ctrl = ChartController::new(opts);
    let mut left_ds = ChartDataset::from_xy(
        "rev",
        "Revenue",
        vec![0.0, 1.0, 2.0],
        vec![40.0, 75.0, 55.0],
        0,
    );
    left_ds.x_labels = vec!["Jan".into(), "Feb".into(), "Mar".into()];

    let mut right_ds = ChartDataset::from_xy(
        "sec",
        "Secondary",
        vec![0.0, 1.0, 2.0],
        vec![12_500.0, 148_900.0, 95_400.0],
        1,
    );
    right_ds.x_labels = vec!["Jan".into(), "Feb".into(), "Mar".into()];
    right_ds.y_axis_index = 1;
    right_ds.chart_type = Some(ChartType::Line);

    ctrl.set_datasets(vec![left_ds, right_ds]);

    let mut sink = RectCaptureSink::default();
    ctrl.render(&mut sink, false);

    let layout = ctrl.layout().expect("layout");
    let right_x = layout.plot_area.x + layout.plot_area.width;

    let (title_x, title_font) = sink
        .chrome_texts
        .iter()
        .find(|(_, _, content, _, rot)| content == "Secondary Metric" && *rot > 0.0)
        .map(|(x, _, _, font, _)| (*x, *font))
        .expect("should emit rotated right Y-axis title");
    let title_left_edge = title_x - title_font * 0.5;

    let right_ticks: Vec<_> = sink
        .chrome_texts
        .iter()
        .filter(|(x, _, content, _, rot)| {
            *x >= right_x && *rot == 0.0 && content != "Secondary Metric"
        })
        .collect();
    assert!(!right_ticks.is_empty(), "expected right Y-axis tick labels");

    for (tx, _, content, font_size, _) in &right_ticks {
        let tick_right_edge = *tx + DefaultTextMeasurer.measure_width(content, *font_size);
        assert!(
            title_left_edge >= tick_right_edge + 4.0,
            "right Y-axis title (left_edge={title_left_edge}) collided with tick '{content}' (right_edge={tick_right_edge})"
        );
    }
}

#[test]
fn render_strategy_selects_components_per_chart_type() {
    let base_ds = ChartDataset::from_xy("s1", "S1", vec![0.0, 1.0, 2.0], vec![10.0, 20.0, 30.0], 0);

    // 1. Standard Cartesian chart includes axes and legend, excludes colorbar and right Y axis
    let mut line_ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::Line,
        ..Default::default()
    });
    line_ctrl.set_datasets(vec![base_ds.clone()]);
    let line_components = line_ctrl.active_components();
    assert!(line_components.contains(&ChartComponent::Card));
    assert!(line_components.contains(&ChartComponent::Header));
    assert!(line_components.contains(&ChartComponent::XAxis));
    assert!(line_components.contains(&ChartComponent::YAxis));
    assert!(line_components.contains(&ChartComponent::Legend));
    assert!(line_components.contains(&ChartComponent::Series));
    assert!(!line_components.contains(&ChartComponent::YAxisRight));
    assert!(!line_components.contains(&ChartComponent::Colorbar));
    assert!(line_ctrl.render_strategy().allows_crosshair());

    // 2. Dual-Y Cartesian chart adds YAxisRight
    let mut right_ds =
        ChartDataset::from_xy("s2", "S2", vec![0.0, 1.0, 2.0], vec![1.0, 2.0, 3.0], 1);
    right_ds.y_axis_index = 1;
    line_ctrl.set_datasets(vec![base_ds.clone(), right_ds]);
    assert!(line_ctrl
        .active_components()
        .contains(&ChartComponent::YAxisRight));

    // 3. Axisless charts (Pie, Donut, Funnel) omit all axes and colorbar
    for ct in [ChartType::Pie, ChartType::Donut, ChartType::Funnel] {
        let mut ctrl = ChartController::new(ChartOptions {
            chart_type: ct,
            ..Default::default()
        });
        ctrl.set_datasets(vec![base_ds.clone()]);
        let comps = ctrl.active_components();
        assert_eq!(
            comps,
            vec![
                ChartComponent::Card,
                ChartComponent::Header,
                ChartComponent::Legend,
                ChartComponent::Series,
            ],
            "unexpected components for {:?}",
            ct
        );
        assert!(!ctrl.render_strategy().allows_crosshair());
    }

    // 4. Heatmap uses Colorbar instead of Legend; 2D matrix includes axes, 1D folded omits them
    let mut hm_ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::Heatmap,
        ..Default::default()
    });
    let r1 = ChartDataset::from_xy("r1", "Row 1", vec![0.0, 1.0], vec![1.0, 2.0], 0);
    let r2 = ChartDataset::from_xy("r2", "Row 2", vec![0.0, 1.0], vec![3.0, 4.0], 1);
    hm_ctrl.set_datasets(vec![r1, r2]);
    let hm_2d = hm_ctrl.active_components();
    assert!(hm_2d.contains(&ChartComponent::Colorbar));
    assert!(hm_2d.contains(&ChartComponent::XAxis));
    assert!(hm_2d.contains(&ChartComponent::YAxis));
    assert!(!hm_2d.contains(&ChartComponent::Legend));

    let folded_ds = ChartDataset::from_xy(
        "f1",
        "Folded",
        vec![0.0, 1.0, 2.0, 3.0],
        vec![10.0, 20.0, 30.0, 40.0],
        0,
    );
    hm_ctrl.set_datasets(vec![folded_ds]);
    let hm_folded = hm_ctrl.active_components();
    assert!(hm_folded.contains(&ChartComponent::Colorbar));
    assert!(!hm_folded.contains(&ChartComponent::XAxis));
    assert!(!hm_folded.contains(&ChartComponent::YAxis));
    assert!(!hm_folded.contains(&ChartComponent::Legend));
}

struct SparklineRenderStrategy;

impl ChartRenderStrategy for SparklineRenderStrategy {
    fn components(&self, _options: &ChartOptions, _datasets: &[ChartDataset]) -> Vec<ChartComponent> {
        vec![ChartComponent::Series]
    }
}

#[test]
fn custom_render_strategy_controls_rendered_components_and_layout() {
    let opts = ChartOptions {
        title: Some("Hidden Title".into()),
        chart_type: ChartType::Line,
        animated: false,
        ..Default::default()
    };
    let mut ctrl = ChartController::new(opts)
        .with_render_strategy(ChartType::Line, Box::new(SparklineRenderStrategy));
    ctrl.set_datasets(vec![ChartDataset::from_xy(
        "spark",
        "Spark",
        vec![0.0, 1.0, 2.0, 3.0],
        vec![10.0, 25.0, 15.0, 35.0],
        0,
    )]);

    let mut sink = RecordingSceneSink::new();
    ctrl.render(&mut sink, false);

    // Strategy omitted Card, Header, Axes, and Legend -> 0 shapes on card/chrome layers
    assert_eq!(sink.count_on_layer(LAYER_CARD), 0);
    assert_eq!(sink.count_on_layer(LAYER_CHROME), 0);
    assert!(sink.count_on_layer(LAYER_SERIES) > 0);

    let layout = ctrl.layout().expect("layout computed");
    assert!(!layout.title_visible);
    assert!(!layout.legend_visible);
    assert_eq!(layout.x_axis, Rect::default());
    assert_eq!(layout.y_axis, Rect::default());
}

#[test]
fn charts_use_splash_gradients_for_top_down_card_background_and_colorbar() {
    use splash2d_core::gfx::{
        color::Color,
        gradient::{ColorGradient, LatticeGradient},
    };

    // 1. Default chart background uses a top-down Splash LinearGradient ([0,0] -> [0,1])
    let mut ctrl = ChartController::new(ChartOptions {
        animated: false,
        ..Default::default()
    });
    ctrl.set_datasets(vec![ChartDataset::from_xy(
        "s1",
        "Series 1",
        vec![0.0, 1.0, 2.0],
        vec![10.0, 20.0, 15.0],
        0,
    )]);
    let mut sink = RecordingSceneSink::new();
    ctrl.render(&mut sink, false);

    let card_slot = sink
        .active_slots
        .iter()
        .find_map(|(&slot, &(layer, _))| (layer == LAYER_CARD).then_some(slot))
        .expect("card slot present");
    match sink.fill_gradients.get(&card_slot) {
        Some(ColorGradient::Linear(lg)) => {
            assert_eq!(lg.start, [0.0, 0.0]);
            assert_eq!(lg.end, [0.0, 1.0]);
            assert_eq!(lg.stops.len(), 3);
        }
        other => panic!("expected top-down LinearGradient on card slot, got {other:?}"),
    }

    // 2. Explicit background_color derives a top-down LinearGradient; transparent stays empty
    let mut ctrl_themed = ChartController::new(ChartOptions {
        animated: false,
        background_color: Some("#112233".to_string()),
        ..Default::default()
    });
    let mut sink_themed = RecordingSceneSink::new();
    ctrl_themed.render(&mut sink_themed, false);
    let themed_card = sink_themed
        .active_slots
        .iter()
        .find_map(|(&slot, &(layer, _))| (layer == LAYER_CARD).then_some(slot))
        .expect("themed card slot");
    match sink_themed.fill_gradients.get(&themed_card) {
        Some(ColorGradient::Linear(lg)) => {
            assert_eq!(lg.start, [0.0, 0.0]);
            assert_eq!(lg.end, [0.0, 1.0]);
        }
        other => panic!("expected top-down LinearGradient for themed card, got {other:?}"),
    }

    let mut ctrl_transparent = ChartController::new(ChartOptions {
        animated: false,
        background_color: Some("transparent".to_string()),
        ..Default::default()
    });
    let mut sink_transparent = RecordingSceneSink::new();
    ctrl_transparent.render(&mut sink_transparent, false);
    assert!(sink_transparent.fill_gradients.is_empty());

    // 3. Custom Splash LatticeGradient passes through directly
    let custom_lattice = ColorGradient::Lattice(LatticeGradient::new(
        2,
        2,
        vec![
            Color::new_hex("#1e293b"),
            Color::new_hex("#334155"),
            Color::new_hex("#0f172a"),
            Color::new_hex("#020617"),
        ],
    ));
    let mut ctrl_lattice = ChartController::new(ChartOptions {
        animated: false,
        background_gradient: Some(custom_lattice.clone()),
        ..Default::default()
    });
    let mut sink_lattice = RecordingSceneSink::new();
    ctrl_lattice.render(&mut sink_lattice, false);
    let lat_slot = sink_lattice
        .active_slots
        .iter()
        .find_map(|(&slot, &(layer, _))| (layer == LAYER_CARD).then_some(slot))
        .expect("lattice card slot");
    assert_eq!(sink_lattice.fill_gradients.get(&lat_slot), Some(&custom_lattice));

    // 4. Heatmap colorbar uses a single Splash LinearGradient on LAYER_CHROME
    let mut hm_ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::Heatmap,
        animated: false,
        ..Default::default()
    });
    let mut ds = ChartDataset::from_xy("hm", "Heat", vec![0.0, 1.0], vec![0.0, 1.0], 0);
    ds.z = vec![10.0, 90.0];
    hm_ctrl.set_datasets(vec![ds]);
    let mut hm_sink = RecordingSceneSink::new();
    hm_ctrl.render(&mut hm_sink, false);

    let chrome_grads: Vec<_> = hm_sink
        .active_slots
        .iter()
        .filter_map(|(&slot, &(layer, _))| {
            (layer == LAYER_CHROME)
                .then(|| hm_sink.fill_gradients.get(&slot))
                .flatten()
        })
        .collect();
    assert_eq!(chrome_grads.len(), 1);
    assert!(matches!(chrome_grads[0], ColorGradient::Linear(_)));
}

#[test]
fn multi_dataset_pie_and_donut_split_into_separate_pies_with_distinct_hit_targets() {
    for ct in [ChartType::Pie, ChartType::Donut] {
        let mut opts = ChartOptions {
            title: Some("Revenue vs Profit".into()),
            chart_type: ct,
            animated: false,
            dimensions: ChartDimensions {
                width: 600.0,
                height: 360.0,
                ..Default::default()
            },
            ..Default::default()
        };
        opts.x_axis.title = Some("Quarter".into());
        opts.y_axis.title = Some("USD".into());

        let mut ds1 = ChartDataset::from_xy(
            "rev",
            "Revenue",
            vec![0.0, 1.0, 2.0],
            vec![50.0, 30.0, 20.0],
            0,
        );
        ds1.x_labels = vec!["Q1".into(), "Q2".into(), "Q3".into()];
        // Simulate a dataset originally typed as Bar (e.g. converted from combo chart)
        ds1.chart_type = Some(ChartType::Bar);

        let mut ds2 = ChartDataset::from_xy(
            "prof",
            "Profit",
            vec![0.0, 1.0, 2.0],
            vec![10.0, 25.0, 15.0],
            1,
        );
        ds2.x_labels = vec!["Q1".into(), "Q2".into(), "Q3".into()];
        ds2.chart_type = Some(ChartType::Line);

        let mut ctrl = ChartController::new(opts);
        ctrl.set_datasets(vec![ds1, ds2]);

        let mut sink = RectCaptureSink::default();
        ctrl.render(&mut sink, false);

        let pa = ctrl.layout().expect("layout").plot_area;
        // 2 pies on a wide plot area -> side-by-side (left half and right half)
        let cell_w = pa.width * 0.5;
        let pie_h = (pa.height - 20.0).max(24.0);
        let outer_r = (cell_w.min(pie_h) * 0.40).max(12.0);
        let left_cx = pa.x + pa.width * 0.25;
        let right_cx = pa.x + pa.width * 0.75;
        let pie_cy = pa.y + pie_h * 0.5;
        let probe_r = outer_r * 0.78;

        let ev_left = ctrl
            .pointer_move(&mut sink, left_cx + probe_r, pie_cy, None)
            .expect("should hit left pie");
        assert_eq!(ev_left.dataset_id, "rev");
        assert_eq!(ev_left.dataset_index, 0);
        assert!(
            sink.overlay_texts.iter().any(|t| t.starts_with("Revenue:")),
            "expected left pie tooltip to show dataset label 'Revenue:', got {:?}",
            sink.overlay_texts
        );

        let ev_right = ctrl
            .pointer_move(&mut sink, right_cx + probe_r, pie_cy, None)
            .expect("should hit right pie");
        assert_eq!(ev_right.dataset_id, "prof");
        assert_eq!(ev_right.dataset_index, 1);
        assert!(
            sink.overlay_texts.iter().any(|t| t.starts_with("Profit:")),
            "expected right pie tooltip to show dataset label 'Profit:', got {:?}",
            sink.overlay_texts
        );
    }
}

#[test]
fn show_values_toggles_series_value_labels_across_chart_types() {
    for ct in [ChartType::Bar, ChartType::Line, ChartType::Pie, ChartType::Donut] {
        let mut opts = ChartOptions {
            chart_type: ct,
            animated: false,
            show_values: false,
            ..Default::default()
        };
        let mut ds = ChartDataset::from_xy(
            "s1",
            "Sales",
            vec![0.0, 1.0, 2.0],
            vec![40.0, 60.0, 100.0],
            0,
        );
        ds.x_labels = vec!["A".into(), "B".into(), "C".into()];

        let mut ctrl = ChartController::new(opts.clone());
        ctrl.set_datasets(vec![ds.clone()]);
        let mut sink_off = RecordingSceneSink::new();
        ctrl.render(&mut sink_off, false);
        let count_off = sink_off.count_on_layer(LAYER_SERIES);

        opts.show_values = true;
        let mut ctrl_on = ChartController::new(opts);
        ctrl_on.set_datasets(vec![ds]);
        let mut sink_on = RecordingSceneSink::new();
        ctrl_on.render(&mut sink_on, false);
        let count_on = sink_on.count_on_layer(LAYER_SERIES);

        assert_eq!(
            count_on,
            count_off + 3,
            "expected 3 value label text marks for {:?} when show_values=true (off={}, on={})",
            ct,
            count_off,
            count_on
        );
    }
}

#[test]
fn geo_topojson_and_geojson_parser_and_projections() {
    use splash2d_charts::{parse_topology, project_raw, GeoProjection};

    // 1. Quantized TopoJSON with shared arc + reversed index
    let topo = r#"{
        "type": "Topology",
        "transform": { "scale": [0.1, 0.1], "translate": [70.0, 10.0] },
        "arcs": [
            [[0, 0], [50, 0], [0, 50], [-50, 0], [0, -50]],
            [[50, 0], [50, 0], [0, 50], [-50, 0], [0, -50]]
        ],
        "objects": {
            "states": {
                "type": "GeometryCollection",
                "geometries": [
                    { "type": "Polygon", "id": "MH", "properties": { "name": "Maharashtra" }, "arcs": [[0]] },
                    { "type": "Polygon", "id": "KA", "properties": { "name": "Karnataka" }, "arcs": [[1]] }
                ]
            }
        }
    }"#;
    let parsed = parse_topology(topo, None).expect("topojson should parse");
    assert_eq!(parsed.features.len(), 2);
    assert_eq!(parsed.find_feature_index("mh"), Some(0));
    assert_eq!(parsed.find_feature_index("Karnataka"), Some(1));
    assert_eq!(parsed.find_feature_index("unknown"), None);

    // 2. GeoJSON FeatureCollection
    let geojson = r#"{
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "id": "IND",
            "properties": { "iso_a2": "IN", "name": "India" },
            "geometry": {
                "type": "Polygon",
                "coordinates": [[[68.0, 8.0], [97.0, 8.0], [97.0, 37.0], [68.0, 37.0], [68.0, 8.0]]]
            }
        }]
    }"#;
    let g_parsed = parse_topology(geojson, None).expect("geojson should parse");
    assert_eq!(g_parsed.features.len(), 1);
    assert_eq!(g_parsed.find_feature_index("IND"), Some(0));
    assert_eq!(g_parsed.find_feature_index("in"), Some(0));
    assert_eq!(g_parsed.find_feature_index("india"), Some(0));

    // 3. All 4 projections produce finite coordinates
    for proj in [
        GeoProjection::NaturalEarth,
        GeoProjection::Mercator,
        GeoProjection::Equirectangular,
        GeoProjection::AlbersUsa,
    ] {
        let p_in = project_raw(77.2, 28.6, proj).expect("New Delhi");
        assert!(p_in.0.is_finite() && p_in.1.is_finite());
        let p_ak = project_raw(-149.9, 61.2, proj).expect("Anchorage");
        assert!(p_ak.0.is_finite() && p_ak.1.is_finite());
        let p_hi = project_raw(-157.8, 21.3, proj).expect("Honolulu");
        assert!(p_hi.0.is_finite() && p_hi.1.is_finite());
    }
}

#[test]
fn geo_parser_splits_antimeridian_crossing_polygons_and_preserves_antarctica() {
    use splash2d_charts::parse_topology;

    let geojson = r#"{
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "id": "FJI",
                "properties": { "name": "Fiji" },
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[
                        [178.5, -17.0],
                        [-179.5, -17.0],
                        [-179.5, -16.0],
                        [178.5, -16.0],
                        [178.5, -17.0]
                    ]]
                }
            },
            {
                "type": "Feature",
                "id": "ATA",
                "properties": { "name": "Antarctica" },
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[
                        [-180.0, -85.0],
                        [-90.0, -70.0],
                        [0.0, -70.0],
                        [90.0, -70.0],
                        [180.0, -85.0],
                        [-180.0, -85.0]
                    ]]
                }
            }
        ]
    }"#;

    let topo = parse_topology(geojson, None).expect("antimeridian geojson should parse");
    assert_eq!(topo.features.len(), 2);

    // Fiji crosses ±180° -> must split into 2 clean rings with no edge jumping > 180°
    let fiji = &topo.features[0];
    assert_eq!(
        fiji.polygons.len(),
        2,
        "Fiji polygon crossing ±180° should split into eastern and western rings"
    );
    for ring in &fiji.polygons {
        assert!(ring.len() >= 3);
        for i in 0..ring.len() {
            let (lon0, _) = ring[i];
            let (lon1, _) = ring[(i + 1) % ring.len()];
            assert!(
                (-180.0..=180.0).contains(&lon0),
                "longitude out of range: {lon0}"
            );
            assert!(
                (lon1 - lon0).abs() <= 180.0,
                "antimeridian jump remained after split: {lon0} -> {lon1}"
            );
        }
    }

    // Antarctica encircles the South Pole (net Δlon = +360°) -> must remain a single ring
    let antarctica = &topo.features[1];
    assert_eq!(
        antarctica.polygons.len(),
        1,
        "Pole-encircling Antarctica ring should be preserved intact"
    );
}

#[test]
fn choropleth_geoscatter_and_geoflow_render_and_hit_test() {
    use splash2d_charts::{GeoConfig, GeoMapPreset, GeoProjection, LAYER_SERIES_LABELS};

    let topo = r#"{
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "id": "WEST",
                "properties": { "name": "West Region" },
                "geometry": { "type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]] }
            },
            {
                "type": "Feature",
                "id": "EAST",
                "properties": { "name": "East Region" },
                "geometry": { "type": "Polygon", "coordinates": [[[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]]] }
            }
        ]
    }"#;

    // 1. Choropleth: Colorbar on LAYER_CHROME + polygons on LAYER_SERIES + polygon hit-test & highlight
    let mut choro_ctrl = ChartController::new(ChartOptions {
        title: Some("Regional Output".into()),
        chart_type: ChartType::Choropleth,
        animated: false,
        show_values: true,
        geo: Some(GeoConfig {
            map: GeoMapPreset::World,
            topology_json: Some(topo.to_string()),
            projection: Some(GeoProjection::Equirectangular),
            show_graticule: true,
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut choro_ds = ChartDataset::from_xy("out", "Output", vec![0.0, 1.0], vec![25.0, 85.0], 0);
    choro_ds.x_labels = vec!["WEST".into(), "EAST".into()];
    choro_ctrl.set_datasets(vec![choro_ds]);

    let mut choro_sink = RecordingSceneSink::new();
    choro_ctrl.render(&mut choro_sink, false);
    assert!(choro_sink.count_on_layer(LAYER_SERIES) >= 2);
    assert!(choro_sink.count_on_layer(LAYER_SERIES_LABELS) >= 2);
    assert!(choro_ctrl.active_components().contains(&ChartComponent::Colorbar));

    let pa = choro_ctrl.layout().expect("layout").plot_area;
    let ev = choro_ctrl
        .pointer_move(&mut choro_sink, pa.x + pa.width * 0.35, pa.y + pa.height * 0.5, None)
        .expect("should hit WEST polygon");
    assert_eq!(ev.label.as_deref(), Some("West Region"));
    assert_eq!(ev.y_value, 25.0);
    assert!(choro_sink.count_on_layer(LAYER_OVERLAY) >= 3); // highlight path + tooltip box + text

    // 2. GeoScatter: Legend + base map + marker ellipses + circle hit-test
    let mut scatter_ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::GeoScatter,
        animated: false,
        geo: Some(GeoConfig {
            topology_json: Some(topo.to_string()),
            projection: Some(GeoProjection::Equirectangular),
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut sc_ds = ChartDataset::from_xy("hubs", "Hubs", vec![5.0, 15.0], vec![5.0, 5.0], 0);
    sc_ds.z = vec![100.0, 400.0];
    sc_ds.point_labels = vec!["Hub A".into(), "Hub B".into()];
    scatter_ctrl.set_datasets(vec![sc_ds]);

    let mut sc_sink = RecordingSceneSink::new();
    scatter_ctrl.render(&mut sc_sink, false);
    assert!(sc_sink.count_on_layer(LAYER_SERIES) >= 4); // 2 base polygons + 2 ellipses
    assert!(scatter_ctrl.active_components().contains(&ChartComponent::Legend));

    // 3. GeoFlow: Base map + curved arc path + endpoint ellipses
    let mut flow_ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::GeoFlow,
        animated: false,
        geo: Some(GeoConfig {
            topology_json: Some(topo.to_string()),
            projection: Some(GeoProjection::Equirectangular),
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut fl_ds = ChartDataset::from_xy("routes", "Routes", vec![5.0], vec![5.0], 0);
    fl_ds.x2 = vec![15.0];
    fl_ds.y2 = vec![5.0];
    fl_ds.z = vec![250.0];
    fl_ds.point_labels = vec!["West → East".into()];
    flow_ctrl.set_datasets(vec![fl_ds]);

    let mut fl_sink = RecordingSceneSink::new();
    flow_ctrl.render(&mut fl_sink, false);
    assert!(fl_sink.count_on_layer(LAYER_SERIES) >= 5); // 2 base polygons + 1 arc + 2 dots
}

#[test]
fn sliding_window_updates_chrome_smoothly_without_nice_snapping() {
    let opts = ChartOptions {
        chart_type: ChartType::Line,
        animated: false,
        ..Default::default()
    };
    let mut ctrl = ChartController::new(opts);
    let xs: Vec<f64> = (1..=40).map(|i| i as f64).collect();
    let ys: Vec<f64> = (1..=40).map(|i| 50.0 + (i as f64 * 0.2).sin() * 15.0).collect();
    ctrl.set_datasets(vec![ChartDataset::from_xy("cpu", "CPU", xs, ys, 0)]);

    let mut sink = RecordingSceneSink::new();
    ctrl.render(&mut sink, false);

    // Append point 41 with cap 40 -> domain shifts from [1,40] to [2,41] without nice-snapping to [0,50].
    assert!(ctrl.append_point(&mut sink, "cpu", 41.0, 55.0, Some(40)));
    let chrome_after_41: Vec<_> = sink
        .active_slots
        .iter()
        .filter(|(_, &(l, _))| l == LAYER_CHROME)
        .map(|(&id, _)| id)
        .collect();

    // Append point 42 with cap 40 -> domain shifts to [3,42], so chrome MUST rebuild (ticks/gridlines move).
    assert!(ctrl.append_point(&mut sink, "cpu", 42.0, 56.0, Some(40)));
    let chrome_after_42: Vec<_> = sink
        .active_slots
        .iter()
        .filter(|(_, &(l, _))| l == LAYER_CHROME)
        .map(|(&id, _)| id)
        .collect();

    assert_ne!(
        chrome_after_41, chrome_after_42,
        "sliding window must rebuild chrome ticks & gridlines on every window shift"
    );
}

#[test]
fn set_x_domain_clips_line_area_and_bar_within_plot_area() {
    struct BoundsSink {
        next: u32,
        min_x: f32,
        max_x: f32,
    }
    impl BoundsSink {
        fn new() -> Self {
            Self {
                next: 1,
                min_x: f32::INFINITY,
                max_x: f32::NEG_INFINITY,
            }
        }
        fn record_x(&mut self, x: f32) {
            self.min_x = self.min_x.min(x);
            self.max_x = self.max_x.max(x);
        }
    }
    impl ChartSceneSink for BoundsSink {
        fn begin_batch(&mut self, _expected_count: usize) {}
        fn commit_batch(&mut self) {}
        fn create_round_rect(
            &mut self,
            x: f32,
            _y: f32,
            width: f32,
            _height: f32,
            _radius: f32,
            style: ShapeStyle,
        ) -> SlotId {
            if style.layer == LAYER_SERIES {
                self.record_x(x);
                self.record_x(x + width);
            }
            let id = SlotId(self.next);
            self.next += 1;
            id
        }
        fn create_ellipse(&mut self, cx: f32, _cy: f32, _rx: f32, _ry: f32, style: ShapeStyle) -> SlotId {
            if style.layer == LAYER_SERIES {
                self.record_x(cx);
            }
            let id = SlotId(self.next);
            self.next += 1;
            id
        }
        fn create_line(&mut self, _x1: f32, _y1: f32, _x2: f32, _y2: f32, _style: ShapeStyle) -> SlotId {
            let id = SlotId(self.next);
            self.next += 1;
            id
        }
        fn create_path(&mut self, ops: &[PathOp], _closed: bool, style: ShapeStyle) -> SlotId {
            if style.layer == LAYER_SERIES {
                for op in ops {
                    match *op {
                        PathOp::MoveTo(x, _) | PathOp::LineTo(x, _) => self.record_x(x),
                        PathOp::CubicTo { x, .. } => self.record_x(x),
                    }
                }
            }
            let id = SlotId(self.next);
            self.next += 1;
            id
        }
        fn create_text(
            &mut self,
            _x: f32,
            _y: f32,
            _content: &str,
            _font_size: f32,
            _color: [f32; 4],
            _align: HorizontalAlign,
            _layer: i32,
            _rotation_rad: f32,
        ) -> SlotId {
            let id = SlotId(self.next);
            self.next += 1;
            id
        }
        fn animate_once(&mut self, _slot: SlotId, _spec: TransitionSpec) {}
        fn remove_slot(&mut self, _slot: SlotId) {}
        fn clear_layer(&mut self, _layer: i32) {}
        fn clear_all(&mut self) {}
    }

    for ct in [ChartType::Line, ChartType::Area, ChartType::Bar] {
        let mut opts = ChartOptions {
            chart_type: ct,
            animated: false,
            ..Default::default()
        };
        opts.x_axis.domain = Some((2.4, 11.4));
        let mut ctrl = ChartController::new(opts);
        let xs: Vec<f64> = (1..=14).map(|i| i as f64).collect();
        let ys: Vec<f64> = (1..=14).map(|i| 30.0 + (i as f64 * 0.5).sin() * 20.0).collect();
        let mut ds = ChartDataset::from_xy("s", "Series", xs, ys, 0);
        ds.curved = true;
        ctrl.set_datasets(vec![ds]);

        let mut sink = BoundsSink::new();
        ctrl.render(&mut sink, false);
        let pa = ctrl.layout().expect("layout").plot_area;
        assert!(
            sink.min_x >= pa.x - 1.0 && sink.max_x <= pa.x + pa.width + 1.0,
            "{:?} series overflowed plot_area [{}, {}]: got [{}, {}]",
            ct,
            pa.x,
            pa.x + pa.width,
            sink.min_x,
            sink.max_x
        );
    }
}

#[test]
fn heatmap_custom_two_color_scale_applies_to_colorbar_and_cells() {
    let stops = vec!["#112233".to_string(), "#ff8800".to_string()];
    let scale = ScaleColor::from_hex_stops((0.0, 100.0), Some(&stops));
    assert_eq!(scale.stops.len(), 2);
    let lo = scale.map(0.0);
    let hi = scale.map(100.0);
    assert!((lo[0] - 0x11 as f32 / 255.0).abs() < 0.01);
    assert!((hi[0] - 1.0).abs() < 0.01);
    assert!((hi[2] - 0.0).abs() < 0.01);

    let mut hm_ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::Heatmap,
        animated: false,
        color_scale: Some(stops),
        ..Default::default()
    });
    let mut ds = ChartDataset::from_xy("hm", "Heat", vec![0.0, 1.0], vec![0.0, 1.0], 0);
    ds.z = vec![10.0, 90.0];
    hm_ctrl.set_datasets(vec![ds]);
    let mut hm_sink = RecordingSceneSink::new();
    hm_ctrl.render(&mut hm_sink, false);

    let chrome_grads: Vec<_> = hm_sink
        .active_slots
        .iter()
        .filter_map(|(&slot, &(layer, _))| {
            (layer == LAYER_CHROME)
                .then(|| hm_sink.fill_gradients.get(&slot))
                .flatten()
        })
        .collect();
    assert_eq!(chrome_grads.len(), 1);
    match chrome_grads[0] {
        splash2d_core::gfx::gradient::ColorGradient::Linear(lg) => {
            assert_eq!(lg.stops.len(), 2);
            assert_eq!(lg.stops[0].color.r, 0x11);
            assert_eq!(lg.stops[0].color.g, 0x22);
            assert_eq!(lg.stops[0].color.b, 0x33);
            assert_eq!(lg.stops[1].color.r, 0xff);
            assert_eq!(lg.stops[1].color.g, 0x88);
            assert_eq!(lg.stops[1].color.b, 0x00);
        }
        other => panic!("expected LinearGradient colorbar, got {other:?}"),
    }
}

#[test]
fn numeric_x_bar_chart_fills_plot_area_without_trailing_nice_space() {
    let mut ctrl = ChartController::new(ChartOptions {
        chart_type: ChartType::Bar,
        animated: false,
        show_values: false,
        ..Default::default()
    });
    let xs: Vec<f64> = (1..=11).map(|i| i as f64).collect();
    let ys: Vec<f64> = vec![20.0, 40.0, 60.0, 80.0, 100.0, 75.0, 50.0, 90.0, 30.0, 65.0, 85.0];
    ctrl.set_datasets(vec![ChartDataset::from_xy("b", "Sales", xs, ys, 0)]);

    let mut sink = RectCaptureSink::default();
    ctrl.render(&mut sink, false);

    let pa = ctrl.layout().expect("layout").plot_area;
    assert_eq!(sink.series_rects.len(), 11);

    let first_left = sink
        .series_rects
        .iter()
        .map(|r| r.x)
        .fold(f32::INFINITY, f32::min);
    let last_right = sink
        .series_rects
        .iter()
        .map(|r| r.x + r.width)
        .fold(f32::NEG_INFINITY, f32::max);

    let left_gap = first_left - pa.x;
    let right_gap = (pa.x + pa.width) - last_right;
    assert!(
        left_gap >= 0.0 && left_gap <= 12.0,
        "unexpected leading gap {left_gap}px (plot_area.x={}, first_left={first_left})",
        pa.x
    );
    assert!(
        right_gap >= 0.0 && right_gap <= 12.0,
        "unexpected trailing gap {right_gap}px (plot_right={}, last_right={last_right})",
        pa.x + pa.width
    );
    assert!(
        (left_gap - right_gap).abs() <= 1.0,
        "leading ({left_gap}) and trailing ({right_gap}) gaps should be symmetric"
    );

    // Line and Area charts with numeric X (e.g. 1..=11) should also span exact plot bounds
    for ct in [ChartType::Line, ChartType::Area] {
        let mut lctrl = ChartController::new(ChartOptions {
            chart_type: ct,
            animated: false,
            ..Default::default()
        });
        let xs: Vec<f64> = (1..=11).map(|i| i as f64).collect();
        let ys: Vec<f64> = vec![20.0, 40.0, 60.0, 80.0, 100.0, 75.0, 50.0, 90.0, 30.0, 65.0, 85.0];
        lctrl.set_datasets(vec![ChartDataset::from_xy("l", "Trend", xs, ys, 0)]);
        let mut lsink = RecordingSceneSink::new();
        lctrl.render(&mut lsink, false);
        let lpa = lctrl.layout().expect("layout").plot_area;
        let first_hit = lctrl
            .pointer_move(&mut lsink, lpa.x + 1.0, lpa.y + lpa.height * 0.5, None)
            .expect("should hit first point at left edge");
        let last_hit = lctrl
            .pointer_move(&mut lsink, lpa.x + lpa.width - 1.0, lpa.y + lpa.height * 0.5, None)
            .expect("should hit last point at right edge");
        assert!(
            (first_hit.screen_x - lpa.x).abs() <= 2.0,
            "{ct:?} first point {} did not reach plot_area.x {}",
            first_hit.screen_x,
            lpa.x
        );
        assert!(
            (last_hit.screen_x - (lpa.x + lpa.width)).abs() <= 2.0,
            "{ct:?} last point {} did not reach plot_right {}",
            last_hit.screen_x,
            lpa.x + lpa.width
        );
    }
}
