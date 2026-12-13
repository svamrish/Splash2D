use std::collections::{HashMap, HashSet, VecDeque};

use splash2d_core::{engine::geometry::entity_store::ShapeId, math::coords::Extent};
use wasm_bindgen::JsCast;

pub const MAX_STATIC_LAYER_CACHES: usize = 8;
pub const MAX_LAYER_BACKING_DIM: u32 = 4096;

/// Policy gate determining whether a static layer should be baked into an `OffscreenCanvas`.
#[inline]
pub fn should_cache_static_layer(shape_count: usize, extent: &Extent, dpr: f32) -> bool {
    if shape_count <= 2 || extent.width <= 0.0 || extent.height <= 0.0 || dpr <= 0.0 {
        return false;
    }
    let phys_w = (extent.width * dpr).round();
    let phys_h = (extent.height * dpr).round();
    phys_w >= 1.0
        && phys_h >= 1.0
        && phys_w <= MAX_LAYER_BACKING_DIM as f32
        && phys_h <= MAX_LAYER_BACKING_DIM as f32
}

/// Pure-Rust index tracking `ShapeId <-> target_id` membership, dirty flags,
/// and bounded LRU eviction (`MAX_STATIC_LAYER_CACHES`) independently of WebGPU/DOM APIs.
#[derive(Debug, Default)]
pub struct StaticLayerInvalidationIndex {
    target_to_shapes: HashMap<u64, Vec<ShapeId>>,
    shape_to_target: HashMap<ShapeId, u64>,
    dirty_targets: HashSet<u64>,
    lru: VecDeque<u64>,
}

impl StaticLayerInvalidationIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cached_target_count(&self) -> usize {
        self.target_to_shapes.len()
    }

    pub fn shapes_for(&self, target_id: u64) -> Option<&[ShapeId]> {
        self.target_to_shapes.get(&target_id).map(|v| v.as_slice())
    }

    pub fn is_dirty(&self, target_id: u64) -> bool {
        self.dirty_targets.contains(&target_id)
    }

    pub fn clear_dirty(&mut self, target_id: u64) {
        self.dirty_targets.remove(&target_id);
    }

    pub fn touch(&mut self, target_id: u64) {
        if let Some(pos) = self.lru.iter().position(|&id| id == target_id) {
            self.lru.remove(pos);
        }
        self.lru.push_back(target_id);
    }

    /// Registers or updates the shape membership for `target_id`.
    /// Returns an evicted `target_id` if inserting a new entry exceeded `MAX_STATIC_LAYER_CACHES`.
    pub fn register_target(&mut self, target_id: u64, shape_ids: &[ShapeId]) -> Option<u64> {
        if let Some(old_shapes) = self.target_to_shapes.remove(&target_id) {
            for sid in old_shapes {
                if self.shape_to_target.get(&sid) == Some(&target_id) {
                    self.shape_to_target.remove(&sid);
                }
            }
        }

        let evicted = if !self.target_to_shapes.contains_key(&target_id)
            && self.target_to_shapes.len() >= MAX_STATIC_LAYER_CACHES
        {
            let ev = self.lru.pop_front();
            if let Some(ev_id) = ev {
                self.remove_target(ev_id);
            }
            ev
        } else {
            None
        };

        self.target_to_shapes.insert(target_id, shape_ids.to_vec());
        for &sid in shape_ids {
            self.shape_to_target.insert(sid, target_id);
        }
        self.touch(target_id);
        evicted
    }

    pub fn mark_shape_dirty(&mut self, shape_id: ShapeId) -> bool {
        if let Some(&target_id) = self.shape_to_target.get(&shape_id) {
            self.dirty_targets.insert(target_id);
            true
        } else {
            false
        }
    }

    pub fn mark_target_dirty(&mut self, target_id: u64) {
        if self.target_to_shapes.contains_key(&target_id) {
            self.dirty_targets.insert(target_id);
        }
    }

    pub fn mark_all_dirty(&mut self) {
        for &target_id in self.target_to_shapes.keys() {
            self.dirty_targets.insert(target_id);
        }
    }

    pub fn remove_target(&mut self, target_id: u64) {
        if let Some(shapes) = self.target_to_shapes.remove(&target_id) {
            for sid in shapes {
                if self.shape_to_target.get(&sid) == Some(&target_id) {
                    self.shape_to_target.remove(&sid);
                }
            }
        }
        self.dirty_targets.remove(&target_id);
        if let Some(pos) = self.lru.iter().position(|&id| id == target_id) {
            self.lru.remove(pos);
        }
    }

    pub fn clear(&mut self) {
        self.target_to_shapes.clear();
        self.shape_to_target.clear();
        self.dirty_targets.clear();
        self.lru.clear();
    }
}

