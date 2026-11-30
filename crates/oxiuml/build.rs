//! Embed Windows executable resources for release packages.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/icon.ico")
            .set("FileDescription", "oxiuml – Draw UML with Mermaid code")
            .set("ProductName", "oxiuml")
            .set("LegalCopyright", "GPL-3.0-or-later")
            .set("FileVersion", env!("CARGO_PKG_VERSION"))
            .set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource
            .compile()
            .expect("failed to compile Windows resources");
    }
}
