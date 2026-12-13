use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use splash2d_core::{
    engine::{
        animation::easing::Easing,
        geometry::{
            entity_store::ShapeId,
            path::{Path, PathCommand},
            shape_primitive::ShapePrimitive,
            shape_trait::DimensionTrait,
            text::{Text, TextAlign},
        },
        material::PrincipledBsdf,
    },
    geometry::shapes::{ellipse::Ellipse, line::Line, rect::Rectangle},
    gfx::gradient::ColorGradient,
    math::{coords::NormVector, norm::n32},
    sys::{
        runtime::{viewport, with_renderer},
        viewport::ViewportId,
    },
};

use crate::types::{HorizontalAlign, MaterialSpec};

/// Opaque handle to a retained shape slot managed by a [`ChartSceneSink`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeStyle {
    pub fill: [f32; 4],
    pub stroke: [f32; 4],
    pub stroke_width: f32,
    pub opacity: f32,
    pub layer: i32,
    pub material: Option<MaterialSpec>,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            fill: [0.0, 0.0, 0.0, 0.0],
            stroke: [0.0, 0.0, 0.0, 0.0],
            stroke_width: 0.0,
            opacity: 1.0,
            layer: 0,
            material: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathOp {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    CubicTo {
        cp1_x: f32,
        cp1_y: f32,
        cp2_x: f32,
        cp2_y: f32,
        x: f32,
        y: f32,
    },
}

/// Declarative one-shot keyframe transition delegating directly to Splash's
/// native `EntityStore` SIMD transition engine (`set_transition` + `play_once`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionSpec {
    pub delay_ms: u64,
    pub duration_ms: u64,
    pub from_scale: (f32, f32),
    pub to_scale: (f32, f32),
    pub from_opacity: f32,
    pub to_opacity: f32,
    pub easing: Easing,
    /// Anchor direction in `[-1, 1]` relative to entity center (`(0, 1)` pins bottom edge,
    /// `(0, -1)` pins top edge, `(-1, 0)` pins left edge, `(1, 0)` pins right edge).
    pub anchor: (f32, f32),
    /// Initial pixel offset `(dx, dy)` that smoothly animates back to `(0, 0)`.
    pub from_offset_px: (f32, f32),
    /// Optional explicit scale pivot in pixel coordinates (pins that exact pixel during scale).
    pub pivot_px: Option<(f32, f32)>,
}

/// Dependency-inverted rendering sink for `splash2d-charts` (DIP / OCP / LSP).
///
/// Decouples chart math and layout from concrete rendering backends so the
/// exact same chart engine drives Canvas 2D, WebGPU, native desktop shells,
/// and deterministic headless tests.
pub trait ChartSceneSink {
    fn begin_batch(&mut self, expected_count: usize);
    fn commit_batch(&mut self);

    fn create_round_rect(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        style: ShapeStyle,
    ) -> SlotId;

    fn create_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, style: ShapeStyle) -> SlotId;

    fn create_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, style: ShapeStyle) -> SlotId;

    fn create_path(&mut self, ops: &[PathOp], closed: bool, style: ShapeStyle) -> SlotId;

    #[allow(clippy::too_many_arguments)]
    fn create_text(
        &mut self,
        x: f32,
        y: f32,
        content: &str,
        font_size: f32,
        color: [f32; 4],
        align: HorizontalAlign,
        layer: i32,
        rotation_rad: f32,
    ) -> SlotId;

    /// Attaches a Splash [`ColorGradient`] fill (Linear, Radial, Angular, or Lattice) to a shape slot.
    fn set_fill_gradient(&mut self, _slot: SlotId, _gradient: ColorGradient) {}

    /// Attaches a native Splash one-shot transition (`set_transition` + `play_once`)
    /// so `EntityStore`'s SIMD lerp animates the mark without any custom per-frame loop.
    fn animate_once(&mut self, slot: SlotId, spec: TransitionSpec);

    fn remove_slot(&mut self, slot: SlotId);
    fn clear_layer(&mut self, layer: i32);
    fn clear_all(&mut self);
}

/// Direct `splash2d-core` scene sink writing straight into `EntityStore` +
/// `RenderableTrait` inside atomic `begin_batch` / `commit_batch` transactions.
/// Works identically for Canvas 2D (`CommandBuffer` + `StaticLayerCache`),
/// WebGPU (`WgpuContext`), and native desktop shells.
pub struct SplashCoreSceneSink {
    viewport_id: ViewportId,
    next_slot: u32,
    slots: HashMap<SlotId, (ShapeId, i32)>,
}

impl SplashCoreSceneSink {
    pub fn new(viewport_id: ViewportId) -> Self {
        Self {
            viewport_id,
            next_slot: 1,
            slots: HashMap::new(),
        }
    }

