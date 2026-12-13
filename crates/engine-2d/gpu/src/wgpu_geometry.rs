use std::ops::Range;
use wgpu::util::DeviceExt;

use crate::{
    shape::get_stroke_shape,
    vertex::Vertex,
};
use splash2d_core::engine::geometry::entity_store::ShapeId;

/// Manages CPU geometry pooling, subpath/stroke tessellation,
/// and GPU vertex buffer allocation and upload.
pub struct GpuGeometryManager {
    vertices: Vec<Vertex>,
    live_vertices: usize,
    buffer: wgpu::Buffer,
    dirty: bool,
}

impl GpuGeometryManager {
    /// Creates a new geometry manager with an initial empty GPU vertex buffer.
    pub fn new(device: &wgpu::Device) -> Self {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shape Vertex Buffer"),
            contents: &[],
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        Self {
            vertices: Vec::new(),
            live_vertices: 0,
            buffer,
            dirty: false,
        }
    }

    /// Returns the CPU slice of all accumulated shape vertices.
    #[inline]
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// Returns the total number of vertices currently stored.
    #[inline]
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Returns a reference to the active GPU vertex buffer.
    #[inline]
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// Returns whether the geometry has been modified and needs uploading.
    #[inline]
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Marks the geometry buffer as dirty, scheduling an upload on the next frame.
    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Clears all vertices and marks the buffer dirty for reallocation/reset.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.vertices.shrink_to_fit();
        self.live_vertices = 0;
        self.dirty = true;
    }

    /// Marks the vertex ranges of a removed shape as dead so compaction can reclaim them.
    #[inline]
    pub fn release_ranges(&mut self, shape_range: &Range<u32>, stroke_range: &Range<u32>) {
        let released = (shape_range.end.saturating_sub(shape_range.start)) as usize
            + (stroke_range.end.saturating_sub(stroke_range.start)) as usize;
        self.live_vertices = self.live_vertices.saturating_sub(released);
    }

    /// Returns `true` when dead tombstoned vertices exceed half of the buffer.
    #[inline]
    pub fn needs_compaction(&self) -> bool {
        self.vertices.len() > 2048 && self.live_vertices * 2 < self.vertices.len()
    }

    /// Compacts live vertex ranges into a dense buffer, invoking `remap(dst, src)` to copy live slices.
    pub fn compact<F>(&mut self, mut remap: F)
    where
        F: FnMut(&mut Vec<Vertex>, &[Vertex]),
    {
        let old = std::mem::take(&mut self.vertices);
        let mut compacted = Vec::with_capacity(self.live_vertices.max(256));
        remap(&mut compacted, &old);
        self.live_vertices = compacted.len();
        self.vertices = compacted;
        self.dirty = true;
    }

    /// Reserves capacity for at least `additional` more vertices in CPU storage.
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        if additional > self.vertices.capacity() {
            let needed = additional - self.vertices.len();
            self.vertices.reserve_exact(needed);
        }
    }

    #[inline]
    fn ensure_vertex_capacity(&mut self, needed: usize) {
        if self.vertices.len() + needed > self.vertices.capacity() {
            let current = self.vertices.capacity();
            // In 32-bit WASM, elem size is 40 bytes. isize::MAX is ~53.6M vertices.
            // Avoid 2x doubling which overflows 53.6M when current > 26.8M.
            let growth = if current < 16_000_000 {
                current.max(1024)
            } else {
                // Grow in conservative chunks (~160 MB) to never overflow 32-bit isize::MAX
                4_000_000
            };
            let target = (current + growth).max(self.vertices.len() + needed);
            let additional = target - self.vertices.len();
            self.vertices.reserve_exact(additional);
        }
    }

    /// Appends vertices and strokes for a newly registered shape.
    ///
    /// Returns a tuple containing:
    /// - `Range<u32>`: vertex index range for the fill geometry
    /// - `Range<u32>`: vertex index range for the stroke geometry
    pub fn append_shape_geometry(
        &mut self,
        shape_id: ShapeId,
        mut shape_vertices: Vec<Vertex>,
        stroke_vertices: Vec<Vertex>,
    ) -> (Range<u32>, Range<u32>) {
        for v in &mut shape_vertices {
            v.shape_index = shape_id as u32;
        }

        let shape_start = self.vertices.len() as u32;
        self.ensure_vertex_capacity(shape_vertices.len());
        self.vertices.extend_from_slice(&shape_vertices);
        let shape_end = self.vertices.len() as u32;

        let stroke_start = self.vertices.len() as u32;
        if !stroke_vertices.is_empty() {
            let mut subpaths = Vec::new();
            let mut current_subpath = Vec::new();
            for v in stroke_vertices {
                if v.position[0].is_nan() {
                    if !current_subpath.is_empty() {
                        subpaths.push(current_subpath);
                        current_subpath = Vec::new();
                    }
                } else {
                    current_subpath.push(v);
                }
            }
            if !current_subpath.is_empty() {
                subpaths.push(current_subpath);
            }

            for subpath in &subpaths {
                let mut stroke_shape_vertices = get_stroke_shape(subpath, 1.0);
                for v in &mut stroke_shape_vertices {
                    v.shape_index = shape_id as u32;
                }
                if !stroke_shape_vertices.is_empty() {
                    self.ensure_vertex_capacity(stroke_shape_vertices.len());
                    self.vertices.extend_from_slice(&stroke_shape_vertices);
                }
            }
        }
        let stroke_end = self.vertices.len() as u32;

        self.live_vertices +=
            (shape_end - shape_start) as usize + (stroke_end - stroke_start) as usize;
        self.dirty = true;
        (shape_start..shape_end, stroke_start..stroke_end)
    }

    /// Updates existing vertex and stroke slices for a shape in-place.
    pub fn update_shape_geometry(
        &mut self,
        shape_id: ShapeId,
        shape_range: &Range<u32>,
        stroke_range: &Range<u32>,
        mut vertices: Vec<Vertex>,
        stroke_vertices: Vec<Vertex>,
    ) {
        for v in &mut vertices {
            v.shape_index = shape_id as u32;
        }

        let start = shape_range.start as usize;
        let end = shape_range.end as usize;
        if end - start == vertices.len() && end <= self.vertices.len() {
            self.vertices[start..end].copy_from_slice(&vertices);
        }

        if !stroke_vertices.is_empty() && stroke_range.end > stroke_range.start {
            let mut subpaths = Vec::new();
            let mut current_subpath = Vec::new();
            for v in stroke_vertices {
                if v.position[0].is_nan() {
                    if !current_subpath.is_empty() {
                        subpaths.push(current_subpath);
                        current_subpath = Vec::new();
                    }
                } else {
                    current_subpath.push(v);
                }
            }
            if !current_subpath.is_empty() {
                subpaths.push(current_subpath);
            }

            let mut offset = stroke_range.start as usize;
            for subpath in &subpaths {
                let mut stroke_shape_vertices = get_stroke_shape(subpath, 1.0);
                for v in &mut stroke_shape_vertices {
                    v.shape_index = shape_id as u32;
                }
                let count = stroke_shape_vertices.len();
                if offset + count <= stroke_range.end as usize
                    && offset + count <= self.vertices.len()
                {
                    self.vertices[offset..offset + count].copy_from_slice(&stroke_shape_vertices);
                    offset += count;
                }
            }
        }

        self.dirty = true;
    }

    /// Flushes dirty vertices to the GPU buffer, dynamically resizing if needed.
    ///
    /// Returns `true` if changes were written to the GPU.
    pub fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if !self.dirty {
            return false;
        }

        if !self.vertices.is_empty() {
            let required_size = (self.vertices.len() * std::mem::size_of::<Vertex>()) as u64;
            let current_size = self.buffer.size();
            let needs_grow = current_size < required_size;
            let needs_shrink = current_size > 4 * 1024 * 1024 && current_size > required_size * 4;
            if needs_grow || needs_shrink {
                self.buffer.destroy();
                let max_buffer_size = device.limits().max_buffer_size;
                let alloc_size = (required_size.saturating_mul(2))
                    .max(256 * 1024)
                    .div_ceil(256)
                    * 256;
                let alloc_size = alloc_size.min(max_buffer_size).max(required_size);
                self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Splash Render Update - Shapes"),
                    size: alloc_size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.vertices));
        } else if self.buffer.size() > 0 {
            self.buffer.destroy();
            self.buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Shape Vertex Buffer"),
                contents: &[],
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        }

        self.dirty = false;
        true
    }
}
