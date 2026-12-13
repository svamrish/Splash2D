#![allow(clippy::field_reassign_with_default)]

use splash2d_core::engine::animation::easing::Easing;
use splash2d_core::engine::animation::simd::{lerp_f32x4, lerp_slice};
use splash2d_core::engine::animation::transform::Transform;
use splash2d_core::engine::animation::transforms::Transforms;
use splash2d_core::math::coords::NormVector;
use splash2d_core::math::norm::n32;

#[test]
fn test_interpolate_simd() {
    let mut start = Transform::default();
    start.origin = NormVector::new(n32::from(10.0), n32::from(20.0));
    start.position = NormVector::new(n32::from(0.0), n32::from(0.0));
    start.rotation = 0.0;
    start.opacity = 1.0;
    start.fill = [0.0, 0.0, 0.0, 1.0];

    let mut end = Transform::default();
    end.origin = NormVector::new(n32::from(30.0), n32::from(40.0));
    end.position = NormVector::new(n32::from(100.0), n32::from(200.0));
    end.rotation = 180.0;
    end.opacity = 0.0;
    end.fill = [1.0, 1.0, 1.0, 0.0];

    let mid = start.interpolate(&end, Easing::Linear, 0.5);

    assert!((mid.origin.x.value - 20.0).abs() < 1e-4);
    assert!((mid.origin.y.value - 30.0).abs() < 1e-4);
    assert!((mid.position.x.value - 50.0).abs() < 1e-4);
    assert!((mid.position.y.value - 100.0).abs() < 1e-4);
    assert!((mid.rotation - 90.0).abs() < 1e-4);
    assert!((mid.opacity - 0.5).abs() < 1e-4);
    assert!((mid.fill[0] - 0.5).abs() < 1e-4);
    assert!((mid.fill[3] - 0.5).abs() < 1e-4);
}

