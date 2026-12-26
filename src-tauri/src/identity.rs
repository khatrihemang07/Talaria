//! The build and the installed app must agree on whether this is the Sandbox.

use std::path::Path;

/// Identifier of the real app.
pub const PRODUCTION: &str = "com.hemang.talaria";
/// Identifier of the Sandbox app.
pub const SANDBOX: &str = "com.hemang.talaria.sandbox";

/// Refuses to run sample data under the real identifier, or the other way round: either would
/// put one app's data in the other's folder.
pub fn check(identifier: &str, sandbox: bool) -> Result<(), String> {
    let expected = if sandbox { SANDBOX } else { PRODUCTION };
    if identifier == expected {
        Ok(())
    } else {
        Err(format!(
            "This build expects the identifier {expected} but is installed as {identifier}."
        ))
    }
}

/// On Android the identifier that counts is the installed package, which names the data folder.
/// Gradle sets it, separately from the Cargo feature.
#[cfg_attr(not(any(test, target_os = "android")), allow(dead_code))]
pub fn package_of(data_dir: &Path) -> &str {
    data_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_pairs_pass() {
        assert!(check(PRODUCTION, false).is_ok());
        assert!(check(SANDBOX, true).is_ok());
    }

    #[test]
    fn mismatches_are_refused() {
        assert!(check(PRODUCTION, true).is_err());
        assert!(check(SANDBOX, false).is_err());
        assert!(check("", false).is_err());
    }

    #[test]
    fn the_package_is_the_data_folders_name() {
        assert_eq!(
            package_of(Path::new("/data/user/0/com.hemang.talaria.sandbox")),
            SANDBOX
        );
    }
}
