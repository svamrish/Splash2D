use std::collections::HashMap;

use wasm_bindgen::prelude::wasm_bindgen;

use crate::engine::canvas::commands::Command;

#[wasm_bindgen]
#[derive(Clone)]
pub struct CommandBuffer {
    commands: Vec<f32>,
}

impl CommandBuffer {
    pub fn new() -> Self {
        Self {
            commands: Vec::with_capacity(1024),
        }
    }

    pub fn add_command(&mut self, cmd: Command, parameters: Option<Vec<f32>>) {
        self.commands.push(cmd as u32 as f32);
        if let Some(params) = parameters {
            self.commands.extend(params);
        }
    }

    #[inline]
    pub fn push_cmd(&mut self, cmd: Command) {
        self.commands.push(cmd as u32 as f32);
    }

    #[inline]
    pub fn push_cmd_1(&mut self, cmd: Command, p0: f32) {
        self.commands.reserve(2);
        self.commands.push(cmd as u32 as f32);
        self.commands.push(p0);
    }

    #[inline]
    pub fn push_cmd_2(&mut self, cmd: Command, p0: f32, p1: f32) {
        self.commands.reserve(3);
        self.commands.push(cmd as u32 as f32);
        self.commands.push(p0);
        self.commands.push(p1);
    }

    #[inline]
    pub fn push_cmd_3(&mut self, cmd: Command, p0: f32, p1: f32, p2: f32) {
        self.commands.reserve(4);
        self.commands.push(cmd as u32 as f32);
        self.commands.push(p0);
        self.commands.push(p1);
        self.commands.push(p2);
    }

    #[inline]
    pub fn push_cmd_4(&mut self, cmd: Command, p0: f32, p1: f32, p2: f32, p3: f32) {
        self.commands.reserve(5);
        self.commands.push(cmd as u32 as f32);
        self.commands.push(p0);
        self.commands.push(p1);
        self.commands.push(p2);
        self.commands.push(p3);
    }

    #[inline]
    pub fn push_cmd_5(&mut self, cmd: Command, p0: f32, p1: f32, p2: f32, p3: f32, p4: f32) {
        self.commands.reserve(6);
        self.commands.push(cmd as u32 as f32);
        self.commands.push(p0);
        self.commands.push(p1);
        self.commands.push(p2);
        self.commands.push(p3);
        self.commands.push(p4);
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn push_cmd_6(
        &mut self,
        cmd: Command,
        p0: f32,
        p1: f32,
        p2: f32,
        p3: f32,
        p4: f32,
        p5: f32,
    ) {
        self.commands.reserve(7);
        self.commands.push(cmd as u32 as f32);
        self.commands.push(p0);
        self.commands.push(p1);
        self.commands.push(p2);
        self.commands.push(p3);
        self.commands.push(p4);
        self.commands.push(p5);
    }

    #[inline]
    pub fn push_cmd_slice(&mut self, cmd: Command, params: &[f32]) {
        self.commands.reserve(1 + params.len());
        self.commands.push(cmd as u32 as f32);
        self.commands.extend_from_slice(params);
    }

    pub fn reserve(&mut self, additional: usize) {
        self.commands.reserve(additional);
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }

    pub fn as_slice(&self) -> &[f32] {
        &self.commands
    }
}

impl Default for CommandBuffer {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl CommandBuffer {
    pub fn ptr(&self) -> *const f32 {
        self.commands.as_ptr()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[wasm_bindgen]
#[derive(Clone)]
pub struct StringTable {
    map: HashMap<String, u32>,
    strings: Vec<String>,
    #[cfg(target_arch = "wasm32")]
    js_array: js_sys::Array,
}

impl StringTable {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            strings: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            js_array: js_sys::Array::new(),
        }
    }

    pub fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.map.get(s) {
            return id;
        }

        let id = self.strings.len() as u32;
        self.strings.push(s.to_string());
        self.map.insert(s.to_string(), id);
        #[cfg(target_arch = "wasm32")]
        self.js_array.push(&wasm_bindgen::JsValue::from_str(s));

        id
    }

    #[inline]
    pub fn get(&self, id: u32) -> Option<&str> {
        self.strings.get(id as usize).map(String::as_str)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.strings.clear();
        #[cfg(target_arch = "wasm32")]
        self.js_array.set_length(0);
    }

    #[cfg(target_arch = "wasm32")]
    #[inline]
    pub fn get_js_array(&self) -> &js_sys::Array {
        &self.js_array
    }
}

impl Default for StringTable {
    fn default() -> Self {
        Self::new()
    }
}
