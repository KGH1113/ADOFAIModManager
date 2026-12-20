fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../resources/AppIcon.ico");
    // GPUI's Windows platform loads icon resource 1 for the window and the
    // taskbar, and Explorer shows it for the executable and its shortcuts.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../resources/AppIcon.ico");
        resource
            .compile()
            .expect("embed the Windows application icon");
    }
}
