use std::{cell::RefCell, rc::Rc};

use splash2d_core::{
    engine::{
        geometry::{
            entity_store::ShapeId, shape_primitive::ShapePrimitive, shape_trait::TransformTrait,
            EntityRegistry,
        },
        material::PrincipledBsdf,
        render::render_trait::RenderableTrait,
    },
    math::coords::Extent,
};

use crate::engine::canvas::{
    command_context::Canvas2DCommandBuilder,
    context::Canvas2DContext,
    geometry::{
        compute_shape_world_aabb, emit_shape_styles, is_shape_visible_in_viewport,
        CanvasShapeRenderContext, CanvasShapeTrait,
    },
    layer_cache::should_cache_static_layer,
    paint::CanvasPaint,
};

fn collect_image_hashes(shape: &ShapePrimitive, out: &mut Vec<u64>) {
    match shape {
        ShapePrimitive::Image(img) => out.push(img.get_hash()),
        ShapePrimitive::Sprite(sprite) => out.push(sprite.base.get_hash()),
        ShapePrimitive::Group(group) => {
            for child in group.shapes.iter().flatten() {
                collect_image_hashes(&child.borrow(), out);
            }
        }
        _ => {}
    }
}

impl Canvas2DContext {
    fn release_shape_resources(&mut self, shape_id: ShapeId) {
        if let Some(Some(shape_rc)) = self.shapes.get(shape_id) {
            let mut hashes = Vec::new();
            collect_image_hashes(&shape_rc.borrow(), &mut hashes);
            if !hashes.is_empty() {
                #[cfg(target_arch = "wasm32")]
                let mut cmds = self.commands.borrow_mut();
                for hash in hashes {
                    if let Some(count) = self.image_ref_counts.get_mut(&hash) {
                        *count = count.saturating_sub(1);
                        if *count == 0 {
                            self.image_ref_counts.remove(&hash);
                            #[cfg(target_arch = "wasm32")]
                            cmds.offscreen_canvas.remove(&hash);
                        }
                    }
                }
            }
        }
        self.group_ids.retain(|&id| id != shape_id);
        if shape_id < self.shapes.len() {
            self.shapes[shape_id] = None;
        }
        if shape_id < self.materials.len() {
            self.materials[shape_id] = None;
        }
        if shape_id < self.paints.len() {
            self.paints[shape_id] = None;
        }
        self.static_layers.invalidate_shape(shape_id);
    }
}

fn record_shapes(
    commands: &mut Canvas2DCommandBuilder,
    shapes: &[Option<Rc<RefCell<ShapePrimitive>>>],
    materials: &[Option<PrincipledBsdf>],
    paints: &[Option<CanvasPaint>],
    extent: &Extent,
    shape_ids: &[ShapeId],
    registry: &EntityRegistry,
) {
    for &shape_id in shape_ids.iter() {
        let Some(shape_transform) = registry.get_transform(shape_id) else {
            continue;
        };
        if shape_transform.opacity <= 0.001 {
            continue;
        }
        let Some(Some(shape_primitive_rc)) = shapes.get(shape_id) else {
            continue;
        };

        let origin = registry
            .get_origin(shape_id)
            .unwrap_or(shape_transform.origin);
        let shape_ref = shape_primitive_rc.borrow();

        let material_opt = materials.get(shape_id).copied().flatten();
        let is_material_rect = matches!(&*shape_ref, ShapePrimitive::Rectangle(_))
            && material_opt.is_some();

        if let Some(aabb) = compute_shape_world_aabb(&shape_ref, &shape_transform, &origin, extent)
        {
            let margin = if is_material_rect { 28.0 } else { 2.0 };
            if !is_shape_visible_in_viewport(aabb, extent, margin) {
                continue;
            }
        }

        emit_shape_styles(
            commands,
            &shape_transform,
            extent,
            &shape_ref,
            material_opt.is_some(),
        );
        let paint_opt = paints.get(shape_id).and_then(|p| p.as_ref());
        let render_ctx = CanvasShapeRenderContext::new(extent)
            .with_material(material_opt)
            .with_paint(paint_opt);
        shape_ref.update_shape_commands(commands, &shape_transform, &origin, &render_ctx);
        commands.reset_transform_if_dirty();
    }
}

impl RenderableTrait for Canvas2DContext {
    fn reserve(&mut self, count: usize) {
        if count > self.shapes.capacity() {
            self.shapes.reserve(count - self.shapes.len());
        }
        if count > self.materials.capacity() {
            self.materials.reserve(count - self.materials.len());
        }
        if count > self.paints.capacity() {
            self.paints.reserve(count - self.paints.len());
        }
        self.commands.borrow_mut().reserve(count);
    }

