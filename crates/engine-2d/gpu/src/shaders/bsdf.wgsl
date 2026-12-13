// =========================================================================
// Physical Principled BSDF Shading Engine
// Pure physically-based shading model for 2D vector elements.
// Snell Refraction, Optical Convex Lens Distortion, Cauchy Prismatic Dispersion,
// Multi-Tap Frosted Vogel Disk Backdrop Blur, Beer-Lambert Optical Absorption,
// Volumetric Subsurface Scattering, GGX Specular Microfacets & Schlick Fresnel.
// =========================================================================

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) side: f32, // Used for texture_type: 0.0=None, 1.0=Text, 2.0=Image
    @location(3) local_uv: vec2<f32>,
    @location(4) scale: vec2<f32>,
    @interpolate(flat)
    @location(5) shape_index: u32,
}

struct SceneUniforms {
    current_time: f32,
    screen_width: f32,
    screen_height: f32,
    _pad: f32,
    background_color: vec4<f32>,
}

struct MaterialUniform {
    optical: vec4<f32>, // [transmission, ior, dispersion, roughness]
    surface: vec4<f32>, // [metallic, specular, emissive, bevel]
    volume: vec4<f32>, // [subsurface_alpha, subsurface_radius, clearcoat, sheen]
    geometry: vec4<f32>, // [width_px, height_px, corner_radius, aspect_ratio]
    subsurface: vec4<f32>, // [r, g, b, a] subsurface scattering color
}

@group(0) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(1)
var s_diffuse: sampler;

@group(1) @binding(1)
var<storage, read> materials: array<MaterialUniform>;

@group(2) @binding(0)
var<uniform> scene: SceneUniforms;

@group(3) @binding(0)
var t_backdrop: texture_2d<f32>;
@group(3) @binding(1)
var s_backdrop: sampler;

fn safe_pow(base: f32, exponent: f32) -> f32 {
    return pow(max(0.00001, base), exponent);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn interleaved_gradient_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(0.06711056 * p.x + 0.00583715 * p.y));
}

/// Evaluated isotropic surface geometry, signed distance boundary, and normals.
struct BsdfGeometry {
    size_px: vec2<f32>,
    half_size_px: vec2<f32>,
    p: vec2<f32>,
    edge_dist: f32,
    bevel_width: f32,
    b_smooth: f32,
    b_tilt: f32,
    n_2d: vec2<f32>,
    normal: vec3<f32>,
}

