use splash2d_core::{
    engine::{
        animation::transform::Transform, geometry::entities::entity_registry::EntityRegistry,
        render::render_trait::TransformStrategy,
    },
    math::coords::NormVector,
};
use splash2d_gpu::{
    vertex::Vertex,
    wgpu_bind_group::BindGroup,
    wgpu_context::{TransformUniform, WgpuShapeDescriptor},
    GpuGeometryManager, GpuTransformManager,
};

async fn create_headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .await
        .ok()?;

    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("Headless Test Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: Default::default(),
            experimental_features: Default::default(),
            trace: wgpu::Trace::Off,
        })
        .await
        .ok()?;

    Some((device, queue))
}

#[test]
fn test_gpu_geometry_manager_lifecycle() {
    let Some((device, queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let mut manager = GpuGeometryManager::new(&device);

    assert_eq!(manager.vertex_count(), 0);
    assert!(!manager.is_dirty());

    // Append shape geometry with stroke
    let fill = vec![
        Vertex::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0], [0.0, 0.0]),
        Vertex::new([1.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0], [1.0, 0.0]),
        Vertex::new([0.0, 1.0, 0.0], [1.0, 1.0, 1.0, 1.0], [0.0, 1.0]),
    ];

    let stroke = vec![
        Vertex::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0], [0.0, 0.0]),
        Vertex::new([1.0, 1.0, 0.0], [1.0, 0.0, 0.0, 1.0], [1.0, 1.0]),
    ];

    let (fill_range, stroke_ranges) = manager.append_shape_geometry(42, fill.clone(), stroke);

    assert_eq!(fill_range, 0..3);
    assert!(!stroke_ranges.is_empty());
    assert!(manager.is_dirty());
    assert!(manager.vertex_count() > 3);

    // Flush to GPU
    let flushed = manager.flush(&device, &queue);
    assert!(flushed);
    assert!(!manager.is_dirty());
    assert!(manager.buffer().size() > 0);

    // Subsequent flush when clean should return false
    assert!(!manager.flush(&device, &queue));

    // Test in-place update
    manager.update_shape_geometry(42, &fill_range, &stroke_ranges, fill, vec![]);
    assert!(manager.is_dirty());
    assert!(manager.flush(&device, &queue));

    // Clear
    manager.clear();
    assert_eq!(manager.vertex_count(), 0);
    assert!(manager.is_dirty());
    assert!(manager.flush(&device, &queue));
}

