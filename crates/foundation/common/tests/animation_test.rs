use splash_common::animation::{
    ease_in, ease_in_out, ease_out, easing_from_str, get_eased_progress, lerp_f32x4, lerp_slice,
    AnimRef, AnimRunPolicy, Easing, Lerp, Track,
};

#[test]
fn test_easing_functions() {
    assert_eq!(get_eased_progress(Easing::Linear, 0.5), 0.5);
    assert_eq!(ease_in(0.5), 0.25);
    assert_eq!(ease_out(0.5), 0.75);
    assert_eq!(ease_in_out(0.25), 0.125);
    assert_eq!(ease_in_out(0.75), 0.875);

    assert_eq!(easing_from_str("linear"), Easing::Linear);
    assert_eq!(easing_from_str("ease-in"), Easing::EaseIn);
    assert_eq!(easing_from_str("ease-out"), Easing::EaseOut);
    assert_eq!(easing_from_str("ease-in-out"), Easing::EaseInOut);
    assert_eq!(easing_from_str("unknown"), Easing::Linear);
}

#[test]
fn test_primitive_lerp() {
    let a: f32 = 10.0;
    let b: f32 = 20.0;
    assert_eq!(a.lerp(&b, 0.5), 15.0);

    let v_a: [f32; 2] = [0.0, 10.0];
    let v_b: [f32; 2] = [10.0, 20.0];
    assert_eq!(v_a.lerp(&v_b, 0.5), [5.0, 15.0]);

    let c_a: [f32; 4] = [0.0, 0.2, 0.4, 0.6];
    let c_b: [f32; 4] = [1.0, 0.8, 0.6, 0.4];
    let c_mid = c_a.lerp(&c_b, 0.5);
    assert!((c_mid[0] - 0.5).abs() < 1e-5);
    assert!((c_mid[1] - 0.5).abs() < 1e-5);
    assert!((c_mid[2] - 0.5).abs() < 1e-5);
    assert!((c_mid[3] - 0.5).abs() < 1e-5);
}

#[test]
fn test_simd_lerp() {
    let a = [1.0f32, 2.0, 3.0, 4.0];
    let b = [5.0f32, 6.0, 7.0, 8.0];
    let res = lerp_f32x4(a, b, 0.5);
    assert_eq!(res, [3.0, 4.0, 5.0, 6.0]);

    let slice_a = [0.0f32; 8];
    let slice_b = [10.0f32; 8];
    let mut slice_out = [0.0f32; 8];
    lerp_slice(&slice_a, &slice_b, &mut slice_out, 0.25);
    assert_eq!(slice_out, [2.5f32; 8]);
}

#[test]
fn test_track_evaluation() {
    let mut track = Track::new(0.0f32).with_loop(false);
    track.add_keyframe(0, 0.0, Easing::Linear);
    track.add_keyframe(1000, 100.0, Easing::Linear);

    assert_eq!(track.sample(0), Some(0.0));
    assert_eq!(track.sample(500), Some(50.0));
    assert_eq!(track.sample(1000), Some(100.0));
    assert_eq!(track.sample(1500), Some(100.0)); // clamped when not looping
}

#[test]
fn test_anim_ref_lifecycle() {
    let mut anim = AnimRef::new(1000.0, AnimRunPolicy::Once);
    assert_eq!(anim.get_progress(), 0.0);
    assert!(!anim.is_animating());

    anim.start(0.0);
    assert!(anim.is_animating());

    anim.update(500.0);
    assert!((anim.get_progress() - 0.5).abs() < 1e-5);

    anim.update(1000.0);
    assert_eq!(anim.get_progress(), 1.0);
    assert!(!anim.is_animating());
}
