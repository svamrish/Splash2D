use splash_common::{
    math::coords::NormVector,
    render::RendererTrait,
    sys::{
        destroy_viewport, normalize, normalize_extent, viewport, with_renderer, with_runtime,
        FpsProfiler, Runtime, Viewport,
    },
};
use std::{cell::RefCell, rc::Rc};
use uuid::Uuid;

struct MockRenderer {
    pub viewport: Viewport,
    pub rendered_frames: usize,
    pub vsync: bool,
    pub profiler: FpsProfiler,
}

impl MockRenderer {
    fn new(width: f32, height: f32) -> Self {
        Self {
            viewport: Viewport::new(width, height),
            rendered_frames: 0,
            vsync: true,
            profiler: FpsProfiler::new(),
        }
    }
}

impl RendererTrait for MockRenderer {
    fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.viewport = Viewport::new(width, height);
    }

    fn render_frame(&mut self) {
        self.rendered_frames += 1;
        self.profiler.on_frame_rendered();
    }

    fn set_vsync(&mut self, enabled: bool) {
        self.vsync = enabled;
    }

    fn is_vsync(&self) -> bool {
        self.vsync
    }

    fn profiler(&self) -> Option<&FpsProfiler> {
        Some(&self.profiler)
    }

    fn profiler_mut(&mut self) -> Option<&mut FpsProfiler> {
        Some(&mut self.profiler)
    }
}

#[test]
fn test_runtime_viewport_and_typed_renderer_lifecycle() {
    let mut runtime = Runtime::new();
    let vp_id = Uuid::new_v4();

    runtime.create_viewport(vp_id, 800.0, 600.0);
    let mock = Rc::new(RefCell::new(MockRenderer::new(800.0, 600.0)));
    runtime.register_renderer(vp_id, mock.clone());

    // Verify viewport lookup
    let vp = runtime.get_viewport(&vp_id).unwrap();
    assert_eq!(vp.get_width(), 800.0);
    assert_eq!(vp.get_height(), 600.0);

    // Verify typed renderer execution
    let frames = runtime
        .with_renderer::<MockRenderer, _, _>(&vp_id, |renderer| {
            let mut r = renderer.borrow_mut();
            r.render_frame();
            r.render_frame();
            r.rendered_frames
        })
        .unwrap();

    assert_eq!(frames, 2);

    // Verify destruction
    runtime.destroy_viewport(&vp_id);
    assert!(runtime.get_viewport(&vp_id).is_none());
    assert!(runtime
        .with_renderer::<MockRenderer, _, _>(&vp_id, |_| ())
        .is_none());
}

#[test]
fn test_thread_local_runtime_helpers() {
    let vp_id = Uuid::new_v4();

    with_runtime(|rt| {
        rt.create_viewport(vp_id, 1000.0, 500.0);
        let mock = Rc::new(RefCell::new(MockRenderer::new(1000.0, 500.0)));
        rt.register_renderer(vp_id, mock);
    });

    // Check viewport helper
    let vp = viewport(&vp_id).expect("Viewport should exist");
    assert_eq!(vp.get_width(), 1000.0);

    // Check normalize helpers
    let norm = normalize(&vp_id, 500.0, 250.0).unwrap();
    assert_eq!(norm, NormVector::new(0.5.into(), 0.5.into()));

    let extent = normalize_extent(&vp_id, 100.0, 50.0).unwrap();
    assert_eq!(extent.width.value, 0.1);
    assert_eq!(extent.height.value, 0.1);

    // Check with_renderer helper
    let is_vsync = with_renderer::<MockRenderer, _, _>(&vp_id, |r| r.borrow().is_vsync()).unwrap();
    assert!(is_vsync);

    // Cleanup
    destroy_viewport(&vp_id);
    assert!(viewport(&vp_id).is_none());
}

#[test]
fn test_fps_profiler_lifecycle() {
    let mut profiler = FpsProfiler::new();
    assert!(!profiler.is_enabled());

    profiler.set_enabled(true);
    assert!(profiler.is_enabled());

    let (is_first, elapsed) = profiler.begin_step(1000.0);
    assert!(is_first);
    assert_eq!(elapsed, 0.0);

    profiler.mark_transition_done();
    profiler.mark_batch_update_done();
    profiler.mark_step_shapes_done();
    profiler.on_frame_rendered();
    profiler.end_step(2000.0);

    assert_eq!(profiler.fps, 1.0);
    assert!(profiler.profile_breakdown().contains("FPS: 1.0"));
}
