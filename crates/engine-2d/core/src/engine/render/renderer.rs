use std::cell::RefCell;
use std::rc::Rc;

use splash_common::{FpsProfiler, RendererTrait};

use crate::engine::render::render_graph::{LayerType, RenderGraph};
use crate::engine::scene::Scene;
use crate::{
    engine::{
        events::{event_manager::EventManager, pub_sub::EventHandler, Event, EventType},
        geometry::entity_store::ShapeId,
        render::render_trait::{RenderableTrait, TransformStrategy},
    },
    math::coords::NormVector,
    sys::viewport::Viewport,
};

/// Scheduling policy for the host's `requestAnimationFrame` render loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderLoopMode {
    /// Reschedules `requestAnimationFrame` on every display refresh (default).
    #[default]
    Continuous,
    /// Only schedules `requestAnimationFrame` when the scene changes, an animation
    /// is actively running, or a frame callback is registered.
    OnDemand,
}

pub struct Renderer {
    pub viewport: Viewport,
    pub render_context: Box<dyn RenderableTrait>,
    pub scene: Scene,
    pub profiler: FpsProfiler,
    pub event_manager: EventManager,
    pub render_graph: RenderGraph,
    pub(crate) changed_buffer: Vec<ShapeId>,
    /// Manual readiness flag (see [`Renderer::set_ready`]). Defaults to `true`.
    ready: bool,
    /// `true` while a [`Renderer::begin_batch`] transaction is open.
    batching: bool,
    /// Forces the next rendered frame to re-upload every entity (set on commit / ready).
    pending_full_refresh: bool,
    /// Render loop scheduling policy (`Continuous` vs `OnDemand`).
    render_loop_mode: RenderLoopMode,
}

impl Renderer {
    pub fn new(renderable: Box<dyn RenderableTrait>, width: f32, height: f32) -> Renderer {
        Renderer {
            viewport: Viewport::new(width, height),
            render_context: renderable,
            scene: Scene::new(),
            profiler: FpsProfiler::new(),
            event_manager: EventManager::new(),
            render_graph: RenderGraph::new(),
            changed_buffer: Vec::new(),
            ready: true,
            batching: false,
            pending_full_refresh: false,
            render_loop_mode: RenderLoopMode::Continuous,
        }
    }

    // ---------------------------------------------------------------------
    // Render gate & transactional batch loading
    // ---------------------------------------------------------------------

    /// Opens a batch transaction. While open, `step()` and `render_once()` are
    /// suppressed so partially loaded scenes are never presented.
    ///
    /// `expected_capacity` pre-reserves entity stores, render context and the
    /// change buffer. Calling this while a batch is already open is a no-op
    /// (apart from the optional extra reservation).
    pub fn begin_batch(&mut self, expected_capacity: Option<usize>) {
        if let Some(count) = expected_capacity {
            if count > 0 {
                self.reserve(count);
            }
        }
        self.batching = true;
    }

    /// Closes the open batch transaction and arms the render pipeline.
    ///
    /// Performs a single spatial index rebuild and batch invalidation, and
    /// schedules one full GPU upload on the next rendered frame.
    /// Returns `false` if no batch was open.
    pub fn commit_batch(&mut self) -> bool {
        if !self.batching {
            return false;
        }
        self.batching = false;
        self.schedule_full_refresh();
        if self.scene.entity_stores.spatial.quadtree_dirty {
            self.scene.entity_stores.rebuild_quadtree();
            self.scene.entity_stores.spatial.quadtree_dirty = false;
        }
        true
    }

    /// Manual readiness control, e.g. while awaiting external asset decodes.
    /// Independent of batch transactions: rendering requires both
    /// `ready == true` and no open batch.
    pub fn set_ready(&mut self, ready: bool) {
        if ready && !self.ready {
            self.schedule_full_refresh();
        }
        self.ready = ready;
    }

    /// `true` when the scene may be presented (ready and not batching).
    #[inline]
    pub fn is_ready(&self) -> bool {
        self.ready && !self.batching
    }

