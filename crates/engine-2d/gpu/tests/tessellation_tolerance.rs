use splash2d_core::{
    engine::geometry::{
        path::{Path, PathCommand},
        shape_trait::PathTrait,
    },
    geometry::shapes::{ellipse::Ellipse, rect::Rectangle},
    math::{coords::NormVector, norm::n32},
};
use splash2d_gpu::Tessellator;

#[test]
fn test_tessellator_initialization() {
    let ref_size = n32::from(1.0 / 600.0);
    let tessellator = Tessellator::new(ref_size);

    assert_eq!(tessellator.min_tolerance, n32::from(0.00001));
    assert_eq!(tessellator.max_tolerance, n32::from(0.001));
    assert_eq!(tessellator.min_size, ref_size);
    assert_eq!(tessellator.max_size, ref_size * 500.0);
    assert!(!tessellator.adaptive);
}

#[test]
fn test_tolerance_calculation_bounds() {
    let ref_size = n32::from(1.0 / 600.0);
    let mut tessellator = Tessellator::new(ref_size);
    tessellator.set_adaptive(true);

    // Shapes <= min_size yield max_tolerance (0.001)
    let tol_zero = tessellator.calculate_tolerance(n32::from(0.0));
    let tol_half = tessellator.calculate_tolerance(ref_size * 0.5);
    let tol_min = tessellator.calculate_tolerance(ref_size);

    assert_eq!(tol_zero, 0.001);
    assert_eq!(tol_half, 0.001);
    assert_eq!(tol_min, 0.001);

    // Shapes >= max_size yield min_tolerance (0.00001)
    let tol_max = tessellator.calculate_tolerance(ref_size * 500.0);
    let tol_above = tessellator.calculate_tolerance(ref_size * 1000.0);

    assert_eq!(tol_max, 0.00001);
    assert_eq!(tol_above, 0.00001);
}

#[test]
fn test_tolerance_calculation_interpolation() {
    let ref_size = n32::from(1.0 / 600.0);
    let mut tessellator = Tessellator::new(ref_size);
    tessellator.set_adaptive(true);

    // Midpoint: shape_size = ref_size * 250.0
    // ratio = (ref_size * 250.0) / (ref_size * 500.0) = 0.5
    // expected = 0.001 - 0.5 * (0.001 - 0.00001) = 0.000505
    let tol_mid = tessellator.calculate_tolerance(ref_size * 250.0);
    assert!((tol_mid - 0.000505).abs() < 1e-6);

    // Strictly monotonic: as size increases, tolerance decreases
    let tol_small = tessellator.calculate_tolerance(ref_size * 50.0);
    let tol_large = tessellator.calculate_tolerance(ref_size * 400.0);
    assert!(tol_small > tol_mid);
    assert!(tol_mid > tol_large);
}

#[test]
fn test_adaptive_tessellation_flag() {
    let ref_size = n32::from(1.0 / 600.0);
    let mut tessellator = Tessellator::new(ref_size);

    // Off by default: must return fixed tolerance of 0.0001
    assert!(!tessellator.is_adaptive());
    let shape_size = ref_size * 0.5; // <= min_size
    assert_eq!(tessellator.calculate_tolerance(shape_size), 0.0001);
    assert_eq!(tessellator.calculate_tolerance(ref_size * 1000.0), 0.0001);

    // Turn on adaptive tessellation: returns calculated tolerance
    tessellator.set_adaptive(true);
    assert!(tessellator.is_adaptive());
    assert_eq!(tessellator.calculate_tolerance(shape_size), 0.001);

    // Turn back off: returns fixed tolerance of 0.0001
    tessellator.set_adaptive(false);
    assert!(!tessellator.is_adaptive());
    assert_eq!(tessellator.calculate_tolerance(shape_size), 0.0001);
}

