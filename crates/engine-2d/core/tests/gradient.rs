use splash2d_core::gfx::color::Color;
use splash2d_core::gfx::gradient::{
    ColorGradient, ColorStop, GradientInterpolation, LinearGradient, SpreadMode,
};

#[test]
fn test_core_gradient_reexport_api() {
    let c1 = Color::new_hex("#38bdf8");
    let c2 = Color::new_hex("#818cf8");

    // Color gradient extension
    let linear = c1
        .linear_to(c2, [0.0, 0.0], [1.0, 1.0])
        .with_spread(SpreadMode::Pad)
        .with_interpolation(GradientInterpolation::Srgb);

    let sample_start = linear.sample(0.0);
    assert_eq!(sample_start, c1);

    let sample_end = linear.sample(1.0);
    assert_eq!(sample_end, c2);

    let sample_mid = linear.sample(0.5);
    let expected_mid = Color::mix(&c1, &c2, 0.5);
    assert_eq!(sample_mid, expected_mid);

    // Multi-stop with stops
    let multi = LinearGradient::new([0.0, 0.0], [100.0, 0.0])
        .add_stop(0.0, Color::new(255, 0, 0, 255))
        .add_stop(0.5, Color::new(0, 255, 0, 255))
        .add_stop(1.0, Color::new(0, 0, 255, 255));

    assert_eq!(multi.sample_at(50.0, 0.0).g, 255);

    // Radial
    let radial = c1.radial_to(c2, [0.5, 0.5], 0.5);
    assert_eq!(radial.sample_at(0.5, 0.5), c1);
    assert_eq!(radial.sample_at(1.0, 0.5), c2);

    // Angular
    let angular = c1.angular_to(c2, [0.5, 0.5]);
    assert_eq!(angular.sample_at(1.0, 0.5), c1);

    // LUT generation
    let lut = linear.generate_lut(128);
    assert_eq!(lut.len(), 128);

    // ColorGradient enum
    let grad_enum = ColorGradient::Radial(radial);
    assert_eq!(grad_enum.sample(0.0), c1);

    // ColorStop constructor
    let stop = ColorStop::new(0.75, c1);
    assert_eq!(stop.offset, 0.75);
    assert_eq!(stop.color, c1);

    // Lattice gradient via re-export
    let c3 = Color::new_hex("#34d399");
    let c4 = Color::new_hex("#fbbf24");
    let lattice = splash2d_core::gfx::gradient::LatticeGradient::new(2, 2, vec![c1, c2, c3, c4]);
    assert_eq!(lattice.sample_at(0.0, 0.0), c1);
    assert_eq!(lattice.sample_at(1.0, 1.0), c4);
    let grad_lattice = ColorGradient::Lattice(lattice);
    assert_eq!(grad_lattice.to_rgba_bytes(4, 4).len(), 64);
}