#[test]
fn test_gpu_transform_manager_lifecycle() {
    let Some((device, queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let bind_group = BindGroup::new(&device, &queue);
    let mut manager = GpuTransformManager::new(&device, &bind_group.transform_bind_group_layout);

    assert_eq!(manager.strategy(), TransformStrategy::ContinuousSegment);
    manager.set_strategy(TransformStrategy::PerFrameCpu);
    assert_eq!(manager.strategy(), TransformStrategy::PerFrameCpu);

    // Ensure capacity
    manager.ensure_capacity(10);
    assert!(manager.transforms().len() >= 11);

    // Set uniform
    let u = TransformUniform {
        start_offset: [0.5, -0.5],
        ..TransformUniform::default()
    };
    manager.set_transform(5, u);

    assert_eq!(manager.transforms()[5].start_offset, [0.5, -0.5]);

    // Flush writes
    let flushed = manager.flush(&device, &queue, &bind_group.transform_bind_group_layout);
    assert!(flushed);

    // Test registry update with shadow
    let mut registry = EntityRegistry::new();
    let shape_id = registry.add(NormVector::default(), NormVector::default());
    let transform = Transform {
        shadow_spread: 5.0,
        shadow_color: [0.0, 0.0, 0.0, 1.0],
        ..Transform::default()
    };
    registry.set_transform(shape_id, &transform);

    let meta = WgpuShapeDescriptor {
        has_uniform: true,
        ..Default::default()
    };

    let mut has_shadows = false;
    let mut max_shadow_spread = 0.0;

    manager.update_shape_transform(
        shape_id,
        &registry,
        &meta,
        &mut has_shadows,
        &mut max_shadow_spread,
    );

    assert!(has_shadows);
    assert!(max_shadow_spread > 0.0);
    assert!(manager.flush(&device, &queue, &bind_group.transform_bind_group_layout));

    // Clear
    manager.clear();
    assert!(manager.transforms().is_empty());
}

#[test]
fn test_500k_shapes_stress() {
    let Some((device, queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let bind_group = BindGroup::new(&device, &queue);
    let mut geom = GpuGeometryManager::new(&device);
    let mut trans = GpuTransformManager::new(&device, &bind_group.transform_bind_group_layout);

    let v = Vertex::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0], [0.0, 0.0]);
    let mut shape_uniforms: Vec<Option<(std::ops::Range<u32>, std::ops::Range<u32>)>> = Vec::new();
    let mut shapes: Vec<
        Option<
            std::rc::Rc<
                std::cell::RefCell<
                    splash2d_core::engine::geometry::shape_primitive::ShapePrimitive,
                >,
            >,
        >,
    > = Vec::new();
    let mut shape_meta: Vec<WgpuShapeDescriptor> = Vec::new();

    let rect = std::rc::Rc::new(std::cell::RefCell::new(
        splash2d_core::engine::geometry::shape_primitive::ShapePrimitive::Rectangle(
            splash2d_core::geometry::shapes::rect::Rectangle::new(
                splash2d_core::math::norm::n32::from(10.0),
                splash2d_core::math::norm::n32::from(10.0),
            ),
        ),
    ));

    for i in 0..500_000 {
        if i >= shapes.len() {
            shapes.resize(i + 1, None);
        }
        shapes[i] = Some(rect.clone());

        if i >= shape_meta.len() {
            shape_meta.resize(i + 1, WgpuShapeDescriptor::default());
        }

        let (fill_range, stroke_range) =
            geom.append_shape_geometry(i, vec![v, v, v, v, v, v], vec![]);
        trans.set_transform(i, TransformUniform::default());

        if i >= shape_uniforms.len() {
            shape_uniforms.resize(i + 1, None);
        }
        shape_uniforms[i] = Some((fill_range, stroke_range));
    }

    assert_eq!(geom.vertex_count(), 3_000_000);
    assert_eq!(trans.transforms().len(), 500_000);
    assert_eq!(shape_uniforms.len(), 500_000);
    assert_eq!(shapes.len(), 500_000);

    geom.flush(&device, &queue);
    trans.flush(&device, &queue, &bind_group.transform_bind_group_layout);
}

#[test]
fn test_ellipse_vertex_count() {
    use splash2d_core::engine::geometry::shape_trait::PathTrait;
    use splash2d_core::geometry::shapes::ellipse::Ellipse;
    use splash2d_core::math::norm::n32;

    let ellipse = Ellipse::new(NormVector::new(n32::from(0.016), n32::from(0.016)));
    let path = ellipse.get_path().borrow().clone();
    let mut tessellator = splash2d_gpu::Tessellator::new(n32::from(1.0 / 600.0));
    tessellator.set_adaptive(true);
    let [fill, stroke] = tessellator.tesellate(&path, [1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]);
    assert!(
        fill.len() <= 50,
        "Ellipse fill vertices count too high: {}",
        fill.len()
    );
    assert!(
        stroke.len() <= 20,
        "Ellipse stroke points count too high: {}",
        stroke.len()
    );
}

#[test]
fn test_mixed_shapes_stress() {
    use splash2d_core::engine::geometry::shape_trait::PathTrait;
    use splash2d_core::geometry::shapes::ellipse::Ellipse;
    use splash2d_core::geometry::shapes::rect::Rectangle;
    use splash2d_core::math::norm::n32;

    let Some((device, queue)) = pollster::block_on(create_headless_device()) else {
        return;
    };
    let bind_group = BindGroup::new(&device, &queue);
    let mut geom = GpuGeometryManager::new(&device);
    let mut trans = GpuTransformManager::new(&device, &bind_group.transform_bind_group_layout);

    geom.reserve(4_000_000);
    trans.reserve(50_000);

    let mut tessellator = splash2d_gpu::Tessellator::new(n32::from(1.0 / 600.0));
    tessellator.set_adaptive(true);

    let ellipse = Ellipse::new(NormVector::new(n32::from(0.016), n32::from(0.016)));
    let path_e = ellipse.get_path().borrow().clone();
    let [fill_e, stroke_e] =
        tessellator.tesellate(&path_e, [1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]);

    let rect = Rectangle::new(n32::from(0.016), n32::from(0.016));
    let path_r = rect.get_path().borrow().clone();
    let [fill_r, stroke_r] =
        tessellator.tesellate(&path_r, [1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]);

    for i in 0..50_000 {
        let (f, s) = if i % 2 == 0 {
            (fill_e.clone(), stroke_e.clone())
        } else {
            (fill_r.clone(), stroke_r.clone())
        };
        geom.append_shape_geometry(i, f, s);
        trans.set_transform(i, TransformUniform::default());
    }

    assert_eq!(trans.transforms().len(), 50_000);
    assert!(geom.vertex_count() > 0);

    geom.flush(&device, &queue);
    trans.flush(&device, &queue, &bind_group.transform_bind_group_layout);
}
