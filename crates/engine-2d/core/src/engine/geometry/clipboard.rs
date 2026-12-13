use crate::engine::geometry::{
    entities::entity_registry::EntitySnapshot, shape_primitive::ShapePrimitive,
};

#[derive(Clone)]
pub struct ClipboardEntry {
    pub primitive: ShapePrimitive,
    pub snapshot: EntitySnapshot,
}

#[derive(Clone, Default)]
pub struct ShapeClipboard {
    entry: Option<ClipboardEntry>,
    paste_count: usize,
}

impl ShapeClipboard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, primitive: ShapePrimitive, snapshot: EntitySnapshot) {
        self.entry = Some(ClipboardEntry {
            primitive,
            snapshot,
        });
        self.paste_count = 0;
    }

    pub fn get(&self) -> Option<&ClipboardEntry> {
        self.entry.as_ref()
    }

    pub fn has_content(&self) -> bool {
        self.entry.is_some()
    }

    pub fn increment_paste(&mut self) -> usize {
        self.paste_count += 1;
        self.paste_count
    }

    pub fn paste_count(&self) -> usize {
        self.paste_count
    }

    pub fn clear(&mut self) {
        self.entry = None;
        self.paste_count = 0;
    }
}
