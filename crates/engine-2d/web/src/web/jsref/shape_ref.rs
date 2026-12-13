use crate::web::jsref::transition::Transition;
use splash2d_core::{
    engine::{
        animation::{anim_ref::AnimRunPolicy, easing::easing_from_str, transform::Transform},
        geometry::{
            collider::ColliderShape, collision::CollisionBoundary, entity_store::ShapeId,
            shape_primitive::ShapePrimitive,
        },
    },
    gfx::color::Color,
    math::{coords::NormVector, norm::n32},
    sys::{
        runtime::{viewport, with_entities, with_renderer},
        viewport::{Viewport, ViewportId},
    },
};
use wasm_bindgen::prelude::wasm_bindgen;

macro_rules! run_with_entities {
    ($viewport_id:expr, |$entities:ident| $body:expr) => {
        with_entities($viewport_id, |$entities| $body)
    };
}

macro_rules! run_with_renderer {
    ($viewport_id:expr, |$renderer:ident| $body:expr) => {
        with_renderer($viewport_id, |$renderer| $body)
    };
}

#[wasm_bindgen]
#[derive(Debug, Clone, Copy)]
pub struct ShapeRef {
    pub(crate) shape_id: ShapeId,
    pub(crate) viewport_id: ViewportId,
}

pub fn create_shape_ref(
    id: ShapeId,
    viewport_id: ViewportId,
    _duration: f64,
    _policy: AnimRunPolicy,
) -> ShapeRef {
    ShapeRef {
        shape_id: id,
        viewport_id,
    }
}

impl ShapeRef {
    pub fn id(&self) -> ShapeId {
        self.shape_id
    }
}

