use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::math::{
    coords::{Extent, NormExtent, NormVector},
    norm::n32,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    extent: Extent,
}

pub type ViewportId = Uuid;

impl Viewport {
    pub fn new(width: f32, height: f32) -> Self {
        Viewport {
            extent: Extent::new(width, height),
        }
    }

    pub fn get_width(&self) -> f32 {
        self.extent.width
    }

    pub fn get_height(&self) -> f32 {
        self.extent.height
    }

    pub fn normalize(&self, x: f32, y: f32) -> NormVector {
        NormVector::new(
            n32::new(x, self.extent.width),
            n32::new(y, self.extent.height),
        )
    }

    pub fn normalize_width(&self, width: f32) -> n32 {
        n32::new(width, self.extent.width)
    }

    pub fn normalize_height(&self, height: f32) -> n32 {
        n32::new(height, self.extent.height)
    }

    pub fn normalize_min(&self, length: f32) -> n32 {
        n32::new(length, self.extent.width.min(self.extent.height) * 0.5)
    }

    pub fn normalize_max(&self, length: f32) -> n32 {
        n32::new(length, self.extent.width.max(self.extent.height) * 0.5)
    }

    pub fn normalize_extent(&self, width: f32, height: f32) -> NormExtent {
        NormExtent::new(
            n32::new(width, self.extent.width),
            n32::new(height, self.extent.height),
        )
    }
}
