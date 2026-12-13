#![cfg(all(not(target_arch = "wasm32"), feature = "canvas"))]

use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::{
            path::{Path, PathCommand},
            shape_primitive::ShapePrimitive,
            text::Text,
        },
    },
    geometry::shapes::{ellipse::Ellipse, rect::Rectangle},
    math::{
        coords::{Extent, NormVector},
        norm::n32,
    },
    sys::viewport::Viewport,
};
use splash2d_web::engine::canvas::{
    command_context::format_canvas_font,
    geometry::{
        compute_shape_world_aabb, is_identity_linear_transform, is_shape_visible_in_viewport,
    },
    layer_cache::{
        should_cache_static_layer, StaticLayerInvalidationIndex, MAX_LAYER_BACKING_DIM,
        MAX_STATIC_LAYER_CACHES,
    },
    state::CanvasStateTracker,
};

#[test]
fn test_canvas_state_tracker_deduplicates_styles_and_restores_stack() {
    let mut tracker = CanvasStateTracker::new();

    assert!(tracker.should_set_fill(0x112233, 255));
    assert!(!tracker.should_set_fill(0x112233, 255));
    assert!(tracker.should_set_stroke(0x445566, 128));
    assert!(!tracker.should_set_stroke(0x445566, 128));
    assert!(tracker.should_set_line_width(2.0));
    assert!(!tracker.should_set_line_width(2.0));
    assert!(tracker.should_set_global_alpha(0.75));
    assert!(!tracker.should_set_global_alpha(0.75));
    assert!(tracker.should_set_font_id(4));
    assert!(!tracker.should_set_font_id(4));
    assert!(tracker.should_set_text_align_id(1));
    assert!(!tracker.should_set_text_align_id(1));
    assert!(tracker.should_set_text_baseline_id(2));
    assert!(!tracker.should_set_text_baseline_id(2));

    assert!(!tracker.is_transform_dirty());
    tracker.mark_transform_dirty();
    assert!(tracker.is_transform_dirty());

    assert!(!tracker.has_active_shadow());
    assert!(tracker.should_set_shadow_blur(8.0));
    assert!(tracker.has_active_shadow());

    tracker.save();
    assert_eq!(tracker.stack_depth(), 1);
    assert!(tracker.should_set_fill(0xabcdef, 255));
    assert!(tracker.should_set_font_id(9));
    tracker.mark_transform_clean();

    tracker.restore();
    assert_eq!(tracker.stack_depth(), 0);
    // Original state before save() is restored
    assert!(!tracker.should_set_fill(0x112233, 255));
    assert!(!tracker.should_set_font_id(4));
    assert!(tracker.is_transform_dirty());

    tracker.reset();
    assert_eq!(tracker.stack_depth(), 0);
    assert!(!tracker.is_transform_dirty());
    assert!(!tracker.has_active_shadow());
    assert!(tracker.should_set_fill(0x112233, 255));
}

#[test]
fn test_format_canvas_font_strips_weight_and_extension() {
    assert_eq!(
        format_canvas_font("Inter-Regular.ttf", 18),
        "18px \"Inter\", sans-serif"
    );
    assert_eq!(
        format_canvas_font("Roboto.woff2", 14),
        "14px \"Roboto\", sans-serif"
    );
    assert_eq!(format_canvas_font("monospace", 12), "12px monospace");
}

#[test]
fn test_identity_linear_transform_detection() {
    assert!(is_identity_linear_transform(0.0, 1.0, 1.0));
    assert!(is_identity_linear_transform(1e-7, 1.0 - 5e-7, 1.0 + 5e-7));
    assert!(!is_identity_linear_transform(0.05, 1.0, 1.0));
    assert!(!is_identity_linear_transform(0.0, 1.5, 1.0));
    assert!(!is_identity_linear_transform(0.0, 1.0, 0.5));
}

