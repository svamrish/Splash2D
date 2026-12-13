pub mod macros;
pub mod manifest;

#[cfg(all(feature = "loader", not(target_arch = "wasm32")))]
pub mod loader;

pub use crate::declare_splash_extension;
pub use manifest::*;

#[cfg(all(feature = "loader", not(target_arch = "wasm32")))]
pub use loader::*;
