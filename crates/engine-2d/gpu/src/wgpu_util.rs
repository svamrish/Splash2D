use splash2d_core::gfx::color::Color;
use splash2d_core::math::norm::n32;

pub fn to_wgpu_color(color: Color) -> wgpu::Color {
    let float_color = color.to_float_array();
    wgpu::Color {
        r: float_color[0] as f64,
        g: float_color[1] as f64,
        b: float_color[2] as f64,
        a: float_color[3] as f64,
    }
}

pub fn ndc_x(x: n32) -> f32 {
    (x.value * 2.0) - 1.0
}

pub fn ndc_y(y: n32) -> f32 {
    1.0 - (y.value * 2.0)
}

pub fn ndc(x: n32, y: n32) -> [f32; 2] {
    [ndc_x(x), ndc_y(y)]
}
