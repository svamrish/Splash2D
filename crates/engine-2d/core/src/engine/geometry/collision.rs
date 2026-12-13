use crate::math::{coords::NormVector, norm::n32};

/// Simplified geometric boundary representation for collision detection and spatial queries.
#[derive(Debug, Clone, PartialEq)]
pub enum CollisionBoundary {
    /// Axis-Aligned Bounding Box (AABB) / Rectangle defined by min and max corners.
    Rectangle { min: NormVector, max: NormVector },
    /// Circle defined by center point and radius.
    Circle { center: NormVector, radius: n32 },
    /// Ellipse defined by center point and horizontal/vertical radii.
    Ellipse {
        center: NormVector,
        radius_x: n32,
        radius_y: n32,
    },
    /// Line segment defined by start and end points.
    Line { start: NormVector, end: NormVector },
    /// Polygon boundary defined by a series of points.
    Polygon { points: Vec<NormVector> },
}

impl CollisionBoundary {
    /// Creates a new rectangle boundary from width and height starting at (0, 0).
    pub fn rect(width: n32, height: n32) -> Self {
        Self::Rectangle {
            min: NormVector::default(),
            max: NormVector::new(width, height),
        }
    }

    /// Creates a new circle boundary.
    pub fn circle(center: NormVector, radius: n32) -> Self {
        Self::Circle { center, radius }
    }

    /// Creates a new ellipse boundary.
    pub fn ellipse(center: NormVector, radius_x: n32, radius_y: n32) -> Self {
        if (radius_x.value - radius_y.value).abs() < f32::EPSILON {
            Self::Circle {
                center,
                radius: radius_x,
            }
        } else {
            Self::Ellipse {
                center,
                radius_x,
                radius_y,
            }
        }
    }

    /// Creates a new line boundary.
    pub fn line(start: NormVector, end: NormVector) -> Self {
        Self::Line { start, end }
    }

    /// Creates a new polygon boundary.
    pub fn polygon(points: Vec<NormVector>) -> Self {
        Self::Polygon { points }
    }

    /// Returns the axis-aligned bounding box (min_xy, max_xy) of this boundary.
    pub fn get_bounding_box(&self) -> (NormVector, NormVector) {
        match self {
            Self::Rectangle { min, max } => {
                let min_x = min.x.min(max.x);
                let min_y = min.y.min(max.y);
                let max_x = min.x.max(max.x);
                let max_y = min.y.max(max.y);
                (NormVector::new(min_x, min_y), NormVector::new(max_x, max_y))
            }
            Self::Circle { center, radius } => (
                NormVector::new(center.x - *radius, center.y - *radius),
                NormVector::new(center.x + *radius, center.y + *radius),
            ),
            Self::Ellipse {
                center,
                radius_x,
                radius_y,
            } => (
                NormVector::new(center.x - *radius_x, center.y - *radius_y),
                NormVector::new(center.x + *radius_x, center.y + *radius_y),
            ),
            Self::Line { start, end } => (
                NormVector::new(start.x.min(end.x), start.y.min(end.y)),
                NormVector::new(start.x.max(end.x), start.y.max(end.y)),
            ),
            Self::Polygon { points } => {
                if points.is_empty() {
                    return (NormVector::default(), NormVector::default());
                }
                let mut min_x = points[0].x;
                let mut min_y = points[0].y;
                let mut max_x = points[0].x;
                let mut max_y = points[0].y;

                for p in &points[1..] {
                    min_x = min_x.min(p.x);
                    min_y = min_y.min(p.y);
                    max_x = max_x.max(p.x);
                    max_y = max_y.max(p.y);
                }

                (NormVector::new(min_x, min_y), NormVector::new(max_x, max_y))
            }
        }
    }