    /// `true` while a batch transaction is open.
    #[inline]
    pub fn is_batching(&self) -> bool {
        self.batching
    }

    fn schedule_full_refresh(&mut self) {
        self.pending_full_refresh = true;
        self.render_graph.last_version = None;
        self.render_context.invalidate_batches();
    }

    /// Marks the renderer as needing a redraw on the next frame (e.g. after background
    /// color or surface resize changes).
    pub fn request_refresh(&mut self) {
        self.pending_full_refresh = true;
    }

    /// Sets the render loop scheduling mode (`Continuous` or `OnDemand`).
    #[inline]
    pub fn set_render_loop_mode(&mut self, mode: RenderLoopMode) {
        self.render_loop_mode = mode;
    }

    /// Returns the active render loop scheduling mode.
    #[inline]
    pub fn render_loop_mode(&self) -> RenderLoopMode {
        self.render_loop_mode
    }

    /// Returns `true` when the renderer has pending visual changes or active
    /// animations that require another frame to be scheduled.
    pub fn has_pending_work(&self) -> bool {
        if !self.is_ready() {
            return false;
        }
        self.pending_full_refresh
            || !self.scene.dirty_entities.is_empty()
            || self.render_graph.last_version != Some(self.scene.entity_stores.version)
            || self.scene.entity_stores.has_active_animations()
    }

    pub fn set_enable_fps(&mut self, enabled: bool) {
        self.profiler.set_enabled(enabled);
    }

    pub fn is_fps_enabled(&self) -> bool {
        self.profiler.is_enabled()
    }

    pub fn reset_fps(&mut self) {
        self.profiler.reset();
    }

    #[inline]
    pub fn fps(&self) -> f32 {
        self.profiler.fps
    }

    #[inline]
    pub fn elapsed_time(&self) -> f32 {
        self.profiler.elapsed_time
    }

    #[inline]
    pub fn profile_times(&self) -> [f32; 4] {
        self.profiler.profile_times
    }

    pub fn profile_breakdown(&self) -> String {
        self.profiler.profile_breakdown()
    }

    pub fn set_transform_strategy(&mut self, strategy: TransformStrategy) {
        self.render_context.set_transform_strategy(strategy);
        self.changed_buffer.clear();
        self.changed_buffer
            .extend(0..self.scene.entity_stores.entities.len());
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        self.render_context.set_vsync(enabled);
    }

    pub fn is_vsync(&self) -> bool {
        self.render_context.is_vsync()
    }

    pub fn set_adaptive_tessellation(&mut self, enabled: bool) {
        self.render_context.set_adaptive_tessellation(enabled);
    }

    pub fn is_adaptive_tessellation(&self) -> bool {
        self.render_context.is_adaptive_tessellation()
    }

    pub fn mark_dirty(&mut self, shape_id: ShapeId) {
        self.scene.mark_dirty(shape_id);
    }

    pub fn remove_shape(&mut self, shape_id: ShapeId) {
        self.event_manager.clear_hover_for(shape_id);
        self.scene.remove_shape(shape_id);
        self.render_context
            .remove(shape_id, &self.scene.entity_stores);
    }

    pub fn reserve(&mut self, count: usize) {
        self.scene.entity_stores.reserve(count);
        self.render_context.reserve(count);
        self.changed_buffer.reserve(count);
    }

    pub fn clear_shapes(&mut self) {
        self.profiler.reset();
        self.render_graph.last_version = None;
        self.changed_buffer.clear();
        self.pending_full_refresh = false;
        self.event_manager.reset();
        self.scene.clear();
        self.render_context.clear();
    }

    pub fn move_shape_after(&mut self, shape_id: ShapeId, target_id: ShapeId) {
        self.scene.move_shape_after(shape_id, target_id);
        self.render_context.move_shape_after(shape_id, target_id);
    }

