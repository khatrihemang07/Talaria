//! What Mail hands to a module the user allowed to get sign-up codes: the newest mails from the
//! site that asks, read from the mailbox at that moment and only read. See ADR 0008.
//!
//! The module that gets them may act with full access, so a mail is given only when Gmail says it
//! really is from the site, or from a system that writes for job sites.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use talaria_core::{AppError, ErrorCode, Note, OfferWork, Offered, registered_domain};

use crate::html;
use crate::run::Run;
use crate::service::{Arrived, Fault};

/// The offer's name in the manifest.
pub(crate) const OFFER: &str = "mails_from_site";
/// The most mails handed over at once.
const MOST: usize = 5;
/// The most of a mail's words that is handed over, in characters.
const TEXT: usize = 20_000;

/// Systems that write to applicants on behalf of many sites, by their whole registered domain.
const JOB_SYSTEMS: [&str; 16] = [
    "amazon.jobs",
    "ashbyhq.com",
    "avature.net",
    "greenhouse-mail.io",
    "greenhouse.io",
    "icims.com",
    "lever.co",
    "myworkday.com",
    "oraclecloud.com",
    "sapsf.com",
    "sapsf.eu",
    "smartrecruiters.com",
    "successfactors.com",
    "successfactors.eu",
    "taleo.net",
    "workday.com",
];

/// Sites where anyone can put up a page, and whose codes guard the user's own accounts. A page
/// there is no reason to hand over their mail.
const NEVER: [&str; 12] = [
    "airtable.com",
    "apple.com",
    "forms.gle",
    "github.com",
    "github.io",
    "google.com",
    "live.com",
    "microsoft.com",
    "office.com",
    "tally.so",
    "typeform.com",
    "linkedin.com",
];

#[derive(Deserialize)]
struct Asked {
    /// The host of the page that asks.
    site: String,
    /// Only what arrived from this moment on, in seconds since 1970.
    since: i64,
}

#[derive(Serialize)]
struct Handed {
    sender: String,
    subject: String,
    /// Seconds since 1970.
    at: i64,
    text: String,
    links: Vec<Linked>,
}

#[derive(Serialize)]
struct Linked {
    words: String,
    url: String,
}

/// The line a server wrote on whether a mail is from who it says, in its parts, without the
/// comments. `None` when it cannot be read for certain: part of it is text the sender chose.
fn parts(line: &str) -> Option<Vec<String>> {
    let mut parts = vec![String::new()];
    let (mut depth, mut quoted) = (0_usize, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        let mut c = c;
        match c {
            '\\' => {
                c = chars.next()?;
                c = if matches!(c, ';' | '(' | ')' | '"') {
                    '_'
                } else {
                    c
                };
            }
            '"' => {
                quoted = !quoted;
                continue;
            }
            '(' if !quoted => {
                depth += 1;
                continue;
            }
            ')' if !quoted => {
                depth = depth.checked_sub(1)?;
                continue;
            }
            ';' if !quoted && depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if depth == 0 {
            // What is quoted is one word, whatever stands in it.
            let joined = quoted && (c.is_whitespace() || c == ';');
            parts.last_mut()?.push(if joined { '_' } else { c });
        }
    }
    (depth == 0 && !quoted).then_some(parts)
}

/// Whether Gmail itself says the mail is from `domain`: DMARC passed, or a signature of that
/// domain did.
fn authentic(line: &str, domain: &str) -> bool {
    let Some(parts) = parts(line) else {
        return false;
    };
    let mut parts = parts.iter().map(|p| p.split_whitespace());
    let server = parts.next().and_then(|mut words| words.next());
    if server != Some("mx.google.com") {
        return false;
    }
    let (mut dmarc, mut signed) = (Vec::new(), false);
    for mut words in parts {
        let Some((method, result)) = words.next().and_then(|w| w.split_once('=')) else {
            continue;
        };
        let ours = |names: &[&str]| {
            words.clone().any(|word| {
                word.split_once('=').is_some_and(|(name, value)| {
                    let host = value.rsplit('@').next().unwrap_or_default();
                    names.contains(&name) && registered_domain(host).as_deref() == Some(domain)
                })
            })
        };
        match method {
            "dmarc" => dmarc.push((result.to_string(), ours(&["header.from"]))),
            "dkim" if result == "pass" => signed |= ours(&["header.d", "header.i"]),
            _ => {}
        }
    }
    match dmarc.as_slice() {
        // Two answers to one question: one of them was written by the sender.
        [_, _, ..] => false,
        [(result, _)] if result == "fail" => false,
        [(result, aligned)] => signed || (result == "pass" && *aligned),
        [] => signed,
    }
}

/// The sender's address, when the mail may be handed to a page of `site`.
fn sender(mail: &Arrived, site: &str) -> Option<String> {
    let [from] = mail.from.as_slice() else {
        return None;
    };
    let people = crate::compose::people(from);
    let [person] = people.as_slice() else {
        return None;
    };
    let (_, host) = person.address.rsplit_once('@')?;
    let domain = registered_domain(host)?;
    let expected = domain == site || JOB_SYSTEMS.contains(&domain.as_str());
    let auth = mail.auth.as_deref()?;
    (expected && authentic(auth, &domain)).then(|| person.address.clone())
}

/// Web addresses written out in a mail that has no HTML.
fn written(text: &str) -> Vec<Linked> {
    text.split(|c: char| c.is_whitespace() || "<>\"'".contains(c))
        .filter(|w| w.starts_with("https://") || w.starts_with("http://"))
        .map(|w| Linked {
            words: String::new(),
            url: w
                .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']'])
                .into(),
        })
        .collect()
}

