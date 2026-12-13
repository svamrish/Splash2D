use std::{cell::RefCell, iter::once, rc::Rc};

use crate::{
    geometry::GpuShapeTrait,
    shape,
    uniforms::{MaterialUniform, SceneUniforms},
    wgpu_context::{WgpuContext, WgpuShapeDescriptor},
    wgpu_render_pass::create_render_pass,
};
use splash2d_core::engine::{
    geometry::{
        entity_store::{EntityRegistry, ShapeId},
        shape_primitive::ShapePrimitive,
        shape_trait::TransformTrait,
    },
    render::render_trait::{RenderableTrait, TransformStrategy},
};

impl RenderableTrait for WgpuContext {
    fn reserve(&mut self, count: usize) {
        self.reserve_shapes(count);
    }

    fn register(&mut self, shape_id: ShapeId, shape: Rc<RefCell<ShapePrimitive>>) {
        if shape_id >= self.shapes.len() {
            self.shapes.resize(shape_id + 1, None);
        }
        self.transform_manager.ensure_capacity(shape_id);

        self.shapes[shape_id] = Some(shape.clone());

        let shape_ref = shape.borrow();

        let mut vertices_data = shape_ref.get_vertices(self);
        let shape_vertices = std::mem::take(&mut vertices_data[0]);
        let stroke_vertices = std::mem::take(&mut vertices_data[1]);

        let (texture, texture_bind_group) = shape_ref.get_texture(self);
        let texture_id = shape_ref.get_texture_id();
        let has_texture_bool = texture.is_some();

        let mut shape_uniform =
            shape::register_shape_uniform(shape_id, self, texture_bind_group, texture, texture_id);

        if let Some(old_uniform) = self.shape_uniforms.get_mut(shape_id).and_then(Option::take) {
            self.geometry_manager
                .release_ranges(&old_uniform.shape_range, &old_uniform.stroke_range);
        }

        let (shape_range, stroke_range) =
            self.geometry_manager
                .append_shape_geometry(shape_id, shape_vertices, stroke_vertices);
        shape_uniform.shape_range = shape_range;
        shape_uniform.stroke_range = stroke_range;

        self.batches_dirty = true;

        let is_text = shape_ref.is_text_shape();
        let uv_offset = shape_ref.get_uv_offset();
        let is_group = matches!(*shape_ref, ShapePrimitive::Group(_));
        let has_texture = if has_texture_bool {
            if is_text {
                1.0
            } else {
                2.0
            }
        } else {
            0.0
        };

        let screen_w = self.config.width as f32;
        let screen_h = self.config.height as f32;
        let (corner_radius, aspect_ratio, size_px) = match &*shape_ref {
            ShapePrimitive::Rectangle(r) => {
                let w_px = r.width.value * screen_w;
                let h_px = r.height.value * screen_h;
                let r_px = r.radius.value * (screen_w.min(screen_h) * 0.5);
                let cr = if h_px > 0.0 { r_px / h_px } else { 0.0 };
                let aspect = if h_px > 0.0 { w_px / h_px } else { 1.0 };
                (cr, aspect, [w_px, h_px])
            }
            ShapePrimitive::Ellipse(e) => {
                let w_px = e.radius.x.value * screen_w * 2.0;
                let h_px = e.radius.y.value * screen_h * 2.0;
                let aspect = if h_px > 0.0 { w_px / h_px } else { 1.0 };
                (0.5, aspect, [w_px, h_px])
            }
            _ => (0.0, 1.0, [100.0, 100.0]),
        };

        if shape_id >= self.shape_meta.len() {
            self.shape_meta
                .resize(shape_id + 1, WgpuShapeDescriptor::default());
        }
        self.shape_meta[shape_id] = WgpuShapeDescriptor {
            is_text,
            is_group,
            has_texture,
            has_fill_gradient: false,
            uv_offset,
            has_uniform: true,
            corner_radius,
            aspect_ratio,
            size_px,
            material: self
                .shape_meta
                .get(shape_id)
                .map(|m| m.material)
                .unwrap_or_default(),
            has_elements: self
                .shape_meta
                .get(shape_id)
                .map(|m| m.has_elements)
                .unwrap_or(false),
            layer: self.shape_meta.get(shape_id).map(|m| m.layer).unwrap_or(0),
        };

        if is_group && !self.group_ids.contains(&shape_id) {
            self.group_ids.push(shape_id);
        }

        let has_mat = self.shape_meta[shape_id].material.is_active();
        let has_elem = self.shape_meta[shape_id].has_elements;
        shape_uniform.has_material = has_mat;
        shape_uniform.has_elements = has_elem;

        if shape_id >= self.shape_uniforms.len() {
            self.shape_uniforms.resize_with(shape_id + 1, || None);
        }
        self.shape_uniforms[shape_id] = Some(shape_uniform);

        self.transform_manager.ensure_capacity(shape_id);
        let mut mat = self.transform_manager.materials()[shape_id];
        mat.geometry = [size_px[0], size_px[1], corner_radius, aspect_ratio];
        self.transform_manager.set_material(shape_id, mat);
    }

