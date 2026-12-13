use crate::objects::coords::Position;

#[derive(Debug, Clone)]
pub struct BoundingBox {
    pub origin: Position,
    pub width: f32,
    pub height: f32,
}

impl BoundingBox {
    pub fn new(origin: Position, width: f32, height: f32) -> Self {
        BoundingBox {
            origin,
            width,
            height,
        }
    }

    pub fn contains(&self, point: &Position) -> bool {
        point.x >= self.origin.x
            && point.x <= self.origin.x + self.width
            && point.y >= self.origin.y
            && point.y <= self.origin.y + self.height
    }
}
