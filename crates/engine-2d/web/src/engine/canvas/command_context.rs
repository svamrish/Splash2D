#[cfg(target_arch = "wasm32")]
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
use crate::engine::canvas::command_context_js::{
    clear_material_cache, execute_commands, execute_commands_offscreen,
};
use crate::engine::canvas::{
    command_buffer::{CommandBuffer, StringTable},
    commands::Command,
    paint::{BlendMode, LineCap, LineJoin, MaterialSurfaceDesc},
    state::CanvasStateTracker,
};
#[cfg(target_arch = "wasm32")]
use splash2d_core::math::coords::Extent;
use splash2d_core::{
    gfx::gradient::{LinearGradient, RadialGradient},
    math::coords::Vector,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use web_sys::OffscreenCanvas;

/// Quantizes an RGBA `[0.0..1.0]` color array into packed `(rgb_u24, alpha_u8)` matching
/// JS `colorCache` keys for lossless Canvas 2D state deduplication.
#[inline]
fn pack_rgba(color: [f32; 4]) -> (u32, u8) {
    let r = (color[0].clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (color[1].clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (color[2].clamp(0.0, 1.0) * 255.0).round() as u32;
    let a = (color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    (((r & 0xff) << 16) | ((g & 0xff) << 8) | (b & 0xff), a)
}

/// Parsed CSS font metadata from a font asset filename or CSS family name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CssFontSpec {
    pub style: &'static str,
    pub weight: &'static str,
    pub family: String,
    pub is_generic: bool,
}

fn is_generic_css_family(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "sans-serif"
            | "serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "system-ui"
            | "ui-sans-serif"
            | "ui-serif"
            | "ui-monospace"
            | "ui-rounded"
    )
}

fn strip_known_font_extension(name: &str) -> &str {
    if let Some(dot) = name.rfind('.') {
        let ext = &name[dot + 1..];
        if ext.eq_ignore_ascii_case("ttf")
            || ext.eq_ignore_ascii_case("otf")
            || ext.eq_ignore_ascii_case("woff")
            || ext.eq_ignore_ascii_case("woff2")
        {
            return &name[..dot];
        }
    }
    name
}

fn match_weight_style_suffix(suffix: &str) -> Option<(&'static str, &'static str)> {
    match suffix.to_ascii_lowercase().as_str() {
        "thin" | "hairline" => Some(("normal", "100")),
        "extralight" | "ultralight" => Some(("normal", "200")),
        "light" => Some(("normal", "300")),
        "regular" | "normal" | "book" => Some(("normal", "400")),
        "medium" => Some(("normal", "500")),
        "semibold" | "demibold" => Some(("normal", "600")),
        "bold" => Some(("normal", "700")),
        "extrabold" | "ultrabold" | "heavybold" => Some(("normal", "800")),
        "black" | "heavy" => Some(("normal", "900")),
        "italic" | "oblique" => Some(("italic", "400")),
        "thinitalic" => Some(("italic", "100")),
        "extralightitalic" | "ultralightitalic" => Some(("italic", "200")),
        "lightitalic" => Some(("italic", "300")),
        "mediumitalic" => Some(("italic", "500")),
        "semibolditalic" | "demiitalic" | "demibolditalic" => Some(("italic", "600")),
        "bolditalic" => Some(("italic", "700")),
        "extrabolditalic" | "ultrabolditalic" => Some(("italic", "800")),
        "blackitalic" | "heavyitalic" => Some(("italic", "900")),
        _ => None,
    }
}

/// Parses an asset name (e.g. `IBM-Plex-Sans-Bold.ttf`) or generic CSS family (`sans-serif`)
/// into structured CSS font style, weight, and family fields without corrupting hyphenated names.
pub fn parse_css_font_spec(raw_font: &str) -> CssFontSpec {
    let trimmed = raw_font.trim();
    if is_generic_css_family(trimmed) {
        return CssFontSpec {
            style: "normal",
            weight: "400",
            family: trimmed.to_string(),
            is_generic: true,
        };
    }

    let basename = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let stem = strip_known_font_extension(basename);
    if is_generic_css_family(stem) {
        return CssFontSpec {
            style: "normal",
            weight: "400",
            family: stem.to_string(),
            is_generic: true,
        };
    }

    let (family, style, weight) = if let Some(dash) = stem.rfind('-') {
        let suffix = &stem[dash + 1..];
        if let Some((st, wt)) = match_weight_style_suffix(suffix) {
            (&stem[..dash], st, wt)
        } else {
            (stem, "normal", "400")
        }
    } else {
        (stem, "normal", "400")
    };

    let clean_family = if family.is_empty() {
        "sans-serif"
    } else {
        family
    };

    CssFontSpec {
        style,
        weight,
        family: clean_family.to_string(),
        is_generic: is_generic_css_family(clean_family),
    }
}

/// Formats a normalized font asset name and pixel size into a valid Canvas 2D CSS font string.
pub fn format_canvas_font(raw_font: &str, size_px: u32) -> String {
    let spec = parse_css_font_spec(raw_font);
    if spec.is_generic {
        return format!("{size_px}px {}", spec.family);
    }

    let mut prefix = String::new();
    if spec.style != "normal" {
        prefix.push_str(spec.style);
        prefix.push(' ');
    }
    if spec.weight != "400" {
        prefix.push_str(spec.weight);
        prefix.push(' ');
    }
    format!("{prefix}{size_px}px \"{}\", sans-serif", spec.family)
}

#[derive(Default)]
pub struct Canvas2DCommandBuilder {
    pub command_buffer: CommandBuffer,
    pub string_table: StringTable,
    #[cfg(target_arch = "wasm32")]
    pub js_values: js_sys::Array,
    #[cfg(target_arch = "wasm32")]
    pub offscreen_canvas: HashMap<u64, OffscreenCanvas>,
    pub(crate) state: CanvasStateTracker,
    font_style_cache: Vec<(String, u32, String)>,
    sub_command_buffer: Option<CommandBuffer>,
    #[cfg(target_arch = "wasm32")]
    sub_js_values: Option<js_sys::Array>,
    sub_state: Option<CanvasStateTracker>,
}

impl Canvas2DCommandBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_command(&mut self, command: Command, parameters: Option<Vec<f32>>) {
        self.command_buffer.add_command(command, parameters);
    }

    pub fn clear(&mut self) {
        self.command_buffer.clear();
        #[cfg(target_arch = "wasm32")]
        self.js_values.set_length(0);
        self.state.reset();
        if self.string_table.len() > 2048 {
            self.string_table.clear();
        }
        if self.font_style_cache.len() > 256 {
            self.font_style_cache.clear();
        }
    }

    pub fn clear_caches(&mut self) {
        self.clear();
        self.string_table.clear();
        self.font_style_cache.clear();
        #[cfg(target_arch = "wasm32")]
        {
            self.offscreen_canvas.clear();
            clear_material_cache();
        }
    }

    pub fn reserve(&mut self, shape_count: usize) {
        self.command_buffer.reserve(shape_count.saturating_mul(16));
    }

    /// Looks up or formats a Canvas 2D CSS font string with zero allocations on cache hit.
    pub fn get_or_format_font(&mut self, raw_font: &str, size_px: u32) -> &str {
        if let Some(pos) = self
            .font_style_cache
            .iter()
            .position(|(f, s, _)| *s == size_px && f == raw_font)
        {
            return self.font_style_cache[pos].2.as_str();
        }
        if self.font_style_cache.len() >= 256 {
            self.font_style_cache.clear();
        }
        let formatted = format_canvas_font(raw_font, size_px);
        self.font_style_cache
            .push((raw_font.to_string(), size_px, formatted));
        self.font_style_cache.last().unwrap().2.as_str()
    }

    /// Sets `ctx.font` from a pre-formatted CSS font string, deduplicated via `CanvasStateTracker`.
    pub fn set_cached_font(&mut self, font: &str) {
        let font_id = self.string_table.intern(font);
        if self.state.should_set_font_id(font_id) {
            self.command_buffer
                .push_cmd_1(Command::SetFont, font_id as f32);
        }
    }

    /// Formats (with cache lookup) and sets `ctx.font` with zero heap allocations on hit.
    pub fn set_font_by_params(&mut self, raw_font: &str, size_px: u32) {
        let pos = if let Some(pos) = self
            .font_style_cache
            .iter()
            .position(|(f, s, _)| *s == size_px && f == raw_font)
        {
            pos
        } else {
            if self.font_style_cache.len() >= 256 {
                self.font_style_cache.clear();
            }
            let formatted = format_canvas_font(raw_font, size_px);
            self.font_style_cache
                .push((raw_font.to_string(), size_px, formatted));
            self.font_style_cache.len() - 1
        };
        let font_id = self
            .string_table
            .intern(self.font_style_cache[pos].2.as_str());
        if self.state.should_set_font_id(font_id) {
            self.command_buffer
                .push_cmd_1(Command::SetFont, font_id as f32);
        }
    }

    /// Emits `ResetTransform` only when a transform command has dirtied the CTM since last reset.
    pub fn reset_transform_if_dirty(&mut self) {
        if self.state.is_transform_dirty() {
            self.reset_transform();
        }
    }

    /// Clears Canvas 2D shadow properties only when a shadow is currently active.
    pub fn clear_shadow_if_active(&mut self) {
        if self.state.has_active_shadow() {
            self.set_shadow_blur(0.0);
            self.set_shadow_color([0.0, 0.0, 0.0, 0.0]);
            self.set_shadow_offset_x(0.0);
            self.set_shadow_offset_y(0.0);
        }
    }

    /// Swaps in a clean scratch command buffer and state tracker for isolated recording
    /// without disturbing the main frame's recording state.
    pub fn begin_sub_recording(&mut self) {
        let prev_cmd = std::mem::take(&mut self.command_buffer);
        #[cfg(target_arch = "wasm32")]
        let prev_vals = std::mem::replace(&mut self.js_values, js_sys::Array::new());
        let prev_state = std::mem::take(&mut self.state);
        self.sub_command_buffer = Some(prev_cmd);
        #[cfg(target_arch = "wasm32")]
        {
            self.sub_js_values = Some(prev_vals);
        }
        self.sub_state = Some(prev_state);
    }

    /// Finishes sub-recording, returning the recorded buffer and restoring the previous main state.
    pub fn finish_sub_recording(&mut self) -> CommandBuffer {
        let recorded = std::mem::take(&mut self.command_buffer);
        #[cfg(target_arch = "wasm32")]
        {
            self.js_values.set_length(0);
            if let Some(prev_vals) = self.sub_js_values.take() {
                self.js_values = prev_vals;
            }
        }
        if let Some(prev_cmd) = self.sub_command_buffer.take() {
            self.command_buffer = prev_cmd;
        }
        if let Some(prev_state) = self.sub_state.take() {
            self.state = prev_state;
        }
        recorded
    }

    /// Executes the sub-recorded command stream on `ctx`, clears the scratch buffer, and
    /// restores the interrupted main-frame command buffer, JS values, and state tracker.
    #[cfg(target_arch = "wasm32")]
    pub fn finish_sub_recording_and_execute(
        &mut self,
        ctx: &web_sys::OffscreenCanvasRenderingContext2d,
        dpr: f32,
    ) {
        self.execute_offscreen(ctx, dpr);
        let _ = self.finish_sub_recording();
    }

    pub fn save(&mut self) {
        self.state.save();
        self.command_buffer.push_cmd(Command::Save);
    }

    pub fn restore(&mut self) {
        self.state.restore();
        self.command_buffer.push_cmd(Command::Restore);
    }

    pub fn translate(&mut self, x: f32, y: f32) {
        self.state.mark_transform_dirty();
        self.command_buffer.push_cmd_2(Command::Translate, x, y);
    }

    pub fn rotate(&mut self, angle: f32) {
        self.state.mark_transform_dirty();
        self.command_buffer.push_cmd_1(Command::Rotate, angle);
    }

    pub fn scale(&mut self, x: f32, y: f32) {
        self.state.mark_transform_dirty();
        self.command_buffer.push_cmd_2(Command::Scale, x, y);
    }

    pub fn set_transform(&mut self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) {
        let is_identity = (a - 1.0).abs() <= 1e-6
            && b.abs() <= 1e-6
            && c.abs() <= 1e-6
            && (d - 1.0).abs() <= 1e-6
            && e.abs() <= 1e-4
            && f.abs() <= 1e-4;
        if is_identity {
            self.state.mark_transform_clean();
        } else {
            self.state.mark_transform_dirty();
        }
        self.command_buffer
            .push_cmd_6(Command::SetTransform, a, b, c, d, e, f);
    }

    pub fn transform(&mut self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) {
        self.state.mark_transform_dirty();
        self.command_buffer
            .push_cmd_6(Command::Transform, a, b, c, d, e, f);
    }

    pub fn begin_path(&mut self) {
        self.command_buffer.push_cmd(Command::BeginPath);
    }

    pub fn close_path(&mut self) {
        self.command_buffer.push_cmd(Command::ClosePath);
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.command_buffer.push_cmd_2(Command::MoveTo, x, y);
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        self.command_buffer.push_cmd_2(Command::LineTo, x, y);
    }

    pub fn arc_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, radius: f32) {
        self.command_buffer
            .push_cmd_5(Command::ArcTo, x1, y1, x2, y2, radius);
    }

    pub fn quadratic_curve_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.command_buffer
            .push_cmd_4(Command::QuadraticCurveTo, cx, cy, x, y);
    }

    pub fn bezier_curve_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        self.command_buffer
            .push_cmd_6(Command::BezierCurveTo, c1x, c1y, c2x, c2y, x, y);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.command_buffer.push_cmd_4(Command::Rect, x, y, w, h);
    }

    pub fn fill(&mut self) {
        self.command_buffer.push_cmd(Command::Fill);
    }

    pub fn stroke(&mut self) {
        self.command_buffer.push_cmd(Command::Stroke);
    }

    pub fn set_fill_style(&mut self, color: [f32; 4]) {
        let (rgb, a) = pack_rgba(color);
        if self.state.should_set_fill(rgb, a) {
            self.command_buffer.push_cmd_4(
                Command::SetFillStyle,
                color[0],
                color[1],
                color[2],
                color[3],
            );
        }
    }

    pub fn set_stroke_style(&mut self, color: [f32; 4]) {
        let (rgb, a) = pack_rgba(color);
        if self.state.should_set_stroke(rgb, a) {
            self.command_buffer.push_cmd_4(
                Command::SetStrokeStyle,
                color[0],
                color[1],
                color[2],
                color[3],
            );
        }
    }

    pub fn set_line_width(&mut self, width: f32) {
        if self.state.should_set_line_width(width) {
            self.command_buffer.push_cmd_1(Command::SetLineWidth, width);
        }
    }

    pub fn set_global_alpha(&mut self, alpha: f32) {
        if self.state.should_set_global_alpha(alpha) {
            self.command_buffer
                .push_cmd_1(Command::SetGlobalAlpha, alpha);
        }
    }

    pub fn fill_text(&mut self, text: &str, x: f32, y: f32) {
        let text_id = self.string_table.intern(text);
        self.command_buffer
            .push_cmd_3(Command::FillText, text_id as f32, x, y);
    }

    pub fn set_font(&mut self, font: &str) {
        self.set_cached_font(font);
    }

    pub fn reset_transform(&mut self) {
        self.state.mark_transform_clean();
        self.command_buffer.push_cmd(Command::ResetTransform);
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.command_buffer
            .push_cmd_4(Command::FillRect, x, y, w, h);
    }

    pub fn arc(
        &mut self,
        x: f32,
        y: f32,
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        anticlockwise: bool,
    ) {
        self.command_buffer.push_cmd_6(
            Command::Arc,
            x,
            y,
            radius,
            start_angle,
            end_angle,
            if anticlockwise { 1.0 } else { 0.0 },
        );
    }

    pub fn set_shadow_blur(&mut self, blur: f32) {
        if self.state.should_set_shadow_blur(blur) {
            self.command_buffer.push_cmd_1(Command::SetShadowBlur, blur);
        }
    }

    pub fn set_shadow_color(&mut self, color: [f32; 4]) {
        let (rgb, a) = pack_rgba(color);
        if self.state.should_set_shadow_color(rgb, a) {
            self.command_buffer.push_cmd_4(
                Command::SetShadowColor,
                color[0],
                color[1],
                color[2],
                color[3],
            );
        }
    }

    pub fn set_shadow_offset_x(&mut self, x: f32) {
        if self.state.should_set_shadow_offset_x(x) {
            self.command_buffer.push_cmd_1(Command::SetShadowOffsetX, x);
        }
    }

    pub fn set_shadow_offset_y(&mut self, y: f32) {
        if self.state.should_set_shadow_offset_y(y) {
            self.command_buffer.push_cmd_1(Command::SetShadowOffsetY, y);
        }
    }

    pub fn set_text_align(&mut self, align: &str) {
        let align_id = self.string_table.intern(align);
        if self.state.should_set_text_align_id(align_id) {
            self.command_buffer
                .push_cmd_1(Command::SetTextAlign, align_id as f32);
        }
    }

    pub fn set_text_baseline(&mut self, baseline: &str) {
        let baseline_id = self.string_table.intern(baseline);
        if self.state.should_set_text_baseline_id(baseline_id) {
            self.command_buffer
                .push_cmd_1(Command::SetTextBaseline, baseline_id as f32);
        }
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.command_buffer
            .push_cmd_4(Command::StrokeRect, x, y, w, h);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ellipse(
        &mut self,
        position: Vector,
        radius: Vector,
        rotation: f32,
        start_angle: f32,
        end_angle: f32,
        anticlockwise: bool,
    ) {
        self.command_buffer.push_cmd_slice(
            Command::Ellipse,
            &[
                position.x,
                position.y,
                radius.x,
                radius.y,
                rotation,
                start_angle,
                end_angle,
                if anticlockwise { 1.0 } else { 0.0 },
            ],
        );
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw_image(
        &mut self,
        image: JsValue,
        sub_rect: Vector,
        sub_rect_size: Extent,
        dest_rect: Vector,
        dest_size: Extent,
    ) {
        let id = self.js_values.length();
        self.js_values.push(&image);
        self.command_buffer.push_cmd_slice(
            Command::DrawImage,
            &[
                id as f32,
                sub_rect.x,
                sub_rect.y,
                sub_rect_size.width,
                sub_rect_size.height,
                dest_rect.x,
                dest_rect.y,
                dest_size.width,
                dest_size.height,
            ],
        );
    }

    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.command_buffer
            .push_cmd_5(Command::RoundRect, x, y, w, h, r);
    }

    pub fn clip(&mut self) {
        self.command_buffer.push_cmd(Command::Clip);
    }

    pub fn set_line_cap(&mut self, cap: LineCap) {
        let cap_id = self.string_table.intern(cap.as_str());
        if self.state.should_set_line_cap_id(cap_id) {
            self.command_buffer
                .push_cmd_1(Command::SetLineCap, cap_id as f32);
        }
    }

    pub fn set_line_join(&mut self, join: LineJoin) {
        let join_id = self.string_table.intern(join.as_str());
        if self.state.should_set_line_join_id(join_id) {
            self.command_buffer
                .push_cmd_1(Command::SetLineJoin, join_id as f32);
        }
    }

    pub fn set_line_dash(&mut self, segments: &[f32]) {
        let mut params = Vec::with_capacity(1 + segments.len());
        params.push(segments.len() as f32);
        params.extend_from_slice(segments);
        self.command_buffer
            .push_cmd_slice(Command::SetLineDash, &params);
    }

    pub fn set_blend_mode(&mut self, mode: BlendMode) {
        let op_id = self.string_table.intern(mode.as_str());
        if self.state.should_set_composite_op_id(op_id) {
            self.command_buffer
                .push_cmd_1(Command::SetGlobalCompositeOperation, op_id as f32);
        }
    }

    pub fn set_linear_gradient_fill(
        &mut self,
        grad: &LinearGradient,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        let x0 = x + grad.start[0] * w;
        let y0 = y + grad.start[1] * h;
        let x1 = x + grad.end[0] * w;
        let y1 = y + grad.end[1] * h;
        let mut params = Vec::with_capacity(5 + grad.stops.len() * 5);
        params.extend_from_slice(&[x0, y0, x1, y1, grad.stops.len() as f32]);
        for stop in &grad.stops {
            let (r, g, b, a) = stop.color.to_float();
            params.extend_from_slice(&[stop.offset, r, g, b, a]);
        }
        self.state.invalidate_fill();
        self.command_buffer
            .push_cmd_slice(Command::SetLinearGradientFill, &params);
    }

    pub fn set_radial_gradient_fill(
        &mut self,
        grad: &RadialGradient,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        let cx1 = x + grad.center[0] * w;
        let cy1 = y + grad.center[1] * h;
        let (cx0, cy0) = match grad.focal_point {
            Some([fx, fy]) => (x + fx * w, y + fy * h),
            None => (cx1, cy1),
        };
        let r1 = (grad.radius * w.min(h)).max(0.0);
        let mut params = Vec::with_capacity(7 + grad.stops.len() * 5);
        params.extend_from_slice(&[cx0, cy0, 0.0, cx1, cy1, r1, grad.stops.len() as f32]);
        for stop in &grad.stops {
            let (r, g, b, a) = stop.color.to_float();
            params.extend_from_slice(&[stop.offset, r, g, b, a]);
        }
        self.state.invalidate_fill();
        self.command_buffer
            .push_cmd_slice(Command::SetRadialGradientFill, &params);
    }

    pub fn draw_material_surface(&mut self, desc: &MaterialSurfaceDesc) {
        self.command_buffer.push_cmd_slice(
            Command::DrawMaterialSurface,
            &[
                desc.x,
                desc.y,
                desc.width,
                desc.height,
                desc.radius,
                desc.transmission,
                desc.ior,
                desc.roughness,
                desc.metallic,
                desc.specular,
                desc.subsurface_alpha,
                desc.subsurface_radius,
                desc.mode.as_f32(),
                desc.stroke_width,
                desc.fill[0],
                desc.fill[1],
                desc.fill[2],
                desc.fill[3],
                desc.stroke[0],
                desc.stroke[1],
                desc.stroke[2],
                desc.stroke[3],
            ],
        );
    }

    #[cfg(target_arch = "wasm32")]
    pub fn execute(&self, canvas: &web_sys::CanvasRenderingContext2d, dpr: f32) {
        execute_commands(
            canvas,
            self.command_buffer.as_slice(),
            self.string_table.get_js_array(),
            &self.js_values,
            dpr,
        );
    }

    #[cfg(target_arch = "wasm32")]
    pub fn execute_offscreen(&self, canvas: &web_sys::OffscreenCanvasRenderingContext2d, dpr: f32) {
        execute_commands_offscreen(
            canvas,
            self.command_buffer.as_slice(),
            self.string_table.get_js_array(),
            &self.js_values,
            dpr,
        );
    }
}
