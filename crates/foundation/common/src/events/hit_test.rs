/// Trait for hit-testing a pointer coordinate against entities.
///
/// In 2D, this performs spatial Quadtree and polygon/shape tests.
/// In 3D, this performs camera screen-to-ray generation and mesh raycasting.
pub trait HitTester<Id> {
    fn hit_test(&self, screen_x: f32, screen_y: f32) -> Option<Id>;
}

// Blanket implementation for closures
impl<Id, F> HitTester<Id> for F
where
    F: Fn(f32, f32) -> Option<Id>,
{
    #[inline]
    fn hit_test(&self, screen_x: f32, screen_y: f32) -> Option<Id> {
        (self)(screen_x, screen_y)
    }
}
