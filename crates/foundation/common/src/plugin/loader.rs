use crate::plugin::manifest::{ExtensionManifest, ManifestError, SPLASH_ABI_VERSION};
use libloading::{Library, Symbol};
use std::path::{Path, PathBuf};

/// Error that can occur when dynamically loading an extension.
#[derive(Debug)]
pub enum ExtensionLoadError {
    Io(std::io::Error),
    Library(libloading::Error),
    Manifest(ManifestError),
    NotFound(String),
}

impl std::fmt::Display for ExtensionLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExtensionLoadError::Io(err) => write!(f, "IO error: {}", err),
            ExtensionLoadError::Library(err) => write!(f, "Library error: {}", err),
            ExtensionLoadError::Manifest(err) => write!(f, "Manifest error: {}", err),
            ExtensionLoadError::NotFound(name) => {
                write!(f, "Could not find extension library for: {}", name)
            }
        }
    }
}

impl std::error::Error for ExtensionLoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ExtensionLoadError::Io(err) => Some(err),
            ExtensionLoadError::Library(err) => Some(err),
            ExtensionLoadError::Manifest(err) => Some(err),
            ExtensionLoadError::NotFound(_) => None,
        }
    }
}

impl From<std::io::Error> for ExtensionLoadError {
    fn from(err: std::io::Error) -> Self {
        ExtensionLoadError::Io(err)
    }
}

impl From<libloading::Error> for ExtensionLoadError {
    fn from(err: libloading::Error) -> Self {
        ExtensionLoadError::Library(err)
    }
}

impl From<ManifestError> for ExtensionLoadError {
    fn from(err: ManifestError) -> Self {
        ExtensionLoadError::Manifest(err)
    }
}

/// Centralized candidate path resolution for native dynamic libraries.
///
/// Searches:
/// 1. `plugins/<name>` relative to current working directory
/// 2. Next to the current executable and `<exe_dir>/plugins/<name>`
/// 3. Cargo `target/debug` and `target/release` directories
/// 4. Parent workspace `../../target/debug` and `../../target/release`
/// 5. Direct filename in current working directory
pub fn get_candidate_paths(lib_names: &[&str]) -> Vec<PathBuf> {
    let mut paths = Vec::new();

    for &lib_name in lib_names {
        // 1. plugins/ and extensions/ directories relative to CWD
        paths.push(PathBuf::from("plugins").join(lib_name));
        paths.push(PathBuf::from("extensions").join(lib_name));
        paths.push(
            PathBuf::from("build")
                .join("extensions")
                .join("native")
                .join(lib_name),
        );
        paths.push(
            PathBuf::from("build")
                .join("native")
                .join("extensions")
                .join(lib_name),
        );
        paths.push(
            PathBuf::from("dist")
                .join("extensions")
                .join("native")
                .join(lib_name),
        );

        // 2. Relative to current executable
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                paths.push(parent.join(lib_name));
                paths.push(parent.join("plugins").join(lib_name));
                paths.push(parent.join("extensions").join(lib_name));
            }
        }

        // 3. Workspace target directories (development mode)
        paths.push(PathBuf::from("target").join("debug").join(lib_name));
        paths.push(PathBuf::from("target").join("release").join(lib_name));
        paths.push(
            PathBuf::from("..")
                .join("..")
                .join("target")
                .join("debug")
                .join(lib_name),
        );
        paths.push(
            PathBuf::from("..")
                .join("..")
                .join("target")
                .join("release")
                .join(lib_name),
        );

        // 4. Direct in current working directory
        paths.push(PathBuf::from(lib_name));
    }

    paths
}

/// A loaded Splash dynamic extension library with verified ABI and manifest.
pub struct ExtensionLibrary {
    lib: Library,
    manifest: ExtensionManifest,
    name: String,
    version: String,
    description: String,
}

impl ExtensionLibrary {
    /// Loads a dynamic library from a file path and verifies its Splash extension manifest.
    ///
    /// # Safety
    /// Loading dynamic libraries can execute arbitrary code during initialization routines.
    pub unsafe fn load_from_path(
        path: &Path,
        manifest_symbol_name: &[u8],
    ) -> Result<Self, ExtensionLoadError> {
        let lib = Library::new(path)?;

        // Query manifest entry point with fallback
        let manifest_symbol: Symbol<extern "C" fn() -> *const ExtensionManifest> = lib
            .get(manifest_symbol_name)
            .or_else(|_| lib.get(b"splash_extension_manifest"))?;
        let manifest_ptr = manifest_symbol();

        if manifest_ptr.is_null() {
            return Err(ExtensionLoadError::Manifest(ManifestError::NullField(
                "manifest return pointer",
            )));
        }

        let manifest = *manifest_ptr;
        manifest.verify_compatibility(SPLASH_ABI_VERSION)?;

        let name = manifest.name_str()?.to_string();
        let version = manifest.version_str()?.to_string();
        let description = manifest.description_str()?.to_string();

        Ok(Self {
            lib,
            manifest,
            name,
            version,
            description,
        })
    }

    /// Attempts to discover and load an extension matching any of the candidate library names.
    pub fn try_load_from_candidates(
        lib_names: &[&str],
        manifest_symbol_name: &[u8],
    ) -> Option<Self> {
        let candidates = get_candidate_paths(lib_names);
        for path in candidates {
            if path.exists() {
                log::debug!("[EXTENSION] Probing candidate at: {:?}", path);
                match unsafe { Self::load_from_path(&path, manifest_symbol_name) } {
                    Ok(ext) => {
                        log::info!(
                            "[EXTENSION] Successfully linked: {} v{} ({}) from {:?}",
                            ext.name,
                            ext.version,
                            ext.description,
                            path
                        );
                        return Some(ext);
                    }
                    Err(err) => {
                        log::warn!(
                            "[EXTENSION] Found library at {:?} but failed to link: {}",
                            path,
                            err
                        );
                    }
                }
            }
        }
        None
    }

    /// Access the verified manifest.
    pub fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    /// Retrieves a typed reference to the extension's VTable embedded in the manifest.
    ///
    /// # Safety
    /// The caller must ensure that `T` matches the layout of the VTable provided by this extension.
    pub unsafe fn vtable<T>(&self) -> Result<&'static T, ManifestError> {
        let ptr = self.manifest.vtable;
        if ptr.is_null() {
            return Err(ManifestError::NullField("vtable"));
        }
        Ok(&*(ptr as *const T))
    }

    /// Obtains a symbol from the loaded dynamic library.
    ///
    /// # Safety
    /// The caller must ensure the requested symbol matches the actual function signature.
    pub unsafe fn get_symbol<T>(
        &self,
        symbol_name: &[u8],
    ) -> Result<Symbol<'_, T>, libloading::Error> {
        self.lib.get(symbol_name)
    }

    /// Obtains a symbol with an optional fallback symbol name.
    ///
    /// # Safety
    /// The caller must ensure the requested symbol matches the actual function signature.
    pub unsafe fn get_symbol_fallback<T>(
        &self,
        primary: &[u8],
        fallback: &[u8],
    ) -> Result<Symbol<'_, T>, libloading::Error> {
        self.lib.get(primary).or_else(|_| self.lib.get(fallback))
    }
}
