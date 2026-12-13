use crate::{wgpu_context::WgpuContext, wgpu_util::to_wgpu_color};
use splash2d_core::sys::constants::DEFAULT_VIEWPORT_BG_COLOR;

/// Strongly-typed pipeline classifier for draw batches.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PipelineKind {
    Elements,
    Material,
    Stroke,
    Standard,
}

impl PipelineKind {
    #[inline(always)]
    pub fn from_batch(batch: &crate::wgpu_context::CachedDrawBatch) -> Self {
        if batch.has_elements {
            Self::Elements
        } else if batch.has_material {
            Self::Material
        } else if batch.is_untextured {
            Self::Stroke
        } else {
            Self::Standard
        }
    }

    #[inline(always)]
    pub fn select_pipeline(
        self,
        pipelines: &crate::wgpu_pipeline::Pipelines,
    ) -> &wgpu::RenderPipeline {
        match self {
            Self::Elements => &pipelines.elements_pipeline,
            Self::Material => &pipelines.material_pipeline,
            Self::Stroke => &pipelines.stroke_pipeline,
            Self::Standard => &pipelines.render_pipeline,
        }
    }
}

/// Helper to composite blurred shadow mask quad onto the active render pass.
#[inline(always)]
fn composite_shadow<'a>(pass: &mut wgpu::RenderPass<'a>, wgpu_context: &'a WgpuContext) {
    wgpu_context.shadow_renderer.composite(pass);
}

/// Executes a list of cached draw batches on the active render pass.
/// Hoists pass-invariant bind groups (1: Transforms/Materials, 2: Scene, 3: Backdrop)
/// so they are bound exactly ONCE per pass, eliminating CPU command thrashing.
#[inline(always)]
fn execute_draw_batches<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    wgpu_context: &'a WgpuContext,
    batches: &'a [crate::wgpu_context::CachedDrawBatch],
    backdrop_bind_group: &'a wgpu::BindGroup,
) {
    if batches.is_empty() {
        return;
    }

    pass.set_vertex_buffer(0, wgpu_context.geometry_manager.buffer().slice(..));

    let mut current_pipeline: Option<PipelineKind> = None;

    for batch in batches {
        let kind = PipelineKind::from_batch(batch);
        if current_pipeline != Some(kind) {
            current_pipeline = Some(kind);
            pass.set_pipeline(kind.select_pipeline(&wgpu_context.pipelines));
            pass.set_bind_group(1, wgpu_context.transform_manager.bind_group(), &[]);
            pass.set_bind_group(2, &wgpu_context.scene_bind_group, &[]);
            pass.set_bind_group(3, backdrop_bind_group, &[]);
        }
        pass.set_bind_group(0, &batch.bind_group, &[]);
        pass.draw(batch.start..batch.end, 0..1);
    }
}

