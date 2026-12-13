use std::collections::HashMap;

use super::storage::{Entity, ShapeId};
use crate::engine::geometry::{
    path::Path,
    shape_variant::{ShapeVariant, ShapeVariantState, VariantInfo},
};

#[derive(PartialEq, Clone, Debug)]
pub enum ShapeError {
    VariantOutOfBounds(usize),
    NoVariantsExist,
}

#[derive(Clone, Debug, Default)]
pub struct VariantManager {
    pub variants: HashMap<ShapeId, VariantInfo>,
}

impl VariantManager {
    pub fn new() -> Self {
        Self {
            variants: HashMap::new(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.variants.len()
    }

    #[inline]
    pub fn contains_key(&self, id: &ShapeId) -> bool {
        self.variants.contains_key(id)
    }

    pub fn has_variants(&self, id: Entity) -> bool {
        self.variants.contains_key(&id)
    }

    pub fn get_variant_info(&self, id: Entity) -> Option<&VariantInfo> {
        self.variants.get(&id)
    }

    pub fn get_variant_info_mut(&mut self, id: Entity) -> Option<&mut VariantInfo> {
        self.variants.get_mut(&id)
    }

    pub fn get_variants(&self, id: Entity) -> Option<&[ShapeVariant]> {
        self.variants.get(&id).map(|v| v.variants.as_slice())
    }

    pub fn get_variants_mut(&mut self, id: Entity) -> Option<&mut Vec<ShapeVariant>> {
        self.variants.get_mut(&id).map(|v| &mut v.variants)
    }

    pub fn get_variant_state(&self, id: Entity) -> Option<&ShapeVariantState> {
        self.variants.get(&id).map(|v| &v.state)
    }

    pub fn get_variant_state_mut(&mut self, id: Entity) -> Option<&mut ShapeVariantState> {
        self.variants.get_mut(&id).map(|v| &mut v.state)
    }

    pub fn is_interpolating(&self, id: Entity) -> bool {
        self.variants
            .get(&id)
            .map(|v| v.state.is_interpolating)
            .unwrap_or(false)
    }

    pub fn add_variant(
        &mut self,
        total_entities: usize,
        id: Entity,
        transition_time: Option<u64>,
        base_path: Path,
        path: Path,
    ) {
        if id >= total_entities {
            return;
        }
        let variant = ShapeVariant::new(transition_time.unwrap_or(0), path);
        let info = self.variants.entry(id).or_insert_with(|| {
            let variants = vec![ShapeVariant::new(0, base_path)];
            let target_variant = variants.first().unwrap().clone();
            VariantInfo {
                variants,
                state: ShapeVariantState {
                    current_index: 0,
                    current_time: 0,
                    is_interpolating: false,
                    target_variant,
                },
            }
        });
        info.variants.push(variant);
    }

    pub fn set_variant(
        &mut self,
        total_entities: usize,
        id: Entity,
        index: usize,
    ) -> Result<bool, ShapeError> {
        if id >= total_entities {
            return Err(ShapeError::NoVariantsExist);
        }
        if let Some(info) = self.variants.get_mut(&id) {
            if info.variants.is_empty() {
                return Err(ShapeError::NoVariantsExist);
            }
            if let Some(target_variant) = info.variants.get(index) {
                info.state = ShapeVariantState {
                    current_index: index,
                    current_time: 0,
                    is_interpolating: true,
                    target_variant: target_variant.clone(),
                };
                Ok(true)
            } else {
                Err(ShapeError::VariantOutOfBounds(index))
            }
        } else {
            Err(ShapeError::NoVariantsExist)
        }
    }

    pub fn swap(&mut self, id1: Entity, id2: Entity) {
        match (self.variants.remove(&id1), self.variants.remove(&id2)) {
            (Some(v1), Some(v2)) => {
                self.variants.insert(id1, v2);
                self.variants.insert(id2, v1);
            }
            (Some(v1), None) => {
                self.variants.insert(id2, v1);
            }
            (None, Some(v2)) => {
                self.variants.insert(id1, v2);
            }
            (None, None) => {}
        }
    }

    pub fn remove(&mut self, id: &Entity) -> Option<VariantInfo> {
        self.variants.remove(id)
    }

    pub fn clear(&mut self) {
        self.variants.clear();
    }
}
