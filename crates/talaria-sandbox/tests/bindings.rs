//! The committed module types must match the Rust types.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

const UI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/modules");

const CONTRACTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/contracts.rs");

fn own_contracts(module: &str) -> String {
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/../modules");
    format!("{crates}/{module}/src/contracts.rs")
}

#[test]
fn module_types_are_current() {
    let committed = std::fs::read_to_string(CONTRACTS).unwrap();
    assert!(
        committed == talaria_sandbox::contracts_rs(None).unwrap(),
        "contracts.rs is stale: run `make bindings`"
    );
    for module in talaria_sandbox::OWN_CRATE {
        let committed = std::fs::read_to_string(own_contracts(module)).unwrap();
        assert!(
            committed == talaria_sandbox::contracts_rs(Some(module)).unwrap(),
            "{module}'s contracts.rs is stale: run `make bindings`"
        );
    }
    for (module, text) in talaria_sandbox::bindings().unwrap() {
        let committed = std::fs::read_to_string(format!("{UI}/{module}/types.ts")).unwrap();
        assert!(committed == text, "{module} is stale: run `make bindings`");
    }
}

#[test]
#[ignore = "writes files; run by `make bindings`"]
fn regenerate_bindings() {
    std::fs::write(CONTRACTS, talaria_sandbox::contracts_rs(None).unwrap()).unwrap();
    for module in talaria_sandbox::OWN_CRATE {
        let text = talaria_sandbox::contracts_rs(Some(module)).unwrap();
        std::fs::write(own_contracts(module), text).unwrap();
    }
    for (module, text) in talaria_sandbox::bindings().unwrap() {
        std::fs::create_dir_all(format!("{UI}/{module}")).unwrap();
        std::fs::write(format!("{UI}/{module}/types.ts"), text).unwrap();
    }
}
