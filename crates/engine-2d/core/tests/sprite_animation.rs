use splash2d_core::{
    engine::animation::sprite_animation::{
        AnimationClip, AnimationWrapMode, PlaybackState, SpriteAnimationController, TextureAtlas,
    },
    geometry::shapes::sprite::Sprite,
    math::coords::NormExtent,
    math::norm::n32,
};

#[test]
fn test_animation_clip_creation_and_durations() {
    let clip = AnimationClip::from_indices("walk", &[0, 1, 2, 3], 100.0, AnimationWrapMode::Loop);
    assert_eq!(clip.name, "walk");
    assert_eq!(clip.frame_count(), 4);
    assert_eq!(clip.total_duration_ms(), 400.0);

    let speed_clip = clip.with_speed(2.0);
    assert_eq!(speed_clip.total_duration_ms(), 200.0);

    let range_clip =
        AnimationClip::from_range("jump", 10, 12, 50.0, AnimationWrapMode::Once).with_next("fall");
    assert_eq!(range_clip.frame_count(), 3);
    assert_eq!(range_clip.next_animation.as_deref(), Some("fall"));
}

#[test]
fn test_sprite_animation_controller_looping() {
    let mut controller = SpriteAnimationController::new();
    let walk_clip =
        AnimationClip::from_indices("walk", &[10, 11, 12], 100.0, AnimationWrapMode::Loop);
    controller.add_clip(walk_clip);

    assert!(controller.play("walk"));
    assert_eq!(controller.current_clip_name(), Some("walk"));
    assert_eq!(controller.current_sprite_index(), Some(10));
    assert_eq!(controller.current_frame_number(), 0);

    // Advance 50ms - still on first frame
    let idx = controller.update(50.0);
    assert_eq!(idx, Some(10));
    assert_eq!(controller.current_frame_number(), 0);

    // Advance another 60ms (total 110ms) -> transitions to frame index 1 (offset 11)
    let idx = controller.update(60.0);
    assert_eq!(idx, Some(11));
    assert_eq!(controller.current_frame_number(), 1);

    // Advance 100ms -> transitions to frame index 2 (offset 12)
    let idx = controller.update(100.0);
    assert_eq!(idx, Some(12));
    assert_eq!(controller.current_frame_number(), 2);

    // Advance 100ms -> loops back to frame index 0 (offset 10)
    let idx = controller.update(100.0);
    assert_eq!(idx, Some(10));
    assert_eq!(controller.current_frame_number(), 0);
}

#[test]
fn test_sprite_animation_controller_once_and_transition() {
    let mut controller = SpriteAnimationController::new();

    let attack_clip =
        AnimationClip::from_indices("attack", &[0, 1], 100.0, AnimationWrapMode::Once)
            .with_next("idle");
    let idle_clip = AnimationClip::from_indices("idle", &[2, 3], 100.0, AnimationWrapMode::Loop);

    controller.add_clip(attack_clip);
    controller.add_clip(idle_clip);

    controller.play("attack");
    assert_eq!(controller.current_clip_name(), Some("attack"));
    assert_eq!(controller.current_sprite_index(), Some(0));

    // Advance 100ms -> frame 1 (offset 1)
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(1));

    // Advance 100ms -> attack finishes and automatically transitions to "idle"
    controller.update(100.0);
    assert_eq!(controller.current_clip_name(), Some("idle"));
    assert_eq!(controller.current_sprite_index(), Some(2));
}

#[test]
fn test_sprite_animation_controller_ping_pong() {
    let mut controller = SpriteAnimationController::new();
    let clip = AnimationClip::from_indices("glow", &[0, 1, 2], 100.0, AnimationWrapMode::PingPong);
    controller.add_clip(clip);

    controller.play("glow");
    assert_eq!(controller.current_sprite_index(), Some(0));

    // 0 -> 1
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(1));

    // 1 -> 2 (end reached, direction becomes -1)
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(2));

    // 2 -> 1 (ping pong reversal)
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(1));

    // 1 -> 0 (start reached, direction becomes +1)
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(0));

    // 0 -> 1
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(1));
}

