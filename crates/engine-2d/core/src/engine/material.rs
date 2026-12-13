use serde::{Deserialize, Serialize};

/// Physically-based surface material parameters (`PhysicalMaterial`, aliased as `PrincipledBsdf`).
/// Decouples visual surface physics (refraction, microfacet roughness, transmission,
/// dispersion, metallic, specular, and subsurface scattering) from geometric transforms.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhysicalMaterial {
    /// Surface microfacet roughness: 0.0 = perfectly smooth/mirror, 1.0 = completely diffuse/matte.
    pub roughness: f32,
    /// Index of Refraction (dielectric Snell's Law): 1.0 = vacuum/air, 1.45 = acrylic, 1.50 = crown glass, 1.58 = polycarbonate.
    pub ior: f32,
    /// Optical transmission weight: 0.0 = opaque dielectric/solid, 1.0 = fully transmissive glass.
    pub transmission: f32,
    /// Cauchy chromatic dispersion: 0.0 = achromatic, 0.05 = glass, 0.1+ = prism/gem.
    pub dispersion: f32,
    /// Metallic conductor reflection: 0.0 = dielectric, 1.0 = conductor.
    pub metallic: f32,
    /// Emissive luminance boost: 0.0 = no emission.
    pub emissive: f32,
    /// Specular reflection intensity: 0.0 = completely matte/no highlights, 1.0 = full physical specularity.
    pub specular: f32,
    /// Subsurface scattering color `[r, g, b, a]` in `[0.0, 1.0]`. Alpha `> 0.0` enables subsurface scattering.
    pub subsurface: [f32; 4],
    /// Subsurface mean free path / scatter spread radius (0.0 = shallow rim scatter, 1.0 = deep volumetric diffusion & edge penetration).
    pub subsurface_radius: f32,
    /// 3D Meniscus Bevel intensity: 0.0 = completely flat 2D surface, 1.0 = full physical 3D curved meniscus.
    pub bevel: f32,
    /// Clearcoat lacquer layer weight: 0.0 = no clearcoat, 1.0 = full physical clearcoat gloss.
    pub clearcoat: f32,
    /// Velvet/cloth microfiber grazing-angle rim scatter: 0.0 = no sheen, 1.0 = full sheen.
    pub sheen: f32,
}

/// Procedural material effects (e.g. interactive ripples, viscosity).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct MaterialEffects {
    /// Interactive concentric water wave ripples (`elements.wgsl`).
    #[serde(default)]
    pub ripple: bool,
    /// Fluid viscosity: 0.05 = water/ripples, 0.45 = standard fluid, 0.95 = viscous oil/honey.
    #[serde(default)]
    pub viscosity: Option<f32>,
}

impl MaterialEffects {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn ripple(viscosity: f32) -> Self {
        Self {
            ripple: true,
            viscosity: Some(viscosity),
        }
    }
}

/// Backward-compatible type alias for [`PhysicalMaterial`].
pub type PrincipledBsdf = PhysicalMaterial;

impl Default for PhysicalMaterial {
    fn default() -> Self {
        Self {
            roughness: 0.0,
            ior: 1.0,
            transmission: 0.0,
            dispersion: 0.0,
            metallic: 0.0,
            emissive: 0.0,
            specular: 1.0,
            subsurface: [0.0; 4],
            subsurface_radius: 0.0,
            bevel: 1.0,
            clearcoat: 0.0,
            sheen: 0.0,
        }
    }
}

impl PhysicalMaterial {
    pub fn solid() -> Self {
        Self::default()
    }

    pub fn glass(ior: f32, dispersion: f32, roughness: f32) -> Self {
        Self {
            roughness: roughness.clamp(0.0, 1.0),
            ior: if ior >= 1.0 { ior } else { 1.50 },
            transmission: 1.0,
            dispersion: dispersion.max(0.0),
            metallic: 0.0,
            emissive: 0.0,
            specular: 1.0,
            subsurface: [0.0; 4],
            subsurface_radius: 0.0,
            bevel: 1.0,
            clearcoat: 0.0,
            sheen: 0.0,
        }
    }

    pub fn liquid(ior: f32, dispersion: f32, roughness: f32) -> Self {
        Self {
            roughness: roughness.clamp(0.0, 1.0),
            ior: if ior >= 1.0 { ior } else { 1.38 },
            transmission: 1.0,
            dispersion: dispersion.max(0.0),
            metallic: 0.0,
            emissive: 0.0,
            specular: 1.0,
            subsurface: [0.0; 4],
            subsurface_radius: 0.0,
            bevel: 1.0,
            clearcoat: 0.0,
            sheen: 0.0,
        }
    }

    pub fn acrylic(roughness: f32) -> Self {
        Self {
            roughness: roughness.clamp(0.0, 1.0),
            ior: 1.08,
            transmission: 0.52,
            dispersion: 0.0,
            metallic: 0.0,
            emissive: 0.0,
            specular: 0.35,
            subsurface: [0.0; 4],
            subsurface_radius: 0.0,
            bevel: 1.0,
            clearcoat: 0.0,
            sheen: 0.0,
        }
    }

    pub fn metal(roughness: f32) -> Self {
        Self {
            roughness: roughness.clamp(0.0, 1.0),
            ior: 1.0,
            transmission: 0.0,
            dispersion: 0.0,
            metallic: 1.0,
            emissive: 0.0,
            specular: 1.0,
            subsurface: [0.0; 4],
            subsurface_radius: 0.0,
            bevel: 1.0,
            clearcoat: 0.0,
            sheen: 0.0,
        }
    }

