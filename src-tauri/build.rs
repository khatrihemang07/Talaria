//! Tauri build script: generates the context and capability schemas.

fn main() {
    // generate_context!() embeds the icons, but tauri-build does not track them.
    println!("cargo:rerun-if-changed=icons");
    // Nothing looks symbols up in the program, and the export table makes it several MB bigger.
    // The target's system, since a build script runs on the host's.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg-bins=-Wl,-no_exported_symbols");
    }
    pass_on_version();
    tauri_build::build();
}

/// The app's version, for the engine to report. The crate's own stays at 0.0.0.
fn pass_on_version() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    let conf = match std::fs::read_to_string("tauri.conf.json") {
        Ok(conf) => conf,
        Err(error) => panic!("could not read tauri.conf.json: {error}"),
    };
    // Two spaces of indent: the file's own key, not one inside a section.
    let version = conf
        .lines()
        .find_map(|line| line.strip_prefix("  \"version\": \"")?.split_once('"'))
        .map(|(version, _)| version)
        .filter(|version| !version.is_empty());
    let Some(version) = version else {
        panic!("no \"version\" in tauri.conf.json");
    };
    println!("cargo:rustc-env=TALARIA_VERSION={version}");
}
