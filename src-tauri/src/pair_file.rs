//! Sandbox only, for testing: with `TALARIA_SANDBOX_PAIR_FILE=1` in the environment, the link a
//! showing Android code holds is also written to `link/pairing-link.txt` in the Sandbox's data
//! folder, so it can be handed to a phone without a camera. It holds the pairing secret, so only
//! this user can read it, and it is gone once the code is.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// The environment variable that turns this on.
const ASKED: &str = "TALARIA_SANDBOX_PAIR_FILE";

/// Where the link is written, if the environment asks for it.
pub fn wanted(data_dir: &Path) -> Option<PathBuf> {
    std::env::var_os(ASKED)
        .is_some_and(|value| value == "1")
        .then(|| data_dir.join("link").join("pairing-link.txt"))
}

/// Makes the file hold `link`, or removes it when there is none.
pub fn keep(path: &Path, link: Option<&str>) -> io::Result<()> {
    // Removed first, so the new file is created with the mode asked for.
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let Some(link) = link else {
        return Ok(());
    };
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(link.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn the_link_is_readable_by_its_owner_only_and_goes_with_the_code() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("pairing-link.txt");
        keep(&path, Some("talaria://pair?v=1&t=invented")).unwrap();
        keep(&path, Some("talaria://pair?v=1&t=second")).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "talaria://pair?v=1&t=second"
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        keep(&path, None).unwrap();
        assert!(!path.exists());
        keep(&path, None).unwrap();
    }
}
