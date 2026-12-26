//! What both sides of the link share: keys, TLS that pins them, and addresses.

pub mod address;
pub mod addresses;
pub mod files;
pub mod identity;
pub mod tls;

use std::fmt;

/// Why a key or a TLS setup could not be made.
#[derive(Debug)]
pub enum NetError {
    /// Reading or writing a file failed.
    Io(std::io::Error),
    /// The key is not usable.
    Key(String),
    /// TLS could not be set up.
    Tls(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Key(e) | Self::Tls(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for NetError {}

impl From<std::io::Error> for NetError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        // Writing to a String cannot fail.
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The bytes written by [`hex`], or `None` for anything else.
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}