    /// Returns the geometric center of this collision boundary.
    pub fn get_center(&self) -> NormVector {
        match self {
            Self::Rectangle { min, max } => {
                NormVector::new((min.x + max.x) / 2.0, (min.y + max.y) / 2.0)
            }
            Self::Circle { center, .. } => *center,
            Self::Ellipse { center, .. } => *center,
            Self::Line { start, end } => {
                NormVector::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0)
            }
            Self::Polygon { points } => {
                if points.is_empty() {
                    return NormVector::default();
                }
                let mut sum_x = 0.0f32;
                let mut sum_y = 0.0f32;
                for p in points {
                    sum_x += p.x.value;
                    sum_y += p.y.value;
                }
                let count = points.len() as f32;
                NormVector::new(n32::from(sum_x / count), n32::from(sum_y / count))
            }
        }
    }

    /// Translates the collision boundary by an offset vector.
    pub fn offset(&self, offset: NormVector) -> Self {
        match self {
            Self::Rectangle { min, max } => Self::Rectangle {
                min: *min + offset,
                max: *max + offset,
            },
            Self::Circle { center, radius } => Self::Circle {
                center: *center + offset,
                radius: *radius,
            },
            Self::Ellipse {
                center,
                radius_x,
                radius_y,
            } => Self::Ellipse {
                center: *center + offset,
                radius_x: *radius_x,
                radius_y: *radius_y,
            },
            Self::Line { start, end } => Self::Line {
                start: *start + offset,
                end: *end + offset,
            },
            Self::Polygon { points } => Self::Polygon {
                points: points.iter().map(|p| *p + offset).collect(),
            },
        }
    }

    /// Scales the boundary around a specified origin point.
    pub fn scale_around(&self, scale: NormVector, origin: NormVector) -> Self {
        match self {
            Self::Rectangle { min, max } => {
                let p1_x = origin.x + (min.x - origin.x) * scale.x;
                let p1_y = origin.y + (min.y - origin.y) * scale.y;
                let p2_x = origin.x + (max.x - origin.x) * scale.x;
                let p2_y = origin.y + (max.y - origin.y) * scale.y;
                Self::Rectangle {
                    min: NormVector::new(p1_x.min(p2_x), p1_y.min(p2_y)),
                    max: NormVector::new(p1_x.max(p2_x), p1_y.max(p2_y)),
                }
            }
            Self::Circle { center, radius } => {
                let new_center = NormVector::new(
                    origin.x + (center.x - origin.x) * scale.x,
                    origin.y + (center.y - origin.y) * scale.y,
                );
                let sx = scale.x.value.abs();
                let sy = scale.y.value.abs();
                if (sx - sy).abs() < f32::EPSILON {
                    Self::Circle {
                        center: new_center,
                        radius: n32::from(radius.value * sx),
                    }
                } else {
                    Self::Ellipse {
                        center: new_center,
                        radius_x: n32::from(radius.value * sx),
                        radius_y: n32::from(radius.value * sy),
                    }
                }
            }
            Self::Ellipse {
                center,
                radius_x,
                radius_y,
            } => {
                let new_center = NormVector::new(
                    origin.x + (center.x - origin.x) * scale.x,
                    origin.y + (center.y - origin.y) * scale.y,
                );
                let rx = n32::from(radius_x.value * scale.x.value.abs());
                let ry = n32::from(radius_y.value * scale.y.value.abs());
                Self::ellipse(new_center, rx, ry)
            }
            Self::Line { start, end } => {
                let new_start = NormVector::new(
                    origin.x + (start.x - origin.x) * scale.x,
                    origin.y + (start.y - origin.y) * scale.y,
                );
                let new_end = NormVector::new(
                    origin.x + (end.x - origin.x) * scale.x,
                    origin.y + (end.y - origin.y) * scale.y,
                );
                Self::Line {
                    start: new_start,
                    end: new_end,
                }
            }
            Self::Polygon { points } => {
                let new_points = points
                    .iter()
                    .map(|p| {
                        NormVector::new(
                            origin.x + (p.x - origin.x) * scale.x,
                            origin.y + (p.y - origin.y) * scale.y,
                        )
                    })
                    .collect();
                Self::Polygon { points: new_points }
            }
        }
    }

    /// Scales the boundary relative to its geometric center.
    pub fn scale(&self, scale: NormVector) -> Self {
        let center = self.get_center();
        self.scale_around(scale, center)
    }

    /// Tests if a given point is contained within this boundary.
    pub fn contains_point(&self, point: NormVector) -> bool {
        match self {
            Self::Rectangle { min, max } => {
                let min_x = min.x.value.min(max.x.value);
                let max_x = min.x.value.max(max.x.value);
                let min_y = min.y.value.min(max.y.value);
                let max_y = min.y.value.max(max.y.value);
                point.x.value >= min_x
                    && point.x.value <= max_x
                    && point.y.value >= min_y
                    && point.y.value <= max_y
            }
            Self::Circle { center, radius } => {
                let dx = point.x.value - center.x.value;
                let dy = point.y.value - center.y.value;
                (dx * dx + dy * dy) <= (radius.value * radius.value)
            }
            Self::Ellipse {
                center,
                radius_x,
                radius_y,
            } => {
                let rx = radius_x.value;
                let ry = radius_y.value;
                if rx <= 0.0 || ry <= 0.0 {
                    return false;
                }
                let dx = point.x.value - center.x.value;
                let dy = point.y.value - center.y.value;
                ((dx * dx) / (rx * rx) + (dy * dy) / (ry * ry)) <= 1.0
            }
            Self::Line { start, end } => {
                // Point on segment with a small tolerance epsilon
                let line_len_sq = start.squared_distance(end);
                if line_len_sq <= f32::EPSILON {
                    return point.squared_distance(start) <= 1e-4;
                }
                let dx = end.x.value - start.x.value;
                let dy = end.y.value - start.y.value;
                let t = (((point.x.value - start.x.value) * dx
                    + (point.y.value - start.y.value) * dy)
                    / line_len_sq)
                    .clamp(0.0, 1.0);
                let proj_x = start.x.value + t * dx;
                let proj_y = start.y.value + t * dy;
                let dist_sq = (point.x.value - proj_x).powi(2) + (point.y.value - proj_y).powi(2);
                dist_sq <= 1e-4
            }
            Self::Polygon { points } => {
                if points.len() < 3 {
                    return false;
                }
                // Ray casting algorithm
                let mut inside = false;
                let mut j = points.len() - 1;
                for i in 0..points.len() {
                    let pi = &points[i];
                    let pj = &points[j];
                    if ((pi.y.value > point.y.value) != (pj.y.value > point.y.value))
                        && (point.x.value
                            < (pj.x.value - pi.x.value) * (point.y.value - pi.y.value)
                                / (pj.y.value - pi.y.value)
                                + pi.x.value)
                    {
                        inside = !inside;
                    }
                    j = i;
                }
                inside
            }
        }
    }

    /// Tests for intersection between this boundary and another collision boundary.
    pub fn intersects(&self, other: &CollisionBoundary) -> bool {
        match (self, other) {
            (
                Self::Rectangle {
                    min: min_a,
                    max: max_a,
                },
                Self::Rectangle {
                    min: min_b,
                    max: max_b,
                },
            ) => rect_intersects_rect(min_a, max_a, min_b, max_b),

            (
                Self::Circle {
                    center: c_a,
                    radius: r_a,
                },
                Self::Circle {
                    center: c_b,
                    radius: r_b,
                },
            ) => circle_intersects_circle(c_a, *r_a, c_b, *r_b),

            (Self::Circle { center, radius }, Self::Rectangle { min, max }) => {
                circle_intersects_rect(center, *radius, min, max)
            }

            (Self::Rectangle { min, max }, Self::Circle { center, radius }) => {
                circle_intersects_rect(center, *radius, min, max)
            }

            (Self::Line { start, end }, Self::Circle { center, radius }) => {
                line_intersects_circle(start, end, center, *radius)
            }

            (Self::Circle { center, radius }, Self::Line { start, end }) => {
                line_intersects_circle(start, end, center, *radius)
            }

            (Self::Line { start, end }, Self::Rectangle { min, max }) => {
                line_intersects_rect(start, end, min, max)
            }

            (Self::Rectangle { min, max }, Self::Line { start, end }) => {
                line_intersects_rect(start, end, min, max)
            }

            (Self::Line { start: s1, end: e1 }, Self::Line { start: s2, end: e2 }) => {
                line_intersects_line(s1, e1, s2, e2)
            }

            // Fallback for Ellipse / Polygon: AABB broadphase + point containment / segment tests
            (
                Self::Ellipse {
                    center,
                    radius_x,
                    radius_y,
                },
                _,
            ) => {
                if (radius_x.value - radius_y.value).abs() < f32::EPSILON {
                    Self::Circle {
                        center: *center,
                        radius: *radius_x,
                    }
                    .intersects(other)
                } else {
                    let (min_a, max_a) = self.get_bounding_box();
                    let (min_b, max_b) = other.get_bounding_box();
                    if !rect_intersects_rect(&min_a, &max_a, &min_b, &max_b) {
                        return false;
                    }
                    self.contains_point(other.get_center())
                        || other.contains_point(self.get_center())
                }
            }

            (
                _,
                Self::Ellipse {
                    center,
                    radius_x,
                    radius_y,
                },
            ) => {
                if (radius_x.value - radius_y.value).abs() < f32::EPSILON {
                    self.intersects(&Self::Circle {
                        center: *center,
                        radius: *radius_x,
                    })
                } else {
                    let (min_a, max_a) = self.get_bounding_box();
                    let (min_b, max_b) = other.get_bounding_box();
                    if !rect_intersects_rect(&min_a, &max_a, &min_b, &max_b) {
                        return false;
                    }
                    self.contains_point(other.get_center())
                        || other.contains_point(self.get_center())
                }
            }

            (Self::Polygon { points }, _) => {
                let (min_a, max_a) = self.get_bounding_box();
                let (min_b, max_b) = other.get_bounding_box();
                if !rect_intersects_rect(&min_a, &max_a, &min_b, &max_b) {
                    return false;
                }
                if points.is_empty() {
                    return false;
                }
                // Check if any polygon edge intersects other or polygon contains other center
                for i in 0..points.len() {
                    let next = (i + 1) % points.len();
                    let edge = Self::Line {
                        start: points[i],
                        end: points[next],
                    };
                    if edge.intersects(other) {
                        return true;
                    }
                }
                self.contains_point(other.get_center()) || other.contains_point(self.get_center())
            }

            (_, Self::Polygon { points }) => {
                let (min_a, max_a) = self.get_bounding_box();
                let (min_b, max_b) = other.get_bounding_box();
                if !rect_intersects_rect(&min_a, &max_a, &min_b, &max_b) {
                    return false;
                }
                if points.is_empty() {
                    return false;
                }
                for i in 0..points.len() {
                    let next = (i + 1) % points.len();
                    let edge = Self::Line {
                        start: points[i],
                        end: points[next],
                    };
                    if self.intersects(&edge) {
                        return true;
                    }
                }
                self.contains_point(other.get_center()) || other.contains_point(self.get_center())
            }
        }
    }
}

