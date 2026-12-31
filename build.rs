fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();

    let mut res = tauri_winres::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "Rustbench");
    res.set("FileDescription", "Rustbench");
    res.set("OriginalFilename", "rustbench.exe");
    res.set("ProductVersion", &version);
    res.set("FileVersion", &version);
    res.set("LegalCopyright", "Copyright (c) 2026 ezy (Igor590)");
    res.set(
        "Comments",
        "Native Rust rebuild of Blockbench (CPM edition).",
    );

    if let Err(err) = res.compile() {
        eprintln!("Failed to compile Windows resources: {err}");
        std::process::exit(1);
    }
}
