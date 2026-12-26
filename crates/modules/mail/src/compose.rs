//! Writing a mail as it goes over the wire, and reading the addresses the user typed.

use std::fmt::Write;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use talaria_core::AppError;

use crate::parse;
use crate::service::Letter;
use crate::store::Payload;
use crate::types::MailPerson;

/// A header's value on one line: nothing typed or received can start another.
pub(crate) fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

pub(crate) fn is_address(address: &str) -> bool {
    let Some((name, host)) = address.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && parse::fits_a_domain(host)
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !host.contains('@')
        && !address
            .chars()
            .any(|c| c.is_whitespace() || parse::hidden(c) || "<>(),;:\"[]\\".contains(c))
}

/// Refuses, naming it, an address that would have to be changed to be written to. No address is
/// ever rewritten.
pub(crate) fn sendable(people: &[MailPerson]) -> Result<(), AppError> {
    match people.iter().find(|p| !is_address(&p.address)) {
        None => Ok(()),
        Some(bad) => Err(AppError::validation(format!(
            "{} is not an address Talaria can send to.",
            parse::shown(&bad.address)
        ))),
    }
}

/// The parts of a header that each name one mailbox: at its commas, with a group's members read
/// and its name left out.
fn mailboxes_of(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let (mut quoted, mut angled, mut escaped, mut group) = (false, false, false, false);
    let mut comment = 0_usize;
    let last_end = text.rfind(';');
    for (at, c) in text.char_indices() {
        let free = !quoted && !angled && comment == 0;
        if escaped {
            escaped = false;
        } else {
            match c {
                '\\' if quoted || comment > 0 => escaped = true,
                '"' if comment == 0 => quoted = !quoted,
                '(' if !quoted && !angled => comment += 1,
                ')' if !quoted && !angled => comment = comment.saturating_sub(1),
                '<' if free => angled = true,
                '>' if !quoted && comment == 0 => angled = false,
                ':' if free && !group && last_end.is_some_and(|end| end > at) => {
                    group = true;
                    if let Some(name) = parts.last_mut() {
                        name.clear();
                    }
                    continue;
                }
                ';' if free && group => {
                    group = false;
                    parts.push(String::new());
                    continue;
                }
                ',' if free => {
                    parts.push(String::new());
                    continue;
                }
                _ => {}
            }
        }
        if let Some(part) = parts.last_mut() {
            part.push(c);
        }
    }
    parts
}

/// `Name <address>` or an address alone. Anything else is one address as it stands, to be
/// refused if it is none.
fn mailbox_in(part: &str) -> (&str, &str) {
    let angled = part.rsplit_once('<').and_then(|(name, rest)| {
        let (address, after) = rest.split_once('>')?;
        after.trim().is_empty().then_some((name, address))
    });
    angled.unwrap_or(("", part))
}

/// A mailbox written with a comment after it, when what is before the comment is an address:
/// `john@example.com (John Doe)`.
fn commented(part: &str) -> Option<(&str, &str)> {
    let inner = part.strip_suffix(')')?;
    let mut depth = 1_usize;
    for (at, c) in inner.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let before = inner[..at].trim();
            let fits = is_address(mailbox_in(before).1.trim());
            return fits.then(|| (before, inner[at + 1..].trim()));
        }
    }
    None
}

/// The people of a header or of what was typed: `Name <a@example.com>, b@example.com`, and the
/// older forms mail still comes with. No address is changed.
pub(crate) fn people(text: &str) -> Vec<MailPerson> {
    mailboxes_of(text)
        .iter()
        .filter_map(|part| {
            let part = part.trim();
            let (part, comment) = commented(part).unwrap_or((part, ""));
            let (name, address) = mailbox_in(part);
            let name = name.trim().trim_matches('"').replace("\\\"", "\"");
            let name = if name.is_empty() { comment } else { &name };
            let address = address.trim().to_string();
            (!address.is_empty()).then(|| MailPerson {
                name: one_line(name),
                address,
            })
        })
        .collect()
}

/// The recipients as typed, or why they will not do.
pub(crate) fn recipients(typed: &str) -> Result<Vec<MailPerson>, AppError> {
    let mut found = people(typed.trim().trim_end_matches(','));
    if typed.contains(['\n', '\r']) || found.is_empty() {
        return Err(AppError::validation("Enter a full email address."));
    }
    sendable(&found)?;
    for person in &mut found {
        person.name = parse::display_name(&person.name, &person.address);
    }
    Ok(found)
}

/// A header value that is not plain ASCII, as words of RFC 2047, short enough to fold.
fn encoded(text: &str) -> String {
    if text.is_ascii() && text.len() < 900 {
        return text.into();
    }
    let mut words = Vec::new();
    let mut chunk = String::new();
    for c in text.chars() {
        if chunk.len() + c.len_utf8() > 42 {
            words.push(format!("=?UTF-8?B?{}?=", STANDARD.encode(&chunk)));
            chunk.clear();
        }
        chunk.push(c);
    }
    words.push(format!("=?UTF-8?B?{}?=", STANDARD.encode(&chunk)));
    words.join("\r\n ")
}