    pub fn move_shape_before(&mut self, shape_id: ShapeId, target_id: ShapeId) {
        self.scene.move_shape_before(shape_id, target_id);
        self.render_context.move_shape_before(shape_id, target_id);
    }

    pub fn clone_shape(&mut self, shape_id: ShapeId) -> Option<ShapeId> {
        let shape_prim = self.render_context.get_shape(shape_id)?;
        let new_prim = Rc::new(RefCell::new(shape_prim.borrow().clone()));
        let new_id = self.scene.clone_entity(shape_id)?;
        self.render_context.register(new_id, new_prim);
        self.render_context
            .update(new_id, &self.scene.entity_stores);
        self.changed_buffer.push(new_id);
        self.render_graph.last_version = None;
        Some(new_id)
    }

    pub fn set_layer(&mut self, shape_id: ShapeId, layer: u16) {
        self.scene.entity_stores.set_layer(shape_id, layer);
        self.render_context.set_layer(shape_id, layer);
        self.render_context.invalidate_batches();
        self.render_graph.last_version = None;
    }

    #[inline]
    pub fn layer(&self, shape_id: ShapeId) -> u16 {
        self.scene.entity_stores.layer(shape_id)
    }

    pub fn duplicate_shape(&mut self, shape_id: ShapeId, offset: NormVector) -> Option<ShapeId> {
        let shape_prim = self.render_context.get_shape(shape_id)?;
        let new_prim = Rc::new(RefCell::new(shape_prim.borrow().clone()));
        let new_id = self.scene.duplicate_entity(shape_id, offset)?;
        self.render_context.register(new_id, new_prim);
        self.render_context
            .update(new_id, &self.scene.entity_stores);
        self.changed_buffer.push(new_id);
        self.render_graph.last_version = None;
        Some(new_id)
    }

    pub fn copy_shape(&mut self, shape_id: ShapeId) -> bool {
        if let Some(shape_prim) = self.render_context.get_shape(shape_id) {
            let prim = shape_prim.borrow().clone();
            self.scene.copy_entity(shape_id, prim)
        } else {
            false
        }
    }

    pub fn cut_shape(&mut self, shape_id: ShapeId) -> bool {
        if self.copy_shape(shape_id) {
            self.remove_shape(shape_id);
            true
        } else {
            false
        }
    }

    pub fn paste_shape(&mut self, offset: Option<NormVector>) -> Option<ShapeId> {
        let (new_id, prim) = self.scene.paste_entity(offset)?;
        let new_prim = Rc::new(RefCell::new(prim));
        self.render_context.register(new_id, new_prim);
        self.render_context
            .update(new_id, &self.scene.entity_stores);
        self.changed_buffer.push(new_id);
        self.render_graph.last_version = None;
        Some(new_id)
    }

    pub fn paste_shape_at(&mut self, world_position: NormVector) -> Option<ShapeId> {
        let (new_id, prim) = self.scene.paste_entity_at(world_position)?;
        let new_prim = Rc::new(RefCell::new(prim));
        self.render_context.register(new_id, new_prim);
        self.render_context
            .update(new_id, &self.scene.entity_stores);
        self.changed_buffer.push(new_id);
        self.render_graph.last_version = None;
        Some(new_id)
    }

    pub fn has_clipboard(&self) -> bool {
        self.scene.has_clipboard()
    }

    pub fn update_viewport(&mut self, width: f32, height: f32) {
        self.viewport = Viewport::new(width, height);
        self.render_context
            .resize(width.max(1.0) as u32, height.max(1.0) as u32);
        self.schedule_full_refresh();
    }

    pub fn set_scale_factor(&mut self, scale_factor: f32) {
        self.render_context.set_scale_factor(scale_factor);
        self.schedule_full_refresh();
    }

