// =========================================================================
// Elemental Effects Shading Engine (elements.wgsl)
// Separate WebGPU Fragment Pipeline for interactive liquid & elemental physics:
// - 3-slot concentric water wave ripple superposition (wave0, wave1, wave2)
// - Full isotropic SDF rounded-box meniscus bevel & analytical normals
// - Snell's Law surface refraction + Cauchy chromatic dispersion
// - GGX microfacet specular reflection + caustic ripple crest luminescence
// =========================================================================

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) side: f32, // Used for texture_type: 0.0=None, 1.0=Text, 2.0=Image
    @location(3) local_uv: vec2<f32>,
    @location(4) scale: vec2<f32>,
    @location(5) @interpolate(flat) shape_index: u32,
};

struct MaterialUniform {
    optical: vec4<f32>,    // [transmission, ior, dispersion, roughness]
    surface: vec4<f32>,    // [metallic, specular, emissive, bevel]
    volume: vec4<f32>,     // [subsurface_alpha, subsurface_radius, clearcoat, sheen]
    geometry: vec4<f32>,   // [width_px, height_px, corner_radius, aspect_ratio]
    subsurface: vec4<f32>, // [r, g, b, a] subsurface scattering color
};

struct ElementUniform {
    wave0: vec4<f32>,     // [start_time_ms, origin_x, origin_y, active]
    wave1: vec4<f32>,     // [start_time_ms, origin_x, origin_y, active]
    wave2: vec4<f32>,     // [start_time_ms, origin_x, origin_y, active]
    params: vec4<f32>,    // [ripple_enabled, viscosity, speed, frequency]
};

struct SceneUniforms {
    current_time: f32,
    screen_width: f32,
    screen_height: f32,
    _pad: f32,
    background_color: vec4<f32>,
};

@group(0) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(1)
var s_diffuse: sampler;

@group(1) @binding(1)
var<storage, read> materials: array<MaterialUniform>;

@group(1) @binding(2)
var<storage, read> elements: array<ElementUniform>;

@group(2) @binding(0)
var<uniform> scene: SceneUniforms;

@group(3) @binding(0)
var t_backdrop: texture_2d<f32>;
@group(3) @binding(1)
var s_backdrop: sampler;

fn safe_pow(base: f32, exponent: f32) -> f32 {
    return pow(max(0.00001, base), exponent);
}

struct WaveContribution {
    slope_2d: vec2<f32>,
    height: f32,
    energy: f32,
};

/// Evaluates a single concentric water wave packet originating at `wave.yz` (`[-1, 1]` relative to center)
fn eval_water_wave(
    wave: vec4<f32>,
    p: vec2<f32>,
    half_size_px: vec2<f32>,
    current_time_ms: f32,
    duration_s: f32,
    speed: f32,
    freq: f32,
    visc: f32,
) -> WaveContribution {
    var out: WaveContribution;
    out.slope_2d = vec2<f32>(0.0, 0.0);
    out.height = 0.0;
    out.energy = 0.0;

    if (wave.w < 0.5) {
        return out;
    }

    let elapsed_ms = select(0.0, current_time_ms - wave.x, wave.x >= 0.0);
    let elapsed_s = elapsed_ms * 0.001;
    if (elapsed_s < 0.0 || elapsed_s >= duration_s) {
        return out;
    }

    let origin_px = wave.yz * half_size_px;
    let to_pixel = p - origin_px;
    let dist = length(to_pixel);
    let dir = select(vec2<f32>(0.0, 1.0), to_pixel / max(0.001, dist), dist > 0.001);

    // Expanding viscous wave packet
    let wave_front = elapsed_s * speed;
    let delta = dist - wave_front;
    let packet_width = mix(18.0, 38.0, visc) + elapsed_s * mix(22.0, 8.0, visc);
    let envelope = exp(-(delta * delta) / (2.0 * packet_width * packet_width));

    // Viscous damping rate: higher viscosity dampens kinetic oscillation faster
    let damping_rate = mix(1.6, 4.2, visc);
    let time_decay = exp(-elapsed_s * damping_rate) * (1.0 - smoothstep(duration_s * 0.65, duration_s, elapsed_s));

    // Smooth viscous wave oscillation: primary wave + gentle harmonic
    let phase = delta * freq;
    let wave_h = (sin(phase) * 0.80 + sin(phase * 1.6 - 0.4) * 0.20) * envelope * time_decay;
    let d_wave = (cos(phase) * 0.80 + cos(phase * 1.6 - 0.4) * 0.32) * freq * envelope * time_decay;

    // Central impact drop ring during initial 220ms (smoothly attenuated by viscosity)
    let drop_env = exp(-dist * dist / 500.0) * exp(-elapsed_s * mix(7.0, 14.0, visc)) * sin(elapsed_s * 18.0) * (1.0 - visc * 0.6);

    out.height = wave_h * 0.85 + drop_env * 0.20;

    // Smooth, realistic optical slope (no violent normal tilt spikes)
    let slope_scale = mix(8.5, 3.2, visc);
    out.slope_2d = dir * (d_wave * slope_scale - (dist / 400.0) * drop_env * 0.20);
    out.energy = envelope * time_decay;
    return out;
}

