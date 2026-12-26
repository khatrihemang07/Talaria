//! A QR code as SVG path data, one unit per module and no quiet zone.

use qrcode::{Color, EcLevel, QrCode};

/// The path and the modules per side, or `None` if `text` is too long for a QR code.
pub fn path(text: &str) -> Option<(String, u32)> {
    use std::fmt::Write;
    let code = QrCode::with_error_correction_level(text, EcLevel::M).ok()?;
    let width = code.width();
    let mut out = String::new();
    for (y, row) in code.to_colors().chunks(width).enumerate() {
        let mut x = 0;
        while x < row.len() {
            let run = row[x..].iter().take_while(|&&c| c == Color::Dark).count();
            if run > 0 {
                // Writing to a String cannot fail.
                let _ = write!(out, "M{x} {y}h{run}v1h-{run}z");
            }
            x += run.max(1);
        }
    }
    Some((out, u32::try_from(width).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_starts_with_the_finder_pattern() {
        let (path, size) = path("talaria").unwrap();
        assert_eq!(size, 21);
        assert!(path.starts_with("M0 0h7v1h-7z"), "{path}");
    }
}
