//! Tauri build script: generates the context and capability schemas.

fn main() {
    // generate_context!() embeds the icons, but tauri-build does not track them.
    println!("cargo:rerun-if-changed=icons");
    // Nothing looks symbols up in the program, and the export table makes it several MB bigger.
    // The target's system, since a build script runs on the host's.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg-bins=-Wl,-no_exported_symbols");
    }
    tauri_build::build();
}