#[test]
fn test_playback_states_pause_resume_stop() {
    let mut controller = SpriteAnimationController::new();
    let clip = AnimationClip::from_indices("run", &[10, 20, 30], 100.0, AnimationWrapMode::Loop);
    controller.add_clip(clip);

    controller.play("run");
    assert_eq!(controller.state(), PlaybackState::Playing);
    assert!(controller.is_playing());

    controller.pause();
    assert_eq!(controller.state(), PlaybackState::Paused);
    assert!(!controller.is_playing());

    // While paused, update does not advance time
    controller.update(500.0);
    assert_eq!(controller.current_sprite_index(), Some(10));

    controller.resume();
    assert_eq!(controller.state(), PlaybackState::Playing);
    controller.update(100.0);
    assert_eq!(controller.current_sprite_index(), Some(20));

    controller.stop();
    assert_eq!(controller.state(), PlaybackState::Stopped);
    assert_eq!(controller.current_frame_number(), 0);
}

#[test]
fn test_sprite_with_animator_integration() {
    let image_extent = NormExtent::new(n32::from(256.0), n32::from(256.0));
    let sprite_extent = NormExtent::new(n32::from(64.0), n32::from(64.0));

    let mut controller = SpriteAnimationController::new();
    let walk_clip = AnimationClip::from_indices("walk", &[0, 1, 2], 100.0, AnimationWrapMode::Loop);
    controller.add_clip(walk_clip);

    let mut sprite = Sprite::new(vec![0; 4], image_extent, sprite_extent).with_animator(controller);

    assert_eq!(sprite.index, 0);
    assert!(sprite.play_animation("walk"));

    // Advance 50ms - frame hasn't changed
    assert!(!sprite.update_animation(50.0));
    assert_eq!(sprite.index, 0);

    // Advance 60ms (total 110ms) -> frame changes to 1
    assert!(sprite.update_animation(60.0));
    assert_eq!(sprite.index, 1);
}

#[test]
fn test_texture_atlas_aseprite_json_parsing() {
    let json_data = r#"{
      "frames": [
        {
          "filename": "hero_idle_0.ase",
          "frame": { "x": 0, "y": 0, "w": 32, "h": 32 },
          "duration": 120
        },
        {
          "filename": "hero_idle_1.ase",
          "frame": { "x": 32, "y": 0, "w": 32, "h": 32 },
          "duration": 120
        },
        {
          "filename": "hero_run_0.ase",
          "frame": { "x": 64, "y": 0, "w": 32, "h": 32 },
          "duration": 80
        },
        {
          "filename": "hero_run_1.ase",
          "frame": { "x": 96, "y": 0, "w": 32, "h": 32 },
          "duration": 80
        }
      ],
      "meta": {
        "size": { "w": 256, "h": 256 },
        "frameTags": [
          { "name": "idle", "from": 0, "to": 1, "direction": "forward" },
          { "name": "run", "from": 2, "to": 3, "direction": "forward" }
        ]
      }
    }"#;

    let atlas = TextureAtlas::from_json(json_data).expect("Failed to parse Aseprite atlas JSON");
    assert_eq!(atlas.image_size, [256.0, 256.0]);
    assert_eq!(atlas.frames.len(), 4);
    assert_eq!(atlas.tags.len(), 2);

    let mut controller = atlas.build_controller(None);
    assert!(controller.play("idle"));
    assert_eq!(controller.current_sprite_index(), Some(0));

    controller.update(120.0);
    assert_eq!(controller.current_sprite_index(), Some(1));

    assert!(controller.play("run"));
    assert_eq!(controller.current_sprite_index(), Some(2));
    controller.update(80.0);
    assert_eq!(controller.current_sprite_index(), Some(3));
}

#[test]
fn test_texture_atlas_grid_json_parsing() {
    let grid_json = r#"{
      "image_width": 128,
      "image_height": 64,
      "frame_width": 32,
      "frame_height": 32,
      "animations": {
        "idle": { "frames": [0, 1], "fps": 10.0, "loop": true },
        "jump": { "frames": [2, 3], "fps": 8.0, "loop": false }
      }
    }"#;

    let atlas = TextureAtlas::from_json(grid_json).expect("Failed to parse grid atlas JSON");
    assert_eq!(atlas.image_size, [128.0, 64.0]);
    assert_eq!(atlas.frames.len(), 8); // (128/32) * (64/32) = 4 * 2 = 8 frames

    let (offsets, block_extent) = atlas.compute_offsets(128.0, 64.0);
    assert_eq!(offsets.len(), 8);
    // Block size should be 32/128 = 0.25 width, 32/64 = 0.5 height
    assert_eq!(block_extent.width.value, 0.25);
    assert_eq!(block_extent.height.value, 0.5);

    let mut controller = atlas.build_controller(Some(10.0));
    assert!(controller.play("idle"));
    assert_eq!(controller.current_sprite_index(), Some(0));
}
