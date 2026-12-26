//! Tauri build script: generates the context and capability schemas.

fn main() {
    // generate_context!() embeds the icons, but tauri-build does not track them.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build();
}
