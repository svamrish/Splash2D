use std::{cell::RefCell, rc::Rc};

use splash2d_core::{
    engine::{
        geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive, EntityRegistry},
        render::{render_trait::RenderableTrait, renderer::Renderer},
    },
    geometry::shapes::image::Image,
    math::coords::{NormExtent, NormVector},
    sys::{
        runtime::{destroy_viewport, normalize, update_viewport, viewport, with_runtime},
        viewport::ViewportId,
    },
};
use uuid::Uuid;

struct MockRenderContext {
    pub resize_calls: Rc<RefCell<Vec<(u32, u32)>>>,
    pub scale_factors: Rc<RefCell<Vec<f32>>>,
    pub frame_renders: Rc<RefCell<usize>>,
    shapes: Vec<Option<Rc<RefCell<ShapePrimitive>>>>,
}

impl MockRenderContext {
    fn new() -> Self {
        Self {
            resize_calls: Rc::new(RefCell::new(Vec::new())),
            scale_factors: Rc::new(RefCell::new(Vec::new())),
            frame_renders: Rc::new(RefCell::new(0)),
            shapes: Vec::new(),
        }
    }
}

impl RenderableTrait for MockRenderContext {
    fn register(&mut self, shape_id: ShapeId, shape: Rc<RefCell<ShapePrimitive>>) {
        if shape_id >= self.shapes.len() {
            self.shapes.resize(shape_id + 1, None);
        }
        self.shapes[shape_id] = Some(shape);
    }

    fn unregister(&mut self, shape_id: ShapeId) {
        if shape_id < self.shapes.len() {
            self.shapes[shape_id] = None;
        }
    }

    fn update(&mut self, _shape_id: ShapeId, _entities: &EntityRegistry) {}

    fn remove(&mut self, shape_id: ShapeId, _entities: &EntityRegistry) {
        self.unregister(shape_id);
    }

    fn clear(&mut self) {
        self.shapes.clear();
    }

    fn move_shape_after(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}

    fn move_shape_before(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {}

    fn render_shapes(&mut self, _shape_ids: &[ShapeId], _entities: &EntityRegistry) {}

    fn end_frame(&mut self) {
        *self.frame_renders.borrow_mut() += 1;
    }

    fn step_shapes(&mut self, _time_ms: u64) -> bool {
        false
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.resize_calls.borrow_mut().push((width, height));
    }

    fn set_scale_factor(&mut self, scale_factor: f32) {
        self.scale_factors.borrow_mut().push(scale_factor);
    }

    fn get_shape(&self, shape_id: ShapeId) -> Option<Rc<RefCell<ShapePrimitive>>> {
        self.shapes.get(shape_id).and_then(|s| s.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[test]
fn test_image_pixel_dimensions_resolution() {
    let size = NormExtent::new(0.2.into(), 0.2.into());

    // 1. Explicit with_pixel_size overrides mismatched display fallback dimensions
    let data_4x8 = vec![255u8; 4 * 8 * 4];
    let img_explicit = Image::new(size, data_4x8).with_pixel_size(4, 8);
    assert_eq!(img_explicit.pixel_dimensions(100, 100), (4, 8));

    // 2. Fallback exact match
    let data_10x6 = vec![255u8; 10 * 6 * 4];
    let img_exact = Image::new(size, data_10x6);
    assert_eq!(img_exact.pixel_dimensions(10, 6), (10, 6));

    // 3. Divisibility heuristic on width and height
    let data_20x5 = vec![255u8; 20 * 5 * 4];
    let img_div = Image::new(size, data_20x5);
    assert_eq!(img_div.pixel_dimensions(20, 99), (20, 5));
    assert_eq!(img_div.pixel_dimensions(99, 5), (20, 5));

    // 4. Square texture heuristic (e.g., 256x256 buffer at 100x100 display size)
    let data_256 = vec![255u8; 256 * 256 * 4];
    let img_square = Image::new(size, data_256);
    assert_eq!(img_square.pixel_dimensions(100, 100), (256, 256));

    // 5. Empty buffer safety
    let img_empty = Image::new(size, Vec::new());
    assert_eq!(img_empty.pixel_dimensions(0, 0), (1, 1));
    assert_eq!(img_empty.pixel_dimensions(32, 16), (32, 16));
}

#[test]
fn test_runtime_update_viewport_syncs_normalization() {
    let vp_id: ViewportId = Uuid::new_v4();
    let mock = MockRenderContext::new();

    with_runtime(|runtime| {
        runtime.create_viewport(
            vp_id,
            800.0,
            600.0,
            Renderer::new(Box::new(mock), 800.0, 600.0),
        );
    });

    let initial = viewport(&vp_id).expect("viewport should exist");
    assert_eq!(initial.get_width(), 800.0);
    assert_eq!(initial.get_height(), 600.0);

    update_viewport(&vp_id, 1280.0, 720.0);

    let updated = viewport(&vp_id).expect("viewport should still exist");
    assert_eq!(updated.get_width(), 1280.0);
    assert_eq!(updated.get_height(), 720.0);

    let norm = normalize(&vp_id, 640.0, 360.0).expect("normalize should succeed");
    assert!((norm.x.value - 0.5).abs() < 1e-6);
    assert!((norm.y.value - 0.5).abs() < 1e-6);

    destroy_viewport(&vp_id);
    assert!(viewport(&vp_id).is_none());
}

#[test]
fn test_renderer_update_viewport_and_scale_factor_trigger_refresh() {
    let mock = MockRenderContext::new();
    let resize_calls = mock.resize_calls.clone();
    let scale_factors = mock.scale_factors.clone();
    let frame_renders = mock.frame_renders.clone();

    let mut renderer = Renderer::new(Box::new(mock), 800.0, 600.0);
    let _id = renderer
        .scene
        .entity_stores
        .add(NormVector::default(), NormVector::from_f32(0.1, 0.1));

    // Frame 1 renders
    assert!(renderer.step(16.0));
    assert_eq!(*frame_renders.borrow(), 1);

    // Static scene skips Frame 2
    assert!(!renderer.step(32.0));
    assert_eq!(*frame_renders.borrow(), 1);

    // Resize updates viewport, calls render_context.resize, and schedules full refresh
    renderer.update_viewport(1024.0, 768.0);
    assert_eq!(renderer.viewport.get_width(), 1024.0);
    assert_eq!(renderer.viewport.get_height(), 768.0);
    assert_eq!(&*resize_calls.borrow(), &[(1024, 768)]);

    assert!(renderer.step(48.0));
    assert_eq!(*frame_renders.borrow(), 2);

    // Scale factor delegates and schedules refresh
    renderer.set_scale_factor(2.0);
    assert_eq!(&*scale_factors.borrow(), &[2.0]);
    assert!(renderer.step(64.0));
    assert_eq!(*frame_renders.borrow(), 3);
}