#[test]
fn test_transforms_interpolate_simd() {
    let mut transforms = Transforms::new();

    let mut start = Transform::default();
    start.origin = NormVector::new(n32::from(10.0), n32::from(20.0));
    start.position = NormVector::new(n32::from(0.0), n32::from(0.0));
    start.scale = NormVector::new(n32::from(1.0), n32::from(1.0));
    start.skew = NormVector::new(n32::from(0.0), n32::from(0.0));
    start.shadow_offset = NormVector::new(n32::from(5.0), n32::from(5.0));
    start.rotation = 0.0;
    start.opacity = 1.0;
    start.stroke_width = n32::from(2.0);
    start.shadow_spread = 4.0;
    start.fill = [0.0, 0.2, 0.4, 1.0];
    start.stroke = [0.1, 0.3, 0.5, 1.0];
    start.shadow_color = [0.0, 0.0, 0.0, 0.5];

    let origin = start.origin;
    transforms.push(origin, &start);

    let mut end = Transform::default();
    end.origin = NormVector::new(n32::from(30.0), n32::from(40.0));
    end.position = NormVector::new(n32::from(100.0), n32::from(200.0));
    end.scale = NormVector::new(n32::from(3.0), n32::from(5.0));
    end.skew = NormVector::new(n32::from(10.0), n32::from(20.0));
    end.shadow_offset = NormVector::new(n32::from(15.0), n32::from(25.0));
    end.rotation = 180.0;
    end.opacity = 0.0;
    end.stroke_width = n32::from(6.0);
    end.shadow_spread = 8.0;
    end.fill = [1.0, 0.8, 0.6, 0.0];
    end.stroke = [0.9, 0.7, 0.5, 0.0];
    end.shadow_color = [1.0, 1.0, 1.0, 1.0];

    // Interpolate at progress = 0.5
    transforms.interpolate(0, &end, Easing::Linear, 0.5);

    let interpolated = transforms
        .get(0)
        .expect("Transform should exist at index 0");
    assert!((interpolated.origin.x.value - 20.0).abs() < 1e-4);
    assert!((interpolated.origin.y.value - 30.0).abs() < 1e-4);
    assert!((interpolated.position.x.value - 50.0).abs() < 1e-4);
    assert!((interpolated.position.y.value - 100.0).abs() < 1e-4);
    assert!((interpolated.scale.x.value - 2.0).abs() < 1e-4);
    assert!((interpolated.scale.y.value - 3.0).abs() < 1e-4);
    assert!((interpolated.skew.x.value - 5.0).abs() < 1e-4);
    assert!((interpolated.skew.y.value - 10.0).abs() < 1e-4);
    assert!((interpolated.shadow_offset.x.value - 10.0).abs() < 1e-4);
    assert!((interpolated.shadow_offset.y.value - 15.0).abs() < 1e-4);
    assert!((interpolated.rotation - 90.0).abs() < 1e-4);
    assert!((interpolated.opacity - 0.5).abs() < 1e-4);
    assert!((interpolated.stroke_width.value - 4.0).abs() < 1e-4);
    assert!((interpolated.shadow_spread - 6.0).abs() < 1e-4);
    assert!((interpolated.fill[0] - 0.5).abs() < 1e-4);
    assert!((interpolated.fill[1] - 0.5).abs() < 1e-4);
    assert!((interpolated.fill[2] - 0.5).abs() < 1e-4);
    assert!((interpolated.fill[3] - 0.5).abs() < 1e-4);
    assert!((interpolated.stroke[0] - 0.5).abs() < 1e-4);
    assert!((interpolated.stroke[1] - 0.5).abs() < 1e-4);
    assert!((interpolated.stroke[2] - 0.5).abs() < 1e-4);
    assert!((interpolated.stroke[3] - 0.5).abs() < 1e-4);
    assert!((interpolated.shadow_color[0] - 0.5).abs() < 1e-4);
    assert!((interpolated.shadow_color[1] - 0.5).abs() < 1e-4);
    assert!((interpolated.shadow_color[2] - 0.5).abs() < 1e-4);
    assert!((interpolated.shadow_color[3] - 0.75).abs() < 1e-4);

    // Out-of-bounds index should safely no-op
    transforms.interpolate(999, &end, Easing::Linear, 0.5);
}

#[test]
fn test_simd_primitives() {
    let a = [1.0, 2.0, 3.0, 4.0];
    let b = [5.0, 6.0, 7.0, 8.0];
    let res = lerp_f32x4(a, b, 0.25);
    assert!((res[0] - 2.0).abs() < 1e-5);
    assert!((res[1] - 3.0).abs() < 1e-5);
    assert!((res[2] - 4.0).abs() < 1e-5);
    assert!((res[3] - 5.0).abs() < 1e-5);

    let slice_a = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0];
    let slice_b = [100.0, 110.0, 120.0, 130.0, 140.0, 150.0];
    let mut slice_out = [0.0; 6];
    lerp_slice(&slice_a, &slice_b, &mut slice_out, 0.5);
    for i in 0..6 {
        let expected = slice_a[i] + (slice_b[i] - slice_a[i]) * 0.5;
        assert!((slice_out[i] - expected).abs() < 1e-5);
    }
}

#[test]
fn test_transform_with_shadow_and_glow() {
    use splash2d_core::gfx::color::Color;

    let shadow_color = Color::new(255, 0, 0, 128);
    let t = Transform::default().with_shadow(
        NormVector::new(n32::from(10.0), n32::from(-5.0)),
        15.0,
        shadow_color,
    );

    assert_eq!(t.shadow_offset.x.value, 10.0);
    assert_eq!(t.shadow_offset.y.value, -5.0);
    assert_eq!(t.shadow_spread, 15.0);
    assert_eq!(t.shadow_color, shadow_color.to_float_array());

    let glow_color = Color::new(0, 255, 255, 200);
    let g = Transform::default().with_glow(25.0, glow_color);

    assert_eq!(g.shadow_offset.x.value, 0.0);
    assert_eq!(g.shadow_offset.y.value, 0.0);
    assert_eq!(g.shadow_spread, 25.0);
    assert_eq!(g.shadow_color, glow_color.to_float_array());
}

