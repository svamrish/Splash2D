use crate::{
    engine::geometry::{
        path::{Path, PathCommand},
        shape_trait::{
            CollisionBoundary, CollisionTrait, DimensionTrait, PathTrait, TransformTrait,
        },
    },
    math::{
        coords::{NormExtent, NormVector},
        norm::n32,
    },
};
use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};

#[derive(Debug, Clone)]
pub struct Image {
    pub size: NormExtent,
    pub(crate) data: Vec<u8>,
    hash: u64,
    pub pixel_width: Option<u32>,
    pub pixel_height: Option<u32>,
}

impl Image {
    pub fn new(size: NormExtent, data: Vec<u8>) -> Self {
        let mut hasher = DefaultHasher::new();
        data.hash(&mut hasher);
        let hash = hasher.finish();

        Image {
            size,
            data,
            hash,
            pixel_width: None,
            pixel_height: None,
        }
    }

    pub fn with_pixel_size(mut self, width: u32, height: u32) -> Self {
        if width > 0 && height > 0 {
            self.pixel_width = Some(width);
            self.pixel_height = Some(height);
        }
        self
    }

    pub fn pixel_dimensions(&self, fallback_width: u32, fallback_height: u32) -> (u32, u32) {
        let len = self.data.len();
        if len < 4 {
            return (fallback_width.max(1), fallback_height.max(1));
        }

        let total_pixels = len / 4;

        if let (Some(pw), Some(ph)) = (self.pixel_width, self.pixel_height) {
            if pw > 0 && ph > 0 && (pw as usize).checked_mul(ph as usize) == Some(total_pixels) {
                return (pw, ph);
            }
        }

        if fallback_width > 0
            && fallback_height > 0
            && (fallback_width as usize).checked_mul(fallback_height as usize) == Some(total_pixels)
        {
            return (fallback_width, fallback_height);
        }

        if fallback_width > 0 && total_pixels.is_multiple_of(fallback_width as usize) {
            let h = (total_pixels / fallback_width as usize).max(1) as u32;
            return (fallback_width, h);
        }

        if fallback_height > 0 && total_pixels.is_multiple_of(fallback_height as usize) {
            let w = (total_pixels / fallback_height as usize).max(1) as u32;
            return (w, fallback_height);
        }

        let side = (total_pixels as f64).sqrt().round() as usize;
        if side > 0 && side * side == total_pixels {
            return (side as u32, side as u32);
        }

        (fallback_width.max(1), fallback_height.max(1))
    }

    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    pub fn get_hash(&self) -> u64 {
        self.hash
    }
}

impl DimensionTrait for Image {
    fn get_min_xy(&self) -> NormVector {
        NormVector::new(n32::from(0.0), n32::from(0.0))
    }

    fn get_max_xy(&self) -> NormVector {
        NormVector::new(self.size.width, self.size.height)
    }
}

impl PathTrait for Image {
    fn get_path(&self) -> Rc<RefCell<Path>> {
        let width = self.size.width;
        let height = self.size.height;

        let points = vec![
            PathCommand::Move {
                position: NormVector::new(n32::from(0.0), n32::from(0.0)),
            },
            PathCommand::Line {
                position: NormVector::new(width, n32::from(0.0)),
                radius: n32::from(0.0),
            },
            PathCommand::Line {
                position: NormVector::new(width, height),
                radius: n32::from(0.0),
            },
            PathCommand::Line {
                position: NormVector::new(n32::from(0.0), height),
                radius: n32::from(0.0),
            },
        ];

        Rc::new(RefCell::new(Path::new(points, true)))
    }
}

impl TransformTrait for Image {}

impl CollisionTrait for Image {
    fn get_collision_boundary(&self) -> CollisionBoundary {
        CollisionBoundary::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(self.size.width, self.size.height),
        }
    }
}
