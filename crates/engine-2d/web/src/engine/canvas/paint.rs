use splash2d_core::{
    engine::material::PrincipledBsdf,
    gfx::gradient::{LinearGradient, RadialGradient},
};

/// Explicit Canvas 2D surface styling mode replacing negative-specular magic sentinels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SurfaceMode {
    Embossed = 0,
    Sunken = 1,
}

impl SurfaceMode {
    #[inline]
    pub fn as_f32(self) -> f32 {
        (self as u8) as f32
    }
}

/// Canvas 2D `ctx.lineCap` options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

impl LineCap {
    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Butt => "butt",
            Self::Round => "round",
            Self::Square => "square",
        }
    }
}

/// Canvas 2D `ctx.lineJoin` options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

impl LineJoin {
    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Miter => "miter",
            Self::Round => "round",
            Self::Bevel => "bevel",
        }
    }
}

/// Canvas 2D `ctx.globalCompositeOperation` blend modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    SourceOver,
    Multiply,
    Screen,
    Overlay,
    Lighten,
    Darken,
    Lighter,
}

impl BlendMode {
    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SourceOver => "source-over",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Lighten => "lighten",
            Self::Darken => "darken",
            Self::Lighter => "lighter",
        }
    }
}

/// Typed Canvas 2D fill paint source.
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasPaint {
    Solid([f32; 4]),
    LinearGradient(LinearGradient),
    RadialGradient(RadialGradient),
}

/// Typed descriptor for physical/embossed/sunken/gradient rectangular surfaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialSurfaceDesc {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub transmission: f32,
    pub ior: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub specular: f32,
    pub subsurface_alpha: f32,
    pub subsurface_radius: f32,
    pub mode: SurfaceMode,
    pub stroke_width: f32,
    pub fill: [f32; 4],
    pub stroke: [f32; 4],
}

impl MaterialSurfaceDesc {
    #[allow(clippy::too_many_arguments)]
    pub fn from_bsdf(
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        stroke_width: f32,
        fill: [f32; 4],
        stroke: [f32; 4],
        mat: PrincipledBsdf,
    ) -> Self {
        let mode = if mat.specular < 0.0 {
            SurfaceMode::Sunken
        } else {
            SurfaceMode::Embossed
        };
        let specular = if mat.specular < 0.0 {
            (-mat.specular - 0.01).max(0.0)
        } else {
            mat.specular
        };
        Self {
            x,
            y,
            width,
            height,
            radius,
            transmission: mat.transmission,
            ior: mat.ior,
            roughness: mat.roughness,
            metallic: mat.metallic,
            specular,
            subsurface_alpha: mat.subsurface[3],
            subsurface_radius: mat.subsurface_radius,
            mode,
            stroke_width,
            fill,
            stroke,
        }
    }
}