/// Default threshold (maximum dimension) below which a shape is considered "small" in an EntityStore,
/// and automatically uses a simplified circle collider.
pub const DEFAULT_COLLIDABLE_SIZE_THRESHOLD: f32 = 0.05;

/// Trait providing collision boundary queries for geometric shapes.
pub trait CollisionTrait {
    /// Returns the collision boundary for this shape in its local coordinate frame.
    fn get_collision_boundary(&self) -> CollisionBoundary;

    /// Alias for `get_collision_boundary`.
    fn get_collision_area(&self) -> CollisionBoundary {
        self.get_collision_boundary()
    }
}

// ----------------------------------------------------------------------------
// Internal collision detection helpers
// ----------------------------------------------------------------------------

fn rect_intersects_rect(
    min_a: &NormVector,
    max_a: &NormVector,
    min_b: &NormVector,
    max_b: &NormVector,
) -> bool {
    let a_min_x = min_a.x.value.min(max_a.x.value);
    let a_max_x = min_a.x.value.max(max_a.x.value);
    let a_min_y = min_a.y.value.min(max_a.y.value);
    let a_max_y = min_a.y.value.max(max_a.y.value);

    let b_min_x = min_b.x.value.min(max_b.x.value);
    let b_max_x = min_b.x.value.max(max_b.x.value);
    let b_min_y = min_b.y.value.min(max_b.y.value);
    let b_max_y = min_b.y.value.max(max_b.y.value);

    a_min_x <= b_max_x && a_max_x >= b_min_x && a_min_y <= b_max_y && a_max_y >= b_min_y
}