pub fn create_render_pass(
    wgpu_context: &WgpuContext,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    batches: &[crate::wgpu_context::CachedDrawBatch],
    clear_background: bool,
) {
    let mut color_attachment_view = view;
    let mut resolve_target = None;
    let mut ops_store = wgpu::StoreOp::Store;

    if let Some(msaa_view) = &wgpu_context.msaa_view {
        color_attachment_view = msaa_view;
        resolve_target = Some(view);
        ops_store = wgpu::StoreOp::Discard;
    }

    let has_shapes = wgpu_context.geometry_manager.buffer().size() > 0
        || !wgpu_context.geometry_manager.vertices().is_empty();

    if !has_shapes || batches.is_empty() {
        if clear_background {
            let _empty_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Splash Empty Clear Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_attachment_view,
                    resolve_target,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(to_wgpu_color(*DEFAULT_VIEWPORT_BG_COLOR)),
                        store: ops_store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
        }
        return;
    }

    let has_shadows = wgpu_context.has_shadows;

    if has_shadows {
        let has_sharp_shadows = batches.iter().any(|b| b.has_shadow && b.is_sharp_shadow);
        let has_subtle_shadows = batches
            .iter()
            .any(|b| b.has_shadow && !b.is_sharp_shadow && b.shadow_spread <= 0.022);
        let has_large_shadows = batches
            .iter()
            .any(|b| b.has_shadow && !b.is_sharp_shadow && b.shadow_spread > 0.022);

        let min_dim = (wgpu_context.config.width.min(wgpu_context.config.height)) as f32;
        let mut has_accumulated = false;

        // Tier 1: Large / Atmospheric Blurred Shadows (spread > 8px)
        if has_large_shadows {
            let large_spread = batches
                .iter()
                .filter(|b| b.has_shadow && !b.is_sharp_shadow && b.shadow_spread > 0.022)
                .map(|b| b.shadow_spread)
                .fold(0.0f32, f32::max);
            let radius_px = (large_spread * 0.5 * min_dim).max(1.0);

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Splash Large Shadow Silhouette Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &wgpu_context.shadow_renderer.ping_target.view,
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

            pass.set_pipeline(&wgpu_context.pipelines.shadow_pipeline);
            pass.set_vertex_buffer(0, wgpu_context.geometry_manager.buffer().slice(..));
            pass.set_bind_group(1, wgpu_context.transform_manager.bind_group(), &[]);
            pass.set_bind_group(2, &wgpu_context.scene_bind_group, &[]);
            pass.set_bind_group(3, &wgpu_context.bind_group.default_backdrop_bind_group, &[]);

            for batch in batches
                .iter()
                .filter(|b| b.has_shadow && !b.is_sharp_shadow && b.shadow_spread > 0.022)
            {
                pass.set_bind_group(0, &batch.bind_group, &[]);
                pass.draw(batch.start..batch.end, 0..1);
            }
            drop(pass);

            wgpu_context
                .shadow_renderer
                .update_radius(&wgpu_context.queue, radius_px);
            wgpu_context.shadow_renderer.execute_blur_ping_to_shadow(
                encoder,
                if has_accumulated {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                },
            );
            has_accumulated = true;
        }

        // Tier 2: Subtle / Soft Blurred Shadows (spread <= 8px, e.g. 1px-6px)
        if has_subtle_shadows {
            let subtle_spread = batches
                .iter()
                .filter(|b| b.has_shadow && !b.is_sharp_shadow && b.shadow_spread <= 0.022)
                .map(|b| b.shadow_spread)
                .fold(0.0f32, f32::max);
            let radius_px = (subtle_spread * 0.5 * min_dim).max(1.0);

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Splash Subtle Shadow Silhouette Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &wgpu_context.shadow_renderer.ping_target.view,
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

            pass.set_pipeline(&wgpu_context.pipelines.shadow_pipeline);
            pass.set_vertex_buffer(0, wgpu_context.geometry_manager.buffer().slice(..));
            pass.set_bind_group(1, wgpu_context.transform_manager.bind_group(), &[]);
            pass.set_bind_group(2, &wgpu_context.scene_bind_group, &[]);
            pass.set_bind_group(3, &wgpu_context.bind_group.default_backdrop_bind_group, &[]);

            for batch in batches
                .iter()
                .filter(|b| b.has_shadow && !b.is_sharp_shadow && b.shadow_spread <= 0.022)
            {
                pass.set_bind_group(0, &batch.bind_group, &[]);
                pass.draw(batch.start..batch.end, 0..1);
            }
            drop(pass);

            wgpu_context
                .shadow_renderer
                .update_radius(&wgpu_context.queue, radius_px);
            wgpu_context.shadow_renderer.execute_blur_ping_to_shadow(
                encoder,
                if has_accumulated {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                },
            );
            has_accumulated = true;
        }

        // Tier 3: Sharp Shadows (spread == 0, drawn directly without blur)
        if has_sharp_shadows {
            let load_op = if has_accumulated {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
            };

            let mut sharp_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Splash Sharp Shadow Silhouette Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &wgpu_context.shadow_renderer.shadow_target.view,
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

            sharp_pass.set_pipeline(&wgpu_context.pipelines.shadow_pipeline);
            sharp_pass.set_vertex_buffer(0, wgpu_context.geometry_manager.buffer().slice(..));
            sharp_pass.set_bind_group(1, wgpu_context.transform_manager.bind_group(), &[]);
            sharp_pass.set_bind_group(2, &wgpu_context.scene_bind_group, &[]);
            sharp_pass.set_bind_group(3, &wgpu_context.bind_group.default_backdrop_bind_group, &[]);

            for batch in batches.iter().filter(|b| b.has_shadow && b.is_sharp_shadow) {
                sharp_pass.set_bind_group(0, &batch.bind_group, &[]);
                sharp_pass.draw(batch.start..batch.end, 0..1);
            }
        }
    }

    let has_material_scene = batches.iter().any(|b| b.has_material || b.has_elements);

    if has_material_scene {
        let mut material_layer_set = std::collections::BTreeSet::new();
        for b in batches {
            if b.has_material || b.has_elements {
                material_layer_set.insert(b.layer);
            }
        }

        if material_layer_set.len() > 1 {
            // MULTI-LAYER COMPOSITING PATH:
            // Shapes are split across distinct layers, where multiple layers contain physical
            // materials (e.g. Layer 1 has Acrylic Card, Layer 2 has Glass Bars).
            // We ping-pong between Target A and Target B so Layer 2 physically refracts Layer 1!
            let mut layer_spans: Vec<(u16, usize, usize)> = Vec::new();
            let mut current_layer: Option<u16> = None;
            let mut span_start = 0;

            for (idx, batch) in batches.iter().enumerate() {
                if current_layer != Some(batch.layer) {
                    if let Some(layer) = current_layer {
                        layer_spans.push((layer, span_start, idx));
                    }
                    current_layer = Some(batch.layer);
                    span_start = idx;
                }
            }
            if let Some(layer) = current_layer {
                layer_spans.push((layer, span_start, batches.len()));
            }

            let k = layer_spans.len();
            let mut current_read_bg = &wgpu_context.backdrop_renderer.bind_group;
            let mut next_target_is_b = true;

            for (i, &(_layer, start, end)) in layer_spans.iter().enumerate() {
                let is_first = i == 0;
                let is_last = i == k - 1;
                let layer_batch_slice = &batches[start..end];

                if is_first {
                    // Pass 0: Base Layer (renders to Target A)
                    let (view, resolve, ops_store) =
                        if let Some(msaa) = &wgpu_context.backdrop_renderer.msaa_view {
                            (
                                msaa,
                                Some(&wgpu_context.backdrop_renderer.target.view),
                                wgpu::StoreOp::Discard,
                            )
                        } else {
                            (
                                &wgpu_context.backdrop_renderer.target.view,
                                None,
                                wgpu::StoreOp::Store,
                            )
                        };

                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Splash Multi-Layer Base Pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
                            resolve_target: resolve,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(to_wgpu_color(
                                    *DEFAULT_VIEWPORT_BG_COLOR,
                                )),
                                store: ops_store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        occlusion_query_set: None,
                        timestamp_writes: None,
                    });

                    execute_draw_batches(
                        &mut pass,
                        wgpu_context,
                        layer_batch_slice,
                        &wgpu_context.bind_group.default_backdrop_bind_group,
                    );

                    if has_shadows {
                        composite_shadow(&mut pass, wgpu_context);
                    }
                    drop(pass);

                    current_read_bg = &wgpu_context.backdrop_renderer.bind_group;
                    next_target_is_b = true;
                } else if is_last {
                    // Final Pass: Top Layer (renders directly to Main Screen)
                    let color_attachment = wgpu::RenderPassColorAttachment {
                        view: color_attachment_view,
                        resolve_target,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(to_wgpu_color(*DEFAULT_VIEWPORT_BG_COLOR)),
                            store: ops_store,
                        },
                    };

                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Splash Multi-Layer Screen Pass"),
                        color_attachments: &[Some(color_attachment)],
                        depth_stencil_attachment: None,
                        occlusion_query_set: None,
                        timestamp_writes: None,
                    });

                    // 1. Blit current accumulated backdrop to screen
                    pass.set_pipeline(&wgpu_context.backdrop_renderer.blit_pipeline);
                    pass.set_bind_group(0, current_read_bg, &[]);
                    pass.draw(0..3, 0..1);

                    // 2. Draw top layer shapes (refracting current accumulated backdrop)
                    execute_draw_batches(
                        &mut pass,
                        wgpu_context,
                        layer_batch_slice,
                        current_read_bg,
                    );
                } else {
                    // Intermediate Pass: Ping-pong to Target B or Target A
                    let (write_view, next_read_bg) = if next_target_is_b {
                        (
                            &wgpu_context.backdrop_renderer.target_b.view,
                            &wgpu_context.backdrop_renderer.bind_group_b,
                        )
                    } else {
                        (
                            &wgpu_context.backdrop_renderer.target.view,
                            &wgpu_context.backdrop_renderer.bind_group,
                        )
                    };

                    let (view, resolve, ops_store) =
                        if let Some(msaa) = &wgpu_context.backdrop_renderer.msaa_view {
                            (msaa, Some(write_view), wgpu::StoreOp::Discard)
                        } else {
                            (write_view, None, wgpu::StoreOp::Store)
                        };

                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Splash Multi-Layer Intermediate Pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
                            resolve_target: resolve,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: ops_store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        occlusion_query_set: None,
                        timestamp_writes: None,
                    });

                    // Blit previous backdrop
                    pass.set_pipeline(&wgpu_context.backdrop_renderer.blit_pipeline);
                    pass.set_bind_group(0, current_read_bg, &[]);
                    pass.draw(0..3, 0..1);

                    // Draw this layer's shapes sampling previous backdrop
                    execute_draw_batches(
                        &mut pass,
                        wgpu_context,
                        layer_batch_slice,
                        current_read_bg,
                    );
                    drop(pass);

                    current_read_bg = next_read_bg;
                    next_target_is_b = !next_target_is_b;
                }
            }
        } else {
            // Standard 2-pass path for single material layer scenes
            let split_idx = batches
                .iter()
                .position(|b| b.has_material || b.has_elements || b.has_shadow)
                .unwrap_or(0);

            // PASS A: Render Backdrop
            {
                let (backdrop_attachment_view, backdrop_resolve_target, backdrop_ops_store) =
                    if let Some(msaa_view) = &wgpu_context.backdrop_renderer.msaa_view {
                        (
                            msaa_view,
                            Some(&wgpu_context.backdrop_renderer.target.view),
                            wgpu::StoreOp::Discard,
                        )
                    } else {
                        (
                            &wgpu_context.backdrop_renderer.target.view,
                            None,
                            wgpu::StoreOp::Store,
                        )
                    };

                let mut backdrop_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Splash Backdrop Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: backdrop_attachment_view,
                        resolve_target: backdrop_resolve_target,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(to_wgpu_color(*DEFAULT_VIEWPORT_BG_COLOR)),
                            store: backdrop_ops_store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                });

                execute_draw_batches(
                    &mut backdrop_pass,
                    wgpu_context,
                    &batches[..split_idx],
                    &wgpu_context.bind_group.default_backdrop_bind_group,
                );

                if has_shadows {
                    composite_shadow(&mut backdrop_pass, wgpu_context);
                }
            }

            // PASS B: Main Render Pass
            let color_attachment = wgpu::RenderPassColorAttachment {
                view: color_attachment_view,
                resolve_target,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(to_wgpu_color(*DEFAULT_VIEWPORT_BG_COLOR)),
                    store: ops_store,
                },
            };

            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Splash Render Pass"),
                color_attachments: &[Some(color_attachment)],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            // 1. Blit the pre-baked backdrop texture
            render_pass.set_pipeline(&wgpu_context.backdrop_renderer.blit_pipeline);
            render_pass.set_bind_group(0, &wgpu_context.backdrop_renderer.bind_group, &[]);
            render_pass.draw(0..3, 0..1);

            // 2. Draw all foreground elements
            execute_draw_batches(
                &mut render_pass,
                wgpu_context,
                &batches[split_idx..],
                &wgpu_context.backdrop_renderer.bind_group,
            );
        }
    } else {
        // =========================================================================
        // FAST-PATH: Zero-overhead standard rendering for scenes without glass materials
        // =========================================================================
        let load_op = if clear_background {
            wgpu::LoadOp::Clear(to_wgpu_color(*DEFAULT_VIEWPORT_BG_COLOR))
        } else {
            wgpu::LoadOp::Load
        };

        let color_attachment = wgpu::RenderPassColorAttachment {
            view: color_attachment_view,
            resolve_target,
            depth_slice: None,
            ops: wgpu::Operations {
                load: load_op,
                store: ops_store,
            },
        };

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Splash Render Pass"),
            color_attachments: &[Some(color_attachment)],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
        });

        let first_shadow_idx = batches.iter().position(|b| b.has_shadow);
        if let Some(shadow_idx) = first_shadow_idx {
            execute_draw_batches(
                &mut render_pass,
                wgpu_context,
                &batches[..shadow_idx],
                &wgpu_context.bind_group.default_backdrop_bind_group,
            );
            if has_shadows {
                composite_shadow(&mut render_pass, wgpu_context);
            }
            execute_draw_batches(
                &mut render_pass,
                wgpu_context,
                &batches[shadow_idx..],
                &wgpu_context.bind_group.default_backdrop_bind_group,
            );
        } else {
            if has_shadows {
                composite_shadow(&mut render_pass, wgpu_context);
            }
            execute_draw_batches(
                &mut render_pass,
                wgpu_context,
                batches,
                &wgpu_context.bind_group.default_backdrop_bind_group,
            );
        }
    }
}
