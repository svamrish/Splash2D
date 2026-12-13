use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlCanvasElement, Window};

pub fn get_window() -> Option<Window> {
    web_sys::window()
}

pub fn get_document() -> Option<Document> {
    get_window().and_then(|w| w.document())
}

pub fn get_canvas(id: &str) -> Option<HtmlCanvasElement> {
    get_document()
        .and_then(|doc| doc.get_element_by_id(id))
        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
}
