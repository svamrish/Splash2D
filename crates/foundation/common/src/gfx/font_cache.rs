use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

/// In-memory cache for raw font binary buffers (TTF, OTF).
#[derive(Debug)]
pub struct FontCache {
    font_buffers: HashMap<String, Vec<u8>>,
}

static FONT_CACHE: OnceLock<Mutex<FontCache>> = OnceLock::new();

/// Returns the thread-safe global singleton font cache.
pub fn get_font_cache() -> &'static Mutex<FontCache> {
    FONT_CACHE.get_or_init(|| Mutex::new(FontCache::new()))
}

impl Default for FontCache {
    fn default() -> Self {
        Self::new()
    }
}

impl FontCache {
    /// Creates a new empty `FontCache`.
    pub fn new() -> Self {
        Self {
            font_buffers: HashMap::new(),
        }
    }

    /// Checks if a font buffer is present by name.
    pub fn has_font_buffer(&self, font_name: &str) -> bool {
        self.font_buffers.contains_key(font_name)
    }

    /// Retrieves a reference to the raw font bytes if present.
    pub fn get_font_buffer(&self, font_name: &str) -> Option<&Vec<u8>> {
        self.font_buffers.get(font_name)
    }

    /// Adds a font buffer to the cache if not already present.
    pub fn add_font_buffer(&mut self, font_name: String, font_buffer: Vec<u8>) {
        if self.has_font_buffer(&font_name) {
            return;
        }
        self.font_buffers.insert(font_name, font_buffer);
    }

    /// Removes a font buffer by name if present.
    pub fn remove_font_buffer(&mut self, font_name: &str) {
        self.font_buffers.remove(font_name);
    }

    /// Clears all cached font buffers.
    pub fn clear(&mut self) {
        self.font_buffers.clear();
    }

    /// Returns the number of cached font buffers.
    pub fn len(&self) -> usize {
        self.font_buffers.len()
    }

    /// Returns `true` if no font buffers are cached.
    pub fn is_empty(&self) -> bool {
        self.font_buffers.is_empty()
    }
}