    fn alloc_slot(&mut self, shape_id: ShapeId, layer: i32) -> SlotId {
        let id = SlotId(self.next_slot);
        self.next_slot = self.next_slot.wrapping_add(1).max(1);
        self.slots.insert(id, (shape_id, layer));
        id
    }

    fn register_primitive(
        &mut self,
        position: NormVector,
        primitive: ShapePrimitive,
        style: ShapeStyle,
        rotation_rad: f32,
    ) -> SlotId {
        let Some(vp) = viewport(&self.viewport_id) else {
            return SlotId(0);
        };
        let shape_id = with_renderer(&self.viewport_id, |renderer| {
            let mut r_borrow = renderer.borrow_mut();
            let r = &mut *r_borrow;
            let prim_rc = Rc::new(RefCell::new(primitive));
            let center = prim_rc.borrow().get_center();
            let id = r.scene.entity_stores.add(center, position);
            r.render_context.register(id, prim_rc);

            r.scene.entity_stores.update_transition(id, 0, |t| {
                t.fill = style.fill;
                t.stroke = style.stroke;
                t.stroke_width = vp.normalize_width(style.stroke_width);
                t.opacity = style.opacity;
                t.rotation = rotation_rad;
            });

            let layer_u16 = style.layer.max(0) as u16;
            r.scene.entity_stores.set_layer(id, layer_u16);
            r.render_context.set_layer(id, layer_u16);

            // Honor Dual-Pipeline Gating Invariant: only attach physical BSDF when active
            if let Some(mat) = style.material {
                if mat.is_physical() {
                    let bsdf = PrincipledBsdf {
                        transmission: mat.transmission,
                        ior: mat.ior,
                        dispersion: mat.dispersion,
                        roughness: mat.roughness,
                        metallic: mat.metallic,
                        specular: mat.specular,
                        ..PrincipledBsdf::default()
                    };
                    r.render_context.set_material(id, bsdf);
                }
            }

            if !r.is_batching() {
                r.render_context.update(id, &r.scene.entity_stores);
            }
            id
        })
        .unwrap_or(0);

        self.alloc_slot(shape_id, style.layer)
    }
}

