#![allow(clippy::bool_assert_comparison, clippy::field_reassign_with_default)]

use splash2d_core::engine::animation::transform::Transform;
use splash2d_core::engine::animation::tweening::Tweening;
use splash2d_core::engine::geometry::active_entity_store::{ActiveEntityStore, ActiveTrack};
use splash2d_core::engine::geometry::collision::{CollisionBoundary, CollisionTrait};
use splash2d_core::engine::geometry::entity_store::EntityRegistry;
use splash2d_core::engine::geometry::entity_store::EntityStore;
use splash2d_core::engine::geometry::group::Group;
use splash2d_core::engine::geometry::path::{Path, PathCommand};
use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
use splash2d_core::engine::geometry::text::Text;
use splash2d_core::engine::geometry::TransformStoreTrait;
use splash2d_core::geometry::shapes::{
    arc::Arc, ellipse::Ellipse, image::Image, line::Line, rect::Rectangle, sprite::Sprite,
};
use splash2d_core::math::coords::{NormExtent, NormVector};
use splash2d_core::math::norm::n32;
use std::{cell::RefCell, rc::Rc};

#[test]
fn test_rect_boundary_and_intersection() {
    let r1 = CollisionBoundary::rect(n32::from(10.0), n32::from(10.0));
    let r2 = CollisionBoundary::Rectangle {
        min: NormVector::new(n32::from(5.0), n32::from(5.0)),
        max: NormVector::new(n32::from(15.0), n32::from(15.0)),
    };
    let r3 = CollisionBoundary::Rectangle {
        min: NormVector::new(n32::from(20.0), n32::from(20.0)),
        max: NormVector::new(n32::from(30.0), n32::from(30.0)),
    };

    assert!(r1.intersects(&r2));
    assert!(r2.intersects(&r1));
    assert!(!r1.intersects(&r3));
    assert!(r1.contains_point(NormVector::new(n32::from(5.0), n32::from(5.0))));
    assert!(!r1.contains_point(NormVector::new(n32::from(15.0), n32::from(5.0))));
}

#[test]
fn test_circle_boundary_and_intersection() {
    let c1 = CollisionBoundary::circle(
        NormVector::new(n32::from(10.0), n32::from(10.0)),
        n32::from(5.0),
    );
    let c2 = CollisionBoundary::circle(
        NormVector::new(n32::from(15.0), n32::from(10.0)),
        n32::from(5.0),
    );
    let c3 = CollisionBoundary::circle(
        NormVector::new(n32::from(30.0), n32::from(30.0)),
        n32::from(5.0),
    );

    assert!(c1.intersects(&c2));
    assert!(!c1.intersects(&c3));
    assert!(c1.contains_point(NormVector::new(n32::from(12.0), n32::from(10.0))));
    assert!(!c1.contains_point(NormVector::new(n32::from(20.0), n32::from(10.0))));
}

#[test]
fn test_circle_rect_intersection() {
    let circle = CollisionBoundary::circle(
        NormVector::new(n32::from(10.0), n32::from(10.0)),
        n32::from(5.0),
    );
    let rect_hit = CollisionBoundary::Rectangle {
        min: NormVector::new(n32::from(12.0), n32::from(12.0)),
        max: NormVector::new(n32::from(20.0), n32::from(20.0)),
    };
    let rect_miss = CollisionBoundary::Rectangle {
        min: NormVector::new(n32::from(20.0), n32::from(20.0)),
        max: NormVector::new(n32::from(30.0), n32::from(30.0)),
    };

    assert!(circle.intersects(&rect_hit));
    assert!(rect_hit.intersects(&circle));
    assert!(!circle.intersects(&rect_miss));
    assert!(!rect_miss.intersects(&circle));
}

#[test]
fn test_line_intersection() {
    let l1 = CollisionBoundary::line(
        NormVector::new(n32::from(0.0), n32::from(0.0)),
        NormVector::new(n32::from(10.0), n32::from(10.0)),
    );
    let l2 = CollisionBoundary::line(
        NormVector::new(n32::from(0.0), n32::from(10.0)),
        NormVector::new(n32::from(10.0), n32::from(0.0)),
    );
    let l3 = CollisionBoundary::line(
        NormVector::new(n32::from(20.0), n32::from(0.0)),
        NormVector::new(n32::from(20.0), n32::from(10.0)),
    );

    assert!(l1.intersects(&l2));
    assert!(!l1.intersects(&l3));

    let circle = CollisionBoundary::circle(
        NormVector::new(n32::from(5.0), n32::from(5.0)),
        n32::from(1.0),
    );
    assert!(l1.intersects(&circle));
}

