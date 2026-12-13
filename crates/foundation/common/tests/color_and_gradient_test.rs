use std::f32::consts::PI;

use splash_common::animation::lerp::Lerp;
use splash_common::color::{
    AngularGradient, BlendMode, Color, ColorGradient, LinearGradient, RadialGradient, SpreadMode,
};

#[test]
fn test_color_hex_parsing() {
    let c1 = Color::new_hex("#ff5555");
    assert_eq!(c1.r, 255);
    assert_eq!(c1.g, 85);
    assert_eq!(c1.b, 85);
    assert_eq!(c1.a, 255);

    let c2 = Color::new_hex("#fff");
    assert_eq!(c2.r, 255);
    assert_eq!(c2.g, 255);
    assert_eq!(c2.b, 255);
    assert_eq!(c2.a, 255);

    let c3 = Color::new_hex("#00000000");
    assert_eq!(c3.r, 0);
    assert_eq!(c3.g, 0);
    assert_eq!(c3.b, 0);
    assert_eq!(c3.a, 0);

    let c4 = Color::new_hex("#12345678");
    assert_eq!(c4.r, 0x12);
    assert_eq!(c4.g, 0x34);
    assert_eq!(c4.b, 0x56);
    assert_eq!(c4.a, 0x78);

    // Empty or malformed fallback
    let c_fallback = Color::new_hex("");
    assert_eq!(c_fallback.a, 255);
}

#[test]
fn test_color_float_and_hsl_conversions() {
    let c = Color::from_float(0.5, 0.25, 0.75, 1.0);
    let (r, g, b, a): (f32, f32, f32, f32) = c.to_float();
    assert!((r - 0.5).abs() < 0.01);
    assert!((g - 0.25).abs() < 0.01);
    assert!((b - 0.75).abs() < 0.01);
    assert_eq!(a, 1.0);

    let pure_red = Color::new(255, 0, 0, 255);
    let (h, s, l): (f32, f32, f32) = pure_red.to_hsl();
    assert!((h - 0.0).abs() < 1e-3);
    assert!((s - 100.0).abs() < 1e-3);
    assert!((l - 50.0).abs() < 1e-3);

    let from_hsl = Color::from_hsl(h, s, l, 255);
    assert_eq!(from_hsl.r, 255);
    assert_eq!(from_hsl.g, 0);
    assert_eq!(from_hsl.b, 0);
}

#[test]
fn test_color_lerp_and_harmonies() {
    let black = Color::new(0, 0, 0, 255);
    let white = Color::new(255, 255, 255, 255);

    let mid = black.lerp(&white, 0.5);
    assert!((mid.r as i16 - 127).abs() <= 1);
    assert!((mid.g as i16 - 127).abs() <= 1);
    assert!((mid.b as i16 - 127).abs() <= 1);

    // Harmonies
    let red = Color::new(255, 0, 0, 255);
    let comp = red.complementary();
    let (comp_h, _, _): (f32, f32, f32) = comp.to_hsl();
    assert!((comp_h - 180.0).abs() < 1.0); // Cyan

    let triadic = red.triadic();
    assert_eq!(triadic.len(), 3);

    // Blending
    let mixed = red.blend(&white, BlendMode::Multiply);
    assert_eq!(mixed.r, 255);
    assert_eq!(mixed.g, 0);
    assert_eq!(mixed.b, 0);
}

#[test]
fn test_gradient_extension_on_color() {
    let start_color = Color::new(255, 0, 0, 255);
    let end_color = Color::new(0, 0, 255, 255);

    // Linear extension
    let linear = start_color.linear_to(end_color, [0.0, 0.0], [100.0, 0.0]);
    assert_eq!(linear.stops.len(), 2);
    assert_eq!(linear.stops[0].offset, 0.0);
    assert_eq!(linear.stops[0].color, start_color);
    assert_eq!(linear.stops[1].offset, 1.0);
    assert_eq!(linear.stops[1].color, end_color);

    // Radial extension
    let radial = start_color.radial_to(end_color, [50.0, 50.0], 50.0);
    assert_eq!(radial.stops.len(), 2);
    assert_eq!(radial.center, [50.0, 50.0]);
    assert_eq!(radial.radius, 50.0);

    // Angular extension
    let angular = start_color.angular_to(end_color, [50.0, 50.0]);
    assert_eq!(angular.stops.len(), 2);
    assert_eq!(angular.center, [50.0, 50.0]);
}