#[wasm_bindgen]
impl ShapeRef {
    #[wasm_bindgen]
    pub fn create_transition(&self, time: f64, easing: String) -> Transition {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.set_transition(self.shape_id, time as u64, easing_from_str(&easing));

            Transition {
                time: time as u64,
                shape_ref: *self,
            }
        })
        .unwrap()
    }

    /// Plays this shape's keyframe transitions once on demand starting on the next frame.
    #[wasm_bindgen]
    pub fn play_once(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.play_once(self.shape_id);
        });
        *self
    }

    pub(crate) fn update_transition<F: FnMut(&mut Transform, &Viewport)>(
        &self,
        at_time: u64,
        mut update: F,
    ) {
        let Some(viewport) = viewport(&self.viewport_id) else {
            return;
        };

        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.scene
                    .entity_stores
                    .update_transition(self.shape_id, at_time, |transform| {
                        update(transform, &viewport);
                    });
                if !r.is_batching() {
                    let r_ptr = &mut *r;
                    r_ptr
                        .render_context
                        .update(self.shape_id, &r_ptr.scene.entity_stores);
                }
            }
        });
    }

    #[wasm_bindgen]
    pub fn set_color(&self, color: String) -> ShapeRef {
        self.update_transition(0, |transform, _viewport| {
            transform.fill = Color::hex_to_float_array(&color);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_stroke(&self, width: f32, color: String) -> ShapeRef {
        self.update_transition(0, |transform, viewport| {
            transform.stroke = Color::hex_to_float_array(&color);
            transform.stroke_width = viewport.normalize_width(width);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_origin(&self, x: f32, y: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let origin = viewport.normalize(x, y);

            run_with_entities!(&self.viewport_id, |entities| {
                entities.set_origin(self.shape_id, origin);
            });
        }

        *self
    }

    #[wasm_bindgen]
    pub fn set_position(&self, x: f32, y: f32) -> ShapeRef {
        self.update_transition(0, |transform, viewport| {
            transform.position = viewport.normalize(x, y);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_scale(&self, x: f32, y: f32) -> ShapeRef {
        self.update_transition(0, |transform, _viewport| {
            transform.scale = NormVector::new(n32::from(x), n32::from(y));
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_opacity(&self, opacity: f32) -> ShapeRef {
        self.update_transition(0, |transform, _viewport| {
            transform.opacity = opacity;
        });

        *self
    }

    #[wasm_bindgen]
    pub fn remove(&self) {
        run_with_renderer!(&self.viewport_id, |renderer| {
            renderer.borrow_mut().remove_shape(self.shape_id);
        });
    }

    #[wasm_bindgen]
    pub fn set_rotation(&self, angle: f32) -> ShapeRef {
        self.update_transition(0, |transform, _viewport| {
            transform.rotation = angle;
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_skew(&self, x: f32, y: f32) -> ShapeRef {
        self.update_transition(0, |transform, _viewport| {
            transform.skew = NormVector::new(n32::from(x), n32::from(y));
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_text(&self, content: String) -> ShapeRef {
        let shape_id = self.shape_id;
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                if let Some(shape_rc) = r.render_context.get_shape(shape_id) {
                    if let ShapePrimitive::Text(text) = &mut *shape_rc.borrow_mut() {
                        text.set_content(content);
                    }
                }
                let r_ptr = &mut *r;
                r_ptr.render_context.invalidate_shape_geometry(shape_id);
                r_ptr
                    .render_context
                    .update(shape_id, &r_ptr.scene.entity_stores);
                r_ptr.mark_dirty(shape_id);
            }
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_shadow(&self, offset_x: f32, offset_y: f32, spread: f32, color: String) -> ShapeRef {
        self.update_transition(0, |transform, viewport| {
            transform.shadow_offset = viewport.normalize(offset_x, offset_y);
            transform.shadow_spread = viewport.normalize_min(spread).value;
            transform.shadow_color = Color::hex_to_float_array(&color);
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_glow(&self, spread: f32, color: String) -> ShapeRef {
        self.set_shadow(0.0, 0.0, spread, color)
    }

    #[wasm_bindgen]
    #[allow(clippy::too_many_arguments)]
    pub fn set_material(
        &self,
        transmission: f32,
        ior: f32,
        dispersion: f32,
        roughness: f32,
        metallic: f32,
        specular: Option<f32>,
        subsurface: Option<String>,
        subsurface_radius: Option<f32>,
        emissive: Option<f32>,
        bevel: Option<f32>,
        clearcoat: Option<f32>,
        sheen: Option<f32>,
        _element_effect: Option<u32>,
    ) -> ShapeRef {
        let spec = specular.unwrap_or(1.0);
        let sss = match subsurface.as_deref() {
            Some(s)
                if !s.trim().is_empty()
                    && s.trim() != "0"
                    && s.trim() != "none"
                    && s.trim() != "transparent" =>
            {
                Color::hex_to_float_array(s.trim())
            }
            _ => [0.0, 0.0, 0.0, 0.0],
        };
        let sss_rad = subsurface_radius.unwrap_or(0.0);
        let em = emissive.unwrap_or(0.0);
        let bev = bevel.unwrap_or(1.0);
        let cc = clearcoat.unwrap_or(0.0);
        let sh = sheen.unwrap_or(0.0);
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.render_context.set_material(
                    self.shape_id,
                    splash2d_core::engine::material::PhysicalMaterial {
                        roughness,
                        ior,
                        transmission,
                        dispersion,
                        metallic,
                        emissive: em,
                        specular: spec,
                        subsurface: sss,
                        subsurface_radius: sss_rad,
                        bevel: bev,
                        clearcoat: cc,
                        sheen: sh,
                    },
                );
            }
        });

        *self
    }

    #[wasm_bindgen]
    pub fn set_effects(&self, ripple: bool, viscosity: Option<f32>) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.render_context
                    .set_effects(self.shape_id, ripple, viscosity);
            }
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_layer(&self, layer: u16) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.set_layer(self.shape_id, layer);
        });
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.render_context.set_layer(self.shape_id, layer);
                r.scene.entity_stores.set_layer(self.shape_id, layer);
            }
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_has_elements(&self, has_elements: bool) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.render_context
                    .set_has_elements(self.shape_id, has_elements);
            }
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_viscosity(&self, viscosity: f32) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                r.render_context.set_viscosity(self.shape_id, viscosity);
            }
        });
        *self
    }

    #[wasm_bindgen]
    pub fn trigger_water_wave(
        &self,
        origin_x: Option<f32>,
        origin_y: Option<f32>,
        viscosity: Option<f32>,
    ) -> ShapeRef {
        let ox = origin_x.unwrap_or(0.0);
        let oy = origin_y.unwrap_or(0.0);
        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(
            &format!(
                "[WASM trigger_water_wave] shape_id={}, origin=[{:.2}, {:.2}], visc={:?}",
                self.shape_id, ox, oy, viscosity
            )
            .into(),
        );
        run_with_renderer!(&self.viewport_id, |renderer| {
            if let Ok(mut r) = renderer.try_borrow_mut() {
                if let Some(v) = viscosity {
                    r.render_context.set_viscosity(self.shape_id, v);
                }
                r.render_context
                    .trigger_element_wave(self.shape_id, [ox, oy]);
            }
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_bevel(&self, bevel: f32) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            let mut mat = r
                .render_context
                .get_material(self.shape_id)
                .unwrap_or_default();
            mat.bevel = bevel;
            r.render_context.set_material(self.shape_id, mat);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_clearcoat(&self, clearcoat: f32) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            let mut mat = r
                .render_context
                .get_material(self.shape_id)
                .unwrap_or_default();
            mat.clearcoat = clearcoat;
            r.render_context.set_material(self.shape_id, mat);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_sheen(&self, sheen: f32) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            let mut mat = r
                .render_context
                .get_material(self.shape_id)
                .unwrap_or_default();
            mat.sheen = sheen;
            r.render_context.set_material(self.shape_id, mat);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_emissive(&self, emissive: f32) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            let mut mat = r
                .render_context
                .get_material(self.shape_id)
                .unwrap_or_default();
            mat.emissive = emissive;
            r.render_context.set_material(self.shape_id, mat);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_variant(&self, index: usize) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            let _ = entities.set_variant(self.shape_id, index);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn move_after(&self, target: &ShapeRef) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            renderer
                .borrow_mut()
                .move_shape_after(self.shape_id, target.id());
        });
        *self
    }

    #[wasm_bindgen]
    pub fn move_before(&self, target: &ShapeRef) -> ShapeRef {
        run_with_renderer!(&self.viewport_id, |renderer| {
            renderer
                .borrow_mut()
                .move_shape_before(self.shape_id, target.id());
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_collider_rect(&self, width: f32, height: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let norm_w = viewport.normalize_width(width);
            let norm_h = viewport.normalize_height(height);
            run_with_entities!(&self.viewport_id, |entities| {
                entities.set_collider(
                    self.shape_id,
                    Some(ColliderShape::with_collidable(
                        CollisionBoundary::rect(norm_w, norm_h),
                        true,
                    )),
                );
            });
        }
        *self
    }

    #[wasm_bindgen]
    pub fn set_collider_circle(&self, radius: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let norm_r = viewport.normalize_min(radius);
            run_with_entities!(&self.viewport_id, |entities| {
                entities.set_collider(
                    self.shape_id,
                    Some(ColliderShape::with_collidable(
                        CollisionBoundary::circle(NormVector::default(), norm_r),
                        true,
                    )),
                );
            });
        }
        *self
    }

    #[wasm_bindgen]
    pub fn set_collider_circle_at(&self, cx: f32, cy: f32, radius: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let center = viewport.normalize(cx, cy);
            let norm_r = viewport.normalize_min(radius);
            run_with_entities!(&self.viewport_id, |entities| {
                entities.set_collider(
                    self.shape_id,
                    Some(ColliderShape::with_collidable(
                        CollisionBoundary::circle(center, norm_r),
                        true,
                    )),
                );
            });
        }
        *self
    }

    #[wasm_bindgen]
    pub fn collides_with(&self, other: &ShapeRef) -> bool {
        if self.viewport_id != other.viewport_id {
            return false;
        }
        let id_a = self.shape_id;
        let id_b = other.shape_id;

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(id_a) {
                if let Some(shape_rc) = r.render_context.get_shape(id_a) {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(id_a, &shape_borrow);
                }
            }
            if !r.scene.entity_stores.is_collidable(id_b) {
                if let Some(shape_rc) = r.render_context.get_shape(id_b) {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(id_b, &shape_borrow);
                }
            }
            let hit = r.scene.entity_stores.check_collision(id_a, id_b);
            if hit {
                r.handle_collision_event(id_a, id_b);
            }
            hit
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        let norm_pt = match viewport(&self.viewport_id) {
            Some(v) => v.normalize(x, y),
            None => return false,
        };
        let id = self.shape_id;

        run_with_renderer!(&self.viewport_id, |renderer| {
            let mut r = renderer.borrow_mut();
            if !r.scene.entity_stores.is_collidable(id) {
                if let Some(shape_rc) = r.render_context.get_shape(id) {
                    let shape_borrow = shape_rc.borrow();
                    r.scene.entity_stores.init_collider(id, &shape_borrow);
                }
            }
            r.scene
                .entity_stores
                .hit_test_point(id, norm_pt.x.value, norm_pt.y.value)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn is_collidable(&self) -> bool {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.is_collidable(self.shape_id)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn clear_collider(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.set_collider(self.shape_id, None);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn start(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.start(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn stop(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.stop(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn pause(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.pause(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn resume(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.resume(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn set_loop(&self, loop_anim: bool) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.set_loop(self.shape_id, loop_anim);
        });
        *self
    }

    #[wasm_bindgen(js_name = loop)]
    pub fn r#loop(&self, loop_anim: bool) -> ShapeRef {
        self.set_loop(loop_anim)
    }

    #[wasm_bindgen]
    pub fn set_speed(&self, x: f32, y: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let speed = NormVector::new(viewport.normalize_width(x), viewport.normalize_height(y));
            run_with_entities!(&self.viewport_id, |entities| {
                entities.set_speed(self.shape_id, speed);
            });
        }
        *self
    }

    #[wasm_bindgen]
    pub fn set_reactive(&self, speed_x: f32, speed_y: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let speed = NormVector::new(
                viewport.normalize_width(speed_x),
                viewport.normalize_height(speed_y),
            );
            run_with_entities!(&self.viewport_id, |entities| {
                entities.set_speed(self.shape_id, speed);
            });
        }
        *self
    }

    #[wasm_bindgen]
    pub fn trigger(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.trigger(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn trigger_with(&self, speed_x: f32, speed_y: f32) -> ShapeRef {
        if let Some(viewport) = viewport(&self.viewport_id) {
            let speed = NormVector::new(
                viewport.normalize_width(speed_x),
                viewport.normalize_height(speed_y),
            );
            run_with_entities!(&self.viewport_id, |entities| {
                entities.trigger_with(self.shape_id, speed);
            });
        }
        *self
    }

    #[wasm_bindgen]
    pub fn stop_moving(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.stop_moving(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn reset_movement(&self) -> ShapeRef {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.reset_movement(self.shape_id);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn is_moving(&self) -> bool {
        run_with_entities!(&self.viewport_id, |entities| {
            entities.is_moving(self.shape_id)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn trigger_on(&self, event_type: String) -> ShapeRef {
        use splash2d_core::engine::events::EventType;
        let et = match event_type.to_lowercase().as_str() {
            "click" | "mouseclick" => EventType::MouseClick,
            "mousedown" | "pointerdown" | "down" => EventType::MouseDown,
            "mouseup" | "pointerup" | "up" => EventType::MouseUp,
            "mousemove" | "pointermove" | "move" => EventType::MouseMove,
            "moveover" => EventType::MoveOver,
            "mouseover" | "hover" | "starthover" => EventType::MouseOver,
            "mouseout" | "endhover" => EventType::MouseOut,
            "keypress" => EventType::KeyPress,
            "keydown" => EventType::KeyDown,
            "keyup" => EventType::KeyUp,
            "collision" => EventType::Collision,
            "frame" | "renderframe" => EventType::RenderFrame,
            _ => EventType::MouseClick,
        };
        run_with_entities!(&self.viewport_id, |entities| {
            entities.set_trigger_on(self.shape_id, et);
        });
        *self
    }

    #[wasm_bindgen]
    pub fn register_event(&self, event_type: String) -> ShapeRef {
        use splash2d_core::engine::events::EventType;
        let et = match event_type.to_lowercase().as_str() {
            "click" | "mouseclick" => EventType::MouseClick,
            "mousedown" | "pointerdown" | "down" => EventType::MouseDown,
            "mouseup" | "pointerup" | "up" => EventType::MouseUp,
            "mousemove" | "pointermove" | "move" => EventType::MouseMove,
            "moveover" => EventType::MoveOver,
            "mouseover" | "hover" | "starthover" => EventType::MouseOver,
            "mouseout" | "endhover" => EventType::MouseOut,
            "keypress" => EventType::KeyPress,
            "keydown" => EventType::KeyDown,
            "keyup" => EventType::KeyUp,
            "collision" => EventType::Collision,
            "frame" | "renderframe" => EventType::RenderFrame,
            _ => EventType::MouseClick,
        };
        run_with_entities!(&self.viewport_id, |entities| {
            entities.register_event(self.shape_id, et);
        });
        *self
    }

    #[wasm_bindgen(js_name = clone)]
    pub fn clone_shape(&self) -> Option<ShapeRef> {
        run_with_renderer!(&self.viewport_id, |renderer| {
            let new_id = renderer.borrow_mut().clone_shape(self.shape_id)?;
            Some(create_shape_ref(
                new_id,
                self.viewport_id,
                0.0,
                AnimRunPolicy::Once,
            ))
        })
        .flatten()
    }

    #[wasm_bindgen]
    pub fn duplicate(&self, offset_x: Option<f32>, offset_y: Option<f32>) -> Option<ShapeRef> {
        let viewport = viewport(&self.viewport_id)?;
        let dx = offset_x.unwrap_or(20.0);
        let dy = offset_y.unwrap_or(20.0);
        let norm_offset =
            NormVector::new(viewport.normalize_width(dx), viewport.normalize_height(dy));

        run_with_renderer!(&self.viewport_id, |renderer| {
            let new_id = renderer
                .borrow_mut()
                .duplicate_shape(self.shape_id, norm_offset)?;
            Some(create_shape_ref(
                new_id,
                self.viewport_id,
                0.0,
                AnimRunPolicy::Once,
            ))
        })
        .flatten()
    }

    #[wasm_bindgen]
    pub fn copy(&self) -> bool {
        run_with_renderer!(&self.viewport_id, |renderer| {
            renderer.borrow_mut().copy_shape(self.shape_id)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn cut(&self) -> bool {
        run_with_renderer!(&self.viewport_id, |renderer| {
            renderer.borrow_mut().cut_shape(self.shape_id)
        })
        .unwrap_or(false)
    }
}
