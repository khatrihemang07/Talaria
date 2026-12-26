//! Reading headers as mail writes them.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// Text in the character set a part or a header word names. Sets other than UTF-8, ASCII,
/// Latin-1 and Windows-1252 are read as UTF-8, with a mark where that fails.
pub(crate) fn text(bytes: &[u8], charset: &str) -> String {
    // Windows-1252 differs from Latin-1 only here.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    let charset = charset.to_ascii_lowercase();
    let latin = [
        "iso-8859-1",
        "iso-8859-15",
        "windows-1252",
        "cp1252",
        "latin1",
    ];
    if latin.contains(&charset.trim_matches('"')) {
        bytes
            .iter()
            .map(|&b| match b {
                0x80..=0x9f => HIGH[usize::from(b - 0x80)],
                _ => char::from(b),
            })
            .collect()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Whether a character has no place in a name shown or saved: controls, and those that turn the
/// writing around or are not seen.
pub(crate) fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{e0000}'..='\u{e0fff}')
}

/// A display name as it may be shown beside `address`: without what is not seen, and not at all
/// when it reads like another address, so that it can never stand for one.
pub(crate) fn display_name(name: &str, address: &str) -> String {
    let name: String = name.chars().filter(|c| !hidden(*c)).collect();
    let name = name.trim();
    if name.contains(['@', '\u{ff20}', '\u{fe6b}']) && !name.eq_ignore_ascii_case(address) {
        String::new()
    } else {
        name.into()
    }
}

/// Text as it goes into an address: everything but the unreserved characters as `%XX`.
pub(crate) fn percent(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn quoted_printable(word: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut bytes = word.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            b'_' => out.push(b' '),
            b'=' => {
                let pair = [bytes.next(), bytes.next()];
                let hex = pair.map(|b| b.and_then(|b| char::from(b).to_digit(16)));
                if let [Some(high), Some(low)] = hex {
                    out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The word of RFC 2047 at the start of `text`, decoded, and what follows it.
fn word(text_at: &str) -> Option<(String, &str)> {
    let inner = text_at.strip_prefix("=?")?;
    let (charset, inner) = inner.split_once('?')?;
    let (encoding, inner) = inner.split_once('?')?;
    let (data, rest) = inner.split_once("?=")?;
    let bytes = match encoding {
        "B" | "b" => STANDARD.decode(data).ok()?,
        "Q" | "q" => quoted_printable(data),
        _ => return None,
    };
    let charset = charset.split('*').next().unwrap_or_default();
    Some((text(&bytes, charset), rest))
}

/// A header value with its encoded words read.
pub(crate) fn words(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    let mut after_word = false;
    while let Some(at) = rest.find("=?") {
        let between = &rest[..at];
        // Space between two words belongs to neither.
        if !(after_word && between.trim().is_empty()) {
            out.push_str(between);
        }
        if let Some((decoded, after)) = word(&rest[at..]) {
            out.push_str(&decoded);
            rest = after;
            after_word = true;
        } else {
            out.push_str("=?");
            rest = &rest[at + 2..];
            after_word = false;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_words_are_read() {
        assert_eq!(
            words("=?utf-8?B?SsO2cmc=?= =?utf-8?Q?_M=C3=BCller?= x"),
            "Jörg Müller x"
        );
        assert_eq!(words("=?iso-8859-1?q?caf=E9?="), "café");
        assert_eq!(words("=?broken"), "=?broken");
    }
}
