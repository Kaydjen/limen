//! Puts the icon and the version details into the Windows exe.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico")
        .set("ProductName", "limen")
        .set("FileDescription", "limen, screen-edge timer")
        .set("LegalCopyright", "Copyright (c) 2026 Kaydjen");
    if let Err(e) = res.compile() {
        println!("cargo:warning=no icon in the exe: {e}");
    }
}