#[test]
fn test_linear_gradient_sampling() {
    let red = Color::new(255, 0, 0, 255);
    let green = Color::new(0, 255, 0, 255);
    let blue = Color::new(0, 0, 255, 255);

    let grad = LinearGradient::new([0.0, 0.0], [1.0, 0.0])
        .add_stop(0.0, red)
        .add_stop(0.5, green)
        .add_stop(1.0, blue);

    // Sample along t
    let at_start = grad.sample(0.0);
    assert_eq!(at_start.r, 255);
    assert_eq!(at_start.g, 0);
    assert_eq!(at_start.b, 0);

    let at_mid = grad.sample(0.5);
    assert_eq!(at_mid.r, 0);
    assert_eq!(at_mid.g, 255);
    assert_eq!(at_mid.b, 0);

    let at_end = grad.sample(1.0);
    assert_eq!(at_end.r, 0);
    assert_eq!(at_end.g, 0);
    assert_eq!(at_end.b, 255);

    // Sample 2D point
    let p_mid = grad.sample_at(0.5, 50.0);
    assert_eq!(p_mid.g, 255);
}

#[test]
fn test_gradient_spread_modes() {
    let red = Color::new(255, 0, 0, 255);
    let blue = Color::new(0, 0, 255, 255);

    // Pad
    let pad_grad = LinearGradient::new([0.0, 0.0], [1.0, 0.0])
        .add_stop(0.0, red)
        .add_stop(1.0, blue)
        .with_spread(SpreadMode::Pad);

    assert_eq!(pad_grad.sample(-0.5), red);
    assert_eq!(pad_grad.sample(1.5), blue);

    // Repeat
    let repeat_grad = LinearGradient::new([0.0, 0.0], [1.0, 0.0])
        .add_stop(0.0, red)
        .add_stop(1.0, blue)
        .with_spread(SpreadMode::Repeat);

    let rep_val = repeat_grad.sample(1.25);
    let base_val = repeat_grad.sample(0.25);
    assert_eq!(rep_val, base_val);

    // Reflect
    let reflect_grad = LinearGradient::new([0.0, 0.0], [1.0, 0.0])
        .add_stop(0.0, red)
        .add_stop(1.0, blue)
        .with_spread(SpreadMode::Reflect);

    let reflected_val = reflect_grad.sample(1.25); // 2.0 - 1.25 = 0.75
    let expected_val = reflect_grad.sample(0.75);
    assert_eq!(reflected_val, expected_val);
}

#[test]
fn test_radial_gradient() {
    let center_color = Color::new(255, 255, 255, 255);
    let edge_color = Color::new(0, 0, 0, 255);

    let radial = RadialGradient::new([100.0, 100.0], 50.0)
        .add_stop(0.0, center_color)
        .add_stop(1.0, edge_color);

    // Center point sample
    let at_center = radial.sample_at(100.0, 100.0);
    assert_eq!(at_center, center_color);

    // Edge point sample (radius 50 away)
    let at_edge = radial.sample_at(150.0, 100.0);
    assert_eq!(at_edge, edge_color);

    // Midpoint sample (distance 25)
    let at_half = radial.sample_at(125.0, 100.0);
    assert!((at_half.r as i16 - 127).abs() <= 1);
}

#[test]
fn test_angular_gradient() {
    let red = Color::new(255, 0, 0, 255);
    let blue = Color::new(0, 0, 255, 255);

    let angular = AngularGradient::new([50.0, 50.0])
        .with_angles(0.0, 2.0 * PI)
        .add_stop(0.0, red)
        .add_stop(1.0, blue);

    // Angle = 0 (point to the right of center: (60, 50))
    let at_zero = angular.sample_at(60.0, 50.0);
    assert_eq!(at_zero, red);

    // Angle = PI (point to the left of center: (40, 50))
    let at_pi = angular.sample_at(40.0, 50.0);
    let mid_expected = red.lerp(&blue, 0.5);
    assert!((at_pi.r as i16 - mid_expected.r as i16).abs() <= 1);
    assert!((at_pi.b as i16 - mid_expected.b as i16).abs() <= 1);
}

#[test]
fn test_gradient_lut_and_unified_enum() {
    let red = Color::new(255, 0, 0, 255);
    let blue = Color::new(0, 0, 255, 255);

    let linear = red.linear_to(blue, [0.0, 0.0], [1.0, 0.0]);
    let lut = linear.generate_lut(256);
    assert_eq!(lut.len(), 256);
    assert_eq!(lut[0], red);
    assert_eq!(lut[255], blue);

    // Unified ColorGradient enum dispatch
    let grad_enum = ColorGradient::Linear(linear);
    assert_eq!(grad_enum.sample(0.0), red);
    assert_eq!(grad_enum.sample(1.0), blue);
    assert_eq!(grad_enum.generate_lut(16).len(), 16);
}

