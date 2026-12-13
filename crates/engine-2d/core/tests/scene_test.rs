use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::{
            entities::transition::ActiveTrack, group::Group, shape_primitive::ShapePrimitive,
        },
        scene::Scene,
    },
    geometry::shapes::rect::Rectangle,
    math::{coords::NormVector, norm::n32},
};
use std::{cell::RefCell, rc::Rc};

#[test]
fn test_scene_basic_cloning() {
    let mut scene = Scene::new();

    let mut t = Transform::default();
    t.position.x = n32::from(50.0);
    t.position.y = n32::from(75.0);

    let id0 = scene.entity_stores.add(NormVector::default(), t.position);
    assert_eq!(scene.entity_stores.entities.len(), 1);

    // Clone in-place
    let id1 = scene.clone_entity(id0).expect("Should clone entity");
    assert_eq!(id1, 1);
    assert_eq!(scene.entity_stores.entities.len(), 2);

    let pos0 = scene.entity_stores.get_world_position(id0).unwrap();
    let pos1 = scene.entity_stores.get_world_position(id1).unwrap();
    assert_eq!(pos0.x.value, 50.0);
    assert_eq!(pos1.x.value, 50.0);
    assert_eq!(pos1.y.value, 75.0);

    // Duplicate with offset
    let offset = NormVector::new(n32::from(20.0), n32::from(30.0));
    let id2 = scene
        .duplicate_entity(id0, offset)
        .expect("Should duplicate entity with offset");
    assert_eq!(id2, 2);

    let pos2 = scene.entity_stores.get_world_position(id2).unwrap();
    assert_eq!(pos2.x.value, 70.0);
    assert_eq!(pos2.y.value, 105.0);
}

#[test]
fn test_scene_duplicate_active_entity_offsets_keyframes() {
    let mut scene = Scene::new();

    let mut initial_t = Transform::default();
    initial_t.position.x = n32::from(10.0);

    let mut track = ActiveTrack::new(initial_t);
    let mut kf1 = Transform::default();
    kf1.position.x = n32::from(100.0);
    track.set_transform(1000, kf1, None);

    let id0 = scene.entity_stores.add_with_track(
        NormVector::default(),
        initial_t,
        Some(track),
        vec![],
        Default::default(),
    );

    // Duplicate with offset of (50.0, 20.0)
    let offset = NormVector::new(n32::from(50.0), n32::from(20.0));
    let id1 = scene
        .duplicate_entity(id0, offset)
        .expect("Should duplicate active entity");

    let pos0 = scene.entity_stores.get_world_position(id0).unwrap();
    let pos1 = scene.entity_stores.get_world_position(id1).unwrap();
    assert_eq!(pos0.x.value, 10.0);
    assert_eq!(pos1.x.value, 60.0);
    assert_eq!(pos1.y.value, 20.0);

    // Verify keyframe 1 in track is also translated by offset
    assert_eq!(
        scene.entity_stores.entities[id1].kind,
        splash2d_core::engine::geometry::entities::EntityKind::Active
    );
    let active_idx = scene.entity_stores.entities[id1].store_idx;
    let cloned_track = &scene.entity_stores.active_entity_store.tracks[active_idx];
    let kf_at_1000 = cloned_track
        .keyframes
        .iter()
        .find(|k| k.at_time == 1000)
        .expect("Keyframe at 1000ms should exist");
    assert_eq!(kf_at_1000.transform.position.x.value, 150.0);
    assert_eq!(kf_at_1000.transform.position.y.value, 20.0);
}

#[test]
fn test_scene_clipboard_copy_paste_cut() {
    let mut scene = Scene::new();
    assert!(!scene.has_clipboard());

    let t = Transform {
        position: NormVector::new(n32::from(100.0), n32::from(200.0)),
        ..Default::default()
    };
    let id = scene.entity_stores.add(NormVector::default(), t.position);

    let rect = ShapePrimitive::Rectangle(Rectangle::new(n32::from(50.0), n32::from(50.0)));

    // Copy to clipboard
    assert!(scene.copy_entity(id, rect));
    assert!(scene.has_clipboard());

    // Paste with custom offset
    let offset = NormVector::new(n32::from(15.0), n32::from(15.0));
    let (pasted_id1, _) = scene
        .paste_entity(Some(offset))
        .expect("Paste should succeed");
    let pos1 = scene.entity_stores.get_world_position(pasted_id1).unwrap();
    assert_eq!(pos1.x.value, 115.0);
    assert_eq!(pos1.y.value, 215.0);

    // Paste at specific world position
    let target = NormVector::new(n32::from(500.0), n32::from(600.0));
    let (pasted_id2, _) = scene
        .paste_entity_at(target)
        .expect("Paste at should succeed");
    let pos2 = scene.entity_stores.get_world_position(pasted_id2).unwrap();
    assert_eq!(pos2.x.value, 500.0);
    assert_eq!(pos2.y.value, 600.0);

    // Cut shape: removes the original
    let cut_rect = ShapePrimitive::Rectangle(Rectangle::new(n32::from(40.0), n32::from(40.0)));
    assert!(scene.cut_entity(id, cut_rect));
    assert!(scene.entity_stores.get_world_position(id).is_none());
}

#[test]
fn test_group_deep_clone_independence() {
    let mut group = Group::new();
    let rect_prim = Rc::new(RefCell::new(ShapePrimitive::Rectangle(Rectangle::new(
        n32::from(100.0),
        n32::from(100.0),
    ))));

    group.add(rect_prim, None, None, None, vec![], None);

    let cloned_group = group.clone();
    assert_eq!(cloned_group.shapes.len(), group.shapes.len());

    // Verify pointer addresses of inner RefCells are distinct (deep clone!)
    let orig_ptr = Rc::as_ptr(group.shapes[0].as_ref().unwrap());
    let clone_ptr = Rc::as_ptr(cloned_group.shapes[0].as_ref().unwrap());
    assert_ne!(
        orig_ptr, clone_ptr,
        "Nested shapes must be deep-cloned into new RefCell instances"
    );
}
