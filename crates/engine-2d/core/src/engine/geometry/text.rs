use std::cell::Cell;

use crate::engine::geometry::shape_trait::{
    CollisionBoundary, CollisionTrait, DimensionTrait, TransformTrait,
};
use crate::math::coords::NormVector;
use crate::math::norm::n32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub struct Text {
    pub content: String,
    pub font: String,
    pub size: u32,
    pub width: Cell<n32>,
    pub height: Cell<n32>,
    pub alignment: TextAlign,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            content: String::new(),
            font: String::new(),
            size: 16,
            width: Cell::new(n32::default()),
            height: Cell::new(n32::default()),
            alignment: TextAlign::Left,
        }
    }
}

impl Text {
    /// Creates a new [`Text`].
    pub fn new(
        content: String,
        size: u32,
        font: String,
        width: Option<n32>,
        height: Option<n32>,
        alignment: Option<TextAlign>,
    ) -> Self {
        Text {
            content,
            font,
            size,
            width: Cell::new(width.unwrap_or_default()),
            height: Cell::new(height.unwrap_or_default()),
            alignment: alignment.unwrap_or(TextAlign::Center),
        }
    }

    /// Updates text content in-place and resets cached dimensions so the active renderer re-measures.
    pub fn set_content(&mut self, content: String) {
        self.content = content;
        self.width.set(n32::default());
        self.height.set(n32::default());
    }
}

impl DimensionTrait for Text {
    fn get_min_xy(&self) -> NormVector {
        NormVector::default()
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.width.get(), self.height.get())
    }
}

impl TransformTrait for Text {}

impl CollisionTrait for Text {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        let w = self.width.get();
        let h = self.height.get();
        let half_h = h / n32::from(2.0);
        match self.alignment {
            TextAlign::Center => {
                let half_w = w / n32::from(2.0);
                CollisionBoundary::Rectangle {
                    min: NormVector::new(-half_w, -half_h),
                    max: NormVector::new(half_w, half_h),
                }
            }
            TextAlign::Right => CollisionBoundary::Rectangle {
                min: NormVector::new(-w, -half_h),
                max: NormVector::new(n32::default(), half_h),
            },
            TextAlign::Left => CollisionBoundary::Rectangle {
                min: NormVector::new(n32::default(), -half_h),
                max: NormVector::new(w, half_h),
            },
        }
    }
}