    fn get_shape(
        &self,
        shape_id: ShapeId,
    ) -> Option<std::rc::Rc<std::cell::RefCell<ShapePrimitive>>> {
        self.shapes.get(shape_id).and_then(|s| s.clone())
    }
    fn update(&mut self, shape_id: ShapeId, _registry: &EntityRegistry) {
        self.static_layers.invalidate_shape(shape_id);
    }

    fn update_batch(&mut self, shape_ids: &[ShapeId], _registry: &EntityRegistry) {
        for &shape_id in shape_ids {
            self.static_layers.invalidate_shape(shape_id);
        }
    }

    fn remove(&mut self, shape_id: ShapeId, _entities: &EntityRegistry) {
        self.release_shape_resources(shape_id);
    }

    fn clear(&mut self) {
        self.shapes.clear();
        self.group_ids.clear();
        self.materials.clear();
        self.paints.clear();
        self.image_ref_counts.clear();
        self.static_layers.clear();
        self.commands.borrow_mut().clear_caches();
    }

    fn invalidate_batches(&mut self) {
        self.static_layers.invalidate_all();
    }

    fn invalidate_shape_geometry(&mut self, shape_id: ShapeId) {
        self.static_layers.invalidate_shape(shape_id);
    }

    fn move_shape_after(&mut self, shape_id: ShapeId, target_id: ShapeId) {
        self.static_layers.invalidate_shape(shape_id);
        self.static_layers.invalidate_shape(target_id);
    }