@fragment
fn fs_elements(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);
    var base_color = in.color;
    if (in.side > 1.5) {
        base_color = vec4<f32>(tex_color.rgb, tex_color.a * in.color.a);
    } else if (in.side > 0.5) {
        base_color = vec4<f32>(in.color.rgb, in.color.a * tex_color.a);
    }

    let mat = materials[in.shape_index];
    let elem = elements[in.shape_index];

    let transmission = mat.optical.x;
    let ior = max(1.15, mat.optical.y);
    let dispersion = mat.optical.z;
    let roughness = mat.optical.w;

    let metallic = mat.surface.x;
    let raw_spec = mat.surface.y;
    let emission = mat.surface.z;
    let bevel = mat.surface.w;
    let sss_alpha = mat.volume.x;
    let subsurface_radius = mat.volume.y;
    let clearcoat = mat.volume.z;
    let sheen = mat.volume.w;
    let sss_color = mat.subsurface.rgb;
    let subsurface = select(0.0, sss_alpha * max(0.15, subsurface_radius), sss_alpha > 0.001);
    let specular_weight = select(max(0.0, -raw_spec - 0.01), raw_spec, raw_spec >= 0.0);

    // 1. Isotropic rounded-box SDF & 3D meniscus bevel geometry
    let base_size = select(vec2<f32>(100.0, 100.0), mat.geometry.xy, mat.geometry.x > 0.1);
    let size_px = max(vec2<f32>(1.0, 1.0), base_size * in.scale);
    let half_size_px = size_px * 0.5;

    let corner_r_px = mat.geometry.z * size_px.y;
    let r = clamp(corner_r_px, 0.0, min(half_size_px.x, half_size_px.y));

    // Fragment position in screen-aligned isotropic pixels relative to center
    let p = vec2<f32>(in.local_uv.x, -in.local_uv.y) * size_px;
    let q = abs(p) - half_size_px + vec2<f32>(r, r);
    let max_q = max(q, vec2<f32>(0.0, 0.0));
    let len_max_q = length(max_q);
    let dist_to_boundary = len_max_q + min(max(q.x, q.y), 0.0) - r;
    let edge_dist = max(0.0, -dist_to_boundary);

    let max_bevel_for_corner = select(12.0, max(6.0, r * 0.70), r > 0.001);
    let bevel_width = clamp(max_bevel_for_corner * bevel, 0.0, 15.0);
    let b_factor = select(0.0, clamp(1.0 - (edge_dist / max(0.001, bevel_width)), 0.0, 1.0), bevel_width > 0.05);
    let b_smooth = smoothstep(0.0, 1.0, b_factor) * clamp(bevel, 0.0, 1.0);

    var n_2d = vec2<f32>(0.0, 0.0);
    if (len_max_q > 0.0001) {
        n_2d = (max_q / len_max_q) * sign(p);
    } else if (q.x > q.y) {
        n_2d = vec2<f32>(sign(p.x), 0.0);
    } else {
        n_2d = vec2<f32>(0.0, sign(p.y));
    }

    // 2. Superpose up to 3 interactive click water waves + boundary reflection damping
    // elem.params: [ripple_enabled, viscosity, speed_override, frequency_override]
    let ripple_enabled = elem.params.x > 0.5;
    let visc = clamp(select(0.45, elem.params.y, elem.params.y > 0.005), 0.05, 0.98);
    let duration_s = mix(1.8, 0.85, visc);
    let speed = select(mix(190.0, 75.0, visc), elem.params.z, elem.params.z > 1.0);
    let freq = select(mix(0.13, 0.045, visc), elem.params.w, elem.params.w > 0.001);

    var wave_slope_2d = vec2<f32>(0.0, 0.0);
    var wave_height = 0.0;
    var wave_energy = 0.0;

    if (ripple_enabled) {
        let w0 = eval_water_wave(elem.wave0, p, half_size_px, scene.current_time, duration_s, speed, freq, visc);
        let w1 = eval_water_wave(elem.wave1, p, half_size_px, scene.current_time, duration_s, speed, freq, visc);
        let w2 = eval_water_wave(elem.wave2, p, half_size_px, scene.current_time, duration_s, speed, freq, visc);

        wave_slope_2d = w0.slope_2d + w1.slope_2d + w2.slope_2d;
        wave_height = w0.height + w1.height + w2.height;
        wave_energy = clamp(w0.energy + w1.energy + w2.energy, 0.0, 1.5);
    }

    // Combine meniscus rim normal with dynamic water wave slope
    let bevel_xy = n_2d * b_smooth;
    let combined_xy = bevel_xy + wave_slope_2d * 0.55;
    let nz = sqrt(max(0.04, 1.0 - min(0.96, dot(combined_xy, combined_xy))));
    let normal = normalize(vec3<f32>(combined_xy, nz));

    // 3. Snell's Law Refraction & Prismatic Cauchy Chromatic Dispersion on Backdrop
    let screen_dim = max(vec2<f32>(1.0, 1.0), vec2<f32>(scene.screen_width, scene.screen_height));
    let screen_uv = in.clip_position.xy / screen_dim;

    let bevel_deflect_px = -n_2d * safe_pow(b_smooth, 1.2) * ((ior - 1.0) * 16.0);
    let lens_radius = min(half_size_px.x, half_size_px.y);
    let center_offset = clamp(p / max(1.0, lens_radius), vec2<f32>(-1.0), vec2<f32>(1.0));
    let center_distort_px = -center_offset * length(center_offset) * ((ior - 1.0) * 1.5);
    let wave_deflect_px = wave_slope_2d * ((ior - 1.0) * 24.0 + 12.0);

    let total_deflect_px = bevel_deflect_px + center_distort_px + wave_deflect_px;
    let total_refract = total_deflect_px / screen_dim;

    let eff_dispersion = dispersion + wave_energy * 0.06;
    let chrom_dir = select(n_2d, normalize(total_deflect_px + vec2<f32>(0.001)), length(total_deflect_px) > 0.01);
    let chrom_shift = (chrom_dir * (eff_dispersion * 22.0) + total_deflect_px * (eff_dispersion * 2.2)) / screen_dim;

    var refracted_bg: vec3<f32>;
    if (length(chrom_shift) < 0.0005) {
        let uv_g = clamp(screen_uv + total_refract, vec2<f32>(0.001), vec2<f32>(0.999));
        refracted_bg = textureSampleLevel(t_backdrop, s_backdrop, uv_g, 0.0).rgb;
    } else {
        let uv_r = clamp(screen_uv + total_refract - chrom_shift, vec2<f32>(0.001), vec2<f32>(0.999));
        let uv_g = clamp(screen_uv + total_refract, vec2<f32>(0.001), vec2<f32>(0.999));
        let uv_b = clamp(screen_uv + total_refract + chrom_shift, vec2<f32>(0.001), vec2<f32>(0.999));

        let bg_r = textureSampleLevel(t_backdrop, s_backdrop, uv_r, 0.0).r;
        let bg_g = textureSampleLevel(t_backdrop, s_backdrop, uv_g, 0.0).g;
        let bg_b = textureSampleLevel(t_backdrop, s_backdrop, uv_b, 0.0).b;
        refracted_bg = vec3<f32>(bg_r, bg_g, bg_b);
    }

    // 4. Beer-Lambert Liquid Volume Absorption, Subsurface Color Scatter & Environment Rim Reflection
    let optical_depth = 1.0 / max(0.2, normal.z);
    let tint_color = max(vec3<f32>(0.02), base_color.rgb);
    let absorption = exp(-(vec3<f32>(1.0) - tint_color) * optical_depth * (0.35 * (1.0 - roughness)));
    let clear_transmitted = refracted_bg * absorption;
    let sss_filter = mix(base_color.rgb, sss_color, clamp(0.45 + subsurface_radius * 0.45, 0.0, 1.0));
    let sss_transmitted = refracted_bg * sss_filter;
    let transmitted_light = mix(clear_transmitted, sss_transmitted, subsurface);

    let dielectric_f0 = safe_pow((ior - 1.0) / (ior + 1.0), 2.0);
    let f0 = mix(vec3<f32>(dielectric_f0), base_color.rgb, metallic);
    let cos_theta = clamp(normal.z, 0.0, 1.0);
    let fresnel = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * safe_pow(1.0 - cos_theta, 5.0);

    let light_dir = normalize(vec3<f32>(-0.45, -0.75, 0.65));
    let view_dir = vec3<f32>(0.0, 0.0, 1.0);
    let n_dot_l = max(0.0, dot(normal, light_dir));
    let ambient_occlusion = smoothstep(0.0, 1.8, edge_dist);
    var surface_body = base_color.rgb * (n_dot_l * 0.72 + 0.28) * mix(0.72, 1.0, ambient_occlusion);
    if (subsurface > 0.001) {
        let wrap_ndl = max(0.0, (dot(normal, light_dir) + subsurface_radius) / (1.0 + subsurface_radius));
        let edge_scatter = b_smooth * (0.45 + 0.55 * subsurface_radius);
        let sss_radiance = sss_color * (wrap_ndl * 0.68 + edge_scatter * 0.52 + 0.22);
        let sss_body_mix = clamp(subsurface * (0.35 + subsurface_radius * 0.50), 0.0, 0.85);
        surface_body = mix(surface_body, sss_radiance, sss_body_mix);
    }

    let env_bg = scene.background_color.rgb;
    var env_refl = env_bg;
    if b_smooth > 0.01 {
        let refl_offset_px = n_2d * (edge_dist + 4.0 + b_smooth * 40.0) + wave_slope_2d * 20.0;
        let refl_uv = clamp(screen_uv + refl_offset_px / screen_dim, vec2<f32>(0.001), vec2<f32>(0.999));
        let backdrop_sample = textureSampleLevel(t_backdrop, s_backdrop, refl_uv, 0.0).rgb;
        env_refl = mix(env_bg, backdrop_sample, 0.5);
    }
    let total_env_reflection = env_refl * fresnel;

    // 5. GGX Specular Microfacets + Ripple Crest Caustic Highlights
    let half_vec = normalize(light_dir + view_dir);
    let n_dot_h = max(0.0, dot(normal, half_vec));
    let alpha = max(0.02, roughness * roughness);
    let alpha_sq = alpha * alpha;
    let d_denom = (n_dot_h * n_dot_h * (alpha_sq - 1.0) + 1.0);
    let ggx_spec = alpha_sq / max(0.0001, 3.14159 * d_denom * d_denom);

    let n_rim_dot = max(0.0, dot(n_2d, normalize(vec2<f32>(-0.45, -0.75))));
    let bevel_catch = n_rim_dot * safe_pow(b_smooth, 1.2) * 0.60 * (1.0 - roughness * 0.4);
    let spec_gleam = vec3<f32>(1.0) * (ggx_spec * 0.28 + bevel_catch) * specular_weight;

    // Smooth, physical liquid surface shimmer (no harsh black trough shadows or blinding white bands)
    let spec_catch = safe_pow(max(0.0, dot(normal, half_vec)), mix(32.0, 16.0, visc)) * wave_energy * mix(0.65, 0.35, visc);
    let crest_glint = smoothstep(0.15, 0.65, wave_height) * wave_energy * mix(0.40, 0.20, visc);
    let wave_caustic = vec3<f32>(0.4, 0.85, 1.0) * (spec_catch + crest_glint);

    let effective_transmission = clamp(transmission * (1.0 - metallic), 0.0, 1.0);
    var final_rgb = surface_body * (1.0 - effective_transmission) + transmitted_light * effective_transmission;
    final_rgb = final_rgb * (vec3<f32>(1.0) - fresnel) + spec_gleam + total_env_reflection + wave_caustic;

    if (sheen > 0.001) {
        let sheen_edge = safe_pow(max(1.0 - cos_theta, b_smooth * 0.95), 2.2);
        let sheen_tint = mix(vec3<f32>(1.0), base_color.rgb, 0.5);
        final_rgb += sheen * sheen_edge * sheen_tint * 0.85;
    }

    if (clearcoat > 0.001) {
        let cc_fresnel = 0.04 + 0.96 * safe_pow(max(1.0 - cos_theta, b_smooth * 0.85), 2.8);
        let cc_spec = safe_pow(n_dot_h, 48.0) * 0.45 + bevel_catch * 0.8;
        final_rgb = final_rgb * (1.0 - clearcoat * cc_fresnel * 0.5) + (vec3<f32>(cc_spec) + env_refl * cc_fresnel * 0.5) * clearcoat;
    }

    if (emission > 0.001) {
        final_rgb += base_color.rgb * emission;
    }

    let final_alpha = clamp(
        mix(base_color.a, 1.0, effective_transmission * 1.8) + max(fresnel.r, max(fresnel.g, fresnel.b)) * 0.45 + wave_energy * 0.25,
        base_color.a,
        1.0
    );

    return vec4<f32>(clamp(final_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), final_alpha);
}