fn circle_intersects_circle(
    center_a: &NormVector,
    radius_a: n32,
    center_b: &NormVector,
    radius_b: n32,
) -> bool {
    let dx = center_a.x.value - center_b.x.value;
    let dy = center_a.y.value - center_b.y.value;
    let r_sum = radius_a.value + radius_b.value;
    (dx * dx + dy * dy) <= (r_sum * r_sum)
}

fn circle_intersects_rect(
    circle_center: &NormVector,
    circle_radius: n32,
    rect_min: &NormVector,
    rect_max: &NormVector,
) -> bool {
    let r_min_x = rect_min.x.value.min(rect_max.x.value);
    let r_max_x = rect_min.x.value.max(rect_max.x.value);
    let r_min_y = rect_min.y.value.min(rect_max.y.value);
    let r_max_y = rect_min.y.value.max(rect_max.y.value);

    let closest_x = circle_center.x.value.clamp(r_min_x, r_max_x);
    let closest_y = circle_center.y.value.clamp(r_min_y, r_max_y);

    let dx = circle_center.x.value - closest_x;
    let dy = circle_center.y.value - closest_y;

    (dx * dx + dy * dy) <= (circle_radius.value * circle_radius.value)
}

fn line_intersects_circle(
    start: &NormVector,
    end: &NormVector,
    center: &NormVector,
    radius: n32,
) -> bool {
    let line_len_sq = start.squared_distance(end);
    if line_len_sq <= f32::EPSILON {
        return start.squared_distance(center) <= (radius.value * radius.value);
    }

    let dx = end.x.value - start.x.value;
    let dy = end.y.value - start.y.value;
    let t = (((center.x.value - start.x.value) * dx + (center.y.value - start.y.value) * dy)
        / line_len_sq)
        .clamp(0.0, 1.0);

    let proj_x = start.x.value + t * dx;
    let proj_y = start.y.value + t * dy;

    let dist_sq = (center.x.value - proj_x).powi(2) + (center.y.value - proj_y).powi(2);
    dist_sq <= (radius.value * radius.value)
}

