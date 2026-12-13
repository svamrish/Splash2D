use crate::{
    engine::geometry::{
        clipboard::ShapeClipboard, entity_store::ShapeId, shape_primitive::ShapePrimitive,
        EntityRegistry,
    },
    math::{coords::NormVector, norm::n32},
};

pub struct Scene {
    pub entity_stores: EntityRegistry,
    pub dirty_entities: Vec<ShapeId>,
    pub clipboard: ShapeClipboard,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        Self {
            entity_stores: EntityRegistry::new(),
            dirty_entities: Vec::new(),
            clipboard: ShapeClipboard::new(),
        }
    }

    pub fn mark_dirty(&mut self, shape_id: ShapeId) {
        if !self.dirty_entities.contains(&shape_id) {
            self.dirty_entities.push(shape_id);
        }
    }

    pub fn remove_shape(&mut self, shape_id: ShapeId) {
        self.entity_stores
            .animation
            .active_animations
            .remove(&shape_id);
        self.entity_stores.remove(shape_id);
    }

    pub fn clear(&mut self) {
        self.dirty_entities.clear();
        self.entity_stores.clear();
        self.clipboard.clear();
    }

    pub fn move_shape_after(&mut self, shape_id: ShapeId, target_id: ShapeId) {
        self.entity_stores.move_after(shape_id, target_id);
    }

    pub fn move_shape_before(&mut self, shape_id: ShapeId, target_id: ShapeId) {
        self.entity_stores.move_before(shape_id, target_id);
    }

    pub fn clone_entity(&mut self, src_id: ShapeId) -> Option<ShapeId> {
        let new_id = self.entity_stores.clone_entity(src_id)?;
        self.mark_dirty(new_id);
        Some(new_id)
    }

    pub fn duplicate_entity(&mut self, src_id: ShapeId, offset: NormVector) -> Option<ShapeId> {
        let new_id = self
            .entity_stores
            .clone_entity_with_offset(src_id, offset)?;
        self.mark_dirty(new_id);
        Some(new_id)
    }

    pub fn copy_entity(&mut self, src_id: ShapeId, primitive: ShapePrimitive) -> bool {
        if let Some(snapshot) = self.entity_stores.snapshot_entity(src_id) {
            self.clipboard.set(primitive, snapshot);
            true
        } else {
            false
        }
    }

    pub fn cut_entity(&mut self, src_id: ShapeId, primitive: ShapePrimitive) -> bool {
        if self.copy_entity(src_id, primitive) {
            self.remove_shape(src_id);
            true
        } else {
            false
        }
    }

    pub fn paste_entity(
        &mut self,
        offset: Option<NormVector>,
    ) -> Option<(ShapeId, ShapePrimitive)> {
        let entry = self.clipboard.get()?.clone();
        let paste_idx = self.clipboard.increment_paste();
        let effective_offset = offset.unwrap_or_else(|| {
            NormVector::new(
                n32::from(0.02 * paste_idx as f32),
                n32::from(0.02 * paste_idx as f32),
            )
        });
        let new_id = self
            .entity_stores
            .spawn_from_snapshot(&entry.snapshot, Some(effective_offset));
        self.mark_dirty(new_id);
        Some((new_id, entry.primitive))
    }

    pub fn paste_entity_at(
        &mut self,
        world_position: NormVector,
    ) -> Option<(ShapeId, ShapePrimitive)> {
        let entry = self.clipboard.get()?.clone();
        let _ = self.clipboard.increment_paste();
        let current_pos = entry.snapshot.origin + entry.snapshot.transform.position;
        let offset = NormVector::new(
            world_position.x - current_pos.x,
            world_position.y - current_pos.y,
        );
        let new_id = self
            .entity_stores
            .spawn_from_snapshot(&entry.snapshot, Some(offset));
        self.mark_dirty(new_id);
        Some((new_id, entry.primitive))
    }

    pub fn has_clipboard(&self) -> bool {
        self.clipboard.has_content()
    }
}