    pub fn step(&mut self, time_ms: f64) -> bool {
        // Render gate: suppress all work (including the profiler's first-frame
        // bookkeeping) until the scene is fully staged.
        if !self.is_ready() {
            return false;
        }

        let (is_first_frame, elapsed) = self.profiler.begin_step(time_ms);

        self.changed_buffer.clear();
        let mut has_changes = if is_first_frame {
            self.changed_buffer
                .extend(0..self.scene.entity_stores.entities.len());
            true
        } else {
            match self.render_context.transform_strategy() {
                TransformStrategy::ContinuousSegment => self
                    .scene
                    .entity_stores
                    .render_transition_segments_into(elapsed as u64, &mut self.changed_buffer),
                TransformStrategy::PerFrameCpu => self
                    .scene
                    .entity_stores
                    .render_transition_into(elapsed as u64, &mut self.changed_buffer),
            }
        };

        let version_changed =
            self.render_graph.last_version != Some(self.scene.entity_stores.version);
        if self.pending_full_refresh || version_changed {
            self.pending_full_refresh = false;
            if !is_first_frame {
                self.changed_buffer.clear();
                self.changed_buffer
                    .extend(0..self.scene.entity_stores.entities.len());
            }
            has_changes = true;
        }

        if !self.scene.dirty_entities.is_empty() {
            has_changes = true;
            if self.changed_buffer.len() >= self.scene.entity_stores.entities.len() {
                self.scene.dirty_entities.clear();
            } else if self.changed_buffer.len() > 256 {
                use std::collections::HashSet;
                let existing: HashSet<usize> = self.changed_buffer.iter().copied().collect();
                for id in self.scene.dirty_entities.drain(..) {
                    if !existing.contains(&id) {
                        self.changed_buffer.push(id);
                    }
                }
            } else {
                for id in self.scene.dirty_entities.drain(..) {
                    if !self.changed_buffer.contains(&id) {
                        self.changed_buffer.push(id);
                    }
                }
            }
        }
        self.profiler.mark_transition_done();

        self.render_context
            .update_batch(&self.changed_buffer, &self.scene.entity_stores);
        self.profiler.mark_batch_update_done();

        if self.render_context.step_shapes(elapsed as u64) {
            has_changes = true;
        }
        self.profiler.mark_step_shapes_done();

        if has_changes || is_first_frame {
            let prev_version = self.render_graph.last_version;
            self.render_graph.build(&self.scene.entity_stores);
            if self.render_graph.last_version != prev_version {
                self.render_context.invalidate_batches();
            }
            self.render_frame();
            self.profiler.on_frame_rendered();
        }

        self.profiler.end_step(time_ms);

        has_changes
    }

    pub fn render_frame(&mut self) {
        self.render_context.begin_frame();
        for (layer_idx, layer) in self.render_graph.layers.iter_mut().enumerate() {
            match layer {
                LayerType::Static {
                    target_id,
                    shape_ids,
                    is_dirty,
                    ..
                } => {
                    let resolved_target_id = target_id.unwrap_or(layer_idx);
                    if self.render_context.render_static_layer(
                        resolved_target_id as u64,
                        shape_ids,
                        *is_dirty,
                        &self.scene.entity_stores,
                    ) {
                        *target_id = Some(resolved_target_id);
                        *is_dirty = false;
                    } else {
                        self.render_context
                            .render_shapes(shape_ids, &self.scene.entity_stores);
                    }
                }
                LayerType::Dynamic { shape_ids, .. } => {
                    self.render_context
                        .render_shapes(shape_ids, &self.scene.entity_stores);
                }
            }
        }
        self.render_context.end_frame();
    }

    pub fn render_once(&mut self) {
        if !self.is_ready() {
            return;
        }
        let current_elapsed = (self.profiler.elapsed_time * 1000.0) as u64;
        self.pending_full_refresh = false;
        let _ = self.scene.entity_stores.render_transition(current_elapsed);
        let all_ids: Vec<usize> = (0..self.scene.entity_stores.entities.len()).collect();
        self.render_context
            .update_batch(&all_ids, &self.scene.entity_stores);

        self.render_context.step_shapes(current_elapsed);
        let prev_version = self.render_graph.last_version;
        self.render_graph.build(&self.scene.entity_stores);
        if self.render_graph.last_version != prev_version {
            self.render_context.invalidate_batches();
        }
        self.render_frame();
    }

