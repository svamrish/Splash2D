use splash2d_core::{
    engine::{
        animation::{easing::Easing, transform::Transform},
        geometry::{
            entities::entity_registry::EntityRegistry, transition::ActiveTrack, TransformStoreTrait,
        },
    },
    math::{coords::NormVector, norm::n32},
};
use splash2d_gpu::{
    wgpu_context::{ElementUniform, MaterialUniform, SceneUniforms, TransformUniform},
    wgpu_transform::GpuTransformContext,
};

#[test]
fn test_uniform_struct_memory_layout() {
    // WGSL struct layout verification: TransformUniform 224 bytes, MaterialUniform 80 bytes, ElementUniform 64 bytes
    assert_eq!(std::mem::size_of::<TransformUniform>(), 224);
    assert_eq!(std::mem::size_of::<MaterialUniform>(), 80);
    assert_eq!(std::mem::size_of::<ElementUniform>(), 64);
    assert_eq!(std::mem::size_of::<SceneUniforms>(), 32);
    assert_eq!(std::mem::align_of::<TransformUniform>(), 16);
    assert_eq!(std::mem::align_of::<MaterialUniform>(), 16);
    assert_eq!(std::mem::align_of::<ElementUniform>(), 16);
    assert_eq!(std::mem::align_of::<SceneUniforms>(), 4);
}

#[test]
fn test_gpu_transition_segment_tracking() {
    let mut registry = EntityRegistry::new();
    let transform_ctx = GpuTransformContext;

    let id0 = registry.add(NormVector::default(), NormVector::default());
    let mut track0 = ActiveTrack::new(Transform::default());
    let mut end_t0 = Transform::default();
    end_t0.position.x = n32::from(100.0);
    track0.set_transform(1000, end_t0, Some(Easing::EaseInOut));

    let mut end_t1 = Transform::default();
    end_t1.position.x = n32::from(200.0);
    track0.set_transform(2000, end_t1, Some(Easing::Linear));

    registry.promote_to_active(id0);
    registry.active_entity_store.tracks[0] = track0;

    // Static entity id1
    let id1 = registry.add(NormVector::default(), NormVector::default());

    // 1. Initial segment lookup via GpuTransformContext
    let seg0 = transform_ctx
        .get_transform_segment(&registry, id0)
        .expect("Should have segment for active entity");
    assert!(seg0.is_animated);
    assert_eq!(seg0.duration, 1000.0);
    assert_eq!(seg0.start_time, 0.0);
    assert_eq!(seg0.start.position.x.value, 0.0);
    assert_eq!(seg0.end.position.x.value, 100.0);

    let seg1 = transform_ctx
        .get_transform_segment(&registry, id1)
        .expect("Should have segment for static entity");
    assert!(!seg1.is_animated);
    assert_eq!(seg1.duration, 0.0);

    // 2. First frame at time 0
    let mut changed = Vec::new();
    let has_changes = registry.render_transition_segments_into(0, &mut changed);
    assert!(has_changes);
    // At time 0, initial segment (0, 1) was armed
    assert!(changed.contains(&id0));

    // 3. Middle of first segment at time 500ms
    changed.clear();
    let has_changes = registry.render_transition_segments_into(500, &mut changed);
    assert!(has_changes, "Should still indicate active animation");
    assert!(
        changed.is_empty(),
        "No uniform update needed during segment interpolation!"
    );

    // 4. Boundary at time 1000ms: switches to segment (1, 2)
    changed.clear();
    let has_changes = registry.render_transition_segments_into(1000, &mut changed);
    assert!(has_changes);
    assert_eq!(
        changed,
        vec![id0],
        "Segment changed, so uniform must be updated!"
    );

    let seg_mid = transform_ctx
        .get_transform_segment(&registry, id0)
        .expect("Updated segment");
    assert!(seg_mid.is_animated);
    assert_eq!(seg_mid.duration, 1000.0);
    assert_eq!(seg_mid.start_time, 1000.0);
    assert_eq!(seg_mid.start.position.x.value, 100.0);
    assert_eq!(seg_mid.end.position.x.value, 200.0);

    // 5. Middle of second segment at time 1500ms
    changed.clear();
    let has_changes = registry.render_transition_segments_into(1500, &mut changed);
    assert!(has_changes);
    assert!(
        changed.is_empty(),
        "No uniform update needed during second segment interpolation!"
    );

    // 6. Loop wrap at time 2000ms (ActiveTrack loop_anim defaults to true)
    changed.clear();
    let has_changes = registry.render_transition_segments_into(2000, &mut changed);
    assert!(has_changes);
    assert_eq!(
        changed,
        vec![id0],
        "Loop wrapped, so uniform updated for segment (0, 1) again!"
    );

    let seg_loop = transform_ctx
        .get_transform_segment(&registry, id0)
        .expect("Looped segment");
    assert!(seg_loop.is_animated);
    assert_eq!(seg_loop.duration, 1000.0);
    assert_eq!(seg_loop.start_time, 2000.0);
    assert_eq!(seg_loop.start.position.x.value, 0.0);
    assert_eq!(seg_loop.end.position.x.value, 100.0);
}

