#![allow(clippy::field_reassign_with_default)]

use splash2d_core::engine::animation::easing::Easing;
use splash2d_core::engine::animation::simd::{lerp_f32x4, lerp_slice, lerp_transform};
use splash2d_core::engine::animation::transform::Transform;
use splash2d_core::engine::animation::transforms::Transforms;
use splash2d_core::math::coords::NormVector;
use splash2d_core::math::norm::n32;

#[test]
fn test_lerp_f32x4() {
    let a = [1.0, 2.0, 3.0, 4.0];
    let b = [5.0, 6.0, 7.0, 8.0];
    let out = lerp_f32x4(a, b, 0.5);
    assert!((out[0] - 3.0).abs() < 1e-5);
    assert!((out[1] - 4.0).abs() < 1e-5);
    assert!((out[2] - 5.0).abs() < 1e-5);
    assert!((out[3] - 6.0).abs() < 1e-5);
}

#[test]
fn test_lerp_slice() {
    let a = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0];
    let b = [20.0, 40.0, 60.0, 80.0, 100.0, 120.0];
    let mut out = [0.0; 6];
    lerp_slice(&a, &b, &mut out, 0.25);
    for i in 0..6 {
        let expected = a[i] + (b[i] - a[i]) * 0.25;
        assert!((out[i] - expected).abs() < 1e-5);
    }
}

#[test]
fn test_lerp_transform() {
    let mut start = Transform::default();
    start.origin = NormVector::new(n32::from(10.0), n32::from(20.0));
    start.position = NormVector::new(n32::from(0.0), n32::from(0.0));
    start.scale = NormVector::new(n32::from(1.0), n32::from(1.0));
    start.rotation = 0.0;
    start.opacity = 1.0;
    start.fill = [0.0, 0.0, 0.0, 1.0];

    let mut end = Transform::default();
    end.origin = NormVector::new(n32::from(30.0), n32::from(40.0));
    end.position = NormVector::new(n32::from(100.0), n32::from(200.0));
    end.scale = NormVector::new(n32::from(3.0), n32::from(5.0));
    end.rotation = 180.0;
    end.opacity = 0.0;
    end.fill = [1.0, 1.0, 1.0, 0.0];

    let mid = lerp_transform(&start, &end, 0.5);
    assert!((mid.origin.x.value - 20.0).abs() < 1e-4);
    assert!((mid.origin.y.value - 30.0).abs() < 1e-4);
    assert!((mid.position.x.value - 50.0).abs() < 1e-4);
    assert!((mid.position.y.value - 100.0).abs() < 1e-4);
    assert!((mid.scale.x.value - 2.0).abs() < 1e-4);
    assert!((mid.scale.y.value - 3.0).abs() < 1e-4);
    assert!((mid.rotation - 90.0).abs() < 1e-4);
    assert!((mid.opacity - 0.5).abs() < 1e-4);
    assert!((mid.fill[0] - 0.5).abs() < 1e-4);
    assert!((mid.fill[3] - 0.5).abs() < 1e-4);
}

#[test]
fn test_transforms_interpolate() {
    let mut transforms = Transforms::new();

    let mut start = Transform::default();
    start.origin = NormVector::new(n32::from(10.0), n32::from(20.0));
    start.position = NormVector::new(n32::from(0.0), n32::from(0.0));
    start.rotation = 0.0;
    start.opacity = 1.0;
    start.fill = [0.0, 0.0, 0.0, 1.0];

    transforms.push(start.origin, &start);

    let mut end = Transform::default();
    end.origin = NormVector::new(n32::from(30.0), n32::from(40.0));
    end.position = NormVector::new(n32::from(100.0), n32::from(200.0));
    end.rotation = 180.0;
    end.opacity = 0.0;
    end.fill = [1.0, 1.0, 1.0, 0.0];

    transforms.interpolate(0, &end, Easing::Linear, 0.5);

    let mid = transforms.get(0).unwrap();
    assert!((mid.origin.x.value - 20.0).abs() < 1e-4);
    assert!((mid.origin.y.value - 30.0).abs() < 1e-4);
    assert!((mid.position.x.value - 50.0).abs() < 1e-4);
    assert!((mid.position.y.value - 100.0).abs() < 1e-4);
    assert!((mid.rotation - 90.0).abs() < 1e-4);
    assert!((mid.opacity - 0.5).abs() < 1e-4);
    assert!((mid.fill[0] - 0.5).abs() < 1e-4);
    assert!((mid.fill[3] - 0.5).abs() < 1e-4);
}
