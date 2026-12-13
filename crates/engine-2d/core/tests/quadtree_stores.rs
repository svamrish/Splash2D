use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::{
            active_entity_store::{ActiveEntityStore, ActiveTrack},
            collision::CollisionBoundary,
            entity_store::{EntityRegistry, EntityStore},
            reactive_entity_store::ReactiveEntityStore,
            shape_primitive::ShapePrimitive,
            SpatialTrait,
        },
    },
    geometry::shapes::rect::Rectangle,
    math::{coords::NormVector, norm::n32},
};

#[test]
fn test_entity_stores_have_independent_quadtrees() {
    let mut entity_store = EntityStore::new();
    let mut active_store = ActiveEntityStore::new();
    let mut reactive_store = ReactiveEntityStore::new();

    let aabb = (0.0, 0.0, 10.0, 10.0);
    entity_store.add_collidable(1, aabb);
    active_store.add_collidable(2, aabb);
    reactive_store.add_collidable(3, aabb);

    let mut res_static = Vec::new();
    let mut res_active = Vec::new();
    let mut res_reactive = Vec::new();

    entity_store.query_point((5.0, 5.0), &mut res_static);
    active_store.query_point((5.0, 5.0), &mut res_active);
    reactive_store.query_point((5.0, 5.0), &mut res_reactive);

    assert_eq!(res_static, vec![1]);
    assert_eq!(res_active, vec![2]);
    assert_eq!(res_reactive, vec![3]);
}

#[test]
fn test_only_collidable_shapes_added_to_quadtrees() {
    let mut meta = EntityRegistry::new();

    // Shape 1: Non-collidable static shape
    let id_non_collidable = meta.add(NormVector::default(), NormVector::default());
    meta.set_collision_boundary(
        id_non_collidable,
        Some(CollisionBoundary::rect(n32::from(10.0), n32::from(10.0))),
    );
    meta.set_collidable(id_non_collidable, false);

    // Shape 2: Collidable static shape
    let id_collidable = meta.add(NormVector::default(), NormVector::default());
    let rect2 = Rectangle::new(n32::from(20.0), n32::from(20.0));
    meta.init_collider(id_collidable, &ShapePrimitive::Rectangle(rect2));
    assert!(meta.is_collidable(id_collidable));

    // Rebuild static quadtree
    meta.rebuild_static_quadtree();

    let mut results = Vec::new();
    meta.entity_store.query_point((5.0, 5.0), &mut results);

    // Only collidable shape is present
    assert!(results.contains(&id_collidable));
    assert!(!results.contains(&id_non_collidable));
}

#[test]
fn test_static_quadtree_updates_only_on_init_and_not_every_frame() {
    let mut meta = EntityRegistry::new();

    // Add static collidable shape at (0, 0) of size (20, 20)
    let static_id = meta.add(NormVector::default(), NormVector::default());
    let rect = Rectangle::new(n32::from(20.0), n32::from(20.0));
    meta.init_collider(static_id, &ShapePrimitive::Rectangle(rect));

    // Initially static quadtree is uninitialized
    assert!(!meta.spatial.static_quadtree_initialized);

    // Initialize quadtrees
    meta.init_quadtrees();
    assert!(meta.spatial.static_quadtree_initialized);

    let mut res = Vec::new();
    meta.entity_store.query_point((10.0, 10.0), &mut res);
    assert_eq!(res, vec![static_id]);

    // Now artificially shift the static shape's position directly
    meta.entity_store.update(0, |t| {
        t.position.x = n32::from(200.0);
    });

    // Run render_transition frame
    meta.render_transition(500);

    // Static quadtree was NOT updated this frame; point at (10, 10) still matches the initial quadtree node
    let mut res_after = Vec::new();
    meta.entity_store.query_point((10.0, 10.0), &mut res_after);
    assert_eq!(res_after, vec![static_id]);

    // And new shifted position is NOT in static quadtree yet
    let mut res_shifted = Vec::new();
    meta.entity_store
        .query_point((210.0, 10.0), &mut res_shifted);
    assert!(res_shifted.is_empty());
}

#[test]
fn test_active_and_reactive_quadtrees_update_every_frame() {
    let mut meta = EntityRegistry::new();

    // 1. Create an active collidable shape moving from (0, 0) to (100, 0) over 1000ms
    let active_id = meta.add(NormVector::default(), NormVector::default());
    let mut track = ActiveTrack::new(Transform::default());
    let mut end_t = Transform::default();
    end_t.position.x = n32::from(100.0);
    track.set_transform(1000, end_t, None);
    meta.promote_to_active(active_id);
    meta.active_entity_store.tracks[0] = track;

    let rect = Rectangle::new(n32::from(10.0), n32::from(10.0));
    meta.init_collider(active_id, &ShapePrimitive::Rectangle(rect));

    // 2. Create a reactive collidable shape with speed 100.0 in x
    let reactive_id = meta.add(NormVector::default(), NormVector::default());
    meta.promote_to_reactive(reactive_id, NormVector::from_f32(100.0, 0.0));
    let rect2 = Rectangle::new(n32::from(10.0), n32::from(10.0));
    meta.init_collider(reactive_id, &ShapePrimitive::Rectangle(rect2));
    meta.trigger(reactive_id);

    // At t=0, initialize
    meta.render_transition(0);

    let mut res_0 = Vec::new();
    meta.query_point((5.0, 5.0), &mut res_0);
    assert!(res_0.contains(&active_id));
    assert!(res_0.contains(&reactive_id));

    // At t=500ms, both have moved by ~50px to x=50
    meta.render_transition(500);

    // Origin (5, 5) no longer contains either shape
    let mut res_old = Vec::new();
    meta.query_point((5.0, 5.0), &mut res_old);
    assert!(!res_old.contains(&active_id));
    assert!(!res_old.contains(&reactive_id));

    // Both shapes are now queryable at (55.0, 5.0) in their respective quadtrees
    let mut res_new = Vec::new();
    meta.query_point((55.0, 5.0), &mut res_new);
    assert!(res_new.contains(&active_id));
    assert!(res_new.contains(&reactive_id));
}

#[test]
fn test_query_point_aggregates_all_stores_without_duplicates() {
    let mut meta = EntityRegistry::new();

    // 1 static collidable shape at origin
    let s_id = meta.add(NormVector::default(), NormVector::default());
    let rect_s = Rectangle::new(n32::from(20.0), n32::from(20.0));
    meta.init_collider(s_id, &ShapePrimitive::Rectangle(rect_s));

    // 1 active collidable shape at origin
    let a_id = meta.add(NormVector::default(), NormVector::default());
    meta.promote_to_active(a_id);
    let rect_a = Rectangle::new(n32::from(20.0), n32::from(20.0));
    meta.init_collider(a_id, &ShapePrimitive::Rectangle(rect_a));

    // 1 reactive collidable shape at origin
    let r_id = meta.add(NormVector::default(), NormVector::default());
    meta.promote_to_reactive(r_id, NormVector::default());
    let rect_r = Rectangle::new(n32::from(20.0), n32::from(20.0));
    meta.init_collider(r_id, &ShapePrimitive::Rectangle(rect_r));

    // 1 non-collidable shape at origin
    let nc_id = meta.add(NormVector::default(), NormVector::default());

    meta.init_quadtrees();

    let mut results = Vec::new();
    meta.query_point((10.0, 10.0), &mut results);

    assert_eq!(results.len(), 3);
    assert!(results.contains(&s_id));
    assert!(results.contains(&a_id));
    assert!(results.contains(&r_id));
    assert!(!results.contains(&nc_id));
}
