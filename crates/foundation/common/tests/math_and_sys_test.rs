use splash_common::animation::lerp::Lerp;
use splash_common::math::{
    coords::{Extent, NormVector, Scalable, Vector},
    norm::n32,
};
use splash_common::sys::{
    logger::{
        get_min_log_level, is_logging_enabled, set_logging_enabled, set_min_log_level, LogLevel,
    },
    time::now,
    viewport::Viewport,
};

#[test]
fn test_n32_operations_and_lerp() {
    let a = n32::new(50.0, 100.0);
    assert_eq!(a.value, 0.5);

    let b = n32::new(25.0, 100.0);
    assert_eq!((a + b).value, 0.75);
    assert_eq!((a - b).value, 0.25);
    assert_eq!((a * 2.0).value, 1.0);

    // Lerp
    let start = n32::new(0.0, 100.0);
    let end = n32::new(100.0, 100.0);
    let mid = start.lerp(&end, 0.5);
    assert_eq!(mid.value, 0.5);
}

#[test]
fn test_norm_vector_and_scalable() {
    let v1 = NormVector::from_f32(0.2, 0.4);
    let v2 = NormVector::from_f32(0.8, 0.6);

    let lerped = v1.lerp(&v2, 0.5);
    assert!((lerped.x.value - 0.5).abs() < 1e-5);
    assert!((lerped.y.value - 0.5).abs() < 1e-5);

    let extent = Extent::new(800.0, 600.0);
    let scaled: Vector = lerped.scale(&extent);
    assert_eq!(scaled.x, 400.0);
    assert_eq!(scaled.y, 300.0);
}

#[test]
fn test_viewport_normalization() {
    let vp = Viewport::new(800.0, 600.0);
    assert_eq!(vp.get_width(), 800.0);
    assert_eq!(vp.get_height(), 600.0);

    let norm_pos = vp.normalize(400.0, 300.0);
    assert_eq!(norm_pos.x.value, 0.5);
    assert_eq!(norm_pos.y.value, 0.5);

    let norm_w = vp.normalize_width(200.0);
    assert_eq!(norm_w.value, 0.25);
}

#[test]
fn test_sys_time_and_logger() {
    let t1 = now();
    assert!(t1 >= 0.0);

    set_logging_enabled(true);
    assert!(is_logging_enabled());

    set_min_log_level(LogLevel::Info);
    assert_eq!(get_min_log_level(), LogLevel::Info);
}
