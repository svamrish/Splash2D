use std::{cell::RefCell, rc::Rc};

use splash2d_core::engine::animation::sprite_animation::{
    AnimationClip, AnimationWrapMode, SpriteAnimationController, TextureAtlas,
};
use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
use splash2d_core::geometry::shapes::sprite::Sprite;
use splash2d_core::math::coords::NormVector;
use splash2d_core::math::norm::n32;
use splash2d_core::sys::{
    runtime::{normalize, normalize_extent, with_renderer},
    viewport::ViewportId,
};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::{canvas::create_shape, shape_ref::ShapeRef};

#[wasm_bindgen]
pub struct SpriteBuilder {
    viewport_id: ViewportId,
    width: f32,
    height: f32,
    position: NormVector,
    sprite: Sprite,
}

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct SpriteRef {
    base: ShapeRef,
}

#[wasm_bindgen]
impl SpriteBuilder {
    pub(crate) fn new(
        viewport_id: ViewportId,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        data: Vec<u8>,
    ) -> SpriteBuilder {
        let pw = width.round().max(0.0) as u32;
        let ph = height.round().max(0.0) as u32;
        let has_exact_dims = pw > 0
            && ph > 0
            && (pw as usize)
                .checked_mul(ph as usize)
                .and_then(|p| p.checked_mul(4))
                == Some(data.len());
        let mut sprite = Sprite::new(
            data,
            normalize_extent(&viewport_id, width, height).unwrap(),
            normalize_extent(&viewport_id, width, height).unwrap(),
        );
        if has_exact_dims {
            sprite.base.pixel_width = Some(pw);
            sprite.base.pixel_height = Some(ph);
        }
        SpriteBuilder {
            viewport_id,
            width,
            height,
            position: normalize(&viewport_id, x, y).unwrap(),
            sprite,
        }
    }

    #[wasm_bindgen]
    pub fn set_block_size(mut self, width: f32, height: f32) -> Self {
        self.sprite.block_size = normalize_extent(&self.viewport_id, width, height).unwrap();
        self
    }

    #[wasm_bindgen]
    pub fn set_sprite_size(mut self, width: f32, height: f32) -> Self {
        self.sprite.size = normalize_extent(&self.viewport_id, width, height).unwrap();
        self
    }

    #[wasm_bindgen]
    pub fn set_sprite_index(mut self, index: u32) -> Self {
        self.sprite.index = index;
        self
    }

    #[wasm_bindgen]
    pub fn add_offset(&mut self, x: f32, y: f32) {
        let offset = NormVector::new(n32::new(x, self.width), n32::new(y, self.height));
        self.sprite.offsets.push(offset);
    }

    #[wasm_bindgen]
    pub fn add_row_offsets(&mut self, y: f32, cols: u32, block_w: f32) {
        for c in 0..cols {
            let x = c as f32 * block_w;
            let offset = NormVector::new(n32::new(x, self.width), n32::new(y, self.height));
            self.sprite.offsets.push(offset);
        }
    }

    #[wasm_bindgen]
    pub fn remove_offset(&mut self, x: f32, y: f32) {
        let offset = NormVector::new(n32::new(x, self.width), n32::new(y, self.height));
        self.sprite.offsets.retain(|&o| o != offset);
    }

    #[wasm_bindgen]
    pub fn clear_offsets(&mut self) {
        self.sprite.offsets.clear();
    }

    /// Adds a named frame sequence animation (e.g. "idle", "run", "jump").
    #[wasm_bindgen]
    pub fn add_animation(
        mut self,
        name: &str,
        start_frame: u32,
        end_frame: u32,
        fps: f32,
        loop_mode: bool,
    ) -> Self {
        let wrap = if loop_mode {
            AnimationWrapMode::Loop
        } else {
            AnimationWrapMode::Once
        };
        let frame_duration = 1000.0 / fps.max(0.1);
        let clip = AnimationClip::from_range(
            name,
            start_frame as usize,
            end_frame as usize,
            frame_duration,
            wrap,
        );
        let animator = self
            .sprite
            .animator
            .get_or_insert_with(SpriteAnimationController::new);
        animator.add_clip(clip);
        self
    }

    /// Adds an animation clip that transitions to `next_anim` upon completion.
    #[wasm_bindgen]
    pub fn add_animation_with_next(
        mut self,
        name: &str,
        start_frame: u32,
        end_frame: u32,
        fps: f32,
        next_anim: &str,
    ) -> Self {
        let frame_duration = 1000.0 / fps.max(0.1);
        let clip = AnimationClip::from_range(
            name,
            start_frame as usize,
            end_frame as usize,
            frame_duration,
            AnimationWrapMode::Once,
        )
        .with_next(next_anim);
        let animator = self
            .sprite
            .animator
            .get_or_insert_with(SpriteAnimationController::new);
        animator.add_clip(clip);
        self
    }

    /// Parses texture atlas JSON (Aseprite or grid format) and configures offsets, block size, and animations.
    #[wasm_bindgen]
    pub fn load_atlas_json(&mut self, json_str: &str) -> Result<(), wasm_bindgen::JsValue> {
        let atlas =
            TextureAtlas::from_json(json_str).map_err(|e| wasm_bindgen::JsValue::from_str(&e))?;
        let (offsets, block_size) = atlas.compute_offsets(self.width, self.height);
        self.sprite.offsets = offsets;
        self.sprite.block_size = block_size;
        let controller = atlas.build_controller(None);
        self.sprite.animator = Some(controller);
        if let Some(anim) = &self.sprite.animator {
            if let Some(first_clip) = anim.current_clip_name().map(|s| s.to_string()) {
                self.sprite.play_animation(&first_clip);
            }
        }
        Ok(())
    }

