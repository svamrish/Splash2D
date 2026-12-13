#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TransformUniform {
    pub start_offset: [f32; 2],
    pub start_scale: [f32; 2],
    pub end_offset: [f32; 2],
    pub end_scale: [f32; 2],
    pub start_origin: [f32; 2],
    pub end_origin: [f32; 2],
    pub uv_offset: [f32; 2],
    pub start_rotation: f32,
    pub end_rotation: f32,
    pub start_color: [f32; 4],
    pub end_color: [f32; 4],
    pub start_stroke_color: [f32; 4],
    pub end_stroke_color: [f32; 4],
    pub start_stroke_width: f32,
    pub end_stroke_width: f32,
    pub start_time: f32,
    pub duration: f32,
    pub easing: u32,
    pub is_animated: f32,
    pub has_texture: f32,
    pub use_vertex_color: f32,
    pub start_shadow_offset: [f32; 2],
    pub end_shadow_offset: [f32; 2],
    pub start_shadow_color: [f32; 4],
    pub end_shadow_color: [f32; 4],
    pub start_shadow_spread: f32,
    pub end_shadow_spread: f32,
    pub _pad: [f32; 2],
}

impl Default for TransformUniform {
    fn default() -> Self {
        Self {
            start_offset: [0.0; 2],
            start_scale: [1.0; 2],
            end_offset: [0.0; 2],
            end_scale: [1.0; 2],
            start_origin: [0.0; 2],
            end_origin: [0.0; 2],
            uv_offset: [0.0; 2],
            start_rotation: 0.0,
            end_rotation: 0.0,
            start_color: [0.0; 4],
            end_color: [0.0; 4],
            start_stroke_color: [0.0; 4],
            end_stroke_color: [0.0; 4],
            start_stroke_width: 0.0,
            end_stroke_width: 0.0,
            start_time: 0.0,
            duration: 0.0,
            easing: 0,
            is_animated: 0.0,
            has_texture: 0.0,
            use_vertex_color: 0.0,
            start_shadow_offset: [0.0; 2],
            end_shadow_offset: [0.0; 2],
            start_shadow_color: [0.0; 4],
            end_shadow_color: [0.0; 4],
            start_shadow_spread: 0.0,
            end_shadow_spread: 0.0,
            _pad: [0.0; 2],
        }
    }
}

/// Dedicated, unquantized physical BSDF material uniform buffer object.
/// Decoupled from TransformUniform to isolate optical physics from spatial transforms.
#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MaterialUniform {
    pub optical: [f32; 4],    // [transmission, ior, dispersion, roughness]
    pub surface: [f32; 4],    // [metallic, specular, emissive, bevel]
    pub volume: [f32; 4],     // [subsurface_alpha, subsurface_radius, clearcoat, sheen]
    pub geometry: [f32; 4],   // [width_px, height_px, corner_radius, aspect_ratio]
    pub subsurface: [f32; 4], // [r, g, b, a] subsurface scattering color
}

impl Default for MaterialUniform {
    fn default() -> Self {
        Self {
            optical: [0.0, 1.0, 0.0, 0.0],
            surface: [0.0, 1.0, 0.0, 1.0],
            volume: [0.0, 0.0, 0.0, 0.0],
            geometry: [100.0, 100.0, 0.0, 1.0],
            subsurface: [0.0; 4],
        }
    }
}

impl MaterialUniform {
    pub fn from_material(
        mat: &splash2d_core::engine::material::PhysicalMaterial,
        size_px: [f32; 2],
        corner_radius: f32,
        aspect_ratio: f32,
    ) -> Self {
        Self {
            optical: [mat.transmission, mat.ior, mat.dispersion, mat.roughness],
            surface: [mat.metallic, mat.specular, mat.emissive, mat.bevel],
            volume: [
                mat.subsurface[3],
                mat.subsurface_radius,
                mat.clearcoat,
                mat.sheen,
            ],
            geometry: [size_px[0], size_px[1], corner_radius, aspect_ratio],
            subsurface: mat.subsurface,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SceneUniforms {
    pub current_time: f32,
    pub screen_width: f32,
    pub screen_height: f32,
    pub _pad: f32,
    pub background_color: [f32; 4],
}

/// Dedicated elemental effects storage uniform (`elements.wgsl`), 64 bytes per shape.
/// Stores up to 3 overlapping water wave ripples (`wave0`, `wave1`, `wave2`) and effect parameters.
/// Decoupled from `TransformUniform` and `MaterialUniform` so hover/press color transitions
/// never overwrite active water ripples.
#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ElementUniform {
    pub wave0: [f32; 4],  // [start_time_ms, origin_x, origin_y, active]
    pub wave1: [f32; 4],  // [start_time_ms, origin_x, origin_y, active]
    pub wave2: [f32; 4],  // [start_time_ms, origin_x, origin_y, active]
    pub params: [f32; 4], // [ripple_enabled, viscosity, speed_override, frequency_override]
}

impl Default for ElementUniform {
    fn default() -> Self {
        Self {
            wave0: [0.0; 4],
            wave1: [0.0; 4],
            wave2: [0.0; 4],
            params: [0.0, 0.45, 0.0, 0.0],
        }
    }
}
