use splash_common::declare_splash_extension;
use splash_common::plugin::{ExtensionManifest, ManifestError, SPLASH_ABI_VERSION, SPLASH_MAGIC};
use std::ffi::CString;

#[test]
fn test_manifest_creation_and_fields() {
    let name = CString::new("test-extension").unwrap();
    let version = CString::new("1.2.3").unwrap();
    let desc = CString::new("Test Extension Description").unwrap();

    let manifest = ExtensionManifest::new(name.as_ptr(), version.as_ptr(), desc.as_ptr());

    assert_eq!(manifest.magic, SPLASH_MAGIC);
    assert_eq!(manifest.abi_version, SPLASH_ABI_VERSION);
    assert_eq!(manifest.name_str().unwrap(), "test-extension");
    assert_eq!(manifest.version_str().unwrap(), "1.2.3");
    assert_eq!(
        manifest.description_str().unwrap(),
        "Test Extension Description"
    );
    assert!(manifest.verify_compatibility(SPLASH_ABI_VERSION).is_ok());
}

#[test]
fn test_manifest_compatibility_checks() {
    let name = CString::new("test-ext").unwrap();
    let version = CString::new("0.1.0").unwrap();
    let desc = CString::new("Desc").unwrap();

    let mut manifest = ExtensionManifest::new(name.as_ptr(), version.as_ptr(), desc.as_ptr());

    // Mismatched ABI
    assert_eq!(
        manifest.verify_compatibility(999),
        Err(ManifestError::IncompatibleAbi {
            expected: 999,
            found: SPLASH_ABI_VERSION,
        })
    );

    // Corrupted magic
    manifest.magic = *b"CORR";
    assert_eq!(
        manifest.verify_compatibility(SPLASH_ABI_VERSION),
        Err(ManifestError::InvalidMagic(*b"CORR"))
    );
    manifest.magic = SPLASH_MAGIC;

    // Null field
    manifest.name = std::ptr::null();
    assert_eq!(
        manifest.verify_compatibility(SPLASH_ABI_VERSION),
        Err(ManifestError::NullField("name"))
    );
}

mod macro_test {
    use super::*;

    #[repr(C)]
    struct DummyVTable {
        pub add: extern "C" fn(i32, i32) -> i32,
    }

    extern "C" fn dummy_add(a: i32, b: i32) -> i32 {
        a + b
    }

    static DUMMY_VTABLE: DummyVTable = DummyVTable { add: dummy_add };

    declare_splash_extension! {
        name: "macro-extension",
        version: "0.2.0",
        description: "Testing declare_splash_extension macro",
        vtable: &DUMMY_VTABLE as *const _ as *const std::ffi::c_void,
    }

    #[test]
    fn test_declare_macro_export() {
        let manifest_ptr = splash_extension_manifest();
        assert!(!manifest_ptr.is_null());
        let manifest = unsafe { *manifest_ptr };

        assert!(manifest.is_valid_magic());
        assert_eq!(manifest.name_str().unwrap(), "macro-extension");
        assert_eq!(manifest.version_str().unwrap(), "0.2.0");
        assert_eq!(
            manifest.description_str().unwrap(),
            "Testing declare_splash_extension macro"
        );
        assert!(!manifest.vtable.is_null());
        let vtable = unsafe { &*(manifest.vtable as *const DummyVTable) };
        assert_eq!((vtable.add)(10, 20), 30);
    }
}

#[cfg(feature = "loader")]
#[test]
fn test_candidate_paths() {
    use splash_common::plugin::get_candidate_paths;
    let paths = get_candidate_paths(&["splash2d_test.dll"]);
    assert!(!paths.is_empty());
    assert!(paths
        .iter()
        .any(|p| p.to_string_lossy().contains("plugins")));
    assert!(paths.iter().any(|p| p.to_string_lossy().contains("target")));
}
