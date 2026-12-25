fn main() {
    // Embed the icon and version info in the Windows .exe.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Rust Booster")
            .set("FileDescription", "Rust Booster")
            .set("CompanyName", "Aaditya Shah")
            .set("LegalCopyright", "Copyright (c) 2026 Aaditya Shah");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