fn read(mail: Arrived, sender: String) -> Handed {
    let (mut text, links) = if let Some(source) = &mail.html {
        let (text, links) = html::read(source);
        let links = links.into_iter().map(|l| Linked {
            words: l.words,
            url: l.url,
        });
        (text, links.collect())
    } else {
        let links = written(&mail.text);
        (mail.text, links)
    };
    if let Some((end, _)) = text.char_indices().nth(TEXT) {
        text.truncate(end);
    }
    Handed {
        sender,
        subject: mail.subject,
        at: mail.at / 1000,
        text,
        links,
    }
}

/// A subject as Activity keeps it: without what could be a code.
fn masked(subject: &str) -> String {
    subject
        .split_whitespace()
        .map(|word| {
            let digits = word.chars().filter(char::is_ascii_digit).count();
            let signs = word.chars().filter(|c| c.is_alphanumeric()).count();
            if digits >= 3 || digits > 0 && signs >= 4 {
                "•••"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn failed(run: &Run, fault: Fault) -> AppError {
    let code = if fault == Fault::SignedOut {
        run.signed_out();
        ErrorCode::Prerequisite
    } else {
        ErrorCode::Io
    };
    AppError::new(code, fault.reason())
}

/// Why Mail has no mailbox to read from.
pub(crate) fn ready(run: &Run) -> Result<(), AppError> {
    if run.connected() {
        return Ok(());
    }
    let why = if run.service.address().is_some() {
        "Google no longer accepts the sign-in. Connect again in Mail."
    } else {
        "No Google account is connected in Mail."
    };
    Err(AppError::new(ErrorCode::Prerequisite, why))
}

/// The work of one ask, run with no lock held.
pub(crate) fn offer(
    run: &Arc<Run>,
    to: &str,
    input: serde_json::Value,
) -> Result<OfferWork, AppError> {
    ready(run)?;
    let asked: Asked = talaria_core::api::read(input)?;
    let (run, to) = (run.clone(), to.to_owned());
    Ok(Box::new(move || {
        let site = registered_domain(&asked.site).filter(|d| !NEVER.contains(&d.as_str()));
        let handed = run.memory(|m| m.handed.clone())?;
        let mut mails = match &site {
            Some(site) => run
                .service
                .arrived(asked.since.saturating_mul(1000), site, &handed)
                .map_err(|fault| failed(&run, fault))?,
            None => Vec::new(),
        };
        mails.sort_by_key(|mail| std::cmp::Reverse(mail.at));
        let found: Vec<(String, Handed)> = mails
            .into_iter()
            .filter(|mail| mail.at >= asked.since.saturating_mul(1000))
            .filter_map(|mail| {
                let from = sender(&mail, site.as_deref()?)?;
                Some((mail.id.clone(), read(mail, from)))
            })
            .take(MOST)
            .collect();
        let (ids, mails): (Vec<_>, Vec<_>) = found.into_iter().unzip();
        let notes: Vec<String> = mails
            .iter()
            .map(|m| format!("{}: {}", m.sender, masked(&m.subject)))
            .collect();
        let value = serde_json::json!({ "mails": mails });
        Ok(Offered::new(value, move || {
            for (id, detail) in ids.into_iter().zip(notes) {
                run.ctx.record(Note {
                    kind: "handed".into(),
                    title: format!("Handed a mail to {to}"),
                    detail,
                    item: None,
                    failed: false,
                })?;
                run.memory(|m| m.handed.insert(id))?;
            }
            Ok(())
        }))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_loses_what_could_be_a_code() {
        assert_eq!(
            masked("Your code: 482913, or A7K9Q2 (123-456) for step 2 of 3"),
            "Your code: ••• or ••• ••• for step 2 of 3"
        );
    }

    #[test]
    fn a_line_that_cannot_be_read_says_nothing() {
        let pass = "mx.google.com; dmarc=pass header.from=example.com";
        assert!(authentic(pass, "example.com"));
        for line in [
            "mx.google.com; dmarc=pass header.from=example.com (",
            "mx.google.com; dmarc=pass header.from=example.com \"",
            "mx.google.com; ); dmarc=pass header.from=example.com",
            "mx.google.com; spf=pass (dmarc=pass header.from=example.com)",
            "mx.google.com; dmarc=pass header.from=notexample.com",
            "mx.google.com; dkim=fail header.d=example.com",
        ] {
            assert!(!authentic(line, "example.com"), "{line}");
        }
    }
}
