//! What Mail hands to a module the user allowed to get sign-up codes: who the newest mails are
//! from and what they are about, then the one that is picked, read from the mailbox at that moment
//! and only read. See ADR 0009.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use talaria_core::{AppError, ErrorCode, Note, OfferWork, Offered};

use crate::html;
use crate::run::Run;
use crate::service::{Arrived, Fault};

/// The offer's name in the manifest.
pub(crate) const OFFER: &str = "recent_mails";
/// The most mails listed at once.
const MOST: usize = 5;
/// The most of a mail's words that is handed over, in characters.
const TEXT: usize = 20_000;

#[derive(Deserialize)]
struct Asked {
    /// Only what arrived from this moment on, in seconds since 1970.
    since: i64,
    /// The mail to read; without it the newest are listed.
    id: Option<String>,
}

#[derive(Serialize)]
struct Listed {
    id: String,
    sender: String,
    subject: String,
    /// Seconds since 1970.
    at: i64,
}

#[derive(Serialize)]
struct Handed {
    #[serde(flatten)]
    mail: Listed,
    text: String,
    links: Vec<Linked>,
}

#[derive(Serialize)]
struct Linked {
    words: String,
    url: String,
}

fn listed(mail: &Arrived) -> Listed {
    Listed {
        id: mail.id.clone(),
        sender: mail.from.clone(),
        subject: mail.subject.clone(),
        at: mail.at / 1000,
    }
}

/// Adds the web addresses written out in a mail's words, each once: a site's link is often
/// there with no `<a>`.
fn written(text: &str, links: &mut Vec<Linked>) {
    for word in text.split(|c: char| c.is_whitespace() || "<>\"'".contains(c)) {
        let Some(at) = word.find("https://").or_else(|| word.find("http://")) else {
            continue;
        };
        let url = word[at..].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
        if !url.ends_with("//") && links.iter().all(|link| link.url != url) {
            links.push(Linked {
                words: String::new(),
                url: url.into(),
            });
        }
    }
}

fn whole(mail: Arrived) -> Handed {
    let listed = listed(&mail);
    let (mut text, mut links) = match &mail.html {
        Some(source) => {
            let (text, links) = html::read(source);
            let links = links.into_iter().map(|l| Linked {
                words: l.words,
                url: l.url,
            });
            (text, links.collect())
        }
        None => (mail.text, Vec::new()),
    };
    // Before the words are cut, so that no address is cut with them.
    written(&text, &mut links);
    if let Some((end, _)) = text.char_indices().nth(TEXT) {
        text.truncate(end);
    }
    Handed {
        mail: listed,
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
    Ok(Box::new(move || match asked.id {
        Some(id) => read(run, to, asked.since, &id),
        None => list(&run, asked.since),
    }))
}

/// Recorded only as it is handed over.
fn read(run: Arc<Run>, to: String, since: i64, id: &str) -> Result<Offered, AppError> {
    // Gmail's ids and the invented mailbox's are of these; no other goes into an address.
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let found = if plain {
        run.service
            .arrived(id)
            .map_err(|fault| failed(&run, fault))?
    } else {
        None
    };
    let Some(mail) = found.filter(|mail| mail.at >= since.saturating_mul(1000)) else {
        return Ok(Offered::new(serde_json::json!({ "mail": null }), || Ok(())));
    };
    let mail = whole(mail);
    // Only the address: a stranger chooses the name before it.
    let people = crate::compose::people(&mail.mail.sender);
    let from = people.first().map_or("Unknown sender", |p| &p.address);
    let detail = format!("{from}: {}", masked(&mail.mail.subject));
    Ok(Offered::new(
        serde_json::json!({ "mail": mail }),
        move || {
            run.ctx.record(Note {
                kind: "handed".into(),
                title: format!("Handed a mail to {to}"),
                detail,
                item: None,
                failed: false,
            })
        },
    ))
}

fn list(run: &Run, since: i64) -> Result<Offered, AppError> {
    let mut mails = run
        .service
        .recent(since.saturating_mul(1000), MOST)
        .map_err(|fault| failed(run, fault))?;
    mails.sort_by_key(|mail| std::cmp::Reverse(mail.at));
    let mails: Vec<Listed> = mails.iter().map(listed).collect();
    Ok(Offered::new(serde_json::json!({ "mails": mails }), || {
        Ok(())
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
}
