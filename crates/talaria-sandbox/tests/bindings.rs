//! The committed module types must match the Rust types.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

const UI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/modules");

#[test]
fn module_types_are_current() {
    for (module, text) in talaria_sandbox::bindings().unwrap() {
        let committed = std::fs::read_to_string(format!("{UI}/{module}/types.ts")).unwrap();
        assert!(committed == text, "{module} is stale: run `make bindings`");
    }
}

#[test]
#[ignore = "writes files; run by `make bindings`"]
fn regenerate_bindings() {
    for (module, text) in talaria_sandbox::bindings().unwrap() {
        std::fs::create_dir_all(format!("{UI}/{module}")).unwrap();
        std::fs::write(format!("{UI}/{module}/types.ts"), text).unwrap();
    }
}