    fn get_shape(&self, shape_id: ShapeId) -> Option<Rc<RefCell<ShapePrimitive>>> {
        self.shapes.get(shape_id).and_then(|s| s.clone())
    }

    fn unregister(&mut self, shape_id: ShapeId) {
        if shape_id < self.shapes.len() {
            self.shapes[shape_id] = None;
        }
        if shape_id < self.shape_meta.len() {
            self.shape_meta[shape_id] = WgpuShapeDescriptor::default();
        }
        if let Some(old_uniform) = self.shape_uniforms.get_mut(shape_id).and_then(Option::take) {
            self.geometry_manager
                .release_ranges(&old_uniform.shape_range, &old_uniform.stroke_range);
        }
        self.group_ids.retain(|&id| id != shape_id);
        self.batches_dirty = true;
    }

    fn update(&mut self, shape_id: ShapeId, registry: &EntityRegistry) {
        self.update_batch(&[shape_id], registry);
    }

    fn invalidate_shape_geometry(&mut self, shape_id: ShapeId) {
        self.update_vertices_for_shape(shape_id);
        self.batches_dirty = true;
    }

    fn update_batch(&mut self, shape_ids: &[ShapeId], registry: &EntityRegistry) {
        if shape_ids.is_empty() {
            return;
        }

        let max_id = shape_ids.iter().copied().max().unwrap_or(0);
        self.transform_manager.ensure_capacity(max_id);

        let has_interpolating_variants = !registry.variants.is_empty();

        for &shape_id in shape_ids {
            if shape_id >= self.shape_meta.len() {
                continue;
            }

            let meta = self.shape_meta[shape_id];

            if meta.has_texture > 0.0 && !meta.has_fill_gradient {
                if let Some(Some(shape_rc)) = self.shapes.get(shape_id) {
                    let shape_ref = shape_rc.borrow();
                    self.shape_meta[shape_id].uv_offset = shape_ref.get_uv_offset();
                }
            }

            if !meta.has_uniform {
                continue;
            }

            if (has_interpolating_variants && registry.is_interpolating(shape_id)) || meta.is_group
            {
                self.update_vertices_for_shape(shape_id);
            }

            self.transform_manager.update_shape_transform(
                shape_id,
                registry,
                &meta,
                &mut self.has_shadows,
                &mut self.max_shadow_spread,
            );

            if let Some(Some(ref mut shape_uniform)) = self.shape_uniforms.get_mut(shape_id) {
                let has_mat = meta.material.is_active();
                let has_elem = meta.has_elements;
                if shape_uniform.has_material != has_mat || shape_uniform.has_elements != has_elem {
                    shape_uniform.has_material = has_mat;
                    shape_uniform.has_elements = has_elem;
                    self.batches_dirty = true;
                }
            }
        }
    }

