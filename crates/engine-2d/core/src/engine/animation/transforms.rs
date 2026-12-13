use crate::{
    engine::animation::{
        easing::{get_eased_progress, Easing},
        simd::lerp_f32x4,
        transform::Transform,
    },
    math::{coords::NormVector, norm::n32},
};

#[derive(Debug, Clone, Default)]
pub struct Transforms {
    pub origin: Vec<[f32; 2]>,
    pub position: Vec<[f32; 2]>,
    pub scale: Vec<[f32; 2]>,
    pub skew: Vec<[f32; 2]>,
    pub shadow_offset: Vec<[f32; 2]>,
    pub rotation: Vec<f32>,
    pub opacity: Vec<f32>,
    pub stroke_width: Vec<n32>,
    pub shadow_spread: Vec<f32>,
    pub fill: Vec<[f32; 4]>,
    pub stroke: Vec<[f32; 4]>,
    pub shadow_color: Vec<[f32; 4]>,
}

impl Transforms {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            origin: Vec::with_capacity(capacity),
            position: Vec::with_capacity(capacity),
            scale: Vec::with_capacity(capacity),
            skew: Vec::with_capacity(capacity),
            shadow_offset: Vec::with_capacity(capacity),
            rotation: Vec::with_capacity(capacity),
            opacity: Vec::with_capacity(capacity),
            stroke_width: Vec::with_capacity(capacity),
            shadow_spread: Vec::with_capacity(capacity),
            fill: Vec::with_capacity(capacity),
            stroke: Vec::with_capacity(capacity),
            shadow_color: Vec::with_capacity(capacity),
        }
    }

    pub fn len(&self) -> usize {
        self.position.len()
    }

    pub fn is_empty(&self) -> bool {
        self.position.is_empty()
    }

    pub fn push(&mut self, origin: NormVector, transform: &Transform) {
        let actual_origin = if origin != NormVector::default() {
            origin
        } else {
            transform.origin
        };
        self.origin
            .push([actual_origin.x.value, actual_origin.y.value]);
        self.position
            .push([transform.position.x.value, transform.position.y.value]);
        self.scale
            .push([transform.scale.x.value, transform.scale.y.value]);
        self.skew
            .push([transform.skew.x.value, transform.skew.y.value]);
        self.shadow_offset.push([
            transform.shadow_offset.x.value,
            transform.shadow_offset.y.value,
        ]);
        self.rotation.push(transform.rotation);
        self.opacity.push(transform.opacity);
        self.stroke_width.push(transform.stroke_width);
        self.shadow_spread.push(transform.shadow_spread);
        self.fill.push(transform.fill);
        self.stroke.push(transform.stroke);
        self.shadow_color.push(transform.shadow_color);
    }

    pub fn interpolate(&mut self, index: usize, end: &Transform, easing: Easing, progress: f32) {
        if index >= self.len() {
            return;
        }

        let eased_progress = get_eased_progress(easing, progress);

        // Interpolate colors via 4-lane SIMD
        self.fill[index] = lerp_f32x4(self.fill[index], end.fill, eased_progress);
        self.stroke[index] = lerp_f32x4(self.stroke[index], end.stroke, eased_progress);
        self.shadow_color[index] =
            lerp_f32x4(self.shadow_color[index], end.shadow_color, eased_progress);

        // Interpolate paired 2D vectors via 4-lane SIMD
        let orig_pos = lerp_f32x4(
            [
                self.origin[index][0],
                self.origin[index][1],
                self.position[index][0],
                self.position[index][1],
            ],
            [
                end.origin.x.value,
                end.origin.y.value,
                end.position.x.value,
                end.position.y.value,
            ],
            eased_progress,
        );
        self.origin[index] = [orig_pos[0], orig_pos[1]];
        self.position[index] = [orig_pos[2], orig_pos[3]];

        let scale_skew = lerp_f32x4(
            [
                self.scale[index][0],
                self.scale[index][1],
                self.skew[index][0],
                self.skew[index][1],
            ],
            [
                end.scale.x.value,
                end.scale.y.value,
                end.skew.x.value,
                end.skew.y.value,
            ],
            eased_progress,
        );
        self.scale[index] = [scale_skew[0], scale_skew[1]];
        self.skew[index] = [scale_skew[2], scale_skew[3]];

        let shadow_rot_op = lerp_f32x4(
            [
                self.shadow_offset[index][0],
                self.shadow_offset[index][1],
                self.rotation[index],
                self.opacity[index],
            ],
            [
                end.shadow_offset.x.value,
                end.shadow_offset.y.value,
                end.rotation,
                end.opacity,
            ],
            eased_progress,
        );
        self.shadow_offset[index] = [shadow_rot_op[0], shadow_rot_op[1]];
        self.rotation[index] = shadow_rot_op[2];
        self.opacity[index] = shadow_rot_op[3];

        let stroke_shadow = lerp_f32x4(
            [
                self.stroke_width[index].value,
                self.shadow_spread[index],
                0.0,
                0.0,
            ],
            [end.stroke_width.value, end.shadow_spread, 0.0, 0.0],
            eased_progress,
        );
        self.stroke_width[index] = n32::from(stroke_shadow[0]);
        self.shadow_spread[index] = stroke_shadow[1];
    }

    pub fn interpolate_between(
        &mut self,
        index: usize,
        start: &Transform,
        end: &Transform,
        easing: Easing,
        progress: f32,
    ) {
        if index >= self.len() {
            return;
        }

        let eased_progress = get_eased_progress(easing, progress);

        // Interpolate colors only if they differ
        if start.fill != end.fill {
            self.fill[index] = lerp_f32x4(start.fill, end.fill, eased_progress);
        }
        if start.stroke != end.stroke {
            self.stroke[index] = lerp_f32x4(start.stroke, end.stroke, eased_progress);
        }
        if start.shadow_color != end.shadow_color {
            self.shadow_color[index] =
                lerp_f32x4(start.shadow_color, end.shadow_color, eased_progress);
        }

        // Interpolate 2D origin and position only if they differ
        if start.origin != end.origin {
            let ox = start.origin.x.value;
            let oy = start.origin.y.value;
            self.origin[index] = [
                ox + (end.origin.x.value - ox) * eased_progress,
                oy + (end.origin.y.value - oy) * eased_progress,
            ];
        }
        if start.position != end.position {
            let px = start.position.x.value;
            let py = start.position.y.value;
            self.position[index] = [
                px + (end.position.x.value - px) * eased_progress,
                py + (end.position.y.value - py) * eased_progress,
            ];
        }

        if start.scale != end.scale {
            let sx = start.scale.x.value;
            let sy = start.scale.y.value;
            self.scale[index] = [
                sx + (end.scale.x.value - sx) * eased_progress,
                sy + (end.scale.y.value - sy) * eased_progress,
            ];
        }
        if start.skew != end.skew {
            let kx = start.skew.x.value;
            let ky = start.skew.y.value;
            self.skew[index] = [
                kx + (end.skew.x.value - kx) * eased_progress,
                ky + (end.skew.y.value - ky) * eased_progress,
            ];
        }

        if start.rotation != end.rotation {
            self.rotation[index] =
                start.rotation + (end.rotation - start.rotation) * eased_progress;
        }
        if start.opacity != end.opacity {
            self.opacity[index] = start.opacity + (end.opacity - start.opacity) * eased_progress;
        }

        if start.shadow_offset != end.shadow_offset {
            let sox = start.shadow_offset.x.value;
            let soy = start.shadow_offset.y.value;
            self.shadow_offset[index] = [
                sox + (end.shadow_offset.x.value - sox) * eased_progress,
                soy + (end.shadow_offset.y.value - soy) * eased_progress,
            ];
        }

        if start.stroke_width != end.stroke_width {
            let sw = start.stroke_width.value
                + (end.stroke_width.value - start.stroke_width.value) * eased_progress;
            self.stroke_width[index] = n32::from(sw);
        }
        if start.shadow_spread != end.shadow_spread {
            self.shadow_spread[index] =
                start.shadow_spread + (end.shadow_spread - start.shadow_spread) * eased_progress;
        }
    }

    pub fn get(&self, index: usize) -> Option<Transform> {
        if index >= self.len() {
            return None;
        }
        Some(Transform {
            origin: NormVector::from_f32(self.origin[index][0], self.origin[index][1]),
            position: NormVector::from_f32(self.position[index][0], self.position[index][1]),
            scale: NormVector::from_f32(self.scale[index][0], self.scale[index][1]),
            skew: NormVector::from_f32(self.skew[index][0], self.skew[index][1]),
            shadow_offset: NormVector::from_f32(
                self.shadow_offset[index][0],
                self.shadow_offset[index][1],
            ),
            rotation: self.rotation[index],
            opacity: self.opacity[index],
            stroke_width: self.stroke_width[index],
            shadow_spread: self.shadow_spread[index],
            fill: self.fill[index],
            stroke: self.stroke[index],
            shadow_color: self.shadow_color[index],
        })
    }

    pub fn get_origin(&self, index: usize) -> Option<NormVector> {
        self.origin
            .get(index)
            .map(|o| NormVector::from_f32(o[0], o[1]))
    }

    pub fn get_world_position(&self, index: usize) -> Option<NormVector> {
        if index >= self.len() {
            return None;
        }
        Some(NormVector::from_f32(
            self.origin[index][0] + self.position[index][0],
            self.origin[index][1] + self.position[index][1],
        ))
    }

    pub fn set(&mut self, index: usize, transform: &Transform) {
        if index < self.len() {
            self.origin[index] = [transform.origin.x.value, transform.origin.y.value];
            self.position[index] = [transform.position.x.value, transform.position.y.value];
            self.scale[index] = [transform.scale.x.value, transform.scale.y.value];
            self.skew[index] = [transform.skew.x.value, transform.skew.y.value];
            self.shadow_offset[index] = [
                transform.shadow_offset.x.value,
                transform.shadow_offset.y.value,
            ];
            self.rotation[index] = transform.rotation;
            self.opacity[index] = transform.opacity;
            self.stroke_width[index] = transform.stroke_width;
            self.shadow_spread[index] = transform.shadow_spread;
            self.fill[index] = transform.fill;
            self.stroke[index] = transform.stroke;
            self.shadow_color[index] = transform.shadow_color;
        }
    }

    pub fn set_origin(&mut self, index: usize, origin: NormVector) {
        if index < self.len() {
            self.origin[index] = [origin.x.value, origin.y.value];
        }
    }

    pub fn swap_remove(&mut self, index: usize) -> (NormVector, Transform) {
        let origin_arr = self.origin.swap_remove(index);
        let origin = NormVector::from_f32(origin_arr[0], origin_arr[1]);
        let pos_arr = self.position.swap_remove(index);
        let scale_arr = self.scale.swap_remove(index);
        let skew_arr = self.skew.swap_remove(index);
        let shadow_off_arr = self.shadow_offset.swap_remove(index);
        let transform = Transform {
            origin,
            position: NormVector::from_f32(pos_arr[0], pos_arr[1]),
            scale: NormVector::from_f32(scale_arr[0], scale_arr[1]),
            skew: NormVector::from_f32(skew_arr[0], skew_arr[1]),
            shadow_offset: NormVector::from_f32(shadow_off_arr[0], shadow_off_arr[1]),
            rotation: self.rotation.swap_remove(index),
            opacity: self.opacity.swap_remove(index),
            stroke_width: self.stroke_width.swap_remove(index),
            shadow_spread: self.shadow_spread.swap_remove(index),
            fill: self.fill.swap_remove(index),
            stroke: self.stroke.swap_remove(index),
            shadow_color: self.shadow_color.swap_remove(index),
        };
        (origin, transform)
    }

    pub fn clear(&mut self) {
        self.origin.clear();
        self.position.clear();
        self.scale.clear();
        self.skew.clear();
        self.shadow_offset.clear();
        self.rotation.clear();
        self.opacity.clear();
        self.stroke_width.clear();
        self.shadow_spread.clear();
        self.fill.clear();
        self.stroke.clear();
        self.shadow_color.clear();
    }

    pub fn reserve(&mut self, additional: usize) {
        self.origin.reserve(additional);
        self.position.reserve(additional);
        self.scale.reserve(additional);
        self.skew.reserve(additional);
        self.shadow_offset.reserve(additional);
        self.rotation.reserve(additional);
        self.opacity.reserve(additional);
        self.stroke_width.reserve(additional);
        self.shadow_spread.reserve(additional);
        self.fill.reserve(additional);
        self.stroke.reserve(additional);
        self.shadow_color.reserve(additional);
    }
}
