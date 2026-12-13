use crate::{vertex::Vertex, wgpu_bind_group::BindGroup, wgpu_context::MSAA_SAMPLE_COUNT};

#[allow(clippy::too_many_arguments)]
pub fn create_custom_pipeline(
    label: &str,
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    sample_count: u32,
    blend: Option<wgpu::BlendState>,
    vertex_buffers: &[wgpu::VertexBufferLayout],
    topology: wgpu::PrimitiveTopology,
    entry_points: [&str; 2],
    shader: &wgpu::ShaderModule,
    render_pipeline_layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    create_staged_custom_pipeline(
        label,
        device,
        format,
        sample_count,
        blend,
        vertex_buffers,
        topology,
        (shader, entry_points[0]),
        (shader, entry_points[1]),
        render_pipeline_layout,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn create_staged_custom_pipeline(
    label: &str,
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    sample_count: u32,
    blend: Option<wgpu::BlendState>,
    vertex_buffers: &[wgpu::VertexBufferLayout],
    topology: wgpu::PrimitiveTopology,
    vs_stage: (&wgpu::ShaderModule, &str),
    fs_stage: (&wgpu::ShaderModule, &str),
    render_pipeline_layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(render_pipeline_layout),
        vertex: wgpu::VertexState {
            module: vs_stage.0,
            entry_point: Some(vs_stage.1),
            buffers: vertex_buffers,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: fs_stage.0,
            entry_point: Some(fs_stage.1),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology,
            strip_index_format: match topology {
                wgpu::PrimitiveTopology::LineStrip | wgpu::PrimitiveTopology::TriangleStrip => {
                    Some(wgpu::IndexFormat::Uint16)
                }
                _ => None,
            },
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: sample_count,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview: None,
        cache: None,
    })
}

pub fn create_render_pipeline(
    label: &str,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    topology: wgpu::PrimitiveTopology,
    entry_points: [&str; 2],
    shader: &wgpu::ShaderModule,
    render_pipeline_layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    create_custom_pipeline(
        label,
        device,
        config.format,
        MSAA_SAMPLE_COUNT,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[Vertex::desc()],
        topology,
        entry_points,
        shader,
        render_pipeline_layout,
    )
}

pub fn create_staged_render_pipeline(
    label: &str,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    topology: wgpu::PrimitiveTopology,
    vs_stage: (&wgpu::ShaderModule, &str),
    fs_stage: (&wgpu::ShaderModule, &str),
    render_pipeline_layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    create_staged_custom_pipeline(
        label,
        device,
        config.format,
        MSAA_SAMPLE_COUNT,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[Vertex::desc()],
        topology,
        vs_stage,
        fs_stage,
        render_pipeline_layout,
    )
}

#[derive(Debug, Clone)]
pub struct Pipelines {
    pub render_pipeline: wgpu::RenderPipeline,
    pub stroke_pipeline: wgpu::RenderPipeline,
    pub material_pipeline: wgpu::RenderPipeline,
    pub shadow_pipeline: wgpu::RenderPipeline,
    pub elements_pipeline: wgpu::RenderPipeline,
}

pub const MAIN_SHADER_SOURCE: &str = include_str!("shaders/shader.wgsl");
pub const BSDF_SHADER_SOURCE: &str = include_str!("shaders/bsdf.wgsl");
pub const ELEMENTS_SHADER_SOURCE: &str = include_str!("shaders/elements.wgsl");
pub const SHADER_SOURCE: &str = MAIN_SHADER_SOURCE;

pub fn create_pipelines(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    bind_group: &BindGroup,
) -> Pipelines {
    let main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Splash Main Shader"),
        source: wgpu::ShaderSource::Wgsl(MAIN_SHADER_SOURCE.into()),
    });

    let bsdf_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Splash BSDF Shader"),
        source: wgpu::ShaderSource::Wgsl(BSDF_SHADER_SOURCE.into()),
    });

    let elements_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Splash Elements Shader"),
        source: wgpu::ShaderSource::Wgsl(ELEMENTS_SHADER_SOURCE.into()),
    });

    let render_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Splash Render Pipeline Layout"),
        bind_group_layouts: &[
            &bind_group.texture_bind_group_layout,
            &bind_group.transform_bind_group_layout,
            &bind_group.scene_bind_group_layout,
            &bind_group.backdrop_bind_group_layout,
        ],
        push_constant_ranges: &[],
    });

    let render_pipeline = create_render_pipeline(
        "Splash Render Pipeline",
        device,
        config,
        wgpu::PrimitiveTopology::TriangleList,
        ["vs_main", "fs_main"],
        &main_shader,
        &render_pipeline_layout,
    );

    let stroke_pipeline = create_render_pipeline(
        "Splash Stroke Pipeline",
        device,
        config,
        wgpu::PrimitiveTopology::TriangleList,
        ["vs_main", "fs_stroke"],
        &main_shader,
        &render_pipeline_layout,
    );

    let material_pipeline = create_staged_render_pipeline(
        "Splash Material Pipeline",
        device,
        config,
        wgpu::PrimitiveTopology::TriangleList,
        (&main_shader, "vs_main"),
        (&bsdf_shader, "fs_material"),
        &render_pipeline_layout,
    );

    let elements_pipeline = create_staged_render_pipeline(
        "Splash Elements Pipeline",
        device,
        config,
        wgpu::PrimitiveTopology::TriangleList,
        (&main_shader, "vs_main"),
        (&elements_shader, "fs_elements"),
        &render_pipeline_layout,
    );

    let shadow_pipeline = create_custom_pipeline(
        "Splash Shadow Pipeline",
        device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        &[Vertex::desc()],
        wgpu::PrimitiveTopology::TriangleList,
        ["vs_shadow", "fs_shadow"],
        &main_shader,
        &render_pipeline_layout,
    );

    Pipelines {
        render_pipeline,
        stroke_pipeline,
        material_pipeline,
        shadow_pipeline,
        elements_pipeline,
    }
}