#[test]
fn test_gpu_transform_context_management() {
    let transform_ctx = GpuTransformContext;

    let mut registry = EntityRegistry::new();
    let id0 = registry.add(NormVector::default(), NormVector::default());
    let mut track0 = ActiveTrack::new(Transform::default());
    let mut end_t0 = Transform::default();
    end_t0.position.x = n32::from(100.0);
    track0.set_transform(1000, end_t0, Some(Easing::Linear));

    registry.promote_to_active(id0);
    registry.active_entity_store.tracks[0] = track0;

    let mut changed = Vec::new();
    registry.render_transition_into(500, &mut changed);
    let cpu_t = registry.get_transform(id0).unwrap();
    // At 500ms / 1000ms with linear easing, position.x should be 50.0 on CPU
    assert!((cpu_t.position.x.value - 50.0).abs() < 1e-4);
    assert_eq!(changed, vec![id0]);

    // GPU transform segment has all data ready for GPU shader
    let seg = transform_ctx.get_transform_segment(&registry, id0).unwrap();
    assert!(seg.is_animated);
    assert_eq!(seg.start.position.x.value, 0.0);
    assert_eq!(seg.end.position.x.value, 100.0);

    let uniform = transform_ctx.to_uniform(&seg, &Default::default());
    assert_eq!(uniform.is_animated, 1.0);
}

#[test]
fn test_segment_based_transitions_skip_unnecessary_calculations() {
    let mut registry = EntityRegistry::new();

    let id0 = registry.add(NormVector::default(), NormVector::default());
    let mut track0 = ActiveTrack::new(Transform::default());
    let mut end_t0 = Transform::default();
    end_t0.position.x = n32::from(100.0);
    track0.set_transform(1000, end_t0, Some(Easing::Linear));

    registry.promote_to_active(id0);
    registry.active_entity_store.tracks[0] = track0;

    // Per-frame CPU evaluation: computes interpolation and marks changed
    let mut changed = Vec::new();
    registry.render_transition_into(500, &mut changed);
    let cpu_t = registry.get_transform(id0).unwrap();
    // At 500ms / 1000ms with linear easing, position.x should be 50.0 on CPU
    assert!((cpu_t.position.x.value - 50.0).abs() < 1e-4);
    assert_eq!(changed, vec![id0]);

    // Reset transform on CPU
    registry
        .active_entity_store
        .base
        .set_transform(0, &Transform::default());

    // Continuous segment evaluation: skips CPU SIMD calculations during segments!
    changed.clear();
    registry.render_transition_segments_into(750, &mut changed);

    // During segment interpolation, changed buffer is empty (no uniform write needed)
    assert!(changed.is_empty());

    // CPU transform was NOT updated because calculation was skipped on CPU
    let skipped_cpu_t = registry.get_transform(id0).unwrap();
    assert_eq!(skipped_cpu_t.position.x.value, 0.0);

    // But segment has all data ready for GPU shader
    let seg = registry.get_transform_segment(id0).unwrap();
    assert!(seg.is_animated);
    assert_eq!(seg.start.position.x.value, 0.0);
    assert_eq!(seg.end.position.x.value, 100.0);
}