    /// Loads atlas JSON via chaining method.
    #[wasm_bindgen]
    pub fn with_atlas_json(mut self, json_str: &str) -> Self {
        let _ = self.load_atlas_json(json_str);
        self
    }

    /// Pre-selects a named animation to play initially.
    #[wasm_bindgen]
    pub fn play_animation(mut self, name: &str) -> Self {
        self.sprite.play_animation(name);
        self
    }

    #[wasm_bindgen]
    pub fn build(&self) -> SpriteRef {
        let shape_ref = create_shape(
            &self.viewport_id,
            self.position,
            Rc::new(RefCell::new(ShapePrimitive::Sprite(self.sprite.clone()))),
        );

        SpriteRef { base: shape_ref }
    }
}

#[wasm_bindgen]
impl SpriteRef {
    #[wasm_bindgen]
    pub fn get_shape_context(&self) -> ShapeRef {
        self.base
    }

    #[wasm_bindgen]
    pub fn set_sprite_index(&self, index: u32) -> SpriteRef {
        with_renderer(&self.base.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            let shape_rc_opt = r.render_context.get_shape(self.base.id());
            if let Some(shape_rc) = shape_rc_opt {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    sprite.index = index;
                }
            }
            r.mark_dirty(self.base.id());
        });

        *self
    }

    /// Plays a named animation track on this sprite.
    #[wasm_bindgen]
    pub fn play(&self, name: &str) -> bool {
        let mut result = false;
        with_renderer(&self.base.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    result = sprite.play_animation(name);
                }
            }
            if result {
                r.mark_dirty(self.base.id());
            }
        });
        result
    }

    /// Pauses the active animation track.
    #[wasm_bindgen]
    pub fn pause(&self) {
        with_renderer(&self.base.viewport_id, |renderer| {
            let r = renderer.borrow();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    sprite.pause_animation();
                }
            }
        });
    }

    /// Resumes the paused animation track.
    #[wasm_bindgen]
    pub fn resume(&self) {
        with_renderer(&self.base.viewport_id, |renderer| {
            let r = renderer.borrow();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    sprite.resume_animation();
                }
            }
        });
    }

    /// Stops animation playback and resets to frame 0.
    #[wasm_bindgen]
    pub fn stop(&self) {
        with_renderer(&self.base.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    sprite.stop_animation();
                }
            }
            r.mark_dirty(self.base.id());
        });
    }

    /// Advances the animation by `dt_ms` milliseconds and updates the displayed frame if changed.
    #[wasm_bindgen]
    pub fn update_animation(&self, dt_ms: f32) -> bool {
        let mut changed = false;
        with_renderer(&self.base.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    changed = sprite.update_animation(dt_ms);
                }
            }
            if changed {
                r.mark_dirty(self.base.id());
            }
        });
        changed
    }

    /// Returns the name of the currently active animation track.
    #[wasm_bindgen]
    pub fn current_animation(&self) -> Option<String> {
        let mut current = None;
        with_renderer(&self.base.viewport_id, |renderer| {
            let r = renderer.borrow();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let borrow = shape_rc.borrow();
                if let ShapePrimitive::Sprite(sprite) = &*borrow {
                    current = sprite
                        .animator
                        .as_ref()
                        .and_then(|a| a.current_clip_name().map(|s| s.to_string()));
                }
            }
        });
        current
    }

    /// Returns the current sprite frame index.
    #[wasm_bindgen]
    pub fn current_frame(&self) -> u32 {
        let mut frame = 0;
        with_renderer(&self.base.viewport_id, |renderer| {
            let r = renderer.borrow();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let borrow = shape_rc.borrow();
                if let ShapePrimitive::Sprite(sprite) = &*borrow {
                    frame = sprite.index;
                }
            }
        });
        frame
    }

    /// Checks if a non-looping animation clip has finished playing.
    #[wasm_bindgen]
    pub fn is_animation_finished(&self) -> bool {
        let mut finished = false;
        with_renderer(&self.base.viewport_id, |renderer| {
            let r = renderer.borrow();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let borrow = shape_rc.borrow();
                if let ShapePrimitive::Sprite(sprite) = &*borrow {
                    finished = sprite
                        .animator
                        .as_ref()
                        .map(|a| a.is_finished())
                        .unwrap_or(false);
                }
            }
        });
        finished
    }

    /// Sets playback speed multiplier for the sprite's animation.
    #[wasm_bindgen]
    pub fn set_animation_speed(&self, speed: f32) {
        with_renderer(&self.base.viewport_id, |renderer| {
            let r = renderer.borrow();
            if let Some(shape_rc) = r.render_context.get_shape(self.base.id()) {
                let mut borrow = shape_rc.borrow_mut();
                if let ShapePrimitive::Sprite(sprite) = &mut *borrow {
                    if let Some(animator) = &mut sprite.animator {
                        animator.set_speed(None, speed);
                    }
                }
            }
        });
    }
}
