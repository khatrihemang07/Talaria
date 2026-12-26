//! Attachments on disk: what the engine holds, and what the user saves to Documents.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const NAME_LIMIT: usize = 150;

fn hashed(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The folder of one mail's files.
pub(crate) fn folder(dir: &Path, mail: &str) -> PathBuf {
    dir.join("files").join(hashed(mail))
}

/// Where the content of a part is held.
pub(crate) fn held(dir: &Path, mail: &str, part: &str) -> PathBuf {
    folder(dir, mail).join(hashed(part))
}

fn create(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// Writes a file only the user can read, whole or not at all.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut file = create(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(new, path)
}

/// Whether a character has no place in a file's name: controls, and those that turn the writing
/// around or are not seen.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// A name that names a file and nothing else.
pub(crate) fn clean_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let plain: String = last
        .chars()
        .filter(|c| !hidden(*c))
        .map(|c| if c == ':' { '-' } else { c })
        .collect();
    let plain = plain
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if plain.is_empty() {
        return "file".into();
    }
    if plain.len() <= NAME_LIMIT {
        return plain.into();
    }
    let (stem, ending) = split(plain);
    let ending = if ending.len() > 20 { "" } else { ending };
    let mut short = String::new();
    for c in stem.chars() {
        if short.len() + c.len_utf8() + ending.len() > NAME_LIMIT {
            break;
        }
        short.push(c);
    }
    short + ending
}

/// A name before its ending, and the ending with its dot.
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    }
}

/// Marks a file as downloaded, as a browser does, so that macOS checks it before it is run.
#[cfg(target_os = "macos")]
pub(crate) fn quarantine(path: &Path) -> bool {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    std::process::Command::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine"])
        .arg(format!("0081;{seconds:08x};Talaria;"))
        .arg(path)
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn quarantine(_path: &Path) -> bool {
    true
}

/// Puts a new file into `folder`; a taken name gets a number. Gives the name used. A file that
/// cannot be marked is not left there.
pub(crate) fn save(
    folder: &Path,
    name: &str,
    bytes: &[u8],
    mark: &dyn Fn(&Path) -> bool,
) -> io::Result<String> {
    fs::create_dir_all(folder)?;
    let name = clean_name(name);
    let (stem, ending) = split(&name);
    for number in 1..1000 {
        let tried = if number == 1 {
            name.clone()
        } else {
            format!("{stem} {number}{ending}")
        };
        // Never an existing file, nor what a link there points to.
        let path = folder.join(&tried);
        match create(&path) {
            Ok(mut file) => {
                let written = file.write_all(bytes).and_then(|()| {
                    mark(&path)
                        .then_some(())
                        .ok_or_else(|| io::Error::other("it could not be marked as downloaded"))
                });
                if let Err(e) = written {
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(tried);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_names_are_cleaned() {
        for (given, wanted) in [
            ("../../.ssh/authorized_keys", "authorized_keys"),
            ("..\\..\\boot.ini", "boot.ini"),
            (".hidden", "hidden"),
            ("a\u{202e}fdp.exe", "afdp.exe"),
            ("line\nbreak\0.txt", "linebreak.txt"),
            ("..", "file"),
            ("", "file"),
            ("12:30.txt", "12-30.txt"),
        ] {
            assert_eq!(clean_name(given), wanted, "{given:?}");
        }
        let long = clean_name(&format!("{}.pdf", "é".repeat(400)));
        assert!(long.len() <= NAME_LIMIT && long.ends_with(".pdf"));
    }
}