/// 1. Geometry & SDF Evaluation
fn bsdf_eval_geometry(
    in: VertexOutput,
    mat: MaterialUniform,
    acrylic_frost: f32,
    is_sunken: f32,
    bevel: f32,
    metallic: f32,
    transmission: f32,
) -> BsdfGeometry {
    var geo: BsdfGeometry;
    let base_size = select(vec2<f32>(100.0, 100.0), mat.geometry.xy, mat.geometry.x > 0.1);
    geo.size_px = max(vec2<f32>(1.0, 1.0), base_size * in.scale);
    geo.half_size_px = geo.size_px * 0.5;

    // True physical corner radius in pixels (ratio * height)
    let corner_r_px = mat.geometry.z * geo.size_px.y;
    let r = clamp(corner_r_px, 0.0, min(geo.half_size_px.x, geo.half_size_px.y));

    // Fragment position in screen-aligned isotropic physical pixels relative to shape center:
    // +x is right (towards right edge), +y is down (towards bottom edge, matching screen_uv)
    geo.p = vec2<f32>(in.local_uv.x, -in.local_uv.y) * geo.size_px;

    // Exact Inigo Quilez Signed Distance to Rounded Box Boundary in isotropic pixels
    let q = abs(geo.p) - geo.half_size_px + vec2<f32>(r, r);
    let max_q = max(q, vec2<f32>(0.0, 0.0));
    let len_max_q = length(max_q);
    let dist_to_boundary = len_max_q + min(max(q.x, q.y), 0.0) - r;
    geo.edge_dist = max(0.0, -dist_to_boundary);

    // Uniform Meniscus Bevel Width in physical pixels (follows the true corner curve and bevel factor)
    // Generous physical bevel width:
    // Glass: deep, curved meniscus pillow profile up to 15px
    let max_bevel_for_corner = select(12.0, max(6.0, r * 0.70), r > 0.001);
    let glass_bevel_w = clamp(max_bevel_for_corner * bevel, 0.0, 15.0);
    // Sharp CNC chamfer: bold, pronounced industrial chamfer rim up to 11.5px
    let sharp_chamfer_w = clamp(select(9.0, max(5.0, r * 0.58), r > 0.001) * bevel, 0.0, 11.5);
    geo.bevel_width = mix(glass_bevel_w, sharp_chamfer_w, metallic);

    let b_factor = select(
            0.0,
            clamp(1.0 - (geo.edge_dist / max(0.001, geo.bevel_width)), 0.0, 1.0),
            geo.bevel_width > 0.05,
        );

    // Smooth rounded meniscus S-curve for glass/acrylic
    let glass_smooth = smoothstep(0.0, 1.0, b_factor) * clamp(bevel, 0.0, 1.0);

    // Precision sharp CNC chamfer facet:
    // Planar 45-degree angled facet (sin 45 deg = 0.7071) with a crisp 0.7px sub-pixel transition at the inner ridge
    let chamfer_facet = smoothstep(geo.bevel_width + 0.35, geo.bevel_width - 0.35, geo.edge_dist);
    let chamfer_smooth = chamfer_facet * clamp(bevel, 0.0, 1.0);
    let chamfer_tilt = chamfer_facet * 0.7071;

    geo.b_smooth = mix(glass_smooth, chamfer_smooth, metallic);

    // Edge profile selection: flat laser-cut 1.5px micro-chamfer for acrylic vs 3D meniscus vs sharp CNC chamfer
    let laser_chamfer = clamp(1.0 - (geo.edge_dist / 1.5), 0.0, 1.0) * 0.22;
    let glass_tilt = mix(glass_smooth, laser_chamfer, acrylic_frost * (1.0 - is_sunken));
    geo.b_tilt = mix(glass_tilt, chamfer_tilt, metallic * (1.0 - is_sunken));

    // Exact Outward-Pointing Normal Vector along straight edges and curved corner arcs
    geo.n_2d = vec2<f32>(0.0, 0.0);
    if len_max_q > 0.0001 {
        geo.n_2d = (max_q / len_max_q) * sign(geo.p);
    } else if q.x > q.y {
        geo.n_2d = vec2<f32>(sign(geo.p.x), 0.0);
    } else {
        geo.n_2d = vec2<f32>(0.0, sign(geo.p.y));
    }

    // 3D pillow curvature for opaque dielectrics (e.g. injection-molded plastic buttons):
    // Subtle convex crowning across the face slopes outward towards edges and key light,
    // creating a rich, authentic glossy surface highlight across the button face.
    let pillow_strength = 0.20 * (1.0 - transmission) * (1.0 - metallic) * clamp(bevel, 0.0, 1.0) * (1.0 - is_sunken);
    let face_uv = clamp(geo.p / max(vec2<f32>(1.0, 1.0), geo.half_size_px), vec2<f32>(-1.0), vec2<f32>(1.0));
    let pillow_xy = face_uv * pillow_strength * (1.0 - geo.b_smooth);

    // Concave sunken wells invert the bevel normal inward (-n_2d)
    let combined_xy = select(geo.n_2d * geo.b_tilt + pillow_xy, -geo.n_2d * geo.b_tilt, is_sunken > 0.5);
    let nz = sqrt(max(0.04, 1.0 - min(0.96, dot(combined_xy, combined_xy))));
    geo.normal = normalize(vec3<f32>(combined_xy, nz));

    return geo;
}

