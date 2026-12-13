use wgpu::util::DeviceExt;

/// Dedicated offscreen render target for shadow silhouettes and blur buffers.
pub struct ShadowTarget {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl ShadowTarget {
    pub fn new(device: &wgpu::Device, width: u32, height: u32, label: &'static str) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }
}

/// Backwards-compatible standalone factory function.
#[inline(always)]
pub fn create_shadow_target(device: &wgpu::Device, width: u32, height: u32) -> ShadowTarget {
    ShadowTarget::new(device, width, height, "Shadow Target")
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BlurUniforms {
    pub direction: [f32; 2],
    pub radius: f32,
    pub _pad: f32,
}

/// Coordinates offscreen shadow silhouette accumulation, multi-tier separable
/// Gaussian blur passes, and fullscreen scene compositing.
pub struct ShadowRenderer {
    pub shadow_target: ShadowTarget,
    pub scratch_target: ShadowTarget,
    pub ping_target: ShadowTarget,

    // Public for scene compositing pass and backwards compatibility
    pub shadow_texture_bind_group: wgpu::BindGroup,
    pub composite_pipeline: wgpu::RenderPipeline,

    // Encapsulated internal blur resources (ISP & DIP)
    blur_texture_bind_group_layout: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    scratch_texture_bind_group: wgpu::BindGroup,
    ping_texture_bind_group: wgpu::BindGroup,

    horizontal_blur_uniform_buffer: wgpu::Buffer,
    vertical_blur_uniform_buffer: wgpu::Buffer,
    horizontal_blur_bind_group: wgpu::BindGroup,
    vertical_blur_bind_group: wgpu::BindGroup,

    blur_pipeline: wgpu::RenderPipeline,
    blur_blend_pipeline: wgpu::RenderPipeline,
}

impl ShadowRenderer {
    /// Helper to create a texture bind group from a target and the shared shadow sampler.
    fn create_texture_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        target: &ShadowTarget,
        sampler: &wgpu::Sampler,
        label: &'static str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&target.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
            label: Some(label),
        })
    }

    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
        width: u32,
        height: u32,
    ) -> Self {
        let shadow_target = ShadowTarget::new(device, width, height, "Shadow Target");
        let scratch_target = ShadowTarget::new(device, width, height, "Scratch Target");
        let ping_target = ShadowTarget::new(device, width, height, "Ping Target");

        let blur_texture_bind_group_layout =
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
                label: Some("Blur Texture Bind Group Layout"),
            });

        let blur_uniform_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
                label: Some("Blur Uniform Bind Group Layout"),
            });

        let horizontal_blur_uniform_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Horizontal Blur Uniform Buffer"),
                contents: bytemuck::cast_slice(&[BlurUniforms {
                    direction: [1.0, 0.0],
                    radius: 0.0,
                    _pad: 0.0,
                }]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let vertical_blur_uniform_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Vertical Blur Uniform Buffer"),
                contents: bytemuck::cast_slice(&[BlurUniforms {
                    direction: [0.0, 1.0],
                    radius: 0.0,
                    _pad: 0.0,
                }]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let horizontal_blur_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &blur_uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: horizontal_blur_uniform_buffer.as_entire_binding(),
            }],
            label: Some("Horizontal Blur Uniform Bind Group"),
        });

        let vertical_blur_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &blur_uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: vertical_blur_uniform_buffer.as_entire_binding(),
            }],
            label: Some("Vertical Blur Uniform Bind Group"),
        });

        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let shadow_texture_bind_group = Self::create_texture_bind_group(
            device,
            &blur_texture_bind_group_layout,
            &shadow_target,
            &shadow_sampler,
            "Shadow Texture Bind Group",
        );

        let scratch_texture_bind_group = Self::create_texture_bind_group(
            device,
            &blur_texture_bind_group_layout,
            &scratch_target,
            &shadow_sampler,
            "Scratch Texture Bind Group",
        );

        let ping_texture_bind_group = Self::create_texture_bind_group(
            device,
            &blur_texture_bind_group_layout,
            &ping_target,
            &shadow_sampler,
            "Ping Texture Bind Group",
        );

        let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Blur Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blur.wgsl").into()),
        });

        let blur_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blur Pipeline Layout"),
            bind_group_layouts: &[
                &blur_texture_bind_group_layout,
                &blur_uniform_bind_group_layout,
            ],
            push_constant_ranges: &[],
        });

        let create_blur_pipeline = |label, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&blur_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &blur_shader,
                    entry_point: Some("vs_quad"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &blur_shader,
                    entry_point: Some("fs_blur"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let blur_pipeline = create_blur_pipeline("Blur Pipeline", wgpu::BlendState::REPLACE);
        let blur_blend_pipeline = create_blur_pipeline(
            "Blur Blend Pipeline",
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
        );

        let composite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Composite Pipeline Layout"),
                bind_group_layouts: &[&blur_texture_bind_group_layout],
                push_constant_ranges: &[],
            });

        let composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Composite Pipeline"),
            layout: Some(&composite_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &blur_shader,
                entry_point: Some("vs_quad"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blur_shader,
                entry_point: Some("fs_composite"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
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
        });

        Self {
            shadow_target,
            scratch_target,
            ping_target,
            shadow_texture_bind_group,
            composite_pipeline,
            blur_texture_bind_group_layout,
            shadow_sampler,
            scratch_texture_bind_group,
            ping_texture_bind_group,
            horizontal_blur_uniform_buffer,
            vertical_blur_uniform_buffer,
            horizontal_blur_bind_group,
            vertical_blur_bind_group,
            blur_pipeline,
            blur_blend_pipeline,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.shadow_target = ShadowTarget::new(device, width, height, "Shadow Target");
        self.scratch_target = ShadowTarget::new(device, width, height, "Scratch Target");
        self.ping_target = ShadowTarget::new(device, width, height, "Ping Target");

        self.shadow_texture_bind_group = Self::create_texture_bind_group(
            device,
            &self.blur_texture_bind_group_layout,
            &self.shadow_target,
            &self.shadow_sampler,
            "Shadow Texture Bind Group",
        );
        self.scratch_texture_bind_group = Self::create_texture_bind_group(
            device,
            &self.blur_texture_bind_group_layout,
            &self.scratch_target,
            &self.shadow_sampler,
            "Scratch Texture Bind Group",
        );
        self.ping_texture_bind_group = Self::create_texture_bind_group(
            device,
            &self.blur_texture_bind_group_layout,
            &self.ping_target,
            &self.shadow_sampler,
            "Ping Texture Bind Group",
        );
    }

    pub fn update_radius(&self, queue: &wgpu::Queue, radius: f32) {
        queue.write_buffer(
            &self.horizontal_blur_uniform_buffer,
            0,
            bytemuck::cast_slice(&[BlurUniforms {
                direction: [1.0, 0.0],
                radius,
                _pad: 0.0,
            }]),
        );
        queue.write_buffer(
            &self.vertical_blur_uniform_buffer,
            0,
            bytemuck::cast_slice(&[BlurUniforms {
                direction: [0.0, 1.0],
                radius,
                _pad: 0.0,
            }]),
        );
    }

    /// Internal 2-pass separable blur executor.
    /// Pass 1: Blurs horizontally from `src_bind_group` into `scratch_target`.
    /// Pass 2: Blurs vertically from `scratch_target` into `dst_view` using `v_pipeline` and `load_op`.
    fn run_separable_blur(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        src_bind_group: &wgpu::BindGroup,
        dst_view: &wgpu::TextureView,
        v_pipeline: &wgpu::RenderPipeline,
        load_op: wgpu::LoadOp<wgpu::Color>,
    ) {
        // Pass 1: Horizontal Blur (src -> scratch_target)
        {
            let mut h_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Horizontal Blur Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scratch_target.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            h_pass.set_pipeline(&self.blur_pipeline);
            h_pass.set_bind_group(0, src_bind_group, &[]);
            h_pass.set_bind_group(1, &self.horizontal_blur_bind_group, &[]);
            h_pass.draw(0..3, 0..1);
        }

        // Pass 2: Vertical Blur (scratch_target -> dst_view)
        {
            let mut v_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Vertical Blur Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: load_op,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            v_pass.set_pipeline(v_pipeline);
            v_pass.set_bind_group(0, &self.scratch_texture_bind_group, &[]);
            v_pass.set_bind_group(1, &self.vertical_blur_bind_group, &[]);
            v_pass.draw(0..3, 0..1);
        }
    }

    /// Blurs `shadow_target` in place (used for single-tier / legacy blur pipelines).
    pub fn execute_blur(&self, encoder: &mut wgpu::CommandEncoder) {
        self.run_separable_blur(
            encoder,
            &self.shadow_texture_bind_group,
            &self.shadow_target.view,
            &self.blur_pipeline,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
        );
    }

    /// Blurs from `ping_target` horizontally to `scratch_target`, then vertically
    /// into `shadow_target` with the specified load operation and alpha blending.
    pub fn execute_blur_ping_to_shadow(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        load_shadow_op: wgpu::LoadOp<wgpu::Color>,
    ) {
        self.run_separable_blur(
            encoder,
            &self.ping_texture_bind_group,
            &self.shadow_target.view,
            &self.blur_blend_pipeline,
            load_shadow_op,
        );
    }

    /// Composites the final accumulated shadow texture onto an active render pass.
    #[inline(always)]
    pub fn composite<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_pipeline(&self.composite_pipeline);
        pass.set_bind_group(0, &self.shadow_texture_bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
