use splash2d_core::{
    engine::{
        animation::transform::Transform,
        geometry::{entities::entity_registry::EntityRegistry, transition::ActiveTrack},
    },
    math::{coords::NormVector, norm::n32},
};
use std::time::Instant;

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct MockTransformUniform {
    start_offset: [f32; 2],
    start_scale: [f32; 2],
    start_rotation: f32,
    _pad0: [f32; 3],
    end_offset: [f32; 2],
    end_scale: [f32; 2],
    end_rotation: f32,
    _pad1: [f32; 3],
    fill_color: [f32; 4],
    stroke_color: [f32; 4],
    shadow_color: [f32; 4],
    shadow_offset: [f32; 2],
    shadow_spread: f32,
    stroke_width: f32,
    glow_spread: f32,
    _pad2: [f32; 7],
}

#[test]
fn test_benchmark_5000_entities() {
    let mut registry = EntityRegistry::new();
    let count = 5000;
    for i in 0..count {
        let id = registry.add(NormVector::default(), NormVector::default());
        let mut track = ActiveTrack::new(Transform::default());
        let mut end_t = Transform::default();
        end_t.position.x = n32::from(100.0);
        track.set_transform(1000, end_t, None);
        registry.promote_to_active(id);
        registry.active_entity_store.tracks[i] = track;
    }

    // Warm up
    let _ = registry.render_transition(16);

    // Measure 100 frames
    let _start = Instant::now();
    for frame in 2..=101 {
        let time = frame * 16;
        let _ = registry.render_transition(time);
    }

    // Benchmark A: Current WgpuContext update pattern (5,000 get_transform calls per frame)
    let mut uniform_map = indexmap::IndexMap::new();
    for i in 0..count {
        uniform_map.insert(i, ());
    }
    let mut transforms: Vec<[f32; 20]> = vec![[0.0; 20]; count];

    let start_a = Instant::now();
    for frame in 2..=101 {
        let time = frame * 16;
        let changed = registry.render_transition(time);
        for &id in &changed {
            if uniform_map.get(&id).is_some() {
                if let Some(t) = registry.get_transform(id) {
                    let origin = registry.get_origin(id).unwrap_or_default();
                    transforms[id][0] = t.position.x.value;
                    transforms[id][1] = t.position.y.value;
                    transforms[id][2] = t.rotation;
                    transforms[id][3] = origin.x.value;
                    transforms[id][4] = origin.y.value;
                }
            }
        }
    }
    let dur_a = start_a.elapsed();
    let per_a = dur_a / 100;
    println!(">>> Current update pattern (5,000 individual unpacks): {:?} ({:?} per frame, equivalent to {:.1} FPS) <<<",
        dur_a, per_a, 1.0 / per_a.as_secs_f64());

    // Benchmark B: Direct batch write from ActiveEntityStore SoA directly into transforms array
    let start_b = Instant::now();
    for frame in 2..=101 {
        let time = frame * 16;
        let _changed = registry.render_transition(time);
        // Direct batch loop
        let store = &registry.active_entity_store.base.transforms;
        for (i, &id) in registry
            .active_entity_store
            .base
            .entity_ids
            .iter()
            .enumerate()
        {
            transforms[id][0] = store.position[i][0];
            transforms[id][1] = store.position[i][1];
            transforms[id][2] = store.rotation[i];
            transforms[id][3] = store.origin[i][0];
            transforms[id][4] = store.origin[i][1];
        }
    }
    let dur_b = start_b.elapsed();
    let per_b = dur_b / 100;
    println!(
        ">>> Direct SoA batch copy: {:?} ({:?} per frame, equivalent to {:.1} FPS) <<<",
        dur_b,
        per_b,
        1.0 / per_b.as_secs_f64()
    );
}