    pub fn plastic(roughness: f32) -> Self {
        Self {
            roughness: roughness.clamp(0.0, 1.0),
            ior: 1.52,
            transmission: 0.0,
            dispersion: 0.0,
            metallic: 0.0,
            emissive: 0.0,
            specular: 1.0,
            subsurface: [0.0; 4],
            subsurface_radius: 0.0,
            bevel: 0.85,
            clearcoat: 0.95,
            sheen: 0.0,
        }
    }

    pub fn candle(roughness: f32) -> Self {
        Self {
            roughness: roughness.clamp(0.25, 0.60),
            ior: 1.44,
            transmission: 0.5,
            dispersion: 0.0,
            metallic: 0.0,
            emissive: 0.0,
            specular: 0.1,
            subsurface: [0.98, 0.75, 0.14, 0.92],
            subsurface_radius: 0.65,
            bevel: 1.0,
            clearcoat: 0.0,
            sheen: 0.0,
        }
    }

    pub fn with_subsurface(mut self, color: [f32; 4], radius: f32) -> Self {
        self.subsurface = [
            color[0].clamp(0.0, 1.0),
            color[1].clamp(0.0, 1.0),
            color[2].clamp(0.0, 1.0),
            color[3].clamp(0.0, 1.0),
        ];
        self.subsurface_radius = radius.clamp(0.0, 1.0);
        self
    }

    pub fn with_bevel(mut self, bevel: f32) -> Self {
        self.bevel = bevel.clamp(0.0, 1.0);
        self
    }

    pub fn with_clearcoat(mut self, clearcoat: f32) -> Self {
        self.clearcoat = clearcoat.clamp(0.0, 1.0);
        self
    }

    pub fn with_sheen(mut self, sheen: f32) -> Self {
        self.sheen = sheen.clamp(0.0, 1.0);
        self
    }

    pub fn with_emissive(mut self, emissive: f32) -> Self {
        self.emissive = emissive.max(0.0);
        self
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.transmission > 0.0
            || self.metallic > 0.0
            || self.ior > 1.0
            || self.roughness > 0.0
            || self.subsurface[3] > 0.0
            || (self.specular - 1.0).abs() > 0.001
            || self.emissive > 0.0
            || self.clearcoat > 0.0
            || self.sheen > 0.0
            || (self.bevel - 1.0).abs() > 0.001
    }

    /// Returns true only when the material requires sampling or blurring the scene backdrop
    /// behind the shape (optical glass transmission, frosted acrylic, or subsurface scattering).
    /// Opaque materials (metallic, glossy plastic) return false and skip Pass A.
    #[inline]
    pub fn needs_backdrop(&self) -> bool {
        self.transmission > 0.001 || self.subsurface[3] > 0.001 || self.specular < 0.0
    }

    #[inline]
    pub fn to_param_vec4(&self) -> [f32; 4] {
        let trans = self.transmission.clamp(0.0, 1.0);
        let bev = self.bevel.clamp(0.0, 1.0);
        let packed_trans = if (bev - 1.0).abs() > 0.001 {
            let bev_q = (bev * 1000.0).round() * 2.0 + 2.0;
            bev_q + trans * 0.999
        } else {
            trans
        };

        let ior_val = if self.ior >= 1.0 { self.ior } else { 1.0 };
        let sheen_val = self.sheen.clamp(0.0, 1.0);
        let packed_ior = if sheen_val > 0.0001 {
            let sheen_q = (sheen_val * 1000.0).round() * 2.0 + 10.0;
            let ior_norm = ((ior_val.min(3.5) - 1.0) / 2.5) * 0.999;
            sheen_q + ior_norm
        } else {
            ior_val
        };

        let disp = self.dispersion.clamp(0.0, 0.95);
        let sss_weight = self.subsurface[3].clamp(0.0, 1.0);
        let packed_disp = if sss_weight > 0.0001 {
            let sss_q = (sss_weight * 1000.0).round() * 2.0;
            sss_q + disp
        } else {
            disp
        };

        let rough = self.roughness.clamp(0.0, 1.0);
        let packed_rough = if self.subsurface_radius > 0.0001 {
            let rad_q = (self.subsurface_radius.clamp(0.0, 1.0) * 1000.0).round() * 2.0;
            rad_q + rough.min(0.999)
        } else {
            rough
        };

        [packed_trans, packed_ior, packed_disp, packed_rough]
    }

    #[inline]
    pub fn to_param_vec4_ext(&self) -> [f32; 4] {
        let metal = self.metallic.clamp(0.0, 1.0);
        let cc = self.clearcoat.clamp(0.0, 1.0);
        let packed_metal = if cc > 0.0001 {
            let cc_q = (cc * 1000.0).round() * 2.0 + 2.0;
            cc_q + metal * 0.999
        } else {
            metal
        };

        let spec = self.specular;
        let emiss = self.emissive.clamp(0.0, 2.0);
        let packed_spec = if emiss > 0.0001 && spec >= 0.0 {
            let emiss_q = (emiss * 1000.0).round() * 2.0 + 10.0;
            let spec_norm = (spec.min(2.0) / 2.0) * 0.999;
            emiss_q + spec_norm
        } else {
            spec
        };

        [packed_metal, packed_spec, 0.0, 0.0]
    }
}
