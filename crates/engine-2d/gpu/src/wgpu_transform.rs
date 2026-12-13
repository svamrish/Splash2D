use crate::{
    uniforms::{ElementUniform, MaterialUniform, TransformUniform},
    wgpu_context::WgpuShapeDescriptor,
};
use splash2d_core::{
    engine::{
        animation::{easing::Easing, transform::Transform},
        geometry::{
            entities::entity_registry::Entity,
            entity_store::{EntityRegistry, ShapeId},
        },
        render::render_trait::TransformStrategy,
    },
    math::coords::NormVector,
};

pub use splash2d_core::engine::animation::segment::TransformSegment;
pub type GpuTransformSegment = TransformSegment;

#[derive(Clone, Copy, Debug, Default)]
pub struct GpuTransformContext;

impl GpuTransformContext {
    pub fn new() -> Self {
        Self
    }

    pub fn get_transform_segment(
        &self,
        registry: &EntityRegistry,
        id: Entity,
    ) -> Option<TransformSegment> {
        registry.get_transform_segment(id)
    }

    pub fn to_uniform(
        &self,
        seg: &GpuTransformSegment,
        meta: &WgpuShapeDescriptor,
    ) -> TransformUniform {
        let start_pos = [seg.start.position.x.value, seg.start.position.y.value];
        let end_pos = [seg.end.position.x.value, seg.end.position.y.value];

        let start_origin = [seg.origin.x.value, seg.origin.y.value];
        let end_origin = [seg.origin.x.value, seg.origin.y.value];

        let start_offset = [(start_pos[0] * 2.0) - 1.0, 1.0 - (start_pos[1] * 2.0)];
        let end_offset = [(end_pos[0] * 2.0) - 1.0, 1.0 - (end_pos[1] * 2.0)];

        let easing_code = match seg.easing {
            Easing::Linear => 0u32,
            Easing::EaseIn => 1u32,
            Easing::EaseOut => 2u32,
            Easing::EaseInOut => 3u32,
        };

        let mut start_color = seg.start.fill;
        start_color[3] *= seg.start.opacity;
        let mut end_color = seg.end.fill;
        end_color[3] *= seg.end.opacity;
        let mut start_stroke = seg.start.stroke;
        start_stroke[3] *= seg.start.opacity;
        let mut end_stroke = seg.end.stroke;
        end_stroke[3] *= seg.end.opacity;

        let mut start_shadow_color = seg.start.shadow_color;
        start_shadow_color[3] *= seg.start.opacity;
        let mut end_shadow_color = seg.end.shadow_color;
        end_shadow_color[3] *= seg.end.opacity;

        let start_shadow_offset = [
            seg.start.shadow_offset.x.value * 2.0,
            -seg.start.shadow_offset.y.value * 2.0,
        ];
        let end_shadow_offset = [
            seg.end.shadow_offset.x.value * 2.0,
            -seg.end.shadow_offset.y.value * 2.0,
        ];

        TransformUniform {
            start_offset,
            start_scale: [seg.start.scale.x.value, seg.start.scale.y.value],
            end_offset,
            end_scale: [seg.end.scale.x.value, seg.end.scale.y.value],
            start_origin: [start_origin[0] * 2.0, start_origin[1] * -2.0],
            end_origin: [end_origin[0] * 2.0, end_origin[1] * -2.0],
            uv_offset: meta.uv_offset,
            start_rotation: seg.start.rotation,
            end_rotation: seg.end.rotation,
            start_color,
            end_color,
            start_stroke_color: start_stroke,
            end_stroke_color: end_stroke,
            start_stroke_width: seg.start.stroke_width.value * 2.0,
            end_stroke_width: seg.end.stroke_width.value * 2.0,
            start_time: seg.start_time,
            duration: seg.duration,
            easing: easing_code,
            is_animated: if seg.is_animated { 1.0 } else { 0.0 },
            has_texture: meta.has_texture,
            use_vertex_color: if meta.is_group { 1.0 } else { 0.0 },
            start_shadow_offset,
            end_shadow_offset,
            start_shadow_color,
            end_shadow_color,
            start_shadow_spread: seg.start.shadow_spread * 2.0,
            end_shadow_spread: seg.end.shadow_spread * 2.0,
            _pad: [0.0; 2],
        }
    }

