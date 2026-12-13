use std::{cell::RefCell, collections::HashMap, rc::Rc};

use wasm_bindgen::prelude::wasm_bindgen;

use crate::web::jsref::shape_ref::create_shape_ref;
use crate::web::jsref::{builder::text::TextBuilder, canvas::create_shape, shape_ref::ShapeRef};
use splash2d_core::engine::animation::anim_ref::AnimRunPolicy;
use splash2d_core::engine::geometry::entity_store::ShapeId;
use splash2d_core::geometry::shapes::{ellipse::Ellipse, line::Line, rect::Rectangle};
use splash2d_core::math::coords::NormVector;
use splash2d_core::sys::runtime::with_viewport;
use splash2d_core::sys::viewport::ViewportId;

fn get_inherited_attribute<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    attr: &str,
) -> Option<&'a str> {
    let mut current = node;
    loop {
        if let Some(val) = current.attribute(attr) {
            return Some(val);
        }
        current = current.parent()?;
    }
}

#[wasm_bindgen]
pub struct SvgBuilder {
    viewport_id: ViewportId,
    id_map: Rc<RefCell<HashMap<String, ShapeId>>>,
}

#[wasm_bindgen]
impl SvgBuilder {
    pub(crate) fn new(
        viewport_id: ViewportId,
        id_map: Rc<RefCell<HashMap<String, ShapeId>>>,
    ) -> SvgBuilder {
        SvgBuilder {
            viewport_id,
            id_map,
        }
    }

    #[wasm_bindgen]
    pub fn load_svg_string(&self, svg_text: String) {
        let doc = match roxmltree::Document::parse(&svg_text) {
            Ok(d) => d,
            Err(e) => {
                splash2d_core::log_error!("Failed to parse SVG: {:?}", e);
                return;
            }
        };

        for node in doc.descendants() {
            if !node.is_element() {
                continue;
            }

            let tag = node.tag_name().name();

            let fill = get_inherited_attribute(node, "fill");
            let stroke = get_inherited_attribute(node, "stroke");
            let stroke_width = get_inherited_attribute(node, "stroke-width");

            let mut shape_ref = None;

            match tag {
                "rect" => {
                    let x = node.attribute("x").unwrap_or("0").parse().unwrap_or(0.0);
                    let y = node.attribute("y").unwrap_or("0").parse().unwrap_or(0.0);
                    let w = node
                        .attribute("width")
                        .unwrap_or("0")
                        .parse()
                        .unwrap_or(0.0);
                    let h = node
                        .attribute("height")
                        .unwrap_or("0")
                        .parse()
                        .unwrap_or(0.0);
                    shape_ref = Some(self.rectangle(x, y, w, h));
                }
                "circle" => {
                    let cx = node.attribute("cx").unwrap_or("0").parse().unwrap_or(0.0);
                    let cy = node.attribute("cy").unwrap_or("0").parse().unwrap_or(0.0);
                    let r = node.attribute("r").unwrap_or("0").parse().unwrap_or(0.0);
                    shape_ref = Some(self.ellipse(cx, cy, r, r));
                }
                "ellipse" => {
                    let cx = node.attribute("cx").unwrap_or("0").parse().unwrap_or(0.0);
                    let cy = node.attribute("cy").unwrap_or("0").parse().unwrap_or(0.0);
                    let rx = node.attribute("rx").unwrap_or("0").parse().unwrap_or(0.0);
                    let ry = node.attribute("ry").unwrap_or("0").parse().unwrap_or(0.0);
                    shape_ref = Some(self.ellipse(cx, cy, rx, ry));
                }
                "line" => {
                    let x1 = node.attribute("x1").unwrap_or("0").parse().unwrap_or(0.0);
                    let y1 = node.attribute("y1").unwrap_or("0").parse().unwrap_or(0.0);
                    let x2 = node.attribute("x2").unwrap_or("0").parse().unwrap_or(0.0);
                    let y2 = node.attribute("y2").unwrap_or("0").parse().unwrap_or(0.0);
                    shape_ref = Some(self.line(x1, y1, x2, y2));
                }
                "text" => {
                    let x = node.attribute("x").unwrap_or("0").parse().unwrap_or(0.0);
                    let y = node.attribute("y").unwrap_or("0").parse().unwrap_or(0.0);
                    let font_name = get_inherited_attribute(node, "font-family")
                        .unwrap_or("Roboto-Regular.ttf");
                    let font_size = get_inherited_attribute(node, "font-size")
                        .unwrap_or("24")
                        .parse()
                        .unwrap_or(24.0);
                    let font_color = fill.unwrap_or("#000000");
                    let text_content = node.text().unwrap_or("").trim().to_string();

                    let text_builder = TextBuilder::new(self.viewport_id)
                        .font_name(font_name.to_string())
                        .font_size(font_size)
                        .font_color(font_color.to_string());

                    let id_attr = node.attribute("id").map(|s| s.to_string());
                    let id_map_clone = self.id_map.clone();

                    wasm_bindgen_futures::spawn_local(async move {
                        let sr = text_builder.build(x, y, text_content).await;
                        if let Some(id_str) = id_attr {
                            id_map_clone.borrow_mut().insert(id_str, sr.id());
                        }
                    });

                    // Skip the synchronous style processing for text
                    continue;
                }
                _ => {}
            }

            if let Some(s) = shape_ref {
                let mut current_ref = s;

                if tag != "text" {
                    if let Some(f) = fill {
                        if f != "none" {
                            current_ref = current_ref.set_color(f.to_string());
                        }
                    }
                }

                if let Some(st) = stroke {
                    if st != "none" {
                        let sw = stroke_width.unwrap_or("1").parse().unwrap_or(1.0);
                        current_ref = current_ref.set_stroke(sw, st.to_string());
                    }
                }

                if let Some(id) = node.attribute("id") {
                    self.id_map
                        .borrow_mut()
                        .insert(id.to_string(), current_ref.id());
                }
            }
        }
    }