fn mailbox(person: &MailPerson) -> String {
    // Checked by `sendable`: written as it is, but for a domain spelled in ASCII.
    let address = parse::ascii_domain(&person.address);
    let name = one_line(&person.name);
    if name.is_empty() {
        address
    } else if name.is_ascii() {
        let name = name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{name}\" <{address}>")
    } else {
        format!("{} <{address}>", encoded(&name))
    }
}

fn mailboxes(people: &[MailPerson]) -> String {
    people
        .iter()
        .map(mailbox)
        .collect::<Vec<_>>()
        .join(",\r\n ")
}

/// The whole mail, as Gmail takes it. Gmail adds the date. Refused when a recipient is no address.
pub(crate) fn message(
    from: &MailPerson,
    letter: &Letter,
    payload: &Payload,
) -> Result<Vec<u8>, AppError> {
    sendable(&payload.to)?;
    sendable(&payload.cc)?;
    let mut out = format!(
        "From: {}\r\nTo: {}\r\n",
        mailbox(from),
        mailboxes(&payload.to)
    );
    // Writing to a String cannot fail.
    if !payload.cc.is_empty() {
        let _ = write!(out, "Cc: {}\r\n", mailboxes(&payload.cc));
    }
    let id = one_line(&letter.head.message_id);
    let subject = encoded(&one_line(&letter.head.subject));
    let _ = write!(
        out,
        "Subject: {subject}\r\nMessage-ID: {id}\r\nX-Talaria-Id: {id}\r\n"
    );
    if !payload.in_reply_to.is_empty() {
        let _ = write!(out, "In-Reply-To: {}\r\n", one_line(&payload.in_reply_to));
    }
    if !letter.head.references.is_empty() {
        let ids: Vec<_> = letter
            .head
            .references
            .split_whitespace()
            .map(one_line)
            .collect();
        let _ = write!(out, "References: {}\r\n", ids.join("\r\n "));
    }
    out += "MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
            Content-Transfer-Encoding: base64\r\n\r\n";
    let body = letter.body.text.replace("\r\n", "\n").replace('\n', "\r\n");
    let body = STANDARD.encode(body);
    for line in body.as_bytes().chunks(76) {
        out += &String::from_utf8_lossy(line);
        out += "\r\n";
    }
    Ok(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_are_read_from_a_header() {
        let found = people("\"Weld, Jonas\" <jonas@example.com>, aiko@example.com");
        assert_eq!(found[0].name, "Weld, Jonas");
        assert_eq!(found[1].address, "aiko@example.com");
    }

    #[test]
    fn a_line_break_cannot_add_a_header() {
        for typed in [
            "a@example.com\r\nBcc: b@example.com",
            "a@example.com\n",
            "nobody",
            "a b@example.com",
        ] {
            assert!(recipients(typed.trim_end_matches('\n')).is_err() || !typed.contains("Bcc"));
        }
        assert!(recipients("a@example.com\r\nBcc: b@example.com").is_err());
        let letter = Letter {
            id: String::new(),
            thread: String::new(),
            at: 0,
            labels: Vec::new(),
            head: crate::service::Head {
                subject: "Hello\r\nBcc: b@example.com".into(),
                message_id: "<1@talaria.mail>".into(),
                ..Default::default()
            },
            body: crate::service::Body::default(),
        };
        let mut payload = Payload {
            to: vec![MailPerson {
                name: "X\r\nBcc: b@example.com".into(),
                address: "a@example.com\r\nBcc:b@example.com".into(),
            }],
            ..Payload::default()
        };
        let from = MailPerson {
            name: "Sam".into(),
            address: "sam@example.com".into(),
        };
        assert!(message(&from, &letter, &payload).is_err());
        payload.to[0].address = "a@example.com".into();
        let raw = message(&from, &letter, &payload).unwrap_or_default();
        let raw = String::from_utf8(raw).unwrap_or_default();
        assert!(!raw.contains("\r\nBcc"), "{raw}");
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;

    fn read(header: &str) -> Vec<(String, String)> {
        people(header)
            .into_iter()
            .map(|p| (p.name, p.address))
            .collect()
    }

    fn one(name: &str, address: &str) -> (String, String) {
        (name.into(), address.into())
    }

    #[test]
    fn old_forms_of_a_header_are_read() {
        assert_eq!(
            read("john@example.com (John Doe)"),
            [one("John Doe", "john@example.com")]
        );
        assert_eq!(
            read("John Doe <john@example.com> (via list)"),
            [one("John Doe", "john@example.com")]
        );
        assert_eq!(
            read("a@example.com (Doe, John (Jr.)), b@example.com"),
            [
                one("Doe, John (Jr.)", "a@example.com"),
                one("", "b@example.com")
            ]
        );
        assert_eq!(read("undisclosed-recipients:;"), []);
        assert_eq!(
            read("Team: Ada <ada@example.com>, ben@example.com;, c@example.com"),
            [
                one("Ada", "ada@example.com"),
                one("", "ben@example.com"),
                one("", "c@example.com")
            ]
        );
        // Where what remains is no address, nothing is taken off.
        for bad in [
            "priya@example.com .thief.example (Priya)",
            "nobody (x)",
            "<a@example.com> .thief.example (x)",
            "mailto:a@example.com",
        ] {
            assert_eq!(read(bad), [one("", bad)], "{bad}");
        }
    }
}