#[test]
fn test_shape_implementations_collision_boundary() {
    // 1. Rectangle
    let rect = Rectangle::new(n32::from(100.0), n32::from(50.0));
    assert_eq!(
        rect.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(100.0), n32::from(50.0)),
        }
    );

    // 2. Ellipse (circular)
    let circle_ellipse = Ellipse::new(NormVector::new(n32::from(30.0), n32::from(30.0)));
    assert_eq!(
        circle_ellipse.get_collision_boundary(),
        CollisionBoundary::Circle {
            center: NormVector::new(n32::from(30.0), n32::from(30.0)),
            radius: n32::from(30.0),
        }
    );

    // 3. Ellipse (non-circular)
    let non_circle_ellipse = Ellipse::new(NormVector::new(n32::from(40.0), n32::from(20.0)));
    assert_eq!(
        non_circle_ellipse.get_collision_boundary(),
        CollisionBoundary::Ellipse {
            center: NormVector::new(n32::from(40.0), n32::from(20.0)),
            radius_x: n32::from(40.0),
            radius_y: n32::from(20.0),
        }
    );

    // 4. Arc
    let arc = Arc::new(n32::from(25.0), 0.0, std::f32::consts::PI);
    assert_eq!(
        arc.get_collision_boundary(),
        CollisionBoundary::Circle {
            center: NormVector::new(n32::from(25.0), n32::from(25.0)),
            radius: n32::from(25.0),
        }
    );

    // 5. Line
    let line = Line::new(
        NormVector::new(n32::from(1.0), n32::from(2.0)),
        NormVector::new(n32::from(3.0), n32::from(4.0)),
    );
    assert_eq!(
        line.get_collision_boundary(),
        CollisionBoundary::Line {
            start: NormVector::new(n32::from(1.0), n32::from(2.0)),
            end: NormVector::new(n32::from(3.0), n32::from(4.0)),
        }
    );

    // 6. Image
    let image = Image::new(
        NormExtent::new(n32::from(80.0), n32::from(60.0)),
        vec![0, 1, 2, 3],
    );
    assert_eq!(
        image.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(80.0), n32::from(60.0)),
        }
    );

    // 7. Sprite
    let sprite = Sprite::new(
        vec![0, 1, 2, 3],
        NormExtent::new(n32::from(100.0), n32::from(100.0)),
        NormExtent::new(n32::from(50.0), n32::from(50.0)),
    );
    assert_eq!(
        sprite.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(50.0), n32::from(50.0)),
        }
    );

    // 8. Text (Center alignment)
    let text = Text::new(
        "Hello".to_string(),
        16,
        "sans-serif".to_string(),
        Some(n32::from(120.0)),
        Some(n32::from(24.0)),
        None,
    );
    assert_eq!(
        text.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::new(n32::from(-60.0), n32::from(-12.0)),
            max: NormVector::new(n32::from(60.0), n32::from(12.0)),
        }
    );

    // 8b. Text (Left alignment)
    let text_left = Text::new(
        "Hello".to_string(),
        16,
        "sans-serif".to_string(),
        Some(n32::from(120.0)),
        Some(n32::from(24.0)),
        Some(splash2d_core::engine::geometry::text::TextAlign::Left),
    );
    assert_eq!(
        text_left.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::new(n32::default(), n32::from(-12.0)),
            max: NormVector::new(n32::from(120.0), n32::from(12.0)),
        }
    );

    // 9. Path
    let path = Path::new(
        vec![
            PathCommand::Line {
                position: NormVector::new(n32::from(10.0), n32::from(20.0)),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(n32::from(50.0), n32::from(80.0)),
                radius: n32::default(),
            },
        ],
        false,
    );
    let path_boundary = path.get_collision_boundary();
    assert_eq!(
        path_boundary,
        CollisionBoundary::Rectangle {
            min: NormVector::new(n32::from(10.0), n32::from(20.0)),
            max: NormVector::new(n32::from(50.0), n32::from(80.0)),
        }
    );

    // 10. Group
    let group = Group::new();
    assert_eq!(
        group.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::default(),
        }
    );

    // 11. ShapePrimitive dispatch
    let prim_rect = ShapePrimitive::Rectangle(rect);
    assert_eq!(
        prim_rect.get_collision_boundary(),
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(100.0), n32::from(50.0)),
        }
    );

    let prim_circle = ShapePrimitive::Ellipse(circle_ellipse);
    assert_eq!(
        prim_circle.get_collision_boundary(),
        CollisionBoundary::Circle {
            center: NormVector::new(n32::from(30.0), n32::from(30.0)),
            radius: n32::from(30.0),
        }
    );
}