/// 2. Optical Refraction & Backdrop Sampling: Cauchy Dispersion vs 24-Tap Vogel Disk Blur
fn bsdf_sample_refraction(
    in: VertexOutput,
    geo: BsdfGeometry,
    ior: f32,
    clarity: f32,
    is_transmissive: f32,
    is_sunken: f32,
    dispersion: f32,
    frost_factor: f32,
    subsurface_factor: f32,
    subsurface_radius: f32,
) -> vec3<f32> {
    let screen_dim = max(vec2<f32>(1.0, 1.0), vec2<f32>(scene.screen_width, scene.screen_height));
    let screen_uv = in.clip_position.xy / screen_dim;

    var total_refract = vec2<f32>(0.0, 0.0);
    let refract_sign = select(-1.0, 0.45, is_sunken > 0.5);
    let refract_strength = max(clarity * is_transmissive, is_sunken * 0.35);
    if ior > 1.001 && refract_strength > 0.01 {
        // Physical rim meniscus deflection along the curved normal
        let bevel_deflect_px = geo.n_2d * refract_sign * safe_pow(geo.b_smooth, 1.2)
            * ((ior - 1.0) * 16.0 * refract_strength);

        // Subtle isotropic center magnification (at most 1.5 pixels deflection)
        let lens_radius = min(geo.half_size_px.x, geo.half_size_px.y);
        let center_offset = clamp(geo.p / max(1.0, lens_radius), vec2<f32>(-1.0), vec2<f32>(1.0));
        let center_distort_px = center_offset * refract_sign * length(center_offset)
            * ((ior - 1.0) * 1.5 * refract_strength);

        let total_deflect_px = bevel_deflect_px + center_distort_px;
        total_refract = total_deflect_px / screen_dim;
    }

    let sss_blur_scale = mix(0.28, 1.22, subsurface_radius);
    let blur_amount = max(max(frost_factor, subsurface_factor * sss_blur_scale), is_sunken * 0.46);

    // Physical Cauchy chromatic dispersion offset along refraction angle and meniscus normal
    // Red wavelengths (lower IOR) bend less, Blue wavelengths (higher IOR) bend more
    let chrom_dir = select(
            geo.n_2d,
            normalize(total_refract * screen_dim + vec2<f32>(0.001)),
            length(total_refract) > 0.0001,
        );
    let chrom_shift_px = chrom_dir * (dispersion * 24.0 * refract_strength)
        + total_refract * screen_dim * (dispersion * 2.5);
    let chrom_shift = chrom_shift_px / screen_dim;

    let has_dispersion = length(chrom_shift) >= 0.0005;

    if blur_amount <= 0.01 {
        if !has_dispersion {
            let uv_g = clamp(screen_uv + total_refract, vec2<f32>(0.001), vec2<f32>(0.999));
            return textureSampleLevel(t_backdrop, s_backdrop, uv_g, 0.0).rgb;
        } else {
            let uv_r = clamp(
                    screen_uv + total_refract - chrom_shift,
                    vec2<f32>(0.001),
                    vec2<f32>(0.999),
                );
            let uv_g = clamp(screen_uv + total_refract, vec2<f32>(0.001), vec2<f32>(0.999));
            let uv_b = clamp(
                    screen_uv + total_refract + chrom_shift,
                    vec2<f32>(0.001),
                    vec2<f32>(0.999),
                );

            let bg_r = textureSampleLevel(t_backdrop, s_backdrop, uv_r, 0.0).r;
            let bg_g = textureSampleLevel(t_backdrop, s_backdrop, uv_g, 0.0).g;
            let bg_b = textureSampleLevel(t_backdrop, s_backdrop, uv_b, 0.0).b;
            return vec3<f32>(bg_r, bg_g, bg_b);
        }
    } else {
        // 24-tap Golden-Angle Vogel Disk Gaussian blur with per-pixel IGN rotation
        // Pre-computed Golden Angle recurrence: cos(2.39996323) = -0.73736882, sin(2.39996323) = 0.67549029
        let blur_radius_px = blur_amount * 44.0;
        let blur_uv_scale = vec2<f32>(blur_radius_px) / screen_dim;
        let rot_angle = interleaved_gradient_noise(in.clip_position.xy) * 6.2831853;
        var dir = vec2<f32>(cos(rot_angle), sin(rot_angle));
        let golden_cos = -0.73736882;
        let golden_sin = 0.67549029;

        var blurred_acc = vec3<f32>(0.0);
        var weight_sum = 0.0;
        for(var i = 0u; i < 24u; i = i + 1u) {
            let fi = f32(i);
            let t_norm = (fi + 0.5) / 24.0;
            let r_norm = sqrt(t_norm);
            let offset_uv = dir * r_norm * blur_uv_scale;
            let center_tap = screen_uv + total_refract + offset_uv;

            var tap_color: vec3<f32>;
            if !has_dispersion {
                let uv_center = clamp(center_tap, vec2<f32>(0.001), vec2<f32>(0.999));
                tap_color = textureSampleLevel(t_backdrop, s_backdrop, uv_center, 0.0).rgb;
            } else {
                let uv_r = clamp(center_tap - chrom_shift, vec2<f32>(0.001), vec2<f32>(0.999));
                let uv_g = clamp(center_tap, vec2<f32>(0.001), vec2<f32>(0.999));
                let uv_b = clamp(center_tap + chrom_shift, vec2<f32>(0.001), vec2<f32>(0.999));

                let r = textureSampleLevel(t_backdrop, s_backdrop, uv_r, 0.0).r;
                let g = textureSampleLevel(t_backdrop, s_backdrop, uv_g, 0.0).g;
                let b = textureSampleLevel(t_backdrop, s_backdrop, uv_b, 0.0).b;
                tap_color = vec3<f32>(r, g, b);
            }

            let w = exp(-2.0 * t_norm);
            blurred_acc += tap_color * w;
            weight_sum += w;

            dir = vec2<f32>(
                    dir.x * golden_cos - dir.y * golden_sin,
                    dir.x * golden_sin + dir.y * golden_cos,
                );
        }
        return blurred_acc / max(0.0001, weight_sum);
    }
}