#[test]
fn test_single_segment_loop_wraps_continuously() {
    use splash2d_core::engine::geometry::entities::transition::{ActiveTrack, TrackStepRef};

    let mut start_t = Transform::default();
    start_t.rotation = 0.0;
    let mut end_t = Transform::default();
    end_t.rotation = std::f32::consts::TAU;

    let mut track = ActiveTrack::new(start_t);
    track.set_transform(8000, end_t, Some(Easing::Linear));
    assert!(track.loop_anim);

    // Initial frame at 0ms: arms segment (0, 1) and triggers uniform update
    let (active, changed) = track.step_segment(0);
    assert!(active);
    assert!(changed, "First frame must trigger uniform upload");
    let (_, _, start_time, duration, _, is_animated) = track.get_segment();
    assert!(is_animated);
    assert_eq!(start_time, 0.0);
    assert_eq!(duration, 8000.0);

    // Mid-segment at 4000ms: active, but no uniform update needed
    let (active, changed) = track.step_segment(4000);
    assert!(active);
    assert!(
        !changed,
        "Mid-segment step should not re-trigger uniform upload"
    );

    // Loop wrap at 8000ms: loop wraps, must trigger uniform update with start_time = 8000
    let (active, changed) = track.step_segment(8000);
    assert!(active);
    assert!(
        changed,
        "Loop wrap boundary must trigger uniform update even on single-segment track!"
    );
    let (_, _, start_time, duration, _, is_animated) = track.get_segment();
    assert!(is_animated);
    assert_eq!(start_time, 8000.0);
    assert_eq!(duration, 8000.0);

    // Mid-segment in loop 1 at 12000ms: active, no uniform update
    let (active, changed) = track.step_segment(12000);
    assert!(active);
    assert!(!changed);

    // Second loop wrap at 16000ms: must trigger uniform update with start_time = 16000
    let (active, changed) = track.step_segment(16000);
    assert!(active);
    assert!(changed, "Second loop wrap must trigger uniform update!");
    let (_, _, start_time, duration, _, _) = track.get_segment();
    assert_eq!(start_time, 16000.0);
    assert_eq!(duration, 8000.0);

    // Test CPU path (step_eval_ref) across multiple loops:
    let mut eval_track = ActiveTrack::new(start_t);
    eval_track.set_transform(8000, end_t, Some(Easing::Linear));

    // Step at 0ms
    match eval_track.step_eval_ref(0) {
        TrackStepRef::Interpolate { progress, .. } => assert!((progress - 0.0).abs() < 1e-4),
        _ => panic!("Expected Interpolate at 0ms"),
    }

    // Step at 4000ms (0.5 progress)
    match eval_track.step_eval_ref(4000) {
        TrackStepRef::Interpolate { progress, .. } => assert!((progress - 0.5).abs() < 1e-4),
        _ => panic!("Expected Interpolate at 4000ms"),
    }

    // Step at 8000ms (wraps to 0.0 progress)
    match eval_track.step_eval_ref(8000) {
        TrackStepRef::Interpolate { progress, .. } => assert!((progress - 0.0).abs() < 1e-4),
        _ => panic!("Expected Interpolate at 8000ms wrap"),
    }

    // Step at 12000ms (0.5 progress in loop 2)
    match eval_track.step_eval_ref(12000) {
        TrackStepRef::Interpolate { progress, .. } => assert!((progress - 0.5).abs() < 1e-4),
        _ => panic!("Expected Interpolate at 12000ms in loop 2"),
    }

    // Never settles when loop_anim is true
    assert!(!eval_track.is_settled);
}