    pub fn to_static_uniform(
        &self,
        t: &Transform,
        origin: NormVector,
        meta: &WgpuShapeDescriptor,
    ) -> TransformUniform {
        let pos = [t.position.x.value, t.position.y.value];
        let offset = [(pos[0] * 2.0) - 1.0, 1.0 - (pos[1] * 2.0)];
        let origin_coord = [origin.x.value * 2.0, origin.y.value * -2.0];

        let mut fill = t.fill;
        fill[3] *= t.opacity;
        let mut stroke = t.stroke;
        stroke[3] *= t.opacity;
        let mut shadow_color = t.shadow_color;
        shadow_color[3] *= t.opacity;

        let shadow_offset = [
            t.shadow_offset.x.value * 2.0,
            -t.shadow_offset.y.value * 2.0,
        ];
        let shadow_spread = t.shadow_spread * 2.0;

        TransformUniform {
            start_offset: offset,
            start_scale: [t.scale.x.value, t.scale.y.value],
            end_offset: offset,
            end_scale: [t.scale.x.value, t.scale.y.value],
            start_origin: origin_coord,
            end_origin: origin_coord,
            uv_offset: meta.uv_offset,
            start_rotation: t.rotation,
            end_rotation: t.rotation,
            start_color: fill,
            end_color: fill,
            start_stroke_color: stroke,
            end_stroke_color: stroke,
            start_stroke_width: t.stroke_width.value * 2.0,
            end_stroke_width: t.stroke_width.value * 2.0,
            start_time: 0.0,
            duration: 0.0,
            easing: 0,
            is_animated: 0.0,
            has_texture: meta.has_texture,
            use_vertex_color: if meta.is_group { 1.0 } else { 0.0 },
            start_shadow_offset: shadow_offset,
            end_shadow_offset: shadow_offset,
            start_shadow_color: shadow_color,
            end_shadow_color: shadow_color,
            start_shadow_spread: shadow_spread,
            end_shadow_spread: shadow_spread,
            _pad: [0.0; 2],
        }
    }
}

pub const INITIAL_SHAPES: usize = 1024;
pub const MAX_SHAPES: usize = INITIAL_SHAPES;

/// Manages transform, material, and elemental uniforms on CPU, dynamic SSBO reallocation on GPU,
/// bind group synchronization, and coalesced dirty range updates.
pub struct GpuTransformManager {
    transforms: Vec<TransformUniform>,
    buffer: wgpu::Buffer,
    materials: Vec<MaterialUniform>,
    material_buffer: wgpu::Buffer,
    elements: Vec<ElementUniform>,
    element_buffer: wgpu::Buffer,
    wave_cursors: Vec<usize>,
    bind_group: wgpu::BindGroup,
    transforms_dirty: bool,
    full_transforms_dirty: bool,
    dirty_indices: Vec<ShapeId>,
    materials_dirty: bool,
    elements_dirty: bool,
    strategy: TransformStrategy,
    context: GpuTransformContext,
}

