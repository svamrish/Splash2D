use std::{cell::RefCell, rc::Rc};

use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::shape_ref::{create_shape_ref, ShapeRef};
use splash2d_core::engine::geometry::group::Group;
use splash2d_core::engine::{animation::anim_ref::AnimRunPolicy, geometry::entity_store::ShapeId};
use splash2d_core::math::coords::NormVector;
use splash2d_core::sys::{
    runtime::{normalize, with_renderer},
    viewport::ViewportId,
};

#[wasm_bindgen]
pub struct GroupRef {
    pub base: ShapeRef,
}

#[wasm_bindgen]
pub struct GroupBuilder {
    viewport_id: ViewportId,
    x: f32,
    y: f32,
    children: Vec<ShapeId>,
}

#[wasm_bindgen]
impl GroupBuilder {
    pub(crate) fn new(viewport_id: ViewportId, x: f32, y: f32) -> GroupBuilder {
        GroupBuilder {
            viewport_id,
            x,
            y,
            children: Vec::new(),
        }
    }

    #[wasm_bindgen]
    pub fn add_child(mut self, child: &ShapeRef) -> GroupBuilder {
        self.children.push(child.id());
        self
    }

    #[wasm_bindgen]
    pub fn build(mut self) -> GroupRef {
        if self.children.is_empty() {
            panic!("Group must have at least one child");
        }

        let viewport_id = self.viewport_id;
        let position = normalize(&viewport_id, self.x, self.y).expect("failed to normalize");

        let group_entity = with_renderer(&viewport_id, |renderer| {
            let mut r_borrow = renderer.borrow_mut();
            let r = &mut *r_borrow;

            let mut group = Group::new();
            for &child_id in &self.children {
                let shape_rc = r
                    .render_context
                    .get_shape(child_id)
                    .expect("get_shape failed");
                if let Some((origin, transform, track, variants, collider)) =
                    r.scene.entity_stores.take_entity(child_id)
                {
                    group.add(
                        shape_rc,
                        Some(origin),
                        Some(transform),
                        track,
                        variants,
                        Some(collider),
                    );
                }
            }
            for &child_id in &self.children {
                r.render_context.remove(child_id, &r.scene.entity_stores);
            }

            use splash2d_core::engine::geometry::shape_trait::DimensionTrait;
            let center = group.get_center();
            let id = r.scene.entity_stores.add(center, position);

            use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
            r.render_context.register(
                id,
                Rc::new(RefCell::new(ShapePrimitive::Group(Box::new(group)))),
            );
            r.render_context.update(id, &r.scene.entity_stores);
            id
        })
        .expect("Failed to build group");

        self.children.clear();

        GroupRef {
            base: create_shape_ref(group_entity, viewport_id, 0.0, AnimRunPolicy::Once),
        }
    }
}

#[wasm_bindgen]
impl GroupRef {
    #[wasm_bindgen]
    pub fn ungroup(self) {
        let viewport_id = self.base.viewport_id;
        let group_id = self.base.id();
        let mut _new_shape_refs = Vec::new();

        with_renderer(&viewport_id, |renderer| {
            let mut renderer_mut = renderer.borrow_mut();

            let group_position = renderer_mut
                .scene
                .entity_stores
                .get_transform(group_id)
                .map(|t| t.position)
                .unwrap_or_default();

            let shape_rc = renderer_mut.render_context.get_shape(group_id);
            if let Some(shape_rc) = shape_rc {
                let mut shape_mut = shape_rc.borrow_mut();
                use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
                if let ShapePrimitive::Group(group) = &mut *shape_mut {
                    let (mut children, mut shapes) = group.take_entities();
                    for (id, shape_slot) in shapes.iter_mut().enumerate() {
                        let shape = shape_slot.take();
                        let entity_data = children.take_entity(id);
                        if let (
                            Some(shape_rc_inner),
                            Some((origin, transform, track, variants, collider)),
                        ) = (shape, entity_data)
                        {
                            let pos = NormVector::new(
                                origin.x + group_position.x,
                                origin.y + group_position.y,
                            );

                            let new_id = renderer_mut
                                .scene
                                .entity_stores
                                .add_with_track(pos, transform, track, variants, collider);
                            renderer_mut.render_context.register(new_id, shape_rc_inner);

                            _new_shape_refs.push(create_shape_ref(
                                new_id,
                                viewport_id,
                                0.0,
                                AnimRunPolicy::Once,
                            ));
                        }
                    }
                }
            }

            renderer_mut.remove_shape(group_id);
        });
    }
}