/// 3. Optical Environment Reflection: Reflects ambient scene background and surrounding canvas
fn bsdf_sample_environment_reflection(
    in: VertexOutput,
    geo: BsdfGeometry,
    refl_roughness: f32,
) -> vec3<f32> {
    let env_bg = scene.background_color.rgb;

    // Flat inner surface (b_smooth <= 0.01) reflects ambient light matching the canvas background color
    if geo.b_smooth <= 0.01 {
        return env_bg;
    }

    let screen_dim = max(vec2<f32>(1.0, 1.0), vec2<f32>(scene.screen_width, scene.screen_height));
    let screen_uv = in.clip_position.xy / screen_dim;

    // Curved bevel edges project outward into the surrounding canvas along outward normal geo.n_2d
    let refl_offset_px = geo.n_2d * (geo.edge_dist + 4.0 + geo.b_tilt * 20.0);
    let refl_uv = clamp(
            screen_uv + refl_offset_px / screen_dim,
            vec2<f32>(0.001),
            vec2<f32>(0.999),
        );

    let blur_radius_px = refl_roughness * 20.0;
    var backdrop_sample: vec3<f32>;
    if blur_radius_px <= 0.6 {
        backdrop_sample = textureSampleLevel(t_backdrop, s_backdrop, refl_uv, 0.0).rgb;
    } else {
        // Fast 8-tap Golden-Angle Vogel disk blur with recurrence
        let blur_uv_scale = vec2<f32>(blur_radius_px) / screen_dim;
        let rot_angle = interleaved_gradient_noise(in.clip_position.xy) * 6.2831853;
        var dir = vec2<f32>(cos(rot_angle), sin(rot_angle));
        let golden_cos = -0.73736882;
        let golden_sin = 0.67549029;

        var acc = vec3<f32>(0.0);
        var weight_sum = 0.0;
        for(var i = 0u; i < 8u; i = i + 1u) {
            let fi = f32(i);
            let t_norm = (fi + 0.5) / 8.0;
            let r_norm = sqrt(t_norm);
            let tap_uv = clamp(
                    refl_uv + dir * r_norm * blur_uv_scale,
                    vec2<f32>(0.001),
                    vec2<f32>(0.999),
                );
            let sample_val = textureSampleLevel(t_backdrop, s_backdrop, tap_uv, 0.0).rgb;
            let w = exp(-2.0 * t_norm);
            acc += sample_val * w;
            weight_sum += w;

            dir = vec2<f32>(
                    dir.x * golden_cos - dir.y * golden_sin,
                    dir.x * golden_sin + dir.y * golden_cos,
                );
        }
        backdrop_sample = acc / max(0.0001, weight_sum);
    }
    // Blend backdrop sample with ambient environment background color along the curved bevel curvature
    return mix(env_bg, backdrop_sample, 0.5);
}