impl ChartSceneSink for SplashCoreSceneSink {
    fn begin_batch(&mut self, expected_count: usize) {
        with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.begin_batch(Some(expected_count));
            }
        });
    }

    fn commit_batch(&mut self) {
        with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.commit_batch();
            }
        });
    }

    fn create_round_rect(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        style: ShapeStyle,
    ) -> SlotId {
        let Some(vp) = viewport(&self.viewport_id) else {
            return SlotId(0);
        };
        let pos = vp.normalize(x, y);
        let prim = ShapePrimitive::Rectangle(
            Rectangle::new(vp.normalize_width(width), vp.normalize_height(height))
                .with_radius(vp.normalize_min(radius)),
        );
        self.register_primitive(pos, prim, style, 0.0)
    }

    fn create_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, style: ShapeStyle) -> SlotId {
        let Some(vp) = viewport(&self.viewport_id) else {
            return SlotId(0);
        };
        let pos = vp.normalize(cx, cy);
        let prim = ShapePrimitive::Ellipse(Ellipse::new(NormVector::new(
            vp.normalize_width(rx),
            vp.normalize_height(ry),
        )));
        self.register_primitive(pos, prim, style, 0.0)
    }

    fn create_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, style: ShapeStyle) -> SlotId {
        let Some(vp) = viewport(&self.viewport_id) else {
            return SlotId(0);
        };
        let pos = vp.normalize((x1 + x2) * 0.5, (y1 + y2) * 0.5);
        let prim = ShapePrimitive::Line(Line::new(vp.normalize(x1, y1), vp.normalize(x2, y2)));
        self.register_primitive(pos, prim, style, 0.0)
    }

    fn create_path(&mut self, ops: &[PathOp], closed: bool, style: ShapeStyle) -> SlotId {
        let Some(vp) = viewport(&self.viewport_id) else {
            return SlotId(0);
        };
        let mut cmds = Vec::with_capacity(ops.len());
        for &op in ops {
            match op {
                PathOp::MoveTo(x, y) => cmds.push(PathCommand::Move {
                    position: vp.normalize(x, y),
                }),
                PathOp::LineTo(x, y) => cmds.push(PathCommand::Line {
                    position: vp.normalize(x, y),
                    radius: n32::from(0.0),
                }),
                PathOp::CubicTo {
                    cp1_x,
                    cp1_y,
                    cp2_x,
                    cp2_y,
                    x,
                    y,
                } => cmds.push(PathCommand::Bezier {
                    control1: vp.normalize(cp1_x, cp1_y),
                    control2: vp.normalize(cp2_x, cp2_y),
                    position: vp.normalize(x, y),
                }),
            }
        }
        let pos = vp.normalize(0.0, 0.0);
        let prim = ShapePrimitive::Path(Path::new(cmds, closed));
        self.register_primitive(pos, prim, style, 0.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn create_text(
        &mut self,
        x: f32,
        y: f32,
        content: &str,
        font_size: f32,
        color: [f32; 4],
        align: HorizontalAlign,
        layer: i32,
        rotation_rad: f32,
    ) -> SlotId {
        let Some(vp) = viewport(&self.viewport_id) else {
            return SlotId(0);
        };
        let pos = vp.normalize(x, y);
        let text_align = match align {
            HorizontalAlign::Left => TextAlign::Left,
            HorizontalAlign::Center => TextAlign::Center,
            HorizontalAlign::Right => TextAlign::Right,
        };
        let prim = ShapePrimitive::Text(Text::new(
            content.to_string(),
            font_size.round().max(1.0) as u32,
            "sans-serif".to_string(),
            None,
            None,
            Some(text_align),
        ));
        let style = ShapeStyle {
            fill: color,
            layer,
            ..ShapeStyle::default()
        };
        self.register_primitive(pos, prim, style, rotation_rad)
    }

    fn set_fill_gradient(&mut self, slot: SlotId, gradient: ColorGradient) {
        let Some(&(shape_id, _)) = self.slots.get(&slot) else {
            return;
        };
        with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r_borrow) = renderer.try_borrow_mut() {
                let r = &mut *r_borrow;
                r.render_context.set_fill_gradient(shape_id, Some(gradient));
                if !r.is_batching() {
                    r.render_context.update(shape_id, &r.scene.entity_stores);
                }
            }
        });
    }

    fn animate_once(&mut self, slot: SlotId, spec: TransitionSpec) {
        let Some(&(shape_id, _)) = self.slots.get(&slot) else {
            return;
        };
        if spec.duration_ms == 0 {
            return;
        }
        let Some(vp) = viewport(&self.viewport_id) else {
            return;
        };
        with_renderer(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                let end_ms = spec.delay_ms.saturating_add(spec.duration_ms).max(1);
                let base_pos = r
                    .scene
                    .entity_stores
                    .get_transform(shape_id)
                    .map(|t| t.position)
                    .unwrap_or_default();
                let origin = r
                    .scene
                    .entity_stores
                    .get_origin(shape_id)
                    .unwrap_or_default();
                let offset_x = vp.normalize_width(spec.from_offset_px.0).value;
                let offset_y = vp.normalize_height(spec.from_offset_px.1).value;
                let from_pos = if let Some((px, py)) = spec.pivot_px {
                    let pivot_norm = vp.normalize(px, py);
                    NormVector::new(
                        n32::from(
                            base_pos.x.value
                                + (pivot_norm.x.value - origin.x.value) * (1.0 - spec.from_scale.0)
                                + offset_x,
                        ),
                        n32::from(
                            base_pos.y.value
                                + (pivot_norm.y.value - origin.y.value) * (1.0 - spec.from_scale.1)
                                + offset_y,
                        ),
                    )
                } else {
                    NormVector::new(
                        n32::from(
                            base_pos.x.value
                                + origin.x.value * (1.0 - spec.from_scale.0) * spec.anchor.0
                                + offset_x,
                        ),
                        n32::from(
                            base_pos.y.value
                                + origin.y.value * (1.0 - spec.from_scale.1) * spec.anchor.1
                                + offset_y,
                        ),
                    )
                };

                r.scene
                    .entity_stores
                    .set_transition(shape_id, 0, spec.easing);
                r.scene.entity_stores.update_transition(shape_id, 0, |t| {
                    t.position = from_pos;
                    t.scale =
                        NormVector::new(n32::from(spec.from_scale.0), n32::from(spec.from_scale.1));
                    t.opacity = spec.from_opacity;
                });
                if spec.delay_ms > 0 {
                    r.scene
                        .entity_stores
                        .set_transition(shape_id, spec.delay_ms, spec.easing);
                    r.scene
                        .entity_stores
                        .update_transition(shape_id, spec.delay_ms, |t| {
                            t.position = from_pos;
                            t.scale = NormVector::new(
                                n32::from(spec.from_scale.0),
                                n32::from(spec.from_scale.1),
                            );
                            t.opacity = spec.from_opacity;
                        });
                }
                r.scene
                    .entity_stores
                    .set_transition(shape_id, end_ms, spec.easing);
                r.scene
                    .entity_stores
                    .update_transition(shape_id, end_ms, |t| {
                        t.position = base_pos;
                        t.scale =
                            NormVector::new(n32::from(spec.to_scale.0), n32::from(spec.to_scale.1));
                        t.opacity = spec.to_opacity;
                    });
                r.scene.entity_stores.play_once(shape_id);
            }
        });
    }

    fn remove_slot(&mut self, slot: SlotId) {
        if let Some((shape_id, _)) = self.slots.remove(&slot) {
            with_renderer(&self.viewport_id, |renderer| {
                if let Ok(mut r) = renderer.try_borrow_mut() {
                    r.remove_shape(shape_id);
                }
            });
        }
    }

    fn clear_layer(&mut self, layer: i32) {
        let mut to_remove: Vec<(SlotId, ShapeId)> = self
            .slots
            .iter()
            .filter_map(|(&slot, &(shape_id, l))| (l == layer).then_some((slot, shape_id)))
            .collect();
        // Remove highest shape_ids first so EntityStorage::free_ids (LIFO) hands them back
        // in deterministic ascending order, preserving z-order across redraws.
        to_remove.sort_unstable_by(|a, b| b.1.cmp(&a.1));
        for (slot, _) in to_remove {
            self.remove_slot(slot);
        }
    }

    fn clear_all(&mut self) {
        let mut all: Vec<(SlotId, ShapeId)> = self
            .slots
            .iter()
            .map(|(&slot, &(shape_id, _))| (slot, shape_id))
            .collect();
        all.sort_unstable_by(|a, b| b.1.cmp(&a.1));
        for (slot, _) in all {
            self.remove_slot(slot);
        }
    }
}