#[test]
fn test_benchmark_100k_entities() {
    let mut registry = EntityRegistry::new();
    let count = 100_000;
    for i in 0..count {
        let id = registry.add(NormVector::default(), NormVector::default());
        let mut track = ActiveTrack::new(Transform::default());
        let mut end_t = Transform::default();
        end_t.position.x = n32::from(100.0);
        track.set_transform(1000, end_t, None);
        registry.promote_to_active(id);
        registry.active_entity_store.tracks[i] = track;
    }

    // Warm up
    let _ = registry.render_transition(16);

    let mut uniforms: Vec<MockTransformUniform> = vec![MockTransformUniform::default(); count];

    let start = Instant::now();
    for frame in 2..=51 {
        let time = frame * 16;
        let _ = registry.render_transition(time);
    }
    let dur_trans = start.elapsed();

    // Test zero-copy step_eval with index caching
    let start_eval_fast = Instant::now();
    for _ in 2..=51 {
        for i in 0..count {
            let track = &mut registry.active_entity_store.tracks[i];
            let eval_time = 500u64;
            // Cached keyframe index check
            let kfs = &track.keyframes;
            let (prev, next, easing, progress) =
                if kfs.len() >= 2 && eval_time >= kfs[0].at_time && eval_time <= kfs[1].at_time {
                    let p = &kfs[0];
                    let n = &kfs[1];
                    let prog = (eval_time - p.at_time) as f32 / (n.at_time - p.at_time) as f32;
                    (&p.transform, &n.transform, p.easing, prog)
                } else {
                    let (p_idx, n_idx) = track.find_bounding_keyframes(eval_time);
                    let p = &kfs[p_idx];
                    let n = &kfs[n_idx];
                    let prog = if p.at_time == n.at_time {
                        0.0
                    } else {
                        (eval_time - p.at_time) as f32 / (n.at_time - p.at_time) as f32
                    };
                    (&p.transform, &n.transform, p.easing, prog)
                };
            // Inlined interpolate_between
            let eased =
                splash2d_core::engine::animation::easing::get_eased_progress(easing, progress);
            let pos = splash2d_core::engine::animation::simd::lerp_f32x4(
                [
                    prev.position.x.value,
                    prev.position.y.value,
                    prev.origin.x.value,
                    prev.origin.y.value,
                ],
                [
                    next.position.x.value,
                    next.position.y.value,
                    next.origin.x.value,
                    next.origin.y.value,
                ],
                eased,
            );
            let store = &mut registry.active_entity_store.base.transforms;
            store.position[i] = [pos[0], pos[1]];
            store.origin[i] = [pos[2], pos[3]];
        }
    }
    let dur_eval_fast = start_eval_fast.elapsed();

    let start_set = Instant::now();
    let sample_t = Transform::default();
    for _ in 2..=51 {
        for i in 0..count {
            registry
                .active_entity_store
                .base
                .transforms
                .set(i, &sample_t);
        }
    }
    let dur_set = start_set.elapsed();

    let start_interp = Instant::now();
    for _ in 2..=51 {
        for i in 0..count {
            registry.active_entity_store.base.transforms.interpolate(
                i,
                &sample_t,
                splash2d_core::engine::animation::easing::Easing::Linear,
                0.5,
            );
        }
    }
    let dur_interp = start_interp.elapsed();

    let start_push = Instant::now();
    for _ in 2..=51 {
        let mut v = Vec::new();
        for i in 0..count {
            v.push(registry.active_entity_store.base.entity_ids[i]);
        }
    }
    let dur_push = start_push.elapsed();

    let start_direct = Instant::now();
    for _ in 2..=51 {
        let active = &registry.active_entity_store;
        let pos = &active.base.transforms.position;
        let rot = &active.base.transforms.rotation;
        let ids = &active.base.entity_ids;
        for i in 0..ids.len() {
            let id = ids[i];
            let u = &mut uniforms[id];
            u.end_offset = [(pos[i][0] * 2.0) - 1.0, 1.0 - (pos[i][1] * 2.0)];
            u.end_rotation = rot[i];
        }
    }
    let dur_direct = start_direct.elapsed();

    let mut staging = vec![0u8; count * std::mem::size_of::<MockTransformUniform>()];
    let start_copy = Instant::now();
    for _ in 2..=51 {
        let bytes: &[u8] = unsafe {
            std::slice::from_raw_parts(
                uniforms.as_ptr() as *const u8,
                count * std::mem::size_of::<MockTransformUniform>(),
            )
        };
        staging.copy_from_slice(bytes);
    }
    let dur_copy = start_copy.elapsed();

    println!(
        "\n>>> 100,000 entities breakdown (50 frames) <<<\n\
         render_transition:  {:?} ({:?} / frame)\n\
         - fast eval+interp: {:?} ({:?} / frame)\n\
         - transforms.set:   {:?} ({:?} / frame)\n\
         - interpolate:      {:?} ({:?} / frame)\n\
         - push to Vec:      {:?} ({:?} / frame)\n\
         update_batch (dir): {:?} ({:?} / frame)\n\
         staging memcpy:     {:?} ({:?} / frame)\n",
        dur_trans,
        dur_trans / 50,
        dur_eval_fast,
        dur_eval_fast / 50,
        dur_set,
        dur_set / 50,
        dur_interp,
        dur_interp / 50,
        dur_push,
        dur_push / 50,
        dur_direct,
        dur_direct / 50,
        dur_copy,
        dur_copy / 50
    );
}