    /// Processes a pointer event, synthesizes hover enter/leave state, and returns
    /// matched event callbacks so callers can drop any `RefCell` borrow before invoking them.
    pub fn collect_pointer_event(
        &mut self,
        event_type: EventType,
        x: f32,
        y: f32,
    ) -> Vec<(Event, Vec<EventHandler>)> {
        if self.scene.entity_stores.spatial.quadtree_dirty {
            self.scene.entity_stores.rebuild_quadtree();
            self.scene.entity_stores.spatial.quadtree_dirty = false;
        }

        let width = self.viewport.get_width();
        let height = self.viewport.get_height();
        let norm_x = if width > 0.0 { x / width } else { x };
        let norm_y = if height > 0.0 { y / height } else { y };

        let (events, dispatches) = self.event_manager.collect_pointer_dispatches(
            event_type,
            norm_x,
            norm_y,
            &self.scene.entity_stores,
            &*self.render_context,
        );

        for ev in &events {
            self.scene.entity_stores.handle_event(ev);
        }

        dispatches
    }

    /// Processes pointer leave/cancel, emitting any synthesized `MouseOut` callbacks to run
    /// outside the renderer borrow.
    pub fn collect_pointer_leave(&mut self, x: f32, y: f32) -> Vec<(Event, Vec<EventHandler>)> {
        let width = self.viewport.get_width();
        let height = self.viewport.get_height();
        let norm_x = if width > 0.0 { x / width } else { x };
        let norm_y = if height > 0.0 { y / height } else { y };

        let (out_ev, dispatches) = self
            .event_manager
            .collect_pointer_leave_dispatches(norm_x, norm_y);

        if let Some(ev) = &out_ev {
            self.scene.entity_stores.handle_event(ev);
        }

        dispatches
    }

    pub fn handle_pointer_event(&mut self, event_type: EventType, x: f32, y: f32) {
        let dispatches = self.collect_pointer_event(event_type, x, y);
        for (ev, handlers) in dispatches {
            for handler in handlers {
                handler.borrow_mut()(&ev);
            }
        }
    }

    pub fn handle_keyboard_event(&mut self, event_type: EventType, key: String, code: String) {
        let event = self
            .event_manager
            .handle_keyboard_event(event_type, key, code);

        self.scene.entity_stores.handle_event(&event);
    }

    pub fn subscribe<F>(&mut self, entity_id: ShapeId, event_type: EventType, callback: F)
    where
        F: FnMut(&crate::engine::events::Event) + 'static,
    {
        self.event_manager
            .subscribe(entity_id, event_type, callback);
    }

    pub fn unsubscribe(&mut self, entity_id: ShapeId) {
        self.event_manager.unsubscribe(entity_id);
    }

    pub fn unsubscribe_event(&mut self, entity_id: ShapeId, event_type: EventType) {
        self.event_manager.unsubscribe_event(entity_id, event_type);
    }

    pub fn handle_collision_event(&mut self, entity_a: ShapeId, entity_b: ShapeId) {
        let event = self
            .event_manager
            .handle_collision_event(entity_a, entity_b);
        self.scene.entity_stores.handle_event(&event);
    }
}

impl RendererTrait for Renderer {
    fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.update_viewport(width, height);
    }

    fn render_frame(&mut self) {
        self.render_frame();
    }

    fn set_vsync(&mut self, enabled: bool) {
        self.set_vsync(enabled);
    }

    fn is_vsync(&self) -> bool {
        self.is_vsync();
        self.render_context.is_vsync()
    }

    fn profiler(&self) -> Option<&FpsProfiler> {
        Some(&self.profiler)
    }

    fn profiler_mut(&mut self) -> Option<&mut FpsProfiler> {
        Some(&mut self.profiler)
    }

    fn clear(&mut self) {
        self.clear_shapes();
    }
}
