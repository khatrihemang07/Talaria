//! TypeScript generated from the Rust types. Used by `make bindings` and the staleness tests.

use std::fmt::Write;

use specta::Types;
use specta_typescript::Typescript;

/// The first line of every generated file.
pub const HEADER: &str = "// Generated from Rust by `make bindings`. Do not edit by hand.";

/// TypeScript for `types`, headed by [`HEADER`].
pub fn export(types: &Types) -> Result<String, String> {
    let body = Typescript::default()
        .export(types, specta_serde::Format)
        .map_err(|e| e.to_string())?;
    Ok(format!("{HEADER}\n\n{}\n", plain(&body).trim()))
}

/// Drops the exporter's comments and rejoins the unions they had broken over lines.
fn plain(source: &str) -> String {
    let mut code = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("/**") {
        let Some(length) = rest[start..].find("*/") else {
            break;
        };
        code.push_str(rest[..start].trim_end_matches([' ', '\t']));
        rest = rest[start + length + 2..].trim_start_matches('\n');
    }
    code.push_str(rest);
    let lines = code.lines().filter(|l| !l.starts_with("// "));
    let mut out = lines.collect::<Vec<_>>().join("\n");
    for joint in [" | ", ": ", " = ", "; "] {
        out = out.replace(&format!("{joint}\n"), joint);
    }
    out
}

/// The whole of `ui/src/lib/client/bindings.ts`.
pub fn api() -> Result<String, String> {
    let types = Types::default()
        .register::<crate::AppError>()
        .register::<crate::ModuleInfo>()
        .register::<crate::SettingValue>()
        .register::<crate::CoreSettings>()
        .register::<crate::EngineInfo>()
        .register::<crate::HomeView>()
        .register::<crate::Outcome>();
    let mut out = export(&types)?;
    out.push_str("\n/** Every call: method name, its parameters and its result. */\n");
    out.push_str("export type Api = {\n");
    for (name, params, result) in crate::api::METHODS {
        // Writing to a String cannot fail.
        let _ = writeln!(out, "\t{name}: {{ params: {params}; result: {result} }};");
    }
    out.push_str("};\n");
    Ok(out)
}