    fn begin_frame(&mut self) {
        let output: wgpu::SurfaceTexture = match self.surface.get_current_texture() {
            Ok(texture) => texture,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_e) => {
                return;
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        if self.compact_and_flush_geometry() {
            self.batches_dirty = true;
        }

        let _ = self.transform_manager.flush(
            &self.device,
            &self.queue,
            &self.bind_group.transform_bind_group_layout,
        );

        if self.batches_dirty || self.cached_batches.is_empty() {
            self.batches_dirty = true;
            self.cached_batches.clear();
        }

        let encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        self.current_frame = Some(crate::wgpu_context::WgpuFrame {
            output,
            view,
            encoder,
        });
    }

    fn render_shapes(&mut self, shape_ids: &[ShapeId], _entities: &EntityRegistry) {
        if self.current_frame.is_none() {
            return;
        }
        if self.batches_dirty {
            let mut batches = self.build_batches_for_shapes(shape_ids);
            self.cached_batches.append(&mut batches);
        }
    }

    fn end_frame(&mut self) {
        self.batches_dirty = false;
        if let Some(mut frame) = self.current_frame.take() {
            create_render_pass(
                self,
                &mut frame.encoder,
                &frame.view,
                &self.cached_batches,
                true,
            );
            self.queue.submit(once(frame.encoder.finish()));
            frame.output.present();
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
    }

    fn invalidate_batches(&mut self) {
        self.batches_dirty = true;
    }

    fn remove(&mut self, shape_id: ShapeId, _entities: &EntityRegistry) {
        if shape_id < self.shapes.len() {
            self.shapes[shape_id] = None;
        }
        if shape_id < self.shape_meta.len() {
            self.shape_meta[shape_id] = crate::wgpu_context::WgpuShapeDescriptor::default();
        }
        if let Some(old_uniform) = self.shape_uniforms.get_mut(shape_id).and_then(Option::take) {
            self.geometry_manager
                .release_ranges(&old_uniform.shape_range, &old_uniform.stroke_range);
            self.batches_dirty = true;
        }
    }

    fn clear(&mut self) {
        self.shapes.clear();
        self.shapes.shrink_to_fit();
        self.shape_meta.clear();
        self.shape_meta.shrink_to_fit();
        self.shape_uniforms.clear();
        self.shape_uniforms.shrink_to_fit();
        self.group_ids.clear();
        self.current_frame = None;
        self.cached_batches.clear();
        self.texture_cache.clear();
        self.geometry_manager.clear();
        self.transform_manager.clear();
        self.batches_dirty = true;
        self.has_shadows = false;
        self.max_shadow_spread = 0.0;
    }

    fn move_shape_after(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {
        self.batches_dirty = true;
    }

    fn move_shape_before(&mut self, _shape_id: ShapeId, _target_id: ShapeId) {
        self.batches_dirty = true;
    }

    fn set_material(
        &mut self,
        shape_id: ShapeId,
        material: splash2d_core::engine::material::PrincipledBsdf,
    ) {
        if shape_id >= self.shape_meta.len() {
            self.shape_meta
                .resize(shape_id + 1, WgpuShapeDescriptor::default());
        }
        self.shape_meta[shape_id].material = material;
        let has_mat = material.is_active();
        let has_elem = self.shape_meta[shape_id].has_elements;
        if let Some(Some(ref mut shape_uniform)) = self.shape_uniforms.get_mut(shape_id) {
            if shape_uniform.has_material != has_mat || shape_uniform.has_elements != has_elem {
                shape_uniform.has_material = has_mat;
                shape_uniform.has_elements = has_elem;
                self.batches_dirty = true;
            }
        }
        let (cr, ar, sz) = self
            .shape_meta
            .get(shape_id)
            .map(|m| (m.corner_radius, m.aspect_ratio, m.size_px))
            .unwrap_or((0.0, 1.0, [100.0, 100.0]));
        let mat_uniform = MaterialUniform::from_material(&material, sz, cr, ar);
        self.transform_manager.set_material(shape_id, mat_uniform);
    }

    fn set_fill_gradient(
        &mut self,
        shape_id: ShapeId,
        gradient: Option<splash2d_core::gfx::gradient::ColorGradient>,
    ) {
        if shape_id >= self.shape_meta.len() {
            self.shape_meta
                .resize(shape_id + 1, WgpuShapeDescriptor::default());
        }
        let Some(grad) = gradient else {
            if self.shape_meta[shape_id].has_fill_gradient {
                self.shape_meta[shape_id].has_fill_gradient = false;
                self.shape_meta[shape_id].has_texture = 0.0;
                self.shape_meta[shape_id].uv_offset = [0.0, 0.0];
                if let Some(Some(ref mut shape_uniform)) = self.shape_uniforms.get_mut(shape_id) {
                    shape_uniform.texture = None;
                    shape_uniform.texture_bind_group = None;
                    shape_uniform.texture_id = None;
                }
                self.batches_dirty = true;
            }
            return;
        };

        let hash = hash_color_gradient(&grad);
        let (texture, bind_group) = if let Some((tex, bg)) = self.texture_cache.get(&hash) {
            (tex.clone(), bg.clone())
        } else {
            use wgpu::util::DeviceExt;
            const TEX_SIZE: u32 = 64;
            let mut rgba = Vec::with_capacity((TEX_SIZE * TEX_SIZE * 4) as usize);
            let denom = (TEX_SIZE - 1) as f32;
            for row in 0..TEX_SIZE {
                // Rectangle vertices encode local_uv.y = 0.5 - pos.y / h, so with
                // uv_offset = [0.5, 0.5], uv.y = 1.0 at top and 0.0 at bottom.
                let y_norm = 1.0 - (row as f32 / denom);
                for col in 0..TEX_SIZE {
                    let x_norm = col as f32 / denom;
                    let c = grad.sample_at(x_norm, y_norm);
                    rgba.extend_from_slice(&[c.r, c.g, c.b, c.a]);
                }
            }
            let texture = self.device.create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: Some("Fill Gradient Texture"),
                    size: wgpu::Extent3d {
                        width: TEX_SIZE,
                        height: TEX_SIZE,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rgba,
            );
            let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                layout: &self.bind_group.texture_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.bind_group.white_sampler),
                    },
                ],
                label: Some("Fill Gradient Bind Group"),
            });
            self.texture_cache
                .insert(hash, (texture.clone(), bind_group.clone()));
            (texture, bind_group)
        };

        self.shape_meta[shape_id].has_fill_gradient = true;
        self.shape_meta[shape_id].has_texture = 2.0;
        self.shape_meta[shape_id].uv_offset = [0.5, 0.5];
        if let Some(Some(ref mut shape_uniform)) = self.shape_uniforms.get_mut(shape_id) {
            shape_uniform.texture = Some(texture);
            shape_uniform.texture_bind_group = Some(bind_group);
            shape_uniform.texture_id = Some(hash);
        }
        self.batches_dirty = true;
    }

    fn set_layer(&mut self, shape_id: ShapeId, layer: u16) {
        if shape_id >= self.shape_meta.len() {
            self.shape_meta
                .resize(shape_id + 1, WgpuShapeDescriptor::default());
        }
        if self.shape_meta[shape_id].layer != layer {
            self.shape_meta[shape_id].layer = layer;
            self.batches_dirty = true;
        }
    }

    fn set_has_elements(&mut self, shape_id: ShapeId, has_elements: bool) {
        if shape_id >= self.shape_meta.len() {
            self.shape_meta
                .resize(shape_id + 1, WgpuShapeDescriptor::default());
        }
        self.shape_meta[shape_id].has_elements = has_elements;
        if let Some(Some(ref mut shape_uniform)) = self.shape_uniforms.get_mut(shape_id) {
            if shape_uniform.has_elements != has_elements {
                shape_uniform.has_elements = has_elements;
                self.batches_dirty = true;
            }
        }
    }

    fn set_effects(&mut self, shape_id: ShapeId, ripple: bool, viscosity: Option<f32>) {
        self.set_has_elements(shape_id, ripple);
        self.transform_manager
            .set_effects(shape_id, ripple, viscosity);
    }

    fn set_background_color(&mut self, color: [f32; 4]) {
        self.background_color = color;
        self.batches_dirty = true;
    }

    fn get_background_color(&self) -> [f32; 4] {
        self.background_color
    }

    fn trigger_element_wave(&mut self, shape_id: ShapeId, origin: [f32; 2]) {
        self.set_has_elements(shape_id, true);
        self.transform_manager.set_effects(shape_id, true, None);
        let start_time = self.last_time_ms as f32;
        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(
            &format!(
                "[GPU trigger_element_wave] shape_id={}, start_time={}, origin={:?}",
                shape_id, start_time, origin
            )
            .into(),
        );
        self.transform_manager
            .trigger_wave(shape_id, start_time, origin);
        self.active_waves_until = self.last_time_ms.saturating_add(1650);
    }

    fn set_viscosity(&mut self, shape_id: ShapeId, viscosity: f32) {
        self.transform_manager.set_viscosity(shape_id, viscosity);
    }

    fn get_material(
        &self,
        shape_id: ShapeId,
    ) -> Option<splash2d_core::engine::material::PrincipledBsdf> {
        self.shape_meta.get(shape_id).map(|m| m.material)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn transform_strategy(&self) -> TransformStrategy {
        self.transform_manager.strategy()
    }

    fn set_transform_strategy(&mut self, strategy: TransformStrategy) {
        self.transform_manager.set_strategy(strategy);
    }

    fn set_vsync(&mut self, enabled: bool) {
        WgpuContext::set_vsync(self, enabled);
    }

    fn is_vsync(&self) -> bool {
        WgpuContext::is_vsync(self)
    }

    fn set_adaptive_tessellation(&mut self, enabled: bool) {
        WgpuContext::set_adaptive_tessellation(self, enabled);
    }

    fn is_adaptive_tessellation(&self) -> bool {
        WgpuContext::is_adaptive_tessellation(self)
    }

    fn resize(&mut self, width: u32, height: u32) {
        WgpuContext::resize(self, width, height);
    }

    fn step_shapes(&mut self, time_ms: u64) -> bool {
        if self.active_waves_until > 0 && self.last_time_ms == 0 {
            self.active_waves_until = time_ms.saturating_add(1650);
        }
        self.last_time_ms = time_ms;
        self.transform_manager.latch_pending_waves(time_ms as f32);

        let scene_data = SceneUniforms {
            current_time: time_ms as f32,
            screen_width: self.config.width as f32,
            screen_height: self.config.height as f32,
            _pad: 0.0,
            background_color: self.background_color,
        };
        self.queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::cast_slice(&[scene_data]));

        let mut has_changes = time_ms < self.active_waves_until;
        let mut changed_groups = Vec::new();
        if !self.group_ids.is_empty() {
            for &shape_id in &self.group_ids {
                if let Some(Some(shape)) = self.shapes.get(shape_id) {
                    if shape.borrow_mut().tranform(time_ms) {
                        changed_groups.push(shape_id);
                        has_changes = true;
                    }
                }
            }
        }
        for shape_id in changed_groups {
            self.update_vertices_for_shape(shape_id);
        }

        let vertex_changes = self.compact_and_flush_geometry();
        if vertex_changes {
            self.batches_dirty = true;
            has_changes = true;
        }

        let transform_changes = self.transform_manager.flush(
            &self.device,
            &self.queue,
            &self.bind_group.transform_bind_group_layout,
        );
        if transform_changes {
            has_changes = true;
        }

        has_changes
    }
}