#[test]
fn test_viewport_aabb_culling_handles_visible_offscreen_rotated_and_dynamic_shapes() {
    let extent = Extent::new(1000.0, 600.0);
    let vp = Viewport::new(extent.width, extent.height);

    // 1. Visible axis-aligned rectangle at (100, 100) sized 200x100
    let rect_prim = ShapePrimitive::Rectangle(Rectangle::new(
        vp.normalize_width(200.0),
        vp.normalize_height(100.0),
    ));
    let mut rect_tf = Transform {
        position: NormVector::new(vp.normalize_width(100.0), vp.normalize_height(100.0)),
        ..Default::default()
    };
    let aabb_visible =
        compute_shape_world_aabb(&rect_prim, &rect_tf, &NormVector::default(), &extent)
            .expect("rectangle has bounded AABB");
    assert!(is_shape_visible_in_viewport(aabb_visible, &extent, 2.0));
    assert!(aabb_visible[0] <= 100.0 && aabb_visible[2] >= 300.0);
    assert!(aabb_visible[1] <= 100.0 && aabb_visible[3] >= 200.0);

    // 2. Offscreen rectangle well outside viewport right edge
    rect_tf.position = NormVector::new(vp.normalize_width(1200.0), vp.normalize_height(100.0));
    let aabb_offscreen =
        compute_shape_world_aabb(&rect_prim, &rect_tf, &NormVector::default(), &extent)
            .expect("offscreen rectangle has bounded AABB");
    assert!(!is_shape_visible_in_viewport(aabb_offscreen, &extent, 2.0));

    // 3. Rotated ellipse near edge should still produce conservative AABB
    let ellipse_prim = ShapePrimitive::Ellipse(Ellipse {
        radius: NormVector::new(vp.normalize_width(50.0), vp.normalize_height(20.0)),
    });
    let ellipse_tf = Transform {
        position: NormVector::new(vp.normalize_width(980.0), vp.normalize_height(300.0)),
        rotation: std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    let aabb_rot =
        compute_shape_world_aabb(&ellipse_prim, &ellipse_tf, &NormVector::default(), &extent)
            .expect("ellipse has bounded AABB");
    assert!(is_shape_visible_in_viewport(aabb_rot, &extent, 2.0));

    // 4. Bounded path works accurately
    let path_prim = ShapePrimitive::Path(Path {
        points: vec![
            PathCommand::Move {
                position: NormVector::new(vp.normalize_width(-200.0), vp.normalize_height(-200.0)),
            },
            PathCommand::Line {
                position: NormVector::new(vp.normalize_width(-150.0), vp.normalize_height(-150.0)),
                radius: n32::default(),
            },
        ],
        closed: false,
    });
    let aabb_path = compute_shape_world_aabb(
        &path_prim,
        &Transform::default(),
        &NormVector::default(),
        &extent,
    )
    .expect("non-empty path has bounded AABB");
    assert!(!is_shape_visible_in_viewport(aabb_path, &extent, 2.0));

    // 5. Unmeasured text returns None so frame 1 measurement is never culled
    let unmeasured_text = ShapePrimitive::Text(Text::new(
        "Hello".to_string(),
        16,
        "Inter".to_string(),
        None,
        None,
        None,
    ));
    assert!(compute_shape_world_aabb(
        &unmeasured_text,
        &Transform::default(),
        &NormVector::default(),
        &extent
    )
    .is_none());
}

#[test]
fn test_static_layer_policy_and_invalidation_lru_index() {
    let normal_extent = Extent::new(1280.0, 720.0);
    assert!(!should_cache_static_layer(2, &normal_extent, 1.0));
    assert!(should_cache_static_layer(3, &normal_extent, 1.0));
    assert!(!should_cache_static_layer(
        10,
        &Extent::new(0.0, 720.0),
        1.0
    ));

    let oversized = Extent::new((MAX_LAYER_BACKING_DIM + 1) as f32, 600.0);
    assert!(!should_cache_static_layer(5, &oversized, 1.0));

    let mut idx = StaticLayerInvalidationIndex::new();
    assert_eq!(idx.register_target(100, &[1, 2, 3]), None);
    assert_eq!(idx.register_target(200, &[4, 5, 6]), None);
    assert!(!idx.is_dirty(100));

    assert!(idx.mark_shape_dirty(2));
    assert!(idx.is_dirty(100));
    assert!(!idx.is_dirty(200));
    idx.clear_dirty(100);
    assert!(!idx.is_dirty(100));

    // Fill remaining capacity up to MAX_STATIC_LAYER_CACHES and verify LRU eviction
    for k in 2..MAX_STATIC_LAYER_CACHES {
        let base = (k + 1) * 10;
        assert_eq!(
            idx.register_target(1000 + k as u64, &[base, base + 1, base + 2]),
            None
        );
    }
    assert_eq!(idx.cached_target_count(), MAX_STATIC_LAYER_CACHES);

    // Touch 100 so 200 becomes the oldest LRU entry
    idx.touch(100);
    let evicted = idx.register_target(9999, &[90, 91, 92]);
    assert_eq!(evicted, Some(200));
    assert_eq!(idx.cached_target_count(), MAX_STATIC_LAYER_CACHES);
}