fn line_intersects_rect(
    start: &NormVector,
    end: &NormVector,
    min: &NormVector,
    max: &NormVector,
) -> bool {
    let r_min_x = min.x.value.min(max.x.value);
    let r_max_x = min.x.value.max(max.x.value);
    let r_min_y = min.y.value.min(max.y.value);
    let r_max_y = min.y.value.max(max.y.value);

    // If either endpoint is inside the rectangle
    if (start.x.value >= r_min_x
        && start.x.value <= r_max_x
        && start.y.value >= r_min_y
        && start.y.value <= r_max_y)
        || (end.x.value >= r_min_x
            && end.x.value <= r_max_x
            && end.y.value >= r_min_y
            && end.y.value <= r_max_y)
    {
        return true;
    }

    // Check intersection with all 4 rectangle edges
    let p_tl = NormVector::new(n32::from(r_min_x), n32::from(r_min_y));
    let p_tr = NormVector::new(n32::from(r_max_x), n32::from(r_min_y));
    let p_br = NormVector::new(n32::from(r_max_x), n32::from(r_max_y));
    let p_bl = NormVector::new(n32::from(r_min_x), n32::from(r_max_y));

    line_intersects_line(start, end, &p_tl, &p_tr)
        || line_intersects_line(start, end, &p_tr, &p_br)
        || line_intersects_line(start, end, &p_br, &p_bl)
        || line_intersects_line(start, end, &p_bl, &p_tl)
}

fn line_intersects_line(
    p1: &NormVector,
    q1: &NormVector,
    p2: &NormVector,
    q2: &NormVector,
) -> bool {
    fn orientation(p: &NormVector, q: &NormVector, r: &NormVector) -> f32 {
        (q.y.value - p.y.value) * (r.x.value - q.x.value)
            - (q.x.value - p.x.value) * (r.y.value - q.y.value)
    }

    fn on_segment(p: &NormVector, q: &NormVector, r: &NormVector) -> bool {
        q.x.value <= p.x.value.max(r.x.value)
            && q.x.value >= p.x.value.min(r.x.value)
            && q.y.value <= p.y.value.max(r.y.value)
            && q.y.value >= p.y.value.min(r.y.value)
    }

    let o1 = orientation(p1, q1, p2);
    let o2 = orientation(p1, q1, q2);
    let o3 = orientation(p2, q2, p1);
    let o4 = orientation(p2, q2, q1);

    if (o1 > 0.0 && o2 < 0.0 || o1 < 0.0 && o2 > 0.0)
        && (o3 > 0.0 && o4 < 0.0 || o3 < 0.0 && o4 > 0.0)
    {
        return true;
    }

    if o1.abs() <= 1e-6 && on_segment(p1, p2, q1) {
        return true;
    }
    if o2.abs() <= 1e-6 && on_segment(p1, q2, q1) {
        return true;
    }
    if o3.abs() <= 1e-6 && on_segment(p2, p1, q2) {
        return true;
    }
    if o4.abs() <= 1e-6 && on_segment(p2, q1, q2) {
        return true;
    }

    false
}
