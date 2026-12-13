use splash2d_core::engine::geometry::path::PathCommand;
use splash2d_core::engine::geometry::shape_trait::PathTrait;
use splash2d_core::engine::geometry::text::Text;
use splash2d_core::geometry::shapes::sprite::Sprite;
use splash2d_core::math::coords::NormExtent;
use splash2d_core::math::norm::n32;

#[test]
fn test_text_get_path_returns_bounding_rect_path() {
    let text = Text::new(
        "Hello World".to_string(),
        16,
        "sans-serif".to_string(),
        Some(n32::from(120.0)),
        Some(n32::from(24.0)),
        None,
    );

    let path_rc = text.get_path();
    let path = path_rc.borrow();
    assert!(path.closed);
    assert_eq!(path.points.len(), 4);

    match &path.points[0] {
        PathCommand::Line { position, .. } => {
            assert_eq!(position.x, n32::from(0.0));
            assert_eq!(position.y, n32::from(0.0));
        }
        _ => panic!("Expected PathCommand::Line"),
    }

    match &path.points[2] {
        PathCommand::Line { position, .. } => {
            assert_eq!(position.x, n32::from(120.0));
            assert_eq!(position.y, n32::from(24.0));
        }
        _ => panic!("Expected PathCommand::Line"),
    }
}

#[test]
fn test_sprite_get_path_returns_bounding_rect_path() {
    let sprite = Sprite::new(
        vec![0; 16],
        NormExtent::new(n32::from(64.0), n32::from(64.0)),
        NormExtent::new(n32::from(32.0), n32::from(32.0)),
    );

    let path_rc = sprite.get_path();
    let path = path_rc.borrow();
    assert!(path.closed);
    assert_eq!(path.points.len(), 4);

    match &path.points[2] {
        PathCommand::Line { position, .. } => {
            assert_eq!(position.x, n32::from(32.0));
            assert_eq!(position.y, n32::from(32.0));
        }
        _ => panic!("Expected PathCommand::Line"),
    }
}
