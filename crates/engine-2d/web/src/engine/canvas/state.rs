/// Snapshot of the Canvas 2D rendering state for deterministic deduplication
/// across command recording and `save`/`restore` scopes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CanvasStateSnapshot {
    pub fill_rgba: Option<(u32, u8)>,
    pub stroke_rgba: Option<(u32, u8)>,
    pub line_width_bits: Option<u32>,
    pub global_alpha_bits: Option<u32>,
    pub shadow_color_rgba: Option<(u32, u8)>,
    pub shadow_blur_bits: Option<u32>,
    pub shadow_offset_x_bits: Option<u32>,
    pub shadow_offset_y_bits: Option<u32>,
    pub font_id: Option<u32>,
    pub text_align_id: Option<u32>,
    pub text_baseline_id: Option<u32>,
    pub line_cap_id: Option<u32>,
    pub line_join_id: Option<u32>,
    pub composite_op_id: Option<u32>,
    pub transform_dirty: bool,
}

/// Tracks Canvas 2D context state during command recording to eliminate
/// redundant state-setting commands and unnecessary `reset_transform` / shadow clears.
#[derive(Debug, Clone, Default)]
pub struct CanvasStateTracker {
    current: CanvasStateSnapshot,
    stack: Vec<CanvasStateSnapshot>,
}

impl CanvasStateTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.current = CanvasStateSnapshot::default();
        self.stack.clear();
    }

    pub fn current(&self) -> &CanvasStateSnapshot {
        &self.current
    }

    pub fn stack_depth(&self) -> usize {
        self.stack.len()
    }

    pub fn save(&mut self) {
        self.stack.push(self.current);
    }

    pub fn restore(&mut self) {
        if let Some(prev) = self.stack.pop() {
            self.current = prev;
        } else {
            self.current = CanvasStateSnapshot::default();
        }
    }

    #[inline]
    pub fn should_set_fill(&mut self, color: u32, opacity: u8) -> bool {
        let next = Some((color, opacity));
        if self.current.fill_rgba == next {
            return false;
        }
        self.current.fill_rgba = next;
        true
    }

    #[inline]
    pub fn should_set_stroke(&mut self, color: u32, opacity: u8) -> bool {
        let next = Some((color, opacity));
        if self.current.stroke_rgba == next {
            return false;
        }
        self.current.stroke_rgba = next;
        true
    }

    #[inline]
    pub fn should_set_line_width(&mut self, width: f32) -> bool {
        let bits = width.to_bits();
        if self.current.line_width_bits == Some(bits) {
            return false;
        }
        self.current.line_width_bits = Some(bits);
        true
    }

    #[inline]
    pub fn should_set_global_alpha(&mut self, alpha: f32) -> bool {
        let bits = alpha.to_bits();
        if self.current.global_alpha_bits == Some(bits) {
            return false;
        }
        self.current.global_alpha_bits = Some(bits);
        true
    }

    #[inline]
    pub fn should_set_shadow_color(&mut self, color: u32, opacity: u8) -> bool {
        let next = Some((color, opacity));
        if self.current.shadow_color_rgba == next {
            return false;
        }
        self.current.shadow_color_rgba = next;
        true
    }

    #[inline]
    pub fn should_set_shadow_blur(&mut self, blur: f32) -> bool {
        let bits = blur.to_bits();
        if self.current.shadow_blur_bits == Some(bits) {
            return false;
        }
        self.current.shadow_blur_bits = Some(bits);
        true
    }

    #[inline]
    pub fn should_set_shadow_offset_x(&mut self, x: f32) -> bool {
        let bits = x.to_bits();
        if self.current.shadow_offset_x_bits == Some(bits) {
            return false;
        }
        self.current.shadow_offset_x_bits = Some(bits);
        true
    }

    #[inline]
    pub fn should_set_shadow_offset_y(&mut self, y: f32) -> bool {
        let bits = y.to_bits();
        if self.current.shadow_offset_y_bits == Some(bits) {
            return false;
        }
        self.current.shadow_offset_y_bits = Some(bits);
        true
    }

    #[inline]
    pub fn should_set_font_id(&mut self, font_id: u32) -> bool {
        if self.current.font_id == Some(font_id) {
            return false;
        }
        self.current.font_id = Some(font_id);
        true
    }

    #[inline]
    pub fn should_set_text_align_id(&mut self, align_id: u32) -> bool {
        if self.current.text_align_id == Some(align_id) {
            return false;
        }
        self.current.text_align_id = Some(align_id);
        true
    }

    #[inline]
    pub fn should_set_text_baseline_id(&mut self, baseline_id: u32) -> bool {
        if self.current.text_baseline_id == Some(baseline_id) {
            return false;
        }
        self.current.text_baseline_id = Some(baseline_id);
        true
    }

    #[inline]
    pub fn should_set_line_cap_id(&mut self, cap_id: u32) -> bool {
        if self.current.line_cap_id == Some(cap_id) {
            return false;
        }
        self.current.line_cap_id = Some(cap_id);
        true
    }

    #[inline]
    pub fn should_set_line_join_id(&mut self, join_id: u32) -> bool {
        if self.current.line_join_id == Some(join_id) {
            return false;
        }
        self.current.line_join_id = Some(join_id);
        true
    }

    #[inline]
    pub fn should_set_composite_op_id(&mut self, op_id: u32) -> bool {
        if self.current.composite_op_id == Some(op_id) {
            return false;
        }
        self.current.composite_op_id = Some(op_id);
        true
    }

    /// Invalidates cached fill color when a gradient fill overrides `ctx.fillStyle`.
    #[inline]
    pub fn invalidate_fill(&mut self) {
        self.current.fill_rgba = None;
    }

    #[inline]
    pub fn mark_transform_dirty(&mut self) {
        self.current.transform_dirty = true;
    }

    #[inline]
    pub fn mark_transform_clean(&mut self) {
        self.current.transform_dirty = false;
    }

    #[inline]
    pub fn is_transform_dirty(&self) -> bool {
        self.current.transform_dirty
    }

    #[inline]
    pub fn has_active_shadow(&self) -> bool {
        let has_color = matches!(self.current.shadow_color_rgba, Some((_, a)) if a > 0);
        let has_blur = matches!(
            self.current.shadow_blur_bits,
            Some(bits) if f32::from_bits(bits) > 0.0
        );
        let has_ox = matches!(
            self.current.shadow_offset_x_bits,
            Some(bits) if f32::from_bits(bits) != 0.0
        );
        let has_oy = matches!(
            self.current.shadow_offset_y_bits,
            Some(bits) if f32::from_bits(bits) != 0.0
        );
        has_color || has_blur || has_ox || has_oy
    }
}
