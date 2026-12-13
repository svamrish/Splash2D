use crate::engine::geometry::{
    interpolation::{InterpolationTrait, PathMatchPointCount},
    path::Path,
};

#[derive(Clone, Debug)]
pub struct ShapeVariant {
    pub transition_time: u64,
    pub shape_path: Path,
}

#[derive(Clone, Debug)]
pub struct ShapeVariantState {
    pub current_index: usize,
    pub current_time: u64,
    pub is_interpolating: bool,
    pub target_variant: ShapeVariant,
}

impl Default for ShapeVariantState {
    fn default() -> Self {
        Self {
            current_index: 0,
            current_time: 0,
            is_interpolating: false,
            target_variant: ShapeVariant::new(0, Path::default()),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VariantInfo {
    pub variants: Vec<ShapeVariant>,
    pub state: ShapeVariantState,
}

impl VariantInfo {
    pub fn new(variants: Vec<ShapeVariant>, state: ShapeVariantState) -> Self {
        Self { variants, state }
    }

    pub fn with_variants(variants: Vec<ShapeVariant>) -> Self {
        let target_variant = variants
            .first()
            .cloned()
            .unwrap_or_else(|| ShapeVariant::new(0, Path::default()));
        Self {
            variants,
            state: ShapeVariantState {
                current_index: 0,
                current_time: 0,
                is_interpolating: false,
                target_variant,
            },
        }
    }
}

impl ShapeVariant {
    pub fn new(transition_time: u64, shape_path: Path) -> Self {
        Self {
            transition_time,
            shape_path,
        }
    }

    pub fn get_interpolated_shape(&mut self, current_shape: &Path, time_ms: u64) -> Path {
        if self.transition_time == 0 || time_ms >= self.transition_time {
            return self.shape_path.clone();
        }

        let progress = time_ms as f32 / self.transition_time as f32;

        let mut start_path = current_shape.clone();
        let mut end_path = self.shape_path.clone();

        let max_points = start_path.points.len().max(end_path.points.len());
        start_path.match_point_count(max_points);
        end_path.match_point_count(max_points);

        start_path.interpolate(&end_path, progress)
    }
}
