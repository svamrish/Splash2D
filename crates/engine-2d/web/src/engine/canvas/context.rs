use splash2d_core::{
    engine::geometry::{entity_store::ShapeId, shape_primitive::ShapePrimitive},
    math::coords::Extent,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use wasm_bindgen::JsCast;

use crate::engine::canvas::{
    command_context::Canvas2DCommandBuilder, layer_cache::StaticLayerCache, paint::CanvasPaint,
};

pub struct Canvas2DContext {
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) canvas: web_sys::CanvasRenderingContext2d,
    pub(crate) canvas_element: web_sys::HtmlCanvasElement,
    pub(crate) commands: RefCell<Canvas2DCommandBuilder>,
    pub(crate) extent: Extent,
    pub(crate) dpr: f32,
    pub shapes: Vec<Option<Rc<RefCell<ShapePrimitive>>>>,
    pub(crate) group_ids: Vec<ShapeId>,
    pub(crate) materials: Vec<Option<splash2d_core::engine::material::PrincipledBsdf>>,
    pub(crate) paints: Vec<Option<CanvasPaint>>,
    pub(crate) background_color: [f32; 4],
    pub(crate) image_ref_counts: HashMap<u64, usize>,
    pub(crate) static_layers: StaticLayerCache,
}

impl Canvas2DContext {
    pub fn new(canvas: web_sys::HtmlCanvasElement) -> Self {
        let mut target_canvas = canvas;
        let mut context_opt = target_canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|ctx| ctx.dyn_into::<web_sys::CanvasRenderingContext2d>().ok());

        if context_opt.is_none() {
            if let Some(parent) = target_canvas.parent_node() {
                if let Ok(new_node) = target_canvas.clone_node_with_deep(false) {
                    if let Ok(new_canvas) = new_node.dyn_into::<web_sys::HtmlCanvasElement>() {
                        let _ = parent.replace_child(&new_canvas, &target_canvas);
                        context_opt = new_canvas.get_context("2d").ok().flatten().and_then(|ctx| {
                            ctx.dyn_into::<web_sys::CanvasRenderingContext2d>().ok()
                        });
                        target_canvas = new_canvas;
                    }
                }
            }
        }

        let context = context_opt.expect("Failed to obtain CanvasRenderingContext2d");
        let ext = Extent::new(target_canvas.width() as f32, target_canvas.height() as f32);

        Self {
            canvas: context,
            canvas_element: target_canvas,
            extent: ext,
            dpr: 1.0,
            commands: RefCell::new(Canvas2DCommandBuilder::new()),
            shapes: Vec::new(),
            group_ids: Vec::new(),
            materials: Vec::new(),
            paints: Vec::new(),
            background_color: splash2d_core::sys::constants::DEFAULT_VIEWPORT_BG_COLOR
                .to_float_array(),
            image_ref_counts: HashMap::new(),
            static_layers: StaticLayerCache::new(),
        }
    }

    pub(crate) fn canvas_element(&self) -> &web_sys::HtmlCanvasElement {
        &self.canvas_element
    }
}