/// Lightweight headless scene sink for native unit tests and server-side inspection.
#[derive(Debug, Default)]
pub struct RecordingSceneSink {
    next_slot: u32,
    pub batch_begins: usize,
    pub batch_commits: usize,
    pub transitions_scheduled: usize,
    pub active_slots: HashMap<SlotId, (i32, &'static str)>,
    pub fill_gradients: HashMap<SlotId, ColorGradient>,
}

impl RecordingSceneSink {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc(&mut self, layer: i32, kind: &'static str) -> SlotId {
        let id = SlotId(self.next_slot.wrapping_add(1).max(1));
        self.next_slot = id.0;
        self.active_slots.insert(id, (layer, kind));
        id
    }

    pub fn count_on_layer(&self, layer: i32) -> usize {
        self.active_slots.values().filter(|&&(l, _)| l == layer).count()
    }
}

impl ChartSceneSink for RecordingSceneSink {
    fn begin_batch(&mut self, _expected_count: usize) {
        self.batch_begins += 1;
    }

    fn commit_batch(&mut self) {
        self.batch_commits += 1;
    }

    fn create_round_rect(
        &mut self,
        _x: f32,
        _y: f32,
        _width: f32,
        _height: f32,
        _radius: f32,
        style: ShapeStyle,
    ) -> SlotId {
        self.alloc(style.layer, "round_rect")
    }

    fn create_ellipse(
        &mut self,
        _cx: f32,
        _cy: f32,
        _rx: f32,
        _ry: f32,
        style: ShapeStyle,
    ) -> SlotId {
        self.alloc(style.layer, "ellipse")
    }

    fn create_line(
        &mut self,
        _x1: f32,
        _y1: f32,
        _x2: f32,
        _y2: f32,
        style: ShapeStyle,
    ) -> SlotId {
        self.alloc(style.layer, "line")
    }

    fn create_path(&mut self, _ops: &[PathOp], _closed: bool, style: ShapeStyle) -> SlotId {
        self.alloc(style.layer, "path")
    }

    #[allow(clippy::too_many_arguments)]
    fn create_text(
        &mut self,
        _x: f32,
        _y: f32,
        _content: &str,
        _font_size: f32,
        _color: [f32; 4],
        _align: HorizontalAlign,
        layer: i32,
        _rotation_rad: f32,
    ) -> SlotId {
        self.alloc(layer, "text")
    }

    fn set_fill_gradient(&mut self, slot: SlotId, gradient: ColorGradient) {
        self.fill_gradients.insert(slot, gradient);
    }

    fn animate_once(&mut self, _slot: SlotId, _spec: TransitionSpec) {
        self.transitions_scheduled += 1;
    }

    fn remove_slot(&mut self, slot: SlotId) {
        self.active_slots.remove(&slot);
        self.fill_gradients.remove(&slot);
    }

    fn clear_layer(&mut self, layer: i32) {
        let removed: Vec<SlotId> = self
            .active_slots
            .iter()
            .filter_map(|(&id, &(l, _))| (l == layer).then_some(id))
            .collect();
        for id in removed {
            self.active_slots.remove(&id);
            self.fill_gradients.remove(&id);
        }
    }

    fn clear_all(&mut self) {
        self.active_slots.clear();
        self.fill_gradients.clear();
    }
}
