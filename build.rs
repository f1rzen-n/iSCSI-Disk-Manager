fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/app_icon.ico");
        resource
            .compile()
            .expect("Failed to embed the Windows application icon");
    }
    println!("cargo:rerun-if-changed=assets/app_icon.ico");
}