pub struct StaticLayerTarget {
    pub canvas: web_sys::OffscreenCanvas,
    pub ctx: web_sys::OffscreenCanvasRenderingContext2d,
    pub width: u32,
    pub height: u32,
    pub dpr: f32,
}

#[derive(Default)]
pub struct StaticLayerCache {
    pub index: StaticLayerInvalidationIndex,
    targets: HashMap<u64, StaticLayerTarget>,
}

impl StaticLayerCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn needs_rebuild(
        &self,
        target_id: u64,
        is_dirty: bool,
        shape_ids: &[ShapeId],
        phys_w: u32,
        phys_h: u32,
        dpr: f32,
    ) -> bool {
        if is_dirty || self.index.is_dirty(target_id) {
            return true;
        }
        let Some(target) = self.targets.get(&target_id) else {
            return true;
        };
        if target.width != phys_w || target.height != phys_h || (target.dpr - dpr).abs() > 1e-4 {
            return true;
        }
        self.index.shapes_for(target_id) != Some(shape_ids)
    }

    pub fn prepare_rebuild_ctx(
        &mut self,
        target_id: u64,
        shape_ids: &[ShapeId],
        phys_w: u32,
        phys_h: u32,
        dpr: f32,
    ) -> Option<web_sys::OffscreenCanvasRenderingContext2d> {
        if let Some(evicted) = self.index.register_target(target_id, shape_ids) {
            if let Some(old) = self.targets.remove(&evicted) {
                old.canvas.set_width(0);
                old.canvas.set_height(0);
            }
        }

        if let Some(target) = self.targets.get_mut(&target_id) {
            if target.width != phys_w || target.height != phys_h {
                target.canvas.set_width(phys_w);
                target.canvas.set_height(phys_h);
                target.width = phys_w;
                target.height = phys_h;
            }
            target.dpr = dpr;
            let _ = target.ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            target
                .ctx
                .clear_rect(0.0, 0.0, phys_w as f64, phys_h as f64);
            let _ = target
                .ctx
                .set_transform(dpr as f64, 0.0, 0.0, dpr as f64, 0.0, 0.0);
            return Some(target.ctx.clone());
        }

        let canvas = web_sys::OffscreenCanvas::new(phys_w, phys_h).ok()?;
        let ctx = canvas
            .get_context("2d")
            .ok()
            .flatten()?
            .dyn_into::<web_sys::OffscreenCanvasRenderingContext2d>()
            .ok()?;
        let _ = ctx.set_transform(dpr as f64, 0.0, 0.0, dpr as f64, 0.0, 0.0);
        let cloned_ctx = ctx.clone();
        self.targets.insert(
            target_id,
            StaticLayerTarget {
                canvas,
                ctx,
                width: phys_w,
                height: phys_h,
                dpr,
            },
        );
        Some(cloned_ctx)
    }

    pub fn mark_clean(&mut self, target_id: u64) {
        self.index.clear_dirty(target_id);
        self.index.touch(target_id);
    }

    pub fn get_canvas(&mut self, target_id: u64) -> Option<(web_sys::OffscreenCanvas, u32, u32)> {
        self.index.touch(target_id);
        self.targets
            .get(&target_id)
            .map(|t| (t.canvas.clone(), t.width, t.height))
    }

    pub fn invalidate_shape(&mut self, shape_id: ShapeId) {
        self.index.mark_shape_dirty(shape_id);
    }

    pub fn invalidate_all(&mut self) {
        self.index.mark_all_dirty();
    }

    pub fn clear(&mut self) {
        for target in self.targets.values() {
            target.canvas.set_width(0);
            target.canvas.set_height(0);
        }
        self.targets.clear();
        self.index.clear();
    }
}