impl WgpuContext {
    pub(crate) fn compact_and_flush_geometry(&mut self) -> bool {
        let mut compacted = false;
        if self.geometry_manager.needs_compaction() {
            let shape_uniforms = &mut self.shape_uniforms;
            self.geometry_manager.compact(|dst, src| {
                for uniform in shape_uniforms.iter_mut().flatten() {
                    let new_shape_start = dst.len() as u32;
                    let sr_start = uniform.shape_range.start as usize;
                    let sr_end = uniform.shape_range.end as usize;
                    if sr_end > sr_start && sr_end <= src.len() {
                        dst.extend_from_slice(&src[sr_start..sr_end]);
                    }
                    let new_shape_end = dst.len() as u32;
                    uniform.shape_range = new_shape_start..new_shape_end;

                    let new_stroke_start = dst.len() as u32;
                    let st_start = uniform.stroke_range.start as usize;
                    let st_end = uniform.stroke_range.end as usize;
                    if st_end > st_start && st_end <= src.len() {
                        dst.extend_from_slice(&src[st_start..st_end]);
                    }
                    let new_stroke_end = dst.len() as u32;
                    uniform.stroke_range = new_stroke_start..new_stroke_end;
                }
            });
            compacted = true;
        }

        let flushed = if self.geometry_manager.is_dirty()
            || (self.geometry_manager.buffer().size() == 0
                && !self.geometry_manager.vertices().is_empty())
        {
            self.geometry_manager.flush(&self.device, &self.queue)
        } else {
            false
        };

        compacted || flushed
    }