#[test]
fn test_collision_boundary_overrides() {
    let mut store = EntityRegistry::new();
    let entity_id = store.add(NormVector::default(), NormVector::default());

    let default_rect = Rectangle::new(n32::from(100.0), n32::from(100.0));
    let prim = ShapePrimitive::Rectangle(default_rect);

    // By default collidable is false -> returns None
    assert_eq!(store.is_collidable(entity_id), false);
    assert_eq!(store.get_collision_boundary(entity_id, &prim), None);

    // After setting collision boundary override on EntityStore via set_collision_boundary, collidable becomes true
    store.set_collision_boundary(
        entity_id,
        Some(CollisionBoundary::Circle {
            center: NormVector::new(n32::from(10.0), n32::from(10.0)),
            radius: n32::from(5.0),
        }),
    );

    assert_eq!(store.is_collidable(entity_id), true);
    assert_eq!(
        store.get_collision_boundary(entity_id, &prim),
        Some(CollisionBoundary::Circle {
            center: NormVector::new(n32::from(10.0), n32::from(10.0)),
            radius: n32::from(5.0),
        })
    );

    // Test with_collision_boundary builder method on EntityRegistry
    let mut store2 = EntityRegistry::new();
    let id2 = store2.add(NormVector::default(), NormVector::default());
    let store2 = store2.with_collision_boundary(
        id2,
        CollisionBoundary::rect(n32::from(20.0), n32::from(20.0)),
    );
    assert_eq!(store2.is_collidable(id2), true);
    assert_eq!(
        store2.get_collision_boundary(id2, &prim),
        Some(CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(20.0), n32::from(20.0)),
        })
    );
}

#[test]
fn test_size_based_adaptive_collision_boundary() {
    let mut store = EntityRegistry::new();

    // 1. Small Rectangle (under EntityRegistry default threshold 0.05) -> automatically AABB rectangle collider when collidable
    let small_rect = Rectangle::new(n32::from(0.02), n32::from(0.04));
    let prim_small_rect = ShapePrimitive::Rectangle(small_rect);
    let id_small = store.add(NormVector::default(), NormVector::default());
    store.set_collidable(id_small, true);

    assert_eq!(
        store.get_collision_boundary(id_small, &prim_small_rect),
        Some(CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(0.02), n32::from(0.04)),
        })
    );

    // 2. Large Rectangle (above default threshold 0.05) -> standard rectangle collider when collidable
    let large_rect = Rectangle::new(n32::from(0.50), n32::from(0.30));
    let prim_large_rect = ShapePrimitive::Rectangle(large_rect);
    let id_large = store.add(NormVector::default(), NormVector::default());
    store.set_collidable(id_large, true);

    assert_eq!(
        store.get_collision_boundary(id_large, &prim_large_rect),
        Some(CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(0.50), n32::from(0.30)),
        })
    );

    // 3. Small Line -> automatically AABB rectangle collider when collidable
    let small_line = Line::new(
        NormVector::new(n32::from(0.01), n32::from(0.01)),
        NormVector::new(n32::from(0.03), n32::from(0.03)),
    );
    let prim_small_line = ShapePrimitive::Line(small_line);
    let id_line = store.add(NormVector::default(), NormVector::default());
    store.set_collidable(id_line, true);
    let line_boundary = store.get_collision_boundary(id_line, &prim_small_line);
    assert_eq!(
        line_boundary,
        Some(CollisionBoundary::Rectangle {
            min: NormVector::new(n32::from(0.01), n32::from(0.01)),
            max: NormVector::new(n32::from(0.03), n32::from(0.03)),
        })
    );

    // 4. Custom threshold on EntityRegistry
    let mut custom_store = EntityRegistry::new();
    custom_store.set_min_size_threshold(15.0);

    let rect_10 = Rectangle::new(n32::from(10.0), n32::from(8.0));
    let prim_10 = ShapePrimitive::Rectangle(rect_10);
    let id_10 = custom_store.add(NormVector::default(), NormVector::default());
    custom_store.set_collidable(id_10, true);

    assert_eq!(
        custom_store.get_collision_boundary(id_10, &prim_10),
        Some(CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(10.0), n32::from(8.0)),
        })
    );
}

