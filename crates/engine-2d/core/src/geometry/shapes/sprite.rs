use std::{cell::RefCell, rc::Rc};

use crate::{
    engine::{
        animation::sprite_animation::SpriteAnimationController,
        geometry::{
            path::{Path, PathCommand},
            shape_trait::{
                CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
            },
        },
    },
    geometry::shapes::image::Image,
    math::{
        coords::{NormExtent, NormVector},
        norm::n32,
    },
};

#[derive(Clone)]
pub struct Sprite {
    pub base: Image,
    pub block_size: NormExtent,
    pub size: NormExtent,
    pub index: u32,
    pub offsets: Vec<NormVector>,
    pub animator: Option<SpriteAnimationController>,
}

impl Sprite {
    /// Creates a new [`Sprite`].
    pub fn new(data: Vec<u8>, image_size: NormExtent, sprite_size: NormExtent) -> Self {
        Sprite {
            base: Image::new(image_size, data),
            size: sprite_size,
            block_size: sprite_size,
            index: 0,
            offsets: Vec::new(),
            animator: None,
        }
    }

    /// Attaches an animation controller to the sprite.
    pub fn with_animator(mut self, animator: SpriteAnimationController) -> Self {
        self.animator = Some(animator);
        self
    }

    /// Sets or replaces the animation controller.
    pub fn set_animator(&mut self, animator: SpriteAnimationController) {
        self.animator = Some(animator);
    }

    /// Plays a named animation track on the attached animator.
    pub fn play_animation(&mut self, name: &str) -> bool {
        if let Some(animator) = &mut self.animator {
            let started = animator.play(name);
            if started {
                if let Some(idx) = animator.current_sprite_index() {
                    self.index = idx as u32;
                }
            }
            started
        } else {
            false
        }
    }

    /// Advances the animation by `dt_ms` milliseconds. Returns `true` if the displayed frame index changed.
    pub fn update_animation(&mut self, dt_ms: f32) -> bool {
        if let Some(animator) = &mut self.animator {
            if let Some(new_idx) = animator.update(dt_ms) {
                let new_u32 = new_idx as u32;
                if self.index != new_u32 {
                    self.index = new_u32;
                    return true;
                }
            }
        }
        false
    }

    /// Pauses animation playback.
    pub fn pause_animation(&mut self) {
        if let Some(animator) = &mut self.animator {
            animator.pause();
        }
    }

    /// Resumes animation playback.
    pub fn resume_animation(&mut self) {
        if let Some(animator) = &mut self.animator {
            animator.resume();
        }
    }

    /// Stops animation playback and resets to the initial frame.
    pub fn stop_animation(&mut self) {
        if let Some(animator) = &mut self.animator {
            animator.stop();
            if let Some(idx) = animator.current_sprite_index() {
                self.index = idx as u32;
            }
        }
    }

    pub fn add_offset(mut self, x: n32, y: n32) -> Self {
        self.offsets.push(NormVector::new(x, y));
        self
    }

    pub fn remove_offset(mut self, x: n32, y: n32) -> Self {
        let offset = NormVector::new(x, y);
        self.offsets.retain(|&o| o != offset);
        self
    }

    pub fn clear_offsets(mut self) -> Self {
        self.offsets.clear();
        self
    }
}

impl DimensionTrait for Sprite {
    fn get_min_xy(&self) -> NormVector {
        NormVector::default()
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.size.width, self.size.height)
    }
}

impl PathTrait for Sprite {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let left = n32::default();
        let right = self.size.width;
        let top = n32::default();
        let bottom = self.size.height;

        let points = vec![
            PathCommand::Line {
                position: NormVector::new(left, top),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(right, top),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(right, bottom),
                radius: n32::default(),
            },
            PathCommand::Line {
                position: NormVector::new(left, bottom),
                radius: n32::default(),
            },
        ];

        Rc::new(RefCell::new(Path::new(points, true)))
    }
}

impl TransformTrait for Sprite {}

impl CollisionTrait for Sprite {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(self.size.width, self.size.height),
        }
    }
}
