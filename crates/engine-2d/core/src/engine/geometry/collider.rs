use crate::{
    engine::geometry::collision::CollisionBoundary,
    math::{coords::NormVector, norm::n32},
};

#[derive(Clone, Debug, PartialEq)]
pub struct ColliderShape {
    /// The current collision boundary, updated with transform scale.
    pub boundary: CollisionBoundary,
    /// The base unscaled collision boundary.
    pub base_boundary: Option<CollisionBoundary>,
    /// Whether this collider is actively collidable / participating in collision & hit testing.
    pub collidable: bool,
}

impl Default for ColliderShape {
    fn default() -> Self {
        Self {
            boundary: CollisionBoundary::rect(n32::default(), n32::default()),
            base_boundary: None,
            collidable: false,
        }
    }
}

impl ColliderShape {
    pub fn new(boundary: CollisionBoundary) -> Self {
        Self {
            boundary: boundary.clone(),
            base_boundary: Some(boundary),
            collidable: false,
        }
    }

    pub fn with_collidable(boundary: CollisionBoundary, collidable: bool) -> Self {
        Self {
            boundary: boundary.clone(),
            base_boundary: Some(boundary),
            collidable,
        }
    }

    pub fn with_base(boundary: CollisionBoundary, base_boundary: CollisionBoundary) -> Self {
        Self {
            boundary,
            base_boundary: Some(base_boundary),
            collidable: false,
        }
    }

    /// Updates the collision boundary with scale relative to the origin.
    pub fn update_scale(&mut self, scale: NormVector, origin: NormVector) {
        let base = self.base_boundary.as_ref().unwrap_or(&self.boundary);
        self.boundary = base.scale_around(scale, origin);
    }

    pub fn rect(width: n32, height: n32) -> Self {
        Self::new(CollisionBoundary::rect(width, height))
    }

    pub fn circle(center: NormVector, radius: n32) -> Self {
        Self::new(CollisionBoundary::circle(center, radius))
    }

    pub fn ellipse(center: NormVector, radius_x: n32, radius_y: n32) -> Self {
        Self::new(CollisionBoundary::ellipse(center, radius_x, radius_y))
    }

    pub fn line(start: NormVector, end: NormVector) -> Self {
        Self::new(CollisionBoundary::line(start, end))
    }

    pub fn polygon(points: Vec<NormVector>) -> Self {
        Self::new(CollisionBoundary::polygon(points))
    }
}
