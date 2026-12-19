//! Embeds the application icon and version metadata into the Windows `.exe`.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/music-player.ico");

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/music-player.ico");
    res.set("ProductName", "Music Player");
    res.set("FileDescription", "Music Player");
    res.set("CompanyName", "familychores");
    res.set("LegalCopyright", "GPL-3.0-or-later");
    res.set("OriginalFilename", "music-player.exe");
    res.set("ProductVersion", &version);
    res.set("FileVersion", &version);
    res.compile()
        .expect("failed to compile Windows resources (rc.exe / llvm-rc required)");
}
