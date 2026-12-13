struct BlurUniforms {
    direction: vec2<f32>,
    radius: f32,
    _pad: f32,
};

@group(0) @binding(0) var t_input: texture_2d<f32>;
@group(0) @binding(1) var s_input: sampler;
@group(1) @binding(0) var<uniform> blur: BlurUniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_quad(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    out.position = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

@fragment
fn fs_blur(in: VertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(t_input));
    let r = max(blur.radius, 0.5);
    
    // Smooth dual-lobe Gaussian + Exponential falloff
    let sigma = max(r * 0.5, 0.75);
    let inv_two_sigma_sq = 1.0 / (2.0 * sigma * sigma);
    let inv_exp_sigma = 1.0 / (sigma * 1.4);
    
    // Reconstruct contiguous texels using hardware bilinear filtering.
    // Each tap k evaluates two consecutive integer texels: (2k - 1) and (2k).
    // The exact sub-texel offset blends both with zero holes or checkerboard artifacts.
    let max_dist = min(r * 1.6, 128.0);
    let num_taps = clamp(u32(ceil(max_dist * 0.5)), 1u, 64u);
    
    var color_acc = textureSample(t_input, s_input, in.uv);
    var weight_acc = 1.0;
    
    let texel_step = blur.direction / dims;
    let exp_step = exp(-inv_exp_sigma);
    var e_curr = exp_step; // d1 for k=1 is 1.0, so exp(-1.0 * inv_exp_sigma) = exp_step
    
    // Smoothly transition from 100% pure Gaussian for subtle shadows (r <= 2.5)
    // to 30% exponential dispersion for radiant atmospheric glows (r >= 8.0)
    let exp_mix = clamp((r - 2.5) / 5.5, 0.0, 0.30);
    let g_mix = 1.0 - exp_mix;
    
    for (var k = 1u; k <= num_taps; k = k + 1u) {
        let d1 = f32(2u * k - 1u);
        let d2 = f32(2u * k);
        
        let g1 = exp(-(d1 * d1) * inv_two_sigma_sq);
        let e1 = e_curr;
        let e2 = e1 * exp_step;
        e_curr = e2 * exp_step; // prepare for next iteration's d1
        
        let w1 = g_mix * g1 + exp_mix * e1;
        let g2 = exp(-(d2 * d2) * inv_two_sigma_sq);
        let w2 = g_mix * g2 + exp_mix * e2;
        
        let W = w1 + w2;
        if (W < 0.0001) {
            break;
        }
        
        // Hardware bilinear interpolation offset between adjacent texels d1 and d2
        let offset = d1 + (w2 / W);
        let uv_offset = texel_step * offset;
        
        color_acc += textureSample(t_input, s_input, in.uv + uv_offset) * W;
        color_acc += textureSample(t_input, s_input, in.uv - uv_offset) * W;
        weight_acc += 2.0 * W;
    }
    
    return color_acc / weight_acc;
}

@fragment
fn fs_composite(in: VertexOutput) -> @location(0) vec4<f32> {
    let s = textureSample(t_input, s_input, in.uv);
    // Incandescent radiance boost: creates rich, luminous neon aura
    let radiance = 1.25;
    return vec4<f32>(s.rgb * radiance, min(1.0, s.a * radiance));
}
