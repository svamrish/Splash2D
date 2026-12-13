use splash2d_gpu::backdrop::BackdropRenderer;
use splash2d_gpu::wgpu_context::{CachedDrawBatch, WgpuShapeDescriptor};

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
fn test_backdrop_renderer_dual_targets_and_resize() {
    let Some((device, _queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let mut renderer = BackdropRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, 1, 400, 300);

    // Assert both Target A and Target B exist with matching dimensions
    assert_eq!(renderer.target.texture.width(), 400);
    assert_eq!(renderer.target.texture.height(), 300);
    assert_eq!(renderer.target_b.texture.width(), 400);
    assert_eq!(renderer.target_b.texture.height(), 300);

    // Assert resizing updates both targets synchronously
    renderer.resize(&device, 800, 600);
    assert_eq!(renderer.target.texture.width(), 800);
    assert_eq!(renderer.target.texture.height(), 600);
    assert_eq!(renderer.target_b.texture.width(), 800);
    assert_eq!(renderer.target_b.texture.height(), 600);
}

#[test]
fn test_shape_descriptor_and_draw_batch_layer_field() {
    let Some((device, _queue)) = pollster::block_on(create_headless_device()) else {
        eprintln!("Skipping test: No GPU adapter available");
        return;
    };

    let renderer = BackdropRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, 1, 400, 300);

    let desc = WgpuShapeDescriptor {
        layer: 2,
        ..Default::default()
    };
    assert_eq!(desc.layer, 2);

    let batch = CachedDrawBatch {
        start: 0,
        end: 6,
        is_untextured: true,
        has_material: true,
        has_elements: false,
        has_shadow: false,
        is_sharp_shadow: false,
        shadow_spread: 0.0,
        bind_group: renderer.bind_group.clone(),
        layer: 1,
    };
    assert_eq!(batch.layer, 1);
}