    fn rectangle(&self, x: f32, y: f32, width: f32, height: f32) -> ShapeRef {
        let (position, (norm_w, norm_h)) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize(x, y),
                (
                    viewport.normalize_width(width),
                    viewport.normalize_height(height),
                ),
            )
        })
        .unwrap();
        use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Rectangle(Rectangle::new(
                norm_w, norm_h,
            )))),
        )
    }

    fn ellipse(&self, x: f32, y: f32, radius_x: f32, radius_y: f32) -> ShapeRef {
        let (position, (norm_w, norm_h)) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize(x, y),
                (
                    viewport.normalize_width(radius_x),
                    viewport.normalize_height(radius_y),
                ),
            )
        })
        .unwrap();
        use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Ellipse(Ellipse::new(
                NormVector::new(norm_w, norm_h),
            )))),
        )
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32) -> ShapeRef {
        let (position, p1, p2) = with_viewport(&self.viewport_id, |viewport| {
            (
                viewport.normalize((x1 + x2) / 2.0, (y1 + y2) / 2.0),
                viewport.normalize(x1, y1),
                viewport.normalize(x2, y2),
            )
        })
        .unwrap();
        use splash2d_core::engine::geometry::shape_primitive::ShapePrimitive;
        create_shape(
            &self.viewport_id,
            position,
            Rc::new(RefCell::new(ShapePrimitive::Line(Line::new(p1, p2)))),
        )
    }

    #[wasm_bindgen]
    pub fn query_selector(&self, selector: String) -> Option<ShapeRef> {
        let id = selector.strip_prefix("#").unwrap_or(&selector);
        self.id_map
            .borrow()
            .get(id)
            .map(|shape_id| create_shape_ref(*shape_id, self.viewport_id, 0.0, AnimRunPolicy::Once))
    }
}
