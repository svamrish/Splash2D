use crate::{
    engine::geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive, EntityRegistry},
    math::{coords::NormVector, norm::n32},
};

use std::{cell::RefCell, rc::Rc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransformStrategy {
    /// Full per-frame CPU evaluation (e.g. Canvas 2D fallback or CPU debug mode)
    #[default]
    PerFrameCpu,
    /// Continuous hardware shader segment evaluation (e.g. WebGPU, native WGPU vertex shaders)
    ContinuousSegment,
}

pub trait RenderableTrait {
    fn reserve(&mut self, _count: usize) {}
    fn register(&mut self, shape_id: ShapeId, shape: Rc<RefCell<ShapePrimitive>>);
    fn unregister(&mut self, shape_id: ShapeId);
    fn update(&mut self, shape_id: ShapeId, entities: &EntityRegistry);
    fn update_batch(&mut self, shape_ids: &[ShapeId], entities: &EntityRegistry) {
        for &id in shape_ids {
            self.update(id, entities);
        }
    }
    fn remove(&mut self, shape_id: ShapeId, entities: &EntityRegistry);
    fn clear(&mut self);
    fn move_shape_after(&mut self, shape_id: ShapeId, target_id: ShapeId);
    fn move_shape_before(&mut self, shape_id: ShapeId, target_id: ShapeId);

    fn begin_frame(&mut self) {}
    fn render_shapes(&mut self, shape_ids: &[ShapeId], entities: &EntityRegistry);
    /// Renders a static baked layer; returns `true` if handled (allowing `is_dirty` to be cleared),
    /// or `false` to fall back to `render_shapes`.
    fn render_static_layer(
        &mut self,
        _target_id: u64,
        _shape_ids: &[ShapeId],
        _is_dirty: bool,
        _entities: &EntityRegistry,
    ) -> bool {
        false
    }
    fn end_frame(&mut self) {}
    fn invalidate_batches(&mut self) {}
    /// Invalidates cached geometry/vertices for a single shape whose internal geometry
    /// or text content was mutated in-place.
    fn invalidate_shape_geometry(&mut self, _shape_id: ShapeId) {}
    fn set_layer(&mut self, _shape_id: ShapeId, _layer: u16) {}

    fn set_material(
        &mut self,
        _shape_id: ShapeId,
        _material: crate::engine::material::PrincipledBsdf,
    ) {
    }
    fn get_material(&self, _shape_id: ShapeId) -> Option<crate::engine::material::PrincipledBsdf> {
        None
    }

    fn set_fill_gradient(
        &mut self,
        _shape_id: ShapeId,
        _gradient: Option<crate::gfx::gradient::ColorGradient>,
    ) {
    }
    fn get_fill_gradient(
        &self,
        _shape_id: ShapeId,
    ) -> Option<crate::gfx::gradient::ColorGradient> {
        None
    }

    fn set_has_elements(&mut self, _shape_id: ShapeId, _has_elements: bool) {}
    fn trigger_element_wave(&mut self, _shape_id: ShapeId, _origin: [f32; 2]) {}
    fn set_viscosity(&mut self, _shape_id: ShapeId, _viscosity: f32) {}
    fn set_effects(&mut self, _shape_id: ShapeId, _ripple: bool, _viscosity: Option<f32>) {}
    fn set_background_color(&mut self, _color: [f32; 4]) {}
    fn get_background_color(&self) -> [f32; 4] {
        crate::sys::constants::DEFAULT_VIEWPORT_BG_COLOR.to_float_array()
    }

    fn step_shapes(&mut self, time_ms: u64) -> bool;

    fn transform_strategy(&self) -> TransformStrategy {
        TransformStrategy::PerFrameCpu
    }

    fn set_transform_strategy(&mut self, _strategy: TransformStrategy) {}

    fn hit_test(&self, shape_id: ShapeId, x: f32, y: f32, entities: &EntityRegistry) -> bool {
        if !entities.is_collidable(shape_id) {
            return false;
        }
        if let Some(shape) = self.get_shape(shape_id) {
            let shape_borrow = shape.borrow();
            if let Some(boundary) = entities.get_collision_boundary(shape_id, &shape_borrow) {
                if let (Some(transform), Some(origin)) = (
                    entities.get_transform(shape_id),
                    entities.get_origin(shape_id),
                ) {
                    let pos = NormVector::new(
                        origin.x + transform.position.x,
                        origin.y + transform.position.y,
                    );
                    let world_boundary = boundary.offset(pos);
                    let point = NormVector::new(n32::from(x), n32::from(y));
                    return world_boundary.contains_point(point);
                }
            }
        }
        false
    }

    fn set_vsync(&mut self, _enabled: bool) {}
    fn is_vsync(&self) -> bool {
        false
    }

    fn set_adaptive_tessellation(&mut self, _enabled: bool) {}
    fn is_adaptive_tessellation(&self) -> bool {
        true
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn set_scale_factor(&mut self, _scale_factor: f32) {}

    fn get_shape(&self, shape_id: ShapeId) -> Option<Rc<RefCell<ShapePrimitive>>>;

    fn as_any(&self) -> &dyn std::any::Any;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    // // Methods for Render Targets (Offscreen Rendering)
    // fn create_render_target(&mut self, _width: u32, _height: u32) -> usize {
    //     0
    // }
    // fn set_render_target(&mut self, _target: Option<usize>) {}
    // fn draw_render_target(&mut self, _target: usize, _x: f32, _y: f32, _w: f32, _h: f32) {}
    // fn clear_render_target(&mut self, _target: usize) {}
}
