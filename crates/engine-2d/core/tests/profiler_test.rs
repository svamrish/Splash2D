use splash_common::FpsProfiler;

#[test]
fn test_fps_profiler_toggle_and_reset() {
    let mut profiler = FpsProfiler::new();
    assert!(!profiler.is_enabled());
    assert_eq!(profiler.fps, 0.0);

    profiler.set_enabled(true);
    assert!(profiler.is_enabled());

    // Step 0ms
    let (is_first, elapsed) = profiler.begin_step(0.0);
    assert!(is_first);
    assert_eq!(elapsed, 0.0);

    profiler.mark_transition_done();
    profiler.mark_batch_update_done();
    profiler.mark_step_shapes_done();
    profiler.on_frame_rendered();
    profiler.end_step(0.0);

    // Step 1000ms: 60 frames later
    for _ in 0..58 {
        profiler.on_frame_rendered();
    }
    let (is_first_2, elapsed_2) = profiler.begin_step(1000.0);
    assert!(!is_first_2);
    assert_eq!(elapsed_2, 1000.0);
    profiler.on_frame_rendered(); // 60 total frames
    profiler.end_step(1000.0);

    assert_eq!(profiler.fps, 60.0);
    assert!(profiler.profile_breakdown().contains("FPS: 60.0"));

    // Disable resets fps
    profiler.set_enabled(false);
    assert!(!profiler.is_enabled());
    assert_eq!(profiler.fps, 0.0);
}
