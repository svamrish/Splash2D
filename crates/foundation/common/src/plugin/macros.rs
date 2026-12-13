/// Declares the standard C ABI extension exports for a Splash extension.
///
/// This macro generates:
/// - A namespaced manifest function (e.g. `splash2d_modifiers_manifest`) or `splash_extension_manifest`.
#[macro_export]
macro_rules! declare_splash_extension {
    (
        manifest_fn: $manifest_fn:ident,
        name: $name:expr,
        version: $version:expr,
        description: $desc:expr,
        vtable: $vtable:expr $(,)?
    ) => {
        static __SPLASH_EXT_NAME: &[u8] = concat!($name, "\0").as_bytes();
        static __SPLASH_EXT_VER: &[u8] = concat!($version, "\0").as_bytes();
        static __SPLASH_EXT_DESC: &[u8] = concat!($desc, "\0").as_bytes();

        static __SPLASH_EXT_MANIFEST: $crate::plugin::ExtensionManifest =
            $crate::plugin::ExtensionManifest::new(
                __SPLASH_EXT_NAME.as_ptr() as *const ::std::os::raw::c_char,
                __SPLASH_EXT_VER.as_ptr() as *const ::std::os::raw::c_char,
                __SPLASH_EXT_DESC.as_ptr() as *const ::std::os::raw::c_char,
            )
            .with_vtable($vtable);

        /// Returns the standard Splash extension manifest.
        #[no_mangle]
        pub extern "C" fn $manifest_fn() -> *const $crate::plugin::ExtensionManifest {
            &__SPLASH_EXT_MANIFEST
        }
    };
    (
        manifest_fn: $manifest_fn:ident,
        name: $name:expr,
        version: $version:expr,
        description: $desc:expr $(,)?
    ) => {
        $crate::declare_splash_extension! {
            manifest_fn: $manifest_fn,
            name: $name,
            version: $version,
            description: $desc,
            vtable: ::std::ptr::null(),
        }
    };
    (
        name: $name:expr,
        version: $version:expr,
        description: $desc:expr,
        vtable: $vtable:expr $(,)?
    ) => {
        $crate::declare_splash_extension! {
            manifest_fn: splash_extension_manifest,
            name: $name,
            version: $version,
            description: $desc,
            vtable: $vtable,
        }
    };
    (
        name: $name:expr,
        version: $version:expr,
        description: $desc:expr $(,)?
    ) => {
        $crate::declare_splash_extension! {
            manifest_fn: splash_extension_manifest,
            name: $name,
            version: $version,
            description: $desc,
            vtable: ::std::ptr::null(),
        }
    };
}
