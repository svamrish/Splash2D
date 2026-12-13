use splash2d_core::engine::geometry::text::Text;
use splash2d_core::gfx::color::Color;
use splash2d_gpu::wgpu_text::TextRenderer;

#[test]
fn test_text_renderer_native() {
    // Use pollster to block on async wgpu initialization
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = match instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
        {
            Ok(a) => a,
            Err(e) => {
                println!("Skipping test: No WGPU adapter found ({:?})", e);
                return;
            }
        };

        let (device, queue) = match adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
        {
            Ok(dq) => dq,
            Err(e) => {
                println!("Skipping test: Failed to request WGPU device ({:?})", e);
                return;
            }
        };

        // Create a bind group layout matching what TextRenderer expects (Texture + Sampler)
        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
                label: Some("Texture Bind Group Layout"),
            });

        // Load font
        let font_data = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../assets/Roboto-Regular.ttf"
        ));
        splash2d_core::gfx::font_cache::get_font_cache()
            .lock()
            .unwrap()
            .add_font_buffer("Roboto-Regular.ttf".to_string(), font_data.to_vec());

        // Initialize TextRenderer
        let mut text_renderer = TextRenderer::new(
            &device,
            &texture_bind_group_layout,
            "Roboto-Regular.ttf".to_string(),
        );

        // Test Glyph Generation (ensure_glyph)
        let ch = 'A';
        let size_px = 32;
        let info = text_renderer.ensure_glyph(ch, size_px, &queue);
        assert!(info.is_some(), "Glyph 'A' should be rasterized");

        let info = info.unwrap();
        assert!(info.size[0] > 0.0);
        assert!(info.size[1] > 0.0);

        // Test Vertex Generation
        let text_obj = Text {
            content: "Hello".to_string(),
            size: 32,
            font: "Roboto-Regular.ttf".to_string(),
            ..Default::default()
        };

        let width = 800.0;
        let height = 600.0;
        let _pos = [100.0, 100.0];
        let _color = Color::new_hex("#FFFFFF");

        let vertices = text_renderer.generate_vertices(&text_obj, &queue, width, height);

        assert!(
            !vertices.is_empty(),
            "Vertices should be generated for 'Hello'"
        );

        // Check number of vertices: 5 letters * 6 vertices per letter = 30
        assert_eq!(vertices.len(), 30);
    });
}