#[test]
fn test_gpu_transform_context_shadow_mapping() {
    let transform_ctx = GpuTransformContext;

    let start_t = Transform {
        shadow_offset: NormVector::new(n32::from(0.05), n32::from(0.10)),
        shadow_spread: 0.15,
        shadow_color: [1.0, 0.0, 0.5, 0.8],
        opacity: 0.5,
        ..Default::default()
    };

    let end_t = Transform {
        shadow_offset: NormVector::new(n32::from(0.10), n32::from(0.20)),
        shadow_spread: 0.30,
        shadow_color: [0.0, 1.0, 0.5, 1.0],
        opacity: 1.0,
        ..Default::default()
    };

    let seg = splash2d_gpu::wgpu_transform::TransformSegment {
        start: start_t,
        end: end_t,
        origin: NormVector::default(),
        start_time: 0.0,
        duration: 1000.0,
        easing: Easing::Linear,
        is_animated: true,
    };

    let uniform = transform_ctx.to_uniform(&seg, &Default::default());

    // start_shadow_offset should be [0.05 * 2.0, -0.10 * 2.0] = [0.10, -0.20]
    assert!((uniform.start_shadow_offset[0] - 0.10).abs() < 1e-5);
    assert!((uniform.start_shadow_offset[1] - (-0.20)).abs() < 1e-5);

    // end_shadow_offset should be [0.10 * 2.0, -0.20 * 2.0] = [0.20, -0.40]
    assert!((uniform.end_shadow_offset[0] - 0.20).abs() < 1e-5);
    assert!((uniform.end_shadow_offset[1] - (-0.40)).abs() < 1e-5);

    // alpha multiplied by opacity: 0.8 * 0.5 = 0.4
    assert!((uniform.start_shadow_color[3] - 0.4).abs() < 1e-5);
    // end alpha: 1.0 * 1.0 = 1.0
    assert!((uniform.end_shadow_color[3] - 1.0).abs() < 1e-5);

    // spread in NDC: spread * 2.0
    assert!((uniform.start_shadow_spread - 0.30).abs() < 1e-5);
    assert!((uniform.end_shadow_spread - 0.60).abs() < 1e-5);

    // Static uniform
    let static_uniform =
        transform_ctx.to_static_uniform(&start_t, NormVector::default(), &Default::default());
    assert!((static_uniform.start_shadow_offset[0] - 0.10).abs() < 1e-5);
    assert!((static_uniform.start_shadow_offset[1] - (-0.20)).abs() < 1e-5);
    assert!((static_uniform.start_shadow_spread - 0.30).abs() < 1e-5);
    assert!((static_uniform.start_shadow_color[3] - 0.4).abs() < 1e-5);
}

#[test]
fn test_shadow_uniform_offsets() {
    assert_eq!(std::mem::size_of::<TransformUniform>(), 224);
    assert_eq!(std::mem::align_of::<TransformUniform>(), 16);

    let u = TransformUniform::default();
    let base_ptr = &u as *const _ as usize;
    let shadow_off_ptr = &u.start_shadow_offset as *const _ as usize;
    let shadow_col_ptr = &u.start_shadow_color as *const _ as usize;
    let shadow_spr_ptr = &u.start_shadow_spread as *const _ as usize;

    assert_eq!(shadow_off_ptr - base_ptr, 160);
    assert_eq!(shadow_col_ptr - base_ptr, 176);
    assert_eq!(shadow_spr_ptr - base_ptr, 208);
}

#[test]
fn test_material_uniform_memory_layout() {
    assert_eq!(std::mem::size_of::<MaterialUniform>(), 80);
    assert_eq!(std::mem::align_of::<MaterialUniform>(), 16);

    let m = MaterialUniform::default();
    let base = &m as *const _ as usize;
    let optical_ptr = &m.optical as *const _ as usize;
    let surface_ptr = &m.surface as *const _ as usize;
    let volume_ptr = &m.volume as *const _ as usize;
    let geometry_ptr = &m.geometry as *const _ as usize;
    let subsurface_ptr = &m.subsurface as *const _ as usize;

    assert_eq!(optical_ptr - base, 0);
    assert_eq!(surface_ptr - base, 16);
    assert_eq!(volume_ptr - base, 32);
    assert_eq!(geometry_ptr - base, 48);
    assert_eq!(subsurface_ptr - base, 64);
}