    pub(crate) fn update_vertices_for_shape(&mut self, shape_id: ShapeId) {
        if let Some(shape_primitive_rc) = self.shapes.get(shape_id).and_then(|s| s.clone()) {
            let shape_ref = shape_primitive_rc.borrow();
            let [vertices, stroke_vertices] = shape_ref.get_vertices(self);

            if let Some(Some(shape_uniform)) = self.shape_uniforms.get(shape_id) {
                self.geometry_manager.update_shape_geometry(
                    shape_id,
                    &shape_uniform.shape_range,
                    &shape_uniform.stroke_range,
                    vertices,
                    stroke_vertices,
                );
            }
        }
    }
}

fn hash_color_gradient(grad: &splash2d_core::gfx::gradient::ColorGradient) -> u64 {
    use splash2d_core::gfx::gradient::ColorGradient;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    0x6772_6164_6965_6e74u64.hash(&mut hasher);
    match grad {
        ColorGradient::Linear(g) => {
            0u8.hash(&mut hasher);
            g.start[0].to_bits().hash(&mut hasher);
            g.start[1].to_bits().hash(&mut hasher);
            g.end[0].to_bits().hash(&mut hasher);
            g.end[1].to_bits().hash(&mut hasher);
            g.spread.hash(&mut hasher);
            g.interpolation.hash(&mut hasher);
            for s in &g.stops {
                s.offset.to_bits().hash(&mut hasher);
                [s.color.r, s.color.g, s.color.b, s.color.a].hash(&mut hasher);
            }
        }
        ColorGradient::Radial(g) => {
            1u8.hash(&mut hasher);
            g.center[0].to_bits().hash(&mut hasher);
            g.center[1].to_bits().hash(&mut hasher);
            g.radius.to_bits().hash(&mut hasher);
            if let Some(fp) = g.focal_point {
                fp[0].to_bits().hash(&mut hasher);
                fp[1].to_bits().hash(&mut hasher);
            }
            g.spread.hash(&mut hasher);
            g.interpolation.hash(&mut hasher);
            for s in &g.stops {
                s.offset.to_bits().hash(&mut hasher);
                [s.color.r, s.color.g, s.color.b, s.color.a].hash(&mut hasher);
            }
        }
        ColorGradient::Angular(g) => {
            2u8.hash(&mut hasher);
            g.center[0].to_bits().hash(&mut hasher);
            g.center[1].to_bits().hash(&mut hasher);
            g.start_angle.to_bits().hash(&mut hasher);
            g.end_angle.to_bits().hash(&mut hasher);
            g.spread.hash(&mut hasher);
            g.interpolation.hash(&mut hasher);
            for s in &g.stops {
                s.offset.to_bits().hash(&mut hasher);
                [s.color.r, s.color.g, s.color.b, s.color.a].hash(&mut hasher);
            }
        }
        ColorGradient::Lattice(g) => {
            3u8.hash(&mut hasher);
            g.cols.hash(&mut hasher);
            g.rows.hash(&mut hasher);
            g.spread.hash(&mut hasher);
            g.interpolation.hash(&mut hasher);
            g.lattice_interpolation.hash(&mut hasher);
            for &x in &g.x_stops {
                x.to_bits().hash(&mut hasher);
            }
            for &y in &g.y_stops {
                y.to_bits().hash(&mut hasher);
            }
            for s in &g.stops {
                s.u.to_bits().hash(&mut hasher);
                s.v.to_bits().hash(&mut hasher);
                [s.color.r, s.color.g, s.color.b, s.color.a].hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}
