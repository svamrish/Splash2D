#![cfg(all(not(target_arch = "wasm32"), feature = "canvas"))]

use splash2d_core::{
    math::{
        coords::{Extent, Vector},
        norm::n32,
    },
    sys::viewport::Viewport,
};
use splash2d_web::engine::canvas::{
    command_buffer::CommandBuffer,
    commands::Command,
    geometry::{
        compute_pivot_affine, path::svg_arc_to_center_params, scale_min_px, scale_stroke_width,
    },
};

#[test]
fn test_scale_min_px_is_exact_inverse_of_normalize_min() {
    for (w, h) in [(1280.0, 720.0), (800.0, 1200.0), (600.0, 600.0)] {
        let vp = Viewport::new(w, h);
        let extent = Extent::new(w, h);
        for px in [0.0, 3.5, 12.0, 24.0, 100.0] {
            let norm = vp.normalize_min(px);
            let recovered = scale_min_px(norm.value, &extent);
            assert!(
                (recovered - px).abs() < 1e-4,
                "Expected {px} for viewport {w}x{h}, got {recovered}"
            );
        }
    }
}

#[test]
fn test_scale_stroke_width_preserves_subpixel_and_matches_viewport() {
    let vp = Viewport::new(1280.0, 720.0);
    let extent = Extent::new(1280.0, 720.0);

    for px in [0.0, 0.25, 0.5, 1.0, 3.5, 12.0] {
        let norm: n32 = vp.normalize_width(px);
        let recovered = scale_stroke_width(norm, &extent);
        assert!(
            (recovered - px).abs() < 1e-5,
            "Expected {px}, got {recovered}"
        );
    }
}

#[test]
fn test_compute_pivot_affine_keeps_origin_fixed_at_pivot() {
    let pivot = Vector::new(320.0, 180.0);
    let origin_scaled = Vector::new(50.0, 25.0);
    let rot = 0.75_f32;
    let sx = 1.5_f32;
    let sy = 0.8_f32;

    let [a, b, c, d, e, f] = compute_pivot_affine(pivot, origin_scaled, rot, sx, sy);

    // Local point `origin_scaled` must map exactly to `pivot`
    let mapped_ox = a * origin_scaled.x + c * origin_scaled.y + e;
    let mapped_oy = b * origin_scaled.x + d * origin_scaled.y + f;
    assert!((mapped_ox - pivot.x).abs() < 1e-4);
    assert!((mapped_oy - pivot.y).abs() < 1e-4);

    // Offset point (origin_scaled + local_delta) matches scale -> rotate -> translate(pivot)
    let dx = 40.0_f32;
    let dy = -12.0_f32;
    let px = origin_scaled.x + dx;
    let py = origin_scaled.y + dy;
    let mapped_x = a * px + c * py + e;
    let mapped_y = b * px + d * py + f;

    let (sin, cos) = rot.sin_cos();
    let expected_x = pivot.x + (dx * sx) * cos - (dy * sy) * sin;
    let expected_y = pivot.y + (dx * sx) * sin + (dy * sy) * cos;
    assert!((mapped_x - expected_x).abs() < 1e-4);
    assert!((mapped_y - expected_y).abs() < 1e-4);
}

#[test]
fn test_svg_arc_to_center_params_ccw_and_cw() {
    let start = Vector::new(100.0, 0.0);
    let end = Vector::new(0.0, 100.0);

    // CCW arc (sweep_flag = false)
    let ccw = svg_arc_to_center_params(start, end, 100.0, 100.0, 0.0, false, false)
        .expect("valid CCW arc");
    assert!(ccw.anticlockwise);
    assert!(ccw.end_angle < ccw.start_angle);
    assert!((ccw.cx - 100.0).abs() < 1e-3);
    assert!((ccw.cy - 100.0).abs() < 1e-3);

    // CW arc (sweep_flag = true)
    let cw =
        svg_arc_to_center_params(start, end, 100.0, 100.0, 0.0, false, true).expect("valid CW arc");
    assert!(!cw.anticlockwise);
    assert!(cw.end_angle > cw.start_angle);
    assert!(cw.cx.abs() < 1e-3);
    assert!(cw.cy.abs() < 1e-3);
}

#[test]
fn test_svg_arc_scales_out_of_range_radii_and_rejects_degenerate() {
    // Chord is 100px, requested rx=20, ry=10 -> must scale up by sqrt((50/20)^2) = 2.5 => rx=50, ry=25
    let start = Vector::new(0.0, 0.0);
    let end = Vector::new(100.0, 0.0);
    let scaled = svg_arc_to_center_params(start, end, 20.0, 10.0, 0.0, false, true)
        .expect("out-of-range radii should scale up");
    assert!((scaled.rx - 50.0).abs() < 1e-3);
    assert!((scaled.ry - 25.0).abs() < 1e-3);
    assert!((scaled.cx - 50.0).abs() < 1e-3);
    assert!(scaled.cy.abs() < 1e-3);

    // Both endpoints must lie on the scaled ellipse
    for pt in [start, end] {
        let nx = (pt.x - scaled.cx) / scaled.rx;
        let ny = (pt.y - scaled.cy) / scaled.ry;
        assert!((nx * nx + ny * ny - 1.0).abs() < 1e-4);
    }

    // Degenerate zero radii and coincident endpoints return None
    assert!(svg_arc_to_center_params(start, end, 0.0, 50.0, 0.0, false, true).is_none());
    assert!(svg_arc_to_center_params(start, end, 50.0, 0.0, 0.0, false, true).is_none());
    assert!(svg_arc_to_center_params(start, start, 50.0, 50.0, 0.0, false, true).is_none());
}

#[test]
fn test_command_buffer_and_transform_opcode() {
    assert_eq!(Command::Transform as u32, 36);

    let mut buf = CommandBuffer::new();
    assert!(buf.is_empty());

    buf.reserve(64);
    buf.push_cmd(Command::BeginPath);
    buf.push_cmd_2(Command::MoveTo, 10.0, 20.0);
    buf.push_cmd_6(Command::Transform, 1.0, 0.0, 0.0, 1.0, 5.0, 6.0);
    buf.push_cmd_slice(
        Command::Ellipse,
        &[10.0, 20.0, 30.0, 40.0, 0.0, 0.0, std::f32::consts::PI, 1.0],
    );

    assert_eq!(buf.len(), 1 + 3 + 7 + 9);
    assert_eq!(buf.as_slice()[0], Command::BeginPath as u32 as f32);
    assert_eq!(buf.as_slice()[4], Command::Transform as u32 as f32);

    buf.clear();
    assert!(buf.is_empty());
}
