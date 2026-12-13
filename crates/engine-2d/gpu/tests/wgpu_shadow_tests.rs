use splash2d_gpu::shadow::ShadowRenderer;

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
fn test_shadow_renderer_initialization_and_resize() {
    let Some((device, queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let mut shadow_renderer =
        ShadowRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, 1, 400, 300);

    assert_eq!(shadow_renderer.shadow_target.texture.width(), 400);
    assert_eq!(shadow_renderer.shadow_target.texture.height(), 300);

    // Test resize
    shadow_renderer.resize(&device, 800, 600);
    assert_eq!(shadow_renderer.shadow_target.texture.width(), 800);
    assert_eq!(shadow_renderer.shadow_target.texture.height(), 600);

    // Test radius update
    shadow_renderer.update_radius(&queue, 15.0);

    // Test executing blur commands on encoder
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Test Encoder"),
    });
    shadow_renderer.execute_blur(&mut encoder);
    queue.submit(std::iter::once(encoder.finish()));
}

#[test]
fn test_wgsl_syntax_all_shaders() {
    let main_module =
        wgpu::naga::front::wgsl::parse_str(splash2d_gpu::wgpu_pipeline::MAIN_SHADER_SOURCE)
            .expect("Failed to parse main shader.wgsl");
    let mut validator = wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    );
    validator
        .validate(&main_module)
        .expect("Failed to validate main shader.wgsl");

    let bsdf_module =
        wgpu::naga::front::wgsl::parse_str(splash2d_gpu::wgpu_pipeline::BSDF_SHADER_SOURCE)
            .expect("Failed to parse bsdf.wgsl");
    validator
        .validate(&bsdf_module)
        .expect("Failed to validate bsdf.wgsl");

    let elements_module =
        wgpu::naga::front::wgsl::parse_str(splash2d_gpu::wgpu_pipeline::ELEMENTS_SHADER_SOURCE)
            .expect("Failed to parse elements.wgsl");
    validator
        .validate(&elements_module)
        .expect("Failed to validate elements.wgsl");

    let blur_module = wgpu::naga::front::wgsl::parse_str(include_str!("../src/shaders/blur.wgsl"))
        .expect("Failed to parse blur.wgsl");
    validator
        .validate(&blur_module)
        .expect("Failed to validate blur.wgsl");
}

#[test]
fn test_shader_compilation_all_entry_points() {
    let Some((device, _queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    // Test compilation of main shader.wgsl
    let main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Main Shader Test"),
        source: wgpu::ShaderSource::Wgsl(splash2d_gpu::wgpu_pipeline::MAIN_SHADER_SOURCE.into()),
    });

    // Test compilation of separate bsdf.wgsl
    let bsdf_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("BSDF Shader Test"),
        source: wgpu::ShaderSource::Wgsl(splash2d_gpu::wgpu_pipeline::BSDF_SHADER_SOURCE.into()),
    });

    // Test compilation of separate elements.wgsl
    let elements_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Elements Shader Test"),
        source: wgpu::ShaderSource::Wgsl(
            splash2d_gpu::wgpu_pipeline::ELEMENTS_SHADER_SOURCE.into(),
        ),
    });

    // Test compilation of blur.wgsl
    let _blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Blur Shader Test"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../src/shaders/blur.wgsl").into()),
    });

    // Bind group layout for verification
    let bind_group = splash2d_gpu::wgpu_bind_group::BindGroup::new(&device, &_queue);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Test Pipeline Layout"),
        bind_group_layouts: &[
            &bind_group.texture_bind_group_layout,
            &bind_group.transform_bind_group_layout,
            &bind_group.scene_bind_group_layout,
            &bind_group.backdrop_bind_group_layout,
        ],
        push_constant_ranges: &[],
    });

    // Verify shadow pipeline can be constructed
    let _shadow_pipeline = splash2d_gpu::wgpu_pipeline::create_custom_pipeline(
        "Shadow Pipeline Test",
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[splash2d_gpu::vertex::Vertex::desc()],
        wgpu::PrimitiveTopology::TriangleList,
        ["vs_shadow", "fs_shadow"],
        &main_shader,
        &pipeline_layout,
    );

    // Verify main pipeline can be constructed
    let _main_pipeline = splash2d_gpu::wgpu_pipeline::create_custom_pipeline(
        "Main Pipeline Test",
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[splash2d_gpu::vertex::Vertex::desc()],
        wgpu::PrimitiveTopology::TriangleList,
        ["vs_main", "fs_main"],
        &main_shader,
        &pipeline_layout,
    );

    // Verify stroke pipeline can be constructed
    let _stroke_pipeline = splash2d_gpu::wgpu_pipeline::create_custom_pipeline(
        "Stroke Pipeline Test",
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[splash2d_gpu::vertex::Vertex::desc()],
        wgpu::PrimitiveTopology::TriangleList,
        ["vs_main", "fs_stroke"],
        &main_shader,
        &pipeline_layout,
    );

    // Verify material pipeline can be constructed with staged shaders (main vs_main + bsdf fs_material)
    let _material_pipeline = splash2d_gpu::wgpu_pipeline::create_staged_custom_pipeline(
        "Material Pipeline Test",
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[splash2d_gpu::vertex::Vertex::desc()],
        wgpu::PrimitiveTopology::TriangleList,
        (&main_shader, "vs_main"),
        (&bsdf_shader, "fs_material"),
        &pipeline_layout,
    );

    // Verify elements pipeline can be constructed with staged shaders (main vs_main + elements fs_elements)
    let _elements_pipeline = splash2d_gpu::wgpu_pipeline::create_staged_custom_pipeline(
        "Elements Pipeline Test",
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[splash2d_gpu::vertex::Vertex::desc()],
        wgpu::PrimitiveTopology::TriangleList,
        (&main_shader, "vs_main"),
        (&elements_shader, "fs_elements"),
        &pipeline_layout,
    );
}

#[test]
fn test_multi_tier_shadow_blur_execution() {
    let Some((device, queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let shadow_renderer =
        ShadowRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, 1, 400, 300);

    // Test subtle blur tier update
    shadow_renderer.update_radius(&queue, 3.0);

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Multi-tier Blur Test Encoder"),
    });

    // Test ping-to-shadow multi-tier accumulation with clear then load
    shadow_renderer
        .execute_blur_ping_to_shadow(&mut encoder, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
    shadow_renderer.execute_blur_ping_to_shadow(&mut encoder, wgpu::LoadOp::Load);

    queue.submit(std::iter::once(encoder.finish()));
}
