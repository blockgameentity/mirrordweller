//! Gives the Windows program its icon and its version details.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = tauri_winres::WindowsResource::new();
    resource
        .set_icon("assets/icons/icon.ico")
        .set("ProductName", "Mirrordweller")
        .set("FileDescription", "Mirrordweller");
    // A check without a resource compiler still has to work; a release must not miss it.
    if let Err(error) = resource.compile() {
        if std::env::var("PROFILE").as_deref() == Ok("release") {
            panic!("the Windows icon and version details were not built: {error}");
        }
        println!("cargo:warning=no Windows icon and version details: {error}");
    }
}
