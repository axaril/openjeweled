//! Gives the program for Windows its icon and its name in Explorer.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/desktop/icon.ico");
    // The system that is built for, not the one that this runs on.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    winresource::WindowsResource::new()
        // Must match `RESOURCE` in `src/window/icon.rs`.
        .set_icon_with_id("assets/desktop/icon.ico", "1")
        .set("ProductName", "Openjeweled")
        .set("FileDescription", "Openjeweled")
        .compile()
        .expect("the icon should compile");
}
