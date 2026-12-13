// Vertex shader

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) shape_index: u32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) side: f32, // Used for texture_type: 0.0=None, 1.0=Text, 2.0=Image
    @location(3) local_uv: vec2<f32>,
    @location(4) scale: vec2<f32>,
    @location(5) @interpolate(flat) shape_index: u32,
};

struct TransformUniform {
    start_offset: vec2<f32>,
    start_scale: vec2<f32>,
    end_offset: vec2<f32>,
    end_scale: vec2<f32>,
    start_origin: vec2<f32>,
    end_origin: vec2<f32>,
    uv_offset: vec2<f32>,
    start_rotation: f32,
    end_rotation: f32,
    start_color: vec4<f32>,
    end_color: vec4<f32>,
    start_stroke_color: vec4<f32>,
    end_stroke_color: vec4<f32>,
    start_stroke_width: f32,
    end_stroke_width: f32,
    start_time: f32,
    duration: f32,
    easing: u32,
    is_animated: f32,
    has_texture: f32,
    use_vertex_color: f32,
    start_shadow_offset: vec2<f32>,
    end_shadow_offset: vec2<f32>,
    start_shadow_color: vec4<f32>,
    end_shadow_color: vec4<f32>,
    start_shadow_spread: f32,
    end_shadow_spread: f32,
    _pad: vec2<f32>,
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

@group(1) @binding(0)
var<storage, read> transforms: array<TransformUniform>;

@group(2) @binding(0)
var<uniform> scene: SceneUniforms;

@group(3) @binding(0)
var t_backdrop: texture_2d<f32>;
@group(3) @binding(1)
var s_backdrop: sampler;

fn get_eased_progress(easing: u32, p: f32) -> f32 {
    let t = clamp(p, 0.0, 1.0);
    switch (easing) {
        case 1u: { // EaseIn
            return t * t;
        }
        case 2u: { // EaseOut
            return t * (2.0 - t);
        }
        case 3u: { // EaseInOut
            if (t < 0.5) {
                return 2.0 * t * t;
            } else {
                return -1.0 + (4.0 - 2.0 * t) * t;
            }
        }
        default: { // Linear
            return t;
        }
    }
}

struct EvaluatedTransform {
    offset: vec2<f32>,
    scale: vec2<f32>,
    origin: vec2<f32>,
    rotation: f32,
    color: vec4<f32>,
    stroke_color: vec4<f32>,
    stroke_width: f32,
    has_texture: f32,
    use_vertex_color: f32,
    uv_offset: vec2<f32>,
    shadow_offset: vec2<f32>,
    shadow_color: vec4<f32>,
    shadow_spread: f32,
};

fn evaluate_transform(t: TransformUniform) -> EvaluatedTransform {
    var out: EvaluatedTransform;
    out.has_texture = t.has_texture;
    out.use_vertex_color = t.use_vertex_color;
    out.uv_offset = t.uv_offset;

    if (t.is_animated > 0.5 && t.duration > 0.0) {
        let raw_p = (scene.current_time - t.start_time) / t.duration;
        let p = get_eased_progress(t.easing, raw_p);

        out.offset = mix(t.start_offset, t.end_offset, p);
        out.scale = mix(t.start_scale, t.end_scale, p);
        out.origin = mix(t.start_origin, t.end_origin, p);
        out.rotation = mix(t.start_rotation, t.end_rotation, p);
        out.color = mix(t.start_color, t.end_color, p);
        out.stroke_color = mix(t.start_stroke_color, t.end_stroke_color, p);
        out.stroke_width = mix(t.start_stroke_width, t.end_stroke_width, p);
        out.shadow_offset = mix(t.start_shadow_offset, t.end_shadow_offset, p);
        out.shadow_color = mix(t.start_shadow_color, t.end_shadow_color, p);
        out.shadow_spread = mix(t.start_shadow_spread, t.end_shadow_spread, p);
    } else {
        out.offset = t.end_offset;
        out.scale = t.end_scale;
        out.origin = t.end_origin;
        out.rotation = t.end_rotation;
        out.color = t.end_color;
        out.stroke_color = t.end_stroke_color;
        out.stroke_width = t.end_stroke_width;
        out.shadow_offset = t.end_shadow_offset;
        out.shadow_color = t.end_shadow_color;
        out.shadow_spread = t.end_shadow_spread;
    }
    return out;
}

fn apply_transform(pos: vec3<f32>, t: EvaluatedTransform) -> vec2<f32> {
    let aspect = select(1.0, scene.screen_width / scene.screen_height, scene.screen_height > 0.0);
    var px = (pos.x - t.origin.x) * t.scale.x * aspect;
    var py = (pos.y - t.origin.y) * t.scale.y;
    
    let s = sin(-t.rotation);
    let c = cos(-t.rotation);
    let rot_x = (px * c - py * s) / aspect;
    let rot_y = py * c + px * s;
    
    return vec2<f32>(rot_x + t.offset.x + t.origin.x, rot_y + t.offset.y + t.origin.y);
}

fn apply_stroke_transform(pos: vec3<f32>, uv: vec2<f32>, t: EvaluatedTransform) -> vec2<f32> {
    let aspect = select(1.0, scene.screen_width / scene.screen_height, scene.screen_height > 0.0);
    let nx = uv.x * t.stroke_width;
    let ny = uv.y * t.stroke_width;
    
    var px = (pos.x - t.origin.x) * t.scale.x;
    var py = (pos.y - t.origin.y) * t.scale.y;
    
    px = (px + nx) * aspect;
    py += ny;
    
    let s = sin(-t.rotation);
    let c = cos(-t.rotation);
    let rot_x = (px * c - py * s) / aspect;
    let rot_y = py * c + px * s;
    
    return vec2<f32>(rot_x + t.offset.x + t.origin.x, rot_y + t.offset.y + t.origin.y);
}

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    let raw_t = transforms[model.shape_index];
    let t = evaluate_transform(raw_t);
    
