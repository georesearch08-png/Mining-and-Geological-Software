// Ikon dan info versi exe, hanya untuk target Windows.
fn main() {
    println!("cargo:rerun-if-changed=ikon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("ikon.ico")
            .set("ProductName", "Nugget Wolf")
            .set("FileDescription", "Nugget Wolf")
            .set("CompanyName", "Habil Abdillah")
            .set("LegalCopyright", "Copyright (c) 2026 Habil Abdillah");
        r.compile().expect("ikon / info versi Windows");
    }
}