impl GpuTransformManager {
    /// Creates a new transform manager with initial SSBOs for transforms, materials, and elements.
    pub fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Transform Storage Buffer"),
            size: (INITIAL_SHAPES * std::mem::size_of::<TransformUniform>()) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let material_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Material Storage Buffer"),
            size: (INITIAL_SHAPES * std::mem::size_of::<MaterialUniform>()) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let element_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Element Storage Buffer"),
            size: (INITIAL_SHAPES * std::mem::size_of::<ElementUniform>()) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: material_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: element_buffer.as_entire_binding(),
                },
            ],
            label: Some("Transform, Material and Element Bind Group"),
        });

        Self {
            transforms: Vec::new(),
            buffer,
            materials: Vec::new(),
            material_buffer,
            elements: Vec::new(),
            element_buffer,
            wave_cursors: Vec::new(),
            bind_group,
            transforms_dirty: true,
            full_transforms_dirty: true,
            dirty_indices: Vec::new(),
            materials_dirty: true,
            elements_dirty: true,
            strategy: TransformStrategy::ContinuousSegment,
            context: GpuTransformContext,
        }
    }

    #[inline]
    pub fn transforms(&self) -> &[TransformUniform] {
        &self.transforms
    }

    #[inline]
    pub fn transforms_mut(&mut self) -> &mut Vec<TransformUniform> {
        &mut self.transforms
    }

    #[inline]
    pub fn materials(&self) -> &[MaterialUniform] {
        &self.materials
    }

    #[inline]
    pub fn materials_mut(&mut self) -> &mut Vec<MaterialUniform> {
        &mut self.materials
    }

    #[inline]
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    #[inline]
    pub fn material_buffer(&self) -> &wgpu::Buffer {
        &self.material_buffer
    }

    #[inline]
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    #[inline]
    pub fn strategy(&self) -> TransformStrategy {
        self.strategy
    }

    #[inline]
    pub fn set_strategy(&mut self, strategy: TransformStrategy) {
        self.strategy = strategy;
    }

    #[inline]
    pub fn context(&self) -> &GpuTransformContext {
        &self.context
    }

    /// Reserves capacity for at least `additional` more shapes in CPU storage.
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        self.transforms.reserve(additional);
        self.materials.reserve(additional);
        self.elements.reserve(additional);
        self.wave_cursors.reserve(additional);
    }

    /// Ensures CPU arrays are sized to hold `max_id`.
    pub fn ensure_capacity(&mut self, max_id: ShapeId) {
        if max_id >= self.transforms.len() {
            self.transforms
                .resize(max_id + 1, TransformUniform::default());
        }
        if max_id >= self.materials.len() {
            self.materials
                .resize(max_id + 1, MaterialUniform::default());
        }
        if max_id >= self.elements.len() {
            self.elements.resize(max_id + 1, ElementUniform::default());
        }
        if max_id >= self.wave_cursors.len() {
            self.wave_cursors.resize(max_id + 1, 0);
        }
    }

    /// Triggers an interactive water wave ripple on `shape_id` originating at `origin` (`[-1, 1]` relative to center).
    /// Uses a 3-slot ring buffer (`wave0`, `wave1`, `wave2`) so rapid clicks produce overlapping concentric waves.
    /// If `start_time_ms <= 0.0`, the wave is armed as pending (`-1.0`) and latched to the exact frame clock in `step_shapes`.
    pub fn trigger_wave(&mut self, shape_id: ShapeId, start_time_ms: f32, origin: [f32; 2]) {
        self.ensure_capacity(shape_id);
        let slot = self.wave_cursors[shape_id] % 3;
        self.wave_cursors[shape_id] = (slot + 1) % 3;
        let t = if start_time_ms > 0.0 {
            start_time_ms
        } else {
            -1.0
        };
        let wave_vec = [
            t,
            origin[0].clamp(-1.0, 1.0),
            origin[1].clamp(-1.0, 1.0),
            1.0,
        ];
        let elem = &mut self.elements[shape_id];
        match slot {
            0 => elem.wave0 = wave_vec,
            1 => elem.wave1 = wave_vec,
            _ => elem.wave2 = wave_vec,
        }
        self.elements_dirty = true;
    }

    /// Sets procedural material effects: `ripple` flag enables interactive water ripples, and `viscosity` controls fluid damping and propagation.
    pub fn set_effects(&mut self, shape_id: ShapeId, ripple: bool, viscosity: Option<f32>) {
        self.ensure_capacity(shape_id);
        self.elements[shape_id].params[0] = if ripple { 1.0 } else { 0.0 };
        if let Some(v) = viscosity {
            self.elements[shape_id].params[1] = v.clamp(0.01, 1.0);
        }
        self.elements_dirty = true;
    }

    /// Sets the fluid viscosity for `shape_id` (`0.05` = low-viscosity water, `0.45` = standard fluid, `0.85` = viscous oil / glycerin).
    pub fn set_viscosity(&mut self, shape_id: ShapeId, viscosity: f32) {
        self.ensure_capacity(shape_id);
        self.elements[shape_id].params[1] = viscosity.clamp(0.01, 1.0);
        self.elements_dirty = true;
    }

    /// Resolves any pending waves (`start_time == -1.0`) to `current_time_ms`.
    pub fn latch_pending_waves(&mut self, current_time_ms: f32) {
        let mut changed = false;
        for elem in &mut self.elements {
            if elem.wave0[3] > 0.5 && elem.wave0[0] < 0.0 {
                elem.wave0[0] = current_time_ms;
                changed = true;
            }
            if elem.wave1[3] > 0.5 && elem.wave1[0] < 0.0 {
                elem.wave1[0] = current_time_ms;
                changed = true;
            }
            if elem.wave2[3] > 0.5 && elem.wave2[0] < 0.0 {
                elem.wave2[0] = current_time_ms;
                changed = true;
            }
        }
        if changed {
            self.elements_dirty = true;
        }
    }

    /// Marks a specific shape index as dirty, capping tracked dirty indices to avoid unbounded growth.
    #[inline]
    pub fn mark_dirty_index(&mut self, shape_id: ShapeId) {
        self.transforms_dirty = true;
        if !self.full_transforms_dirty {
            if self.dirty_indices.len() >= 1000 {
                self.full_transforms_dirty = true;
                self.dirty_indices.clear();
            } else {
                self.dirty_indices.push(shape_id);
            }
        }
    }

    /// Sets the transform uniform for a shape and marks its index dirty.
    pub fn set_transform(&mut self, shape_id: ShapeId, uniform: TransformUniform) {
        self.ensure_capacity(shape_id);
        self.transforms[shape_id] = uniform;
        self.mark_dirty_index(shape_id);
    }

    /// Sets the material uniform for a shape and marks materials dirty.
    pub fn set_material(&mut self, shape_id: ShapeId, uniform: MaterialUniform) {
        self.ensure_capacity(shape_id);
        self.materials[shape_id] = uniform;
        self.materials_dirty = true;
    }

    /// Marks all transforms and materials as needing a full re-upload.
    pub fn mark_all_dirty(&mut self) {
        self.transforms_dirty = true;
        self.full_transforms_dirty = true;
        self.materials_dirty = true;
        self.elements_dirty = true;
    }

    /// Clears CPU transform and material storage and schedules a GPU buffer reset.
    pub fn clear(&mut self) {
        self.transforms.clear();
        self.transforms.shrink_to_fit();
        self.materials.clear();
        self.materials.shrink_to_fit();
        self.elements.clear();
        self.elements.shrink_to_fit();
        self.wave_cursors.clear();
        self.wave_cursors.shrink_to_fit();
        self.dirty_indices.clear();
        self.transforms_dirty = true;
        self.full_transforms_dirty = true;
        self.materials_dirty = true;
        self.elements_dirty = true;
    }

    /// Evaluates and updates the transform uniform for a single shape from the entity registry.
    /// Also updates shadow flags and spread limits if a shadow is present.
    pub fn update_shape_transform(
        &mut self,
        shape_id: ShapeId,
        registry: &EntityRegistry,
        meta: &WgpuShapeDescriptor,
        has_shadows: &mut bool,
        max_shadow_spread: &mut f32,
    ) {
        let u_opt = match self.strategy {
            TransformStrategy::ContinuousSegment => self
                .context
                .get_transform_segment(registry, shape_id)
                .map(|seg| self.context.to_uniform(&seg, meta)),
            TransformStrategy::PerFrameCpu => registry.get_transform(shape_id).map(|t| {
                let origin = registry.get_origin(shape_id).unwrap_or_default();
                self.context.to_static_uniform(&t, origin, meta)
            }),
        };

        if let Some(u) = u_opt {
            if (u.start_shadow_spread > 0.0
                || u.end_shadow_spread > 0.0
                || u.start_shadow_offset != [0.0, 0.0]
                || u.end_shadow_offset != [0.0, 0.0])
                && (u.start_shadow_color[3] > 0.0 || u.end_shadow_color[3] > 0.0)
            {
                *has_shadows = true;
                *max_shadow_spread = (*max_shadow_spread)
                    .max(u.start_shadow_spread)
                    .max(u.end_shadow_spread);
            }
            self.ensure_capacity(shape_id);
            self.transforms[shape_id] = u;
            self.materials[shape_id] = MaterialUniform::from_material(
                &meta.material,
                meta.size_px,
                meta.corner_radius,
                meta.aspect_ratio,
            );
            self.mark_dirty_index(shape_id);
            self.materials_dirty = true;
        }
    }

    /// Flushes dirty transform and material ranges to their GPU storage buffers.
    ///
    /// Reallocates buffers and bind group if capacity changed,
    /// or writes contiguous dirty slices using coalescing.
    ///
    /// Returns `true` if changes were written to the GPU.
    pub fn flush(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bind_group_layout: &wgpu::BindGroupLayout,
    ) -> bool {
        if !self.transforms_dirty && !self.materials_dirty && !self.elements_dirty {
            return false;
        }

        let mut bind_group_rebuilt = false;

        // 1. Flush transforms buffer
        if !self.transforms.is_empty() {
            let required_size =
                (self.transforms.len() * std::mem::size_of::<TransformUniform>()) as u64;
            let current_size = self.buffer.size();
            let needs_realloc = current_size < required_size || current_size > required_size * 2;

            if needs_realloc {
                self.buffer.destroy();
                let aligned_size = required_size.div_ceil(256) * 256;
                self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Transform Storage Buffer"),
                    size: aligned_size,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                bind_group_rebuilt = true;
                queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.transforms));
                self.dirty_indices.clear();
            } else if self.full_transforms_dirty
                || self.dirty_indices.len() > 1000
                || self.dirty_indices.len() >= self.transforms.len() / 4
            {
                queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.transforms));
                self.dirty_indices.clear();
            } else if !self.dirty_indices.is_empty() {
                self.dirty_indices.sort_unstable();
                self.dirty_indices.dedup();

                let uniform_size = std::mem::size_of::<TransformUniform>();
                let mut i = 0;
                while i < self.dirty_indices.len() {
                    let start_id = self.dirty_indices[i];
                    let mut end_id = start_id;
                    while i + 1 < self.dirty_indices.len()
                        && self.dirty_indices[i + 1] == end_id + 1
                    {
                        end_id = self.dirty_indices[i + 1];
                        i += 1;
                    }
                    let offset = (start_id * uniform_size) as u64;
                    let count = end_id - start_id + 1;
                    let slice = &self.transforms[start_id..start_id + count];
                    queue.write_buffer(&self.buffer, offset, bytemuck::cast_slice(slice));
                    i += 1;
                }
                self.dirty_indices.clear();
            }
        }

        // 2. Flush materials buffer
        if !self.materials.is_empty() {
            let required_size =
                (self.materials.len() * std::mem::size_of::<MaterialUniform>()) as u64;
            let current_size = self.material_buffer.size();
            let needs_realloc = current_size < required_size || current_size > required_size * 2;

            if needs_realloc {
                self.material_buffer.destroy();
                let aligned_size = required_size.div_ceil(256) * 256;
                self.material_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Material Storage Buffer"),
                    size: aligned_size,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                bind_group_rebuilt = true;
                queue.write_buffer(
                    &self.material_buffer,
                    0,
                    bytemuck::cast_slice(&self.materials),
                );
            } else if self.materials_dirty {
                queue.write_buffer(
                    &self.material_buffer,
                    0,
                    bytemuck::cast_slice(&self.materials),
                );
            }
        }

        // 3. Flush elements buffer
        if !self.elements.is_empty() {
            let required_size =
                (self.elements.len() * std::mem::size_of::<ElementUniform>()) as u64;
            let current_size = self.element_buffer.size();
            let needs_realloc = current_size < required_size || current_size > required_size * 2;

            if needs_realloc {
                self.element_buffer.destroy();
                let aligned_size = required_size.div_ceil(256) * 256;
                self.element_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Element Storage Buffer"),
                    size: aligned_size,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                bind_group_rebuilt = true;
                queue.write_buffer(
                    &self.element_buffer,
                    0,
                    bytemuck::cast_slice(&self.elements),
                );
            } else if self.elements_dirty {
                queue.write_buffer(
                    &self.element_buffer,
                    0,
                    bytemuck::cast_slice(&self.elements),
                );
            }
        }

        if bind_group_rebuilt {
            self.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                layout: bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.material_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.element_buffer.as_entire_binding(),
                    },
                ],
                label: Some("Transform, Material and Element Bind Group"),
            });
        }

        self.full_transforms_dirty = false;
        self.transforms_dirty = false;
        self.materials_dirty = false;
        self.elements_dirty = false;
        true
    }
}