    let is_stroke = abs(model.position.z) > 0.5;
    let final_pos = select(
        apply_transform(model.position, t),
        apply_stroke_transform(model.position, model.uv, t),
        is_stroke
    );
    
    let base_color = select(t.color, t.stroke_color, is_stroke);
    let final_color = select(base_color, model.color, t.use_vertex_color > 0.5);
    
    var out: VertexOutput;
    out.clip_position = vec4<f32>(final_pos.x, final_pos.y, 0.0, 1.0);
    out.color = final_color;
    out.uv = vec2<f32>(model.uv.x + t.uv_offset.x, model.uv.y + t.uv_offset.y);
    out.side = select(t.has_texture, 0.0, is_stroke);
    out.local_uv = model.uv;
    out.scale = t.scale;
    out.shape_index = model.shape_index;
    return out;
}

// =========================================================================
// PIPELINE A: Standard Albedo Fast-Path (ZERO Material / BSDF Overhead)
// Executed for all standard shapes, lines, UI icons, and typography.
// =========================================================================
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);
    if in.side > 1.5 {
        return vec4<f32>(tex_color.rgb, tex_color.a * in.color.a);
    } else if in.side > 0.5 {
        return vec4<f32>(in.color.rgb, in.color.a * tex_color.a);
    }
    return in.color;
}

@fragment
fn fs_stroke(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}

fn get_culled_vertex_output() -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.color = vec4<f32>(0.0);
    out.uv = vec2<f32>(0.0);
    out.side = 0.0;
    out.local_uv = vec2<f32>(0.0);
    out.scale = vec2<f32>(1.0, 1.0);
    out.shape_index = 0u;
    return out;
}

@vertex
fn vs_shadow(model: VertexInput) -> VertexOutput {
    let raw_t = transforms[model.shape_index];
    let t = evaluate_transform(raw_t);
    
    // Cull shapes that do not cast a shadow or glow
    if (t.shadow_spread <= 0.0001 && length(t.shadow_offset) <= 0.0001) || t.shadow_color.a <= 0.001 {
        return get_culled_vertex_output();
    }
    
    let is_stroke = abs(model.position.z) > 0.5;
    
    // Cull fill vertices if shape's fill is fully transparent (e.g. hollow rings, lines)
    if (!is_stroke && t.color.a <= 0.001) {
        return get_culled_vertex_output();
    }
    
    // Cull stroke vertices if shape's stroke has 0 width or is fully transparent
    if (is_stroke && (t.stroke_width <= 0.001 || t.stroke_color.a <= 0.001)) {
        return get_culled_vertex_output();
    }
    
    var final_pos = select(
        apply_transform(model.position, t),
        apply_stroke_transform(model.position, model.uv, t),
        is_stroke
    );
    
    final_pos += t.shadow_offset;
    
    let base_alpha = select(t.color.a, t.stroke_color.a, is_stroke);
    
    var out: VertexOutput;
    out.clip_position = vec4<f32>(final_pos.x, final_pos.y, 0.0, 1.0);
    out.color = vec4<f32>(t.shadow_color.rgb, t.shadow_color.a * base_alpha);
    out.uv = vec2<f32>(model.uv.x + t.uv_offset.x, model.uv.y + t.uv_offset.y);
    out.side = select(t.has_texture, 0.0, is_stroke);
    out.local_uv = model.uv;
    out.scale = t.scale;
    out.shape_index = model.shape_index;
    return out;
}

@fragment
fn fs_shadow(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_diffuse, s_diffuse, in.uv);
    var c = in.color;
    if in.side > 0.5 {
        c = vec4<f32>(in.color.rgb, in.color.a * tex_color.a);
    }
    // Output premultiplied color for linear filtering and compositing
    return vec4<f32>(c.rgb * c.a, c.a);
}