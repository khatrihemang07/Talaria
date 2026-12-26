//! The committed TypeScript must match the Rust types.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

use std::path::Path;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/src/lib/client/bindings.ts"
);

const CONTRACTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/contracts.rs");

#[test]
fn bindings_are_current() {
    let committed = std::fs::read_to_string(FILE).unwrap();
    assert!(
        committed == talaria_core::bindings::api().unwrap(),
        "stale: run `make bindings`"
    );
    let committed = std::fs::read_to_string(CONTRACTS).unwrap();
    assert!(
        committed == talaria_core::bindings::api_contracts().unwrap(),
        "stale: run `make bindings`"
    );
}

#[test]
#[ignore = "writes a file; run by `make bindings`"]
fn regenerate_bindings() {
    std::fs::write(Path::new(FILE), talaria_core::bindings::api().unwrap()).unwrap();
    let contracts = talaria_core::bindings::api_contracts().unwrap();
    std::fs::write(CONTRACTS, contracts).unwrap();
}
