use splash2d_core::gfx::color::Color;

#[test]
fn test_new_hex_various() {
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

    // Invalid/empty fallback
    let c_empty = Color::new_hex("");
    assert_eq!(c_empty.a, 255);
}