/// 4. Unified Master Physical Principled BSDF Evaluation
fn render_principled_bsdf(
    in: VertexOutput,
    mat: MaterialUniform,
    base_color: vec4<f32>,
) -> vec4<f32> {
    let transmission = mat.optical.x;
    let ior = mat.optical.y;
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

    let is_sunken = select(0.0, 1.0, raw_spec < 0.0);
    let specular = select(max(0.0, -raw_spec - 0.01), raw_spec, raw_spec >= 0.0);

    // Fast-path bypass if no physical optical features active
    if transmission <= 0.0 && ior <= 1.0 && metallic <= 0.0 && subsurface <= 0.0 && is_sunken <= 0.0
        && clearcoat <= 0.0 && sheen <= 0.0 && emission <= 0.0
        && bevel >= 0.99 && (specular <= 0.0 || roughness >= 0.99) {
        return base_color;
    }

    let base_col = base_color;

    // 1. Evaluate surface geometry, SDF distance, and 3D normals
    let effective_roughness = max(roughness, is_sunken * 0.38);
    let geo = bsdf_eval_geometry(in, mat, effective_roughness, is_sunken, bevel, metallic, transmission);

    // 2. Optical Refraction & Backdrop Sampling (for Glass, Acrylic & Subsurface)
    let has_refraction = (transmission > 0.001 || subsurface > 0.001 || is_sunken > 0.5)
        && metallic < 0.999;
    var refracted_bg = vec3<f32>(0.0);
    if has_refraction {
        let clarity = (1.0 - effective_roughness) * (1.0 - subsurface) * transmission;
        refracted_bg = bsdf_sample_refraction(
                in,
                geo,
                ior,
                clarity,
                max(transmission, is_sunken * 0.85),
                is_sunken,
                dispersion,
                effective_roughness,
                subsurface,
                subsurface_radius,
            );
    }

    // 3. Beer-Lambert Optical Absorption (tinted transparent volume)
    let optical_depth = 1.0 / max(0.2, geo.normal.z);
    let tint_color = max(vec3<f32>(0.02), base_col.rgb);
    let absorption =
        exp(-(vec3<f32>(1.0) - tint_color) * optical_depth * (0.35 * (1.0 - effective_roughness)));
    let clear_transmitted = refracted_bg * absorption;

    // Subsurface Scattering (volumetric color scatter using mat.subsurface.rgb)
    let sss_filter = mix(base_col.rgb, sss_color, clamp(0.45 + subsurface_radius * 0.45, 0.0, 1.0));
    let sss_transmitted = refracted_bg * sss_filter;
    let transmitted_light = mix(clear_transmitted, sss_transmitted, subsurface);

    // 4. Unified Dielectric & Conductor Fresnel (Schlick Approximation)
    let dielectric_f0 = select(0.04, safe_pow((ior - 1.0) / (ior + 1.0), 2.0), ior > 1.001);
    let f0 = mix(vec3<f32>(dielectric_f0), base_col.rgb, metallic);
    let cos_theta = clamp(geo.normal.z, 0.0, 1.0);
    let fresnel = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * safe_pow(1.0 - cos_theta, 5.0);

    // 5. Surface Body Reflection:
    // Dielectrics scatter light diffusely (Lambertian diffuse with ambient occlusion).
    // Conductors (Metals) reflect ambient studio lighting with brushed anisotropic horizon, tinted by base_color.
    let view_dir = vec3<f32>(0.0, 0.0, 1.0);

    // 5. Directional Studio Key Light & Diffuse Body
    // Studio light vector: directional light from top-left (-0.45, -0.75, +0.65)
    let light_dir = normalize(vec3<f32>(-0.45, -0.75, 0.65));
    let n_dot_l = max(0.0, dot(geo.normal, light_dir));
    let ambient_occlusion = smoothstep(0.0, 1.8, geo.edge_dist);
    var diffuse = base_col.rgb * (n_dot_l * 0.72 + 0.28) * mix(0.72, 1.0, ambient_occlusion);
    if subsurface > 0.001 {
        let wrap_ndl = max(
                0.0,
                (dot(geo.normal, light_dir) + subsurface_radius) / (1.0 + subsurface_radius),
            );
        let edge_scatter = geo.b_smooth * (0.45 + 0.55 * subsurface_radius);
        let sss_radiance = sss_color * (wrap_ndl * 0.68 + edge_scatter * 0.52 + 0.22);
        let sss_body_mix = clamp(subsurface * (0.35 + subsurface_radius * 0.50), 0.0, 0.85);
        diffuse = mix(diffuse, sss_radiance, sss_body_mix);
    }

    // 3. Optical Environment Reflection:
    // Samples the surrounding backdrop to ensure the ambient environment reflection
    // matches the active background color across the entire surface and curved bevel edges.
    let env_refl = bsdf_sample_environment_reflection(in, geo, max(0.06, effective_roughness));
    let edge_refl_factor = smoothstep(0.08, 0.88, geo.b_smooth);

    // Physical Conductor (Metallic) Reflection:
    // Pure conductors reflect light tinted by base_color (F0) with physical lighting and ambient occlusion
    let metallic_body = base_col.rgb * (n_dot_l * 0.72 + 0.28) * mix(0.72, 1.0, ambient_occlusion);

    // Sheen reflection (micro-fiber grazing angle rim scatter for velvet/satin/cloth)
    var sheen_radiance = vec3<f32>(0.0);
    if sheen > 0.001 {
        let sheen_edge = safe_pow(max(1.0 - cos_theta, geo.b_smooth * 0.95), 2.2);
        let sheen_face = max(0.0, dot(geo.normal, light_dir)) * 0.45 + 0.25;
        let sheen_tint = mix(
                mix(vec3<f32>(1.0), base_col.rgb, 0.65),
                env_refl,
                edge_refl_factor * 0.35,
            );
        sheen_radiance = sheen * (sheen_edge * 1.8 + sheen_face * 0.65) * sheen_tint
            * (n_dot_l * 0.6 + 0.4);
    }

    // Surface body: Smooth interpolation between Dielectric Diffuse and Conductor Metallic Reflection
    let surface_body = mix(diffuse, metallic_body, metallic);

    // 6. Specular Reflection (Physical GGX Microfacet Reflection on Top Surface + Bevel Catch)
    let half_vec = normalize(light_dir + view_dir);
    let n_dot_h = max(0.0, dot(geo.normal, half_vec));

    let alpha = max(0.02, roughness * roughness);
    let alpha_sq = alpha * alpha;
    let d_denom = (n_dot_h * n_dot_h * (alpha_sq - 1.0) + 1.0);
    let ggx_spec = alpha_sq / max(0.0001, 3.14159 * d_denom * d_denom);

    // Meniscus bevel rim catchlight
    let n_rim_dot = max(0.0, dot(geo.n_2d, normalize(vec2<f32>(-0.45, -0.75))));
    let glass_catch = n_rim_dot * safe_pow(geo.b_smooth, 1.2) * 0.60;

    let dist_to_ridge = abs(geo.edge_dist - geo.bevel_width);
    let sharp_ridge = exp(-dist_to_ridge * dist_to_ridge * 3.5);
    let metallic_catch = n_rim_dot * (sharp_ridge * 1.4 + geo.b_smooth * 0.50) * 0.9;

    let bevel_catch = mix(glass_catch, metallic_catch, metallic) * (1.0 - roughness * 0.4);

    let spec_tint = mix(vec3<f32>(1.0), base_col.rgb, metallic * 0.65);
    let spec_gleam = spec_tint * (ggx_spec * 0.28 + bevel_catch) * specular;

    // 7. Sunken Well Cavity Shadow (When is_sunken > 0.5)
    var cavity_occlusion = 1.0;
    var cavity_catch = 0.0;
    if is_sunken > 0.5 {
        let dist_from_top = max(0.0, (0.5 - in.local_uv.y) * geo.size_px.y);
        let dist_from_left = max(0.0, (0.5 + in.local_uv.x) * geo.size_px.x);
        let dist_from_bottom = max(0.0, (0.5 + in.local_uv.y) * geo.size_px.y);
        let dist_from_right = max(0.0, (0.5 - in.local_uv.x) * geo.size_px.x);

        let top_shadow = smoothstep(18.0, 0.0, dist_from_top) * 0.65
            + exp(-dist_from_top * 0.4) * 0.25;
        let left_shadow = smoothstep(14.0, 0.0, dist_from_left) * 0.45;
        cavity_occlusion = 1.0 - clamp(top_shadow + left_shadow, 0.0, 0.88);

        let bot_lip = exp(-(dist_from_bottom - 1.2) * (dist_from_bottom - 1.2) * 0.8) * 0.45;
        let right_lip = exp(-(dist_from_right - 1.2) * (dist_from_right - 1.2) * 0.8) * 0.28;
        cavity_catch = (bot_lip + right_lip) * specular;
    }

    // 8. Unified Energy Conservation Composite
    // Conductors have no internal transmission (effective transmission goes to zero with metallic)
    let effective_transmission = transmission * (1.0 - metallic);
    var final_rgb =
        (surface_body * (1.0 - effective_transmission) + transmitted_light * effective_transmission)
        * cavity_occlusion;

    // Conductor (Metallic) vs Transmissive environment reflection gating:
    // Transmissive glass reflects ambient environment across the entire surface for crystal clarity.
    // Opaque surfaces (dielectrics & metals) reflect ambient environment at bevel curvature and grazing angles,
    // preserving rich metallic albedo and contrast on the face without blowing out into blinding white.
    let env_factor = mix(
        clamp(edge_refl_factor + safe_pow(1.0 - cos_theta, 3.5), 0.0, 1.0),
        1.0,
        effective_transmission
    );
    let total_env_reflection = env_refl * fresnel * env_factor;

    // Specular gleam and environment reflection conserved with Fresnel
    final_rgb =
        final_rgb * (vec3<f32>(1.0) - fresnel * env_factor)
        + spec_gleam * (1.0 - roughness * 0.3)
        + total_env_reflection
        + vec3<f32>(cavity_catch);

    // Front-surface Sheen addition (visible on both transmissive glass and opaque surfaces)
    final_rgb += sheen_radiance;

    // Clearcoat lacquer layer (secondary crisp glossy specular reflection & surface glaze)
    if clearcoat > 0.001 {
        // Clearcoat Fresnel: polyurethane/varnish (IOR 1.5, F0 = 0.04)
        let cc_fresnel = 0.04
            + (1.0 - 0.04) * safe_pow(max(1.0 - cos_theta, geo.b_smooth * 0.85), 2.8);

        // Low roughness microfacet GGX specular lobe
        let cc_alpha = 0.10;
        let cc_alpha_sq = cc_alpha * cc_alpha;
        let cc_d_denom = (n_dot_h * n_dot_h * (cc_alpha_sq - 1.0) + 1.0);
        let cc_ggx = cc_alpha_sq / max(0.0001, 3.14159 * cc_d_denom * cc_d_denom);

        // Crisp Meniscus Bevel Glaze
        let cc_bevel_catch = max(0.0, dot(geo.n_2d, normalize(vec2<f32>(-0.45, -0.75))))
            * mix(safe_pow(geo.b_smooth, 1.0), sharp_ridge * 1.5 + geo.b_smooth * 0.5, metallic);

        // Clearcoat reflects the surrounding background environment across the surface
        let cc_env_refl = bsdf_sample_environment_reflection(in, geo, 0.04);
        let cc_env = cc_env_refl * cc_fresnel * 0.65;

        let cc_spec_term = cc_ggx * 0.45 + cc_bevel_catch * 0.80;
        let cc_layer = (vec3<f32>(cc_spec_term) + cc_env) * clearcoat;

        final_rgb = final_rgb * (1.0 - clearcoat * cc_fresnel * 0.65) + cc_layer;
    }

    // Emission self-luminance boost
    if emission > 0.001 {
        final_rgb += base_col.rgb * emission;
    }

    // Microfacet subtle dither grain
    let frag_xy = floor(in.clip_position.xy);
    let dither = (hash12(frag_xy) - 0.5) * (roughness * 0.032);
    final_rgb += vec3<f32>(dither);

    // 9. Final Alpha (Strictly opaque when metallic or non-transmissive, transmissive when clear glass)
    let is_opaque_surface = metallic > 0.01 || (transmission <= 0.01 && subsurface <= 0.01);
    let final_alpha = select(
            clamp(
                mix(base_col.a, 1.0, transmission * 1.8 + metallic + is_sunken * 0.92)
                + max(fresnel.r, max(fresnel.g, fresnel.b)) * 0.45,
                base_col.a,
                1.0,
            ),
            1.0,
            is_opaque_surface,
        );

    return vec4<f32>(clamp(final_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), final_alpha);
}

// =========================================================================
// PIPELINE B: Physical Principled BSDF Glass Refraction Entry Points
// =========================================================================
@fragment
fn fs_material(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);
    var col = in.color;
    if in.side > 1.5 {
        col = vec4<f32>(tex_color.rgb, tex_color.a * in.color.a);
    } else if in.side > 0.5 {
        col = vec4<f32>(in.color.rgb, in.color.a * tex_color.a);
    }
    let mat = materials[in.shape_index];
    return render_principled_bsdf(in, mat, col);
}
