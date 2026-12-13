use crate::engine::geometry::{entity_store::ShapeId, EntityRegistry};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayerType {
    Static {
        target_id: Option<usize>,
        shape_ids: Vec<ShapeId>,
        is_dirty: bool,
        layer: u16,
    },
    Dynamic {
        shape_ids: Vec<ShapeId>,
        layer: u16,
    },
}

impl LayerType {
    #[inline]
    pub fn shape_ids(&self) -> &[ShapeId] {
        match self {
            Self::Static { shape_ids, .. } => shape_ids,
            Self::Dynamic { shape_ids, .. } => shape_ids,
        }
    }

    #[inline]
    pub fn layer(&self) -> u16 {
        match self {
            Self::Static { layer, .. } => *layer,
            Self::Dynamic { layer, .. } => *layer,
        }
    }
}

pub struct RenderGraph {
    pub layers: Vec<LayerType>,
    pub last_version: Option<usize>,
    pub enable_multi_layer: bool,
}

impl Default for RenderGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderGraph {
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            last_version: None,
            enable_multi_layer: false,
        }
    }

    pub fn build(&mut self, entities: &EntityRegistry) {
        if let Some(v) = self.last_version {
            if v == entities.version && !self.layers.is_empty() {
                return;
            }
        }
        self.last_version = Some(entities.version);
        self.layers.clear();

        use crate::engine::geometry::entity_store::EntityKind;

        let sorted_ids = entities.layer_ordered_entities();
        if sorted_ids.is_empty() {
            return;
        }

        let mut current_static_sequence = Vec::new();
        let mut current_dynamic_sequence = Vec::new();
        let mut current_layer: Option<u16> = None;

        for &id in &sorted_ids {
            let desc = &entities.entities[id];
            let shape_layer = desc.layer;

            // When crossing into a different layer, flush pending sequences for previous layer
            if let Some(prev_layer) = current_layer {
                if prev_layer != shape_layer {
                    self.flush_static_sequence(&mut current_static_sequence, prev_layer);
                    if !current_dynamic_sequence.is_empty() {
                        self.layers.push(LayerType::Dynamic {
                            shape_ids: std::mem::take(&mut current_dynamic_sequence),
                            layer: prev_layer,
                        });
                    }
                }
            }
            current_layer = Some(shape_layer);

            if !self.enable_multi_layer {
                match desc.kind {
                    EntityKind::Static => current_static_sequence.push(id),
                    EntityKind::Active => {
                        let act_idx = desc.store_idx;
                        if entities.active_entity_store.tracks[act_idx].get_duration() == 0 {
                            current_static_sequence.push(id);
                        } else {
                            current_dynamic_sequence.push(id);
                        }
                    }
                    EntityKind::Reactive => {
                        current_dynamic_sequence.push(id);
                    }
                    EntityKind::None => {}
                }
            } else {
                let is_static = match desc.kind {
                    EntityKind::Static => Some(true),
                    EntityKind::Active => {
                        let act_idx = desc.store_idx;
                        Some(entities.active_entity_store.tracks[act_idx].get_duration() == 0)
                    }
                    EntityKind::Reactive => Some(false),
                    EntityKind::None => None,
                };

                if let Some(is_static) = is_static {
                    if is_static {
                        if !current_dynamic_sequence.is_empty() {
                            self.layers.push(LayerType::Dynamic {
                                shape_ids: std::mem::take(&mut current_dynamic_sequence),
                                layer: shape_layer,
                            });
                        }
                        current_static_sequence.push(id);
                    } else {
                        self.flush_static_sequence(&mut current_static_sequence, shape_layer);
                        current_dynamic_sequence.push(id);
                    }
                }
            }
        }

        if let Some(last_layer) = current_layer {
            self.flush_static_sequence(&mut current_static_sequence, last_layer);
            if !current_dynamic_sequence.is_empty() {
                self.layers.push(LayerType::Dynamic {
                    shape_ids: current_dynamic_sequence,
                    layer: last_layer,
                });
            }
        }
    }

    fn flush_static_sequence(&mut self, sequence: &mut Vec<ShapeId>, layer: u16) {
        if sequence.is_empty() {
            return;
        }

        // Bake the shapes to texture only when there is more than 2 shapes in sequence
        if sequence.len() > 2 {
            self.layers.push(LayerType::Static {
                target_id: None,
                shape_ids: sequence.clone(),
                is_dirty: true,
                layer,
            });
        } else {
            for &id in sequence.iter() {
                self.layers.push(LayerType::Dynamic {
                    shape_ids: vec![id],
                    layer,
                });
            }
        }

        sequence.clear();
    }
}
