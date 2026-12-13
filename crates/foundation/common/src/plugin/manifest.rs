use std::ffi::{c_void, CStr};
use std::os::raw::c_char;

/// 4-byte magic identifier for all Splash extensions: b"SPLS"
pub const SPLASH_MAGIC: [u8; 4] = *b"SPLS";

/// Current ABI version for the Splash Extension Framework
pub const SPLASH_ABI_VERSION: u32 = 1;

/// Error type when verifying extension manifest compatibility
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    InvalidMagic([u8; 4]),
    IncompatibleAbi { expected: u32, found: u32 },
    NullField(&'static str),
    Utf8Error(&'static str),
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ManifestError::InvalidMagic(m) => write!(f, "Invalid magic bytes: {:?}", m),
            ManifestError::IncompatibleAbi { expected, found } => {
                write!(
                    f,
                    "Incompatible ABI: expected {}, found {}",
                    expected, found
                )
            }
            ManifestError::NullField(field) => {
                write!(f, "Required manifest field is null: {}", field)
            }
            ManifestError::Utf8Error(field) => write!(f, "Invalid UTF-8 in field: {}", field),
        }
    }
}

impl std::error::Error for ManifestError {}

/// Standard C-ABI manifest exported by every Splash dynamic extension.
/// Focuses strictly on binary identity, versioning, ABI safety, and interface VTable.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionManifest {
    pub magic: [u8; 4],
    pub abi_version: u32,
    pub name: *const c_char,
    pub version: *const c_char,
    pub description: *const c_char,
    pub vtable: *const c_void,
}

// Safety: The string and vtable pointers in ExtensionManifest refer to static items with 'static lifetime.
unsafe impl Send for ExtensionManifest {}
unsafe impl Sync for ExtensionManifest {}

impl ExtensionManifest {
    pub const fn new(
        name: *const c_char,
        version: *const c_char,
        description: *const c_char,
    ) -> Self {
        Self {
            magic: SPLASH_MAGIC,
            abi_version: SPLASH_ABI_VERSION,
            name,
            version,
            description,
            vtable: std::ptr::null(),
        }
    }

    pub const fn with_vtable(mut self, vtable: *const c_void) -> Self {
        self.vtable = vtable;
        self
    }

    pub fn vtable_ptr(&self) -> *const c_void {
        self.vtable
    }

    pub fn is_valid_magic(&self) -> bool {
        self.magic == SPLASH_MAGIC
    }

    pub fn verify_compatibility(&self, expected_abi: u32) -> Result<(), ManifestError> {
        if !self.is_valid_magic() {
            return Err(ManifestError::InvalidMagic(self.magic));
        }
        if self.abi_version != expected_abi {
            return Err(ManifestError::IncompatibleAbi {
                expected: expected_abi,
                found: self.abi_version,
            });
        }
        if self.name.is_null() {
            return Err(ManifestError::NullField("name"));
        }
        if self.version.is_null() {
            return Err(ManifestError::NullField("version"));
        }
        if self.description.is_null() {
            return Err(ManifestError::NullField("description"));
        }
        Ok(())
    }

    pub fn name_str(&self) -> Result<&str, ManifestError> {
        if self.name.is_null() {
            return Err(ManifestError::NullField("name"));
        }
        unsafe { CStr::from_ptr(self.name) }
            .to_str()
            .map_err(|_| ManifestError::Utf8Error("name"))
    }

    pub fn version_str(&self) -> Result<&str, ManifestError> {
        if self.version.is_null() {
            return Err(ManifestError::NullField("version"));
        }
        unsafe { CStr::from_ptr(self.version) }
            .to_str()
            .map_err(|_| ManifestError::Utf8Error("version"))
    }

    pub fn description_str(&self) -> Result<&str, ManifestError> {
        if self.description.is_null() {
            return Err(ManifestError::NullField("description"));
        }
        unsafe { CStr::from_ptr(self.description) }
            .to_str()
            .map_err(|_| ManifestError::Utf8Error("description"))
    }
}