#[test]
fn test_linear_angle_and_stop_management() {
    let red = Color::new(255, 0, 0, 255);
    let green = Color::new(0, 255, 0, 255);
    let blue = Color::new(0, 0, 255, 255);

    let mut grad = LinearGradient::from_angle(90.0)
        .add_stop(0.0, red)
        .add_stop(1.0, blue);

    // Top-to-bottom: (0.5, 0.0) is start (red), (0.5, 1.0) is end (blue)
    assert_eq!(grad.sample_at(0.5, 0.0), red);
    assert_eq!(grad.sample_at(0.5, 1.0), blue);

    // Mutate stops: insert/update/remove
    grad = grad.add_stop(0.5, green);
    assert_eq!(grad.stops().len(), 3);
    assert_eq!(grad.sample_at(0.5, 0.5), green);

    assert!(grad.set_stop(1, 0.25, green));
    assert_eq!(grad.sample_at(0.5, 0.25), green);

    let removed = grad.remove_stop(1);
    assert!(removed.is_some());
    assert_eq!(grad.stops().len(), 2);
}

#[test]
fn test_radial_gradient_with_focal_point() {
    let white = Color::new(255, 255, 255, 255);
    let black = Color::new(0, 0, 0, 255);

    let radial = RadialGradient::new([0.5, 0.5], 0.5)
        .with_focal([0.25, 0.5])
        .add_stop(0.0, white)
        .add_stop(1.0, black);

    // At focal point -> stop 0 (white)
    assert_eq!(radial.sample_at(0.25, 0.5), white);
    // On outer boundary -> stop 1 (black)
    assert_eq!(radial.sample_at(1.0, 0.5), black);
    assert_eq!(radial.sample_at(0.0, 0.5), black);
    // Midpoint between focal (0.25) and right edge (1.0) is x = 0.625 -> t = 0.5
    let mid = radial.sample_at(0.625, 0.5);
    assert!((mid.r as i16 - 127).abs() <= 2);
}

#[test]
fn test_lattice_gradient_structured_and_area_stops() {
    use splash_common::color::{LatticeGradient, LatticeInterpolation, LatticeStop};

    let red = Color::new(255, 0, 0, 255);
    let green = Color::new(0, 255, 0, 255);
    let blue = Color::new(0, 0, 255, 255);
    let white = Color::new(255, 255, 255, 255);

    // 1. 2x2 structured lattice grid
    let mut lattice = LatticeGradient::new(2, 2, vec![red, green, blue, white])
        .with_lattice_interpolation(LatticeInterpolation::Bilinear);
    assert!(lattice.is_structured());
    assert_eq!(lattice.sample_at(0.0, 0.0), red);
    assert_eq!(lattice.sample_at(1.0, 0.0), green);
    assert_eq!(lattice.sample_at(0.0, 1.0), blue);
    assert_eq!(lattice.sample_at(1.0, 1.0), white);

    // Center of 2x2 bilinear blend = average of all 4 nodes: (127.5, 127.5, 127.5)
    let center = lattice.sample_at(0.5, 0.5);
    assert!((center.r as i16 - 127).abs() <= 2);
    assert!((center.g as i16 - 127).abs() <= 2);
    assert!((center.b as i16 - 127).abs() <= 2);

    // Mutate a lattice node in place
    assert!(lattice.set_node(1, 1, red));
    assert_eq!(lattice.sample_at(1.0, 1.0), red);

    // 2. Non-uniform 3x3 lattice with smoothstep interpolation
    let grid_3x3 = LatticeGradient::from_axes(
        vec![0.0, 0.3, 1.0],
        vec![0.0, 0.7, 1.0],
        vec![red, green, blue, white, red, green, blue, white, red],
    )
    .with_lattice_interpolation(LatticeInterpolation::Smooth);
    assert_eq!(grid_3x3.sample_at(0.3, 0.7), red);
    assert_eq!(grid_3x3.sample_at(0.3, 0.0), green);
    assert_eq!(grid_3x3.sample_at(1.0, 0.7), green);

    // 3. Freeform scattered 2D area stops
    let scattered = LatticeGradient::from_stops(vec![
        LatticeStop::new(0.2, 0.2, red),
        LatticeStop::new(0.8, 0.8, blue),
        LatticeStop::new(0.5, 0.5, green),
    ]);
    assert!(!scattered.is_structured());
    assert_eq!(scattered.sample_at(0.2, 0.2), red);
    assert_eq!(scattered.sample_at(0.5, 0.5), green);
    assert_eq!(scattered.sample_at(0.8, 0.8), blue);

    // 4. Unified ColorGradient::Lattice + area RGBA rasterization
    let unified = ColorGradient::Lattice(grid_3x3);
    let area = unified.sample_area(8, 8);
    assert_eq!(area.len(), 64);
    let rgba = unified.to_rgba_bytes(8, 8);
    assert_eq!(rgba.len(), 64 * 4);
}