#[test]
fn test_tessellate_rectangle() {
    let ref_size = n32::from(1.0 / 600.0);
    let tessellator = Tessellator::new(ref_size);

    let rect = Rectangle::new(n32::from(0.1), n32::from(0.1));
    let path = rect.get_path().borrow().clone();

    let [fill, stroke] = tessellator.tesellate(&path, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);

    assert!(!fill.is_empty(), "Rectangle fill should not be empty");
    assert!(!stroke.is_empty(), "Rectangle stroke should not be empty");

    // Must have closing point so first and last non-NaN vertices match
    let non_nan_stroke: Vec<_> = stroke
        .iter()
        .filter(|v| !v.position[0].is_nan())
        .copied()
        .collect();
    assert!(
        non_nan_stroke.len() >= 5,
        "Rectangle stroke must have at least 5 points (start + 3 corners + closed start)"
    );
    assert_eq!(
        non_nan_stroke.first().unwrap().position,
        non_nan_stroke.last().unwrap().position,
        "First and last stroke positions must match for a closed rectangle"
    );

    // Expanding stroke should generate 4 full quads (24 vertices) with zero end-caps
    let stroke_mesh = splash2d_gpu::shape::get_stroke_shape(&non_nan_stroke, 0.01);
    assert_eq!(
        stroke_mesh.len(),
        24,
        "Closed rectangle stroke must produce 4 quads (24 vertices)"
    );
}

#[test]
fn test_tessellate_ellipse() {
    let ref_size = n32::from(1.0 / 600.0);
    let tessellator = Tessellator::new(ref_size);

    let ellipse = Ellipse::new(NormVector::new(n32::from(0.1), n32::from(0.1)));
    let path = ellipse.get_path().borrow().clone();

    let [fill, stroke] = tessellator.tesellate(&path, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);

    assert!(!fill.is_empty(), "Ellipse fill should not be empty");
    assert!(!stroke.is_empty(), "Ellipse stroke should not be empty");
}

#[test]
fn test_vertex_count_scales_with_shape_size() {
    let ref_size = n32::from(1.0 / 600.0);
    let mut tessellator = Tessellator::new(ref_size);
    tessellator.set_adaptive(true);

    // Small ellipse (small size -> higher tolerance -> fewer segments)
    let small_ellipse = Ellipse::new(NormVector::new(n32::from(0.005), n32::from(0.005)));
    let path_small = small_ellipse.get_path().borrow().clone();
    let [fill_small, stroke_small] =
        tessellator.tesellate(&path_small, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);

    // Large ellipse (large size -> lower tolerance -> more segments)
    let large_ellipse = Ellipse::new(NormVector::new(n32::from(0.4), n32::from(0.4)));
    let path_large = large_ellipse.get_path().borrow().clone();
    let [fill_large, stroke_large] =
        tessellator.tesellate(&path_large, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);

    assert!(
        fill_large.len() > fill_small.len(),
        "Large ellipse fill vertices ({}) should be greater than small ellipse ({})",
        fill_large.len(),
        fill_small.len()
    );
    assert!(
        stroke_large.len() > stroke_small.len(),
        "Large ellipse stroke vertices ({}) should be greater than small ellipse ({})",
        stroke_large.len(),
        stroke_small.len()
    );
}

#[test]
fn test_empty_and_minimal_path_safety() {
    let ref_size = n32::from(1.0 / 600.0);
    let tessellator = Tessellator::new(ref_size);

    // 0 points
    let empty_path = Path::new(Vec::new(), false);
    let [fill_0, stroke_0] =
        tessellator.tesellate(&empty_path, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 1.0]);
    assert!(fill_0.is_empty());
    assert!(stroke_0.is_empty());

    // 1 point
    let single_point_path = Path::new(
        vec![PathCommand::Move {
            position: NormVector::new(n32::from(0.5), n32::from(0.5)),
        }],
        false,
    );
    let [fill_1, stroke_1] = tessellator.tesellate(
        &single_point_path,
        [1.0, 1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0, 1.0],
    );
    assert!(fill_1.is_empty());
    assert!(stroke_1.is_empty());
}