#[test]
fn test_collidable_default_false_and_no_unnecessary_work() {
    let mut store = EntityRegistry::new();
    let id = store.add(NormVector::default(), NormVector::default());

    // By default, collidable is false
    assert_eq!(store.is_collidable(id), false);
    assert_eq!(store.get_boundary(id), None);

    // Add animation scaling to (3.0, 3.0)
    let mut tweening = Tweening::default();
    let mut transform = Transform::default();
    transform.scale = NormVector::new(n32::from(3.0), n32::from(3.0));
    tweening.tween.set_transform(1000, transform, None);
    store.set_tweening(id, tweening);

    // Render transition - since collidable is false, no collider work/boundary update is done
    store.render_transition(500);
    assert_eq!(store.entities[id].collider.collidable, false);
    assert_eq!(store.get_boundary(id), None);

    // Now enable collidable via init_collider
    let rect = Rectangle::new(n32::from(10.0), n32::from(10.0));
    let prim = ShapePrimitive::Rectangle(rect);
    store.init_collider(id, &prim);

    assert_eq!(store.is_collidable(id), true);
    assert!(store.get_boundary(id).is_some());
}

#[test]
fn test_collision_boundary_stored_and_scaled_on_transform() {
    let mut store = EntityRegistry::new();
    let origin = NormVector::new(n32::from(0.0), n32::from(0.0));
    let entity_id = store.add(origin, NormVector::default());

    // 1. Initialize collider and verify it is stored in the colliders vector
    let rect_shape = Rectangle::new(n32::from(100.0), n32::from(50.0));
    let prim = ShapePrimitive::Rectangle(rect_shape);
    store.init_collider(entity_id, &prim);

    assert_eq!(
        store.get_boundary(entity_id),
        Some(&CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(100.0), n32::from(50.0)),
        })
    );

    // 2. Setup a transition animating scale from (1.0, 1.0) to (2.0, 3.0) over 1000ms
    let mut tweening = Tweening::default();
    let mut start_transform = Transform::default();
    start_transform.scale = NormVector::new(n32::from(1.0), n32::from(1.0));
    tweening.tween.set_transform(0, start_transform, None);

    let mut end_transform = Transform::default();
    end_transform.scale = NormVector::new(n32::from(2.0), n32::from(3.0));
    tweening.tween.set_transform(1000, end_transform, None);
    tweening.tween.loop_anim = false;

    store.set_tweening(entity_id, tweening);

    // 3. Render transition at 50% (500ms) -> scale becomes (1.5, 2.0)
    let changed = store.render_transition(500);
    assert_eq!(changed, vec![entity_id]);

    let boundary_at_500 = store.get_boundary(entity_id).unwrap();
    assert_eq!(
        *boundary_at_500,
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(150.0), n32::from(100.0)),
        }
    );

    // 4. Render transition at 100% (1000ms) -> scale becomes (2.0, 3.0)
    store.render_transition(1000);
    let boundary_at_1000 = store.get_boundary(entity_id).unwrap();
    assert_eq!(
        *boundary_at_1000,
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(200.0), n32::from(150.0)),
        }
    );
}

#[test]
fn test_group_initializes_collider_vector() {
    let mut group = Group::new();
    let rect = Rc::new(RefCell::new(ShapePrimitive::Rectangle(Rectangle::new(
        n32::from(60.0),
        n32::from(40.0),
    ))));

    // Default: no collider, collidable is false
    group.add(rect.clone(), None, None, None, vec![], None);
    assert_eq!(group.entities.is_collidable(0), false);
    assert_eq!(group.entities.entities[0].collider.collidable, false);

    // Explicit collider: with collidable = true
    let collider = splash2d_core::engine::geometry::collider::ColliderShape::with_collidable(
        CollisionBoundary::rect(n32::from(60.0), n32::from(40.0)),
        true,
    );
    group.add(rect, None, None, None, vec![], Some(collider));
    assert_eq!(group.entities.is_collidable(1), true);
    assert_eq!(
        group.entities.get_boundary(1),
        Some(&CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(n32::from(60.0), n32::from(40.0)),
        })
    );
}

