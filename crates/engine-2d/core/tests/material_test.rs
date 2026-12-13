use splash2d_core::engine::material::PhysicalMaterial;

#[test]
fn test_physical_material_defaults() {
    let mat = PhysicalMaterial::default();
    assert_eq!(mat.roughness, 0.0);
    assert_eq!(mat.ior, 1.0);
    assert_eq!(mat.transmission, 0.0);
    assert_eq!(mat.dispersion, 0.0);
    assert_eq!(mat.metallic, 0.0);
    assert_eq!(mat.emissive, 0.0);
    assert_eq!(mat.specular, 1.0);
    assert_eq!(mat.subsurface, [0.0; 4]);
    assert_eq!(mat.subsurface_radius, 0.0);
    assert_eq!(mat.bevel, 1.0);
    assert_eq!(mat.clearcoat, 0.0);
    assert_eq!(mat.sheen, 0.0);
    assert!(!mat.is_active());
}

#[test]
fn test_physical_material_builders() {
    let mat = PhysicalMaterial::default()
        .with_bevel(0.5)
        .with_clearcoat(0.8)
        .with_sheen(0.3)
        .with_emissive(1.5)
        .with_subsurface([0.98, 0.75, 0.14, 0.6], 0.4);

    assert_eq!(mat.bevel, 0.5);
    assert_eq!(mat.clearcoat, 0.8);
    assert_eq!(mat.sheen, 0.3);
    assert_eq!(mat.emissive, 1.5);
    assert_eq!(mat.subsurface, [0.98, 0.75, 0.14, 0.6]);
    assert_eq!(mat.subsurface_radius, 0.4);
    assert!(mat.is_active());
}

#[test]
fn test_physical_material_is_active_conditions() {
    // Bevel customized away from 1.0 triggers active
    let mat_bevel = PhysicalMaterial::default().with_bevel(0.0);
    assert!(mat_bevel.is_active());

    // Clearcoat triggers active
    let mat_cc = PhysicalMaterial::default().with_clearcoat(0.2);
    assert!(mat_cc.is_active());

    // Sheen triggers active
    let mat_sheen = PhysicalMaterial::default().with_sheen(0.1);
    assert!(mat_sheen.is_active());

    // Emissive triggers active
    let mat_emissive = PhysicalMaterial::default().with_emissive(0.5);
    assert!(mat_emissive.is_active());
}

#[test]
fn test_uniform_packing_and_wgsl_decoding_roundtrip() {
    // 1. Default glass material with custom bevel, clearcoat, sheen, emission
    let mat = PhysicalMaterial::glass(1.52, 0.06, 0.15)
        .with_bevel(0.42)
        .with_clearcoat(0.75)
        .with_sheen(0.30)
        .with_emissive(0.85);

    let params1 = mat.to_param_vec4();
    let params2 = mat.to_param_vec4_ext();

    // Verify WGSL decoding logic for params1.x: bevel & transmission
    let trans_raw = params1[0];
    assert!(trans_raw >= 1.5);
    let decoded_bevel = ((trans_raw.floor() - 2.0) / 2000.0).clamp(0.0, 1.0);
    let decoded_trans = (trans_raw.fract() / 0.999).clamp(0.0, 1.0);
    assert!((decoded_bevel - 0.42).abs() < 0.002);
    assert!((decoded_trans - 1.0).abs() < 0.002);

    // Verify WGSL decoding logic for params1.y: sheen & ior
    let ior_raw = params1[1];
    assert!(ior_raw >= 9.5);
    let decoded_sheen = ((ior_raw.floor() - 10.0) / 2000.0).clamp(0.0, 1.0);
    let decoded_ior = 1.0 + (ior_raw.fract() / 0.999) * 2.5;
    assert!((decoded_sheen - 0.30).abs() < 0.002);
    assert!((decoded_ior - 1.52).abs() < 0.005);

    // Verify WGSL decoding logic for params2.x: clearcoat & metallic
    let metal_raw = params2[0];
    assert!(metal_raw >= 1.5);
    let decoded_cc = ((metal_raw.floor() - 2.0) / 2000.0).clamp(0.0, 1.0);
    let decoded_metal = (metal_raw.fract() / 0.999).clamp(0.0, 1.0);
    assert!((decoded_cc - 0.75).abs() < 0.002);
    assert!((decoded_metal - 0.0).abs() < 0.002);

    // Verify WGSL decoding logic for params2.y: emission & specular
    let raw_spec = params2[1];
    assert!(raw_spec >= 9.5);
    let decoded_emiss = ((raw_spec.floor() - 10.0) / 2000.0).clamp(0.0, 2.0);
    let decoded_spec = ((raw_spec.fract() / 0.999) * 2.0).clamp(0.0, 2.0);
    assert!((decoded_emiss - 0.85).abs() < 0.002);
    assert!((decoded_spec - 1.0).abs() < 0.005);
}

#[test]
fn test_uniform_packing_legacy_compatibility() {
    // When bevel=1.0, clearcoat=0.0, sheen=0.0, emissive=0.0:
    // params should match legacy raw floats directly without packing offsets!
    let legacy_mat = PhysicalMaterial::glass(1.50, 0.05, 0.20);
    let params1 = legacy_mat.to_param_vec4();
    let params2 = legacy_mat.to_param_vec4_ext();

    // Raw transmission (1.0 < 1.5)
    assert_eq!(params1[0], 1.0);
    // Raw ior (1.50 < 9.5)
    assert_eq!(params1[1], 1.50);
    // Raw metallic (0.0 < 1.5)
    assert_eq!(params2[0], 0.0);
    // Raw specular (1.0 < 9.5)
    assert_eq!(params2[1], 1.0);
}