    fn move_shape_before(&mut self, shape_id: ShapeId, target_id: ShapeId) {
        self.static_layers.invalidate_shape(shape_id);
        self.static_layers.invalidate_shape(target_id);
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            let next_w = width as f32;
            let next_h = height as f32;
            if (self.extent.width - next_w).abs() > 0.5 || (self.extent.height - next_h).abs() > 0.5
            {
                self.extent = Extent::new(next_w, next_h);
                self.static_layers.invalidate_all();
            }
        }
    }

    fn set_scale_factor(&mut self, scale_factor: f32) {
        let next_dpr = scale_factor.max(0.1);
        if (self.dpr - next_dpr).abs() > 1e-4 {
            self.dpr = next_dpr;
            self.static_layers.invalidate_all();
        }
    }

    fn begin_frame(&mut self) {
        let mut commands = self.commands.borrow_mut();
        commands.clear();
        commands.reset_transform();

        // Clear & Background Draw
        commands.set_fill_style(self.background_color);
        commands.fill_rect(0.0, 0.0, self.extent.width, self.extent.height);
    }

    fn render_shapes(&mut self, shape_ids: &[ShapeId], registry: &EntityRegistry) {
        let mut commands = self.commands.borrow_mut();
        record_shapes(
            &mut commands,
            &self.shapes,
            &self.materials,
            &self.paints,
            &self.extent,
            shape_ids,
            registry,
        );
    }

    fn render_static_layer(
        &mut self,
        target_id: u64,
        shape_ids: &[ShapeId],
        is_dirty: bool,
        entities: &EntityRegistry,
    ) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            if !should_cache_static_layer(shape_ids.len(), &self.extent, self.dpr) {
                return false;
            }
            let phys_w = (self.extent.width * self.dpr).round().max(1.0) as u32;
            let phys_h = (self.extent.height * self.dpr).round().max(1.0) as u32;

            if self
                .static_layers
                .needs_rebuild(target_id, is_dirty, shape_ids, phys_w, phys_h, self.dpr)
            {
                let Some(off_ctx) = self
                    .static_layers
                    .prepare_rebuild_ctx(target_id, shape_ids, phys_w, phys_h, self.dpr)
                else {
                    return false;
                };
                {
                    let mut cmds = self.commands.borrow_mut();
                    cmds.begin_sub_recording();
                    record_shapes(
                        &mut cmds,
                        &self.shapes,
                        &self.materials,
                        &self.paints,
                        &self.extent,
                        shape_ids,
                        entities,
                    );
                    cmds.finish_sub_recording_and_execute(&off_ctx, self.dpr);
                }
                self.static_layers.mark_clean(target_id);
            }

            if let Some((off_canvas, cw, ch)) = self.static_layers.get_canvas(target_id) {
                let mut cmds = self.commands.borrow_mut();
                cmds.reset_transform_if_dirty();
                cmds.clear_shadow_if_active();
                let prev_alpha = cmds.state.current().global_alpha_bits;
                cmds.set_global_alpha(1.0);
                cmds.draw_image(
                    off_canvas.into(),
                    splash2d_core::math::coords::Vector::new(0.0, 0.0),
                    Extent::new(cw as f32, ch as f32),
                    splash2d_core::math::coords::Vector::new(0.0, 0.0),
                    self.extent,
                );
                if let Some(bits) = prev_alpha {
                    cmds.set_global_alpha(f32::from_bits(bits));
                }
                return true;
            }
            false
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (
                target_id,
                shape_ids,
                is_dirty,
                entities,
                should_cache_static_layer,
            );
            false
        }
    }

    fn set_material(
        &mut self,
        shape_id: ShapeId,
        material: splash2d_core::engine::material::PrincipledBsdf,
    ) {
        if shape_id >= self.materials.len() {
            self.materials.resize(shape_id + 1, None);
        }
        self.materials[shape_id] = Some(material);
        self.static_layers.invalidate_shape(shape_id);
    }

    fn get_material(
        &self,
        shape_id: ShapeId,
    ) -> Option<splash2d_core::engine::material::PrincipledBsdf> {
        self.materials.get(shape_id).copied().flatten()
    }

    fn set_fill_gradient(
        &mut self,
        shape_id: ShapeId,
        gradient: Option<splash2d_core::gfx::gradient::ColorGradient>,
    ) {
        if shape_id >= self.paints.len() {
            self.paints.resize(shape_id + 1, None);
        }
        self.paints[shape_id] = gradient.and_then(|g| match g {
            splash2d_core::gfx::gradient::ColorGradient::Linear(lg) => {
                Some(CanvasPaint::LinearGradient(lg))
            }
            splash2d_core::gfx::gradient::ColorGradient::Radial(rg) => {
                Some(CanvasPaint::RadialGradient(rg))
            }
            splash2d_core::gfx::gradient::ColorGradient::Lattice(lat) => {
                // Canvas 2D fallback: project lattice diagonal into a smooth multi-stop linear gradient
                let mut lg = splash2d_core::gfx::gradient::LinearGradient::new([0.0, 0.0], [1.0, 1.0]);
                for i in 0..=4 {
                    let t = i as f32 / 4.0;
                    lg = lg.add_stop(t, lat.sample_at(t, t));
                }
                Some(CanvasPaint::LinearGradient(lg))
            }
            splash2d_core::gfx::gradient::ColorGradient::Angular(_) => None,
        });
        self.static_layers.invalidate_shape(shape_id);
    }

    fn get_fill_gradient(
        &self,
        shape_id: ShapeId,
    ) -> Option<splash2d_core::gfx::gradient::ColorGradient> {
        match self.paints.get(shape_id)?.as_ref()? {
            CanvasPaint::LinearGradient(lg) => {
                Some(splash2d_core::gfx::gradient::ColorGradient::Linear(lg.clone()))
            }
            CanvasPaint::RadialGradient(rg) => {
                Some(splash2d_core::gfx::gradient::ColorGradient::Radial(rg.clone()))
            }
            CanvasPaint::Solid(_) => None,
        }
    }

    fn set_background_color(&mut self, color: [f32; 4]) {
        self.background_color = color;
    }

    fn get_background_color(&self) -> [f32; 4] {
        self.background_color
    }

    fn end_frame(&mut self) {
        // Execute commands
        #[cfg(target_arch = "wasm32")]
        self.commands.borrow().execute(&self.canvas, self.dpr);
    }

    fn step_shapes(&mut self, time_ms: u64) -> bool {
        let mut has_changes = false;
        if !self.group_ids.is_empty() {
            for &shape_id in &self.group_ids {
                if let Some(Some(shape)) = self.shapes.get(shape_id) {
                    if shape.borrow_mut().tranform(time_ms) {
                        self.static_layers.invalidate_shape(shape_id);
                        has_changes = true;
                    }
                }
            }
        }
        has_changes
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn register(&mut self, shape_id: ShapeId, shape: Rc<RefCell<ShapePrimitive>>) {
        if let Some(Some(_)) = self.shapes.get(shape_id) {
            self.release_shape_resources(shape_id);
        }
        if matches!(*shape.borrow(), ShapePrimitive::Group(_))
            && !self.group_ids.contains(&shape_id)
        {
            self.group_ids.push(shape_id);
        }
        let mut hashes = Vec::new();
        collect_image_hashes(&shape.borrow(), &mut hashes);
        for hash in hashes {
            *self.image_ref_counts.entry(hash).or_insert(0) += 1;
        }
        if shape_id >= self.shapes.len() {
            self.shapes.resize(shape_id + 1, None);
        }
        self.shapes[shape_id] = Some(shape);
        self.static_layers.invalidate_shape(shape_id);
    }

    fn unregister(&mut self, shape_id: ShapeId) {
        self.release_shape_resources(shape_id);
    }
}