#[test]
fn test_boundary_scale_around_methods() {
    // 1. Circle scaled non-uniformly transforms into Ellipse
    let circle = CollisionBoundary::circle(
        NormVector::new(n32::from(10.0), n32::from(10.0)),
        n32::from(5.0),
    );
    let scaled_circle = circle.scale(NormVector::new(n32::from(2.0), n32::from(3.0)));
    assert_eq!(
        scaled_circle,
        CollisionBoundary::Ellipse {
            center: NormVector::new(n32::from(10.0), n32::from(10.0)),
            radius_x: n32::from(10.0),
            radius_y: n32::from(15.0),
        }
    );

    // 2. Line scaled around origin
    let line = CollisionBoundary::line(
        NormVector::new(n32::from(2.0), n32::from(3.0)),
        NormVector::new(n32::from(4.0), n32::from(6.0)),
    );
    let scaled_line = line.scale_around(
        NormVector::new(n32::from(2.0), n32::from(2.0)),
        NormVector::default(),
    );
    assert_eq!(
        scaled_line,
        CollisionBoundary::Line {
            start: NormVector::new(n32::from(4.0), n32::from(6.0)),
            end: NormVector::new(n32::from(8.0), n32::from(12.0)),
        }
    );
}

#[test]
fn test_render_transition() {
    let mut store = EntityRegistry::new();
    let e1 = store.spawn();
    let mut tweening = Tweening::default();
    tweening.tween.set_transform(0, Transform::default(), None);
    let mut end_t = Transform::default();
    end_t.position.x = n32::from(100.0);
    tweening.tween.set_transform(1000, end_t, None);
    store.set_tweening(e1, tweening);

    let changed = store.render_transition(500);
    assert_eq!(changed, vec![e1]);

    let state_t = store.get_transform(e1).unwrap();
    assert!((state_t.position.x.value - 50.0).abs() < 1e-4);
}

#[test]
fn test_static_store() {
    let mut store = EntityStore::new();
    let mut t1 = Transform::default();
    t1.position.x = n32::from(10.0);
    let idx0 = store.add(100, NormVector::default(), t1);
    assert_eq!(idx0, 0);
    assert_eq!(store.len(), 1);
    assert_eq!(store.get_world_position(0).unwrap().x.value, 10.0);

    let mut t2 = Transform::default();
    t2.position.x = n32::from(20.0);
    let idx1 = store.add(101, NormVector::default(), t2);
    assert_eq!(idx1, 1);
    assert_eq!(store.len(), 2);

    // Swap remove first
    let swapped = store.swap_remove(0);
    assert_eq!(swapped, Some(101));
    assert_eq!(store.len(), 1);
    assert_eq!(store.get_world_position(0).unwrap().x.value, 20.0);
}

#[test]
fn test_active_entity_store() {
    let mut store = ActiveEntityStore::new();
    let mut track = ActiveTrack::new(Transform::default());
    let mut end_t = Transform::default();
    end_t.position.x = n32::from(100.0);
    track.set_transform(1000, end_t, None);

    let idx = store.add_with_track(200, NormVector::default(), Transform::default(), track);
    assert_eq!(idx, 0);

    let changed = store.step(500);
    assert_eq!(changed, vec![200]);
    let cur = store.get_transform(0).unwrap();
    assert!((cur.position.x.value - 50.0).abs() < 1e-4);
}

#[test]
fn test_check_collision_and_hit_test_point() {
    let mut registry = EntityRegistry::new();
    let id_a = registry.add(NormVector::default(), NormVector::from_f32(10.0, 10.0));
    let id_b = registry.add(NormVector::default(), NormVector::from_f32(15.0, 15.0));
    let id_c = registry.add(NormVector::default(), NormVector::from_f32(100.0, 100.0));

    let rect_a = Rectangle::new(n32::from(20.0), n32::from(20.0));
    let rect_b = Rectangle::new(n32::from(20.0), n32::from(20.0));
    let rect_c = Rectangle::new(n32::from(20.0), n32::from(20.0));

    registry.init_collider(id_a, &ShapePrimitive::Rectangle(rect_a));
    registry.init_collider(id_b, &ShapePrimitive::Rectangle(rect_b));
    registry.init_collider(id_c, &ShapePrimitive::Rectangle(rect_c));

    assert!(registry.check_collision(id_a, id_b));
    assert!(registry.check_collision(id_b, id_a));
    assert!(!registry.check_collision(id_a, id_c));

    assert!(registry.hit_test_point(id_a, 15.0, 15.0));
    assert!(!registry.hit_test_point(id_a, 50.0, 50.0));
}
