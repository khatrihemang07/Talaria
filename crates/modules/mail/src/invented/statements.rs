//! Invented statement mails, which agree with the statements of the Sandbox's Transactions. No
//! real bank, firm or person. Their files' names say to the invented reader there what comes of
//! them: one with `locked` asks for the password.

use crate::service::Part;
use crate::statements::{Found, Wanted, says};

struct Sent {
    name: &'static str,
    address: &'static str,
    subject: &'static str,
    /// Days before now.
    ago: i64,
    file: Option<&'static str>,
    /// Whether it passed Google's check.
    genuine: bool,
}

const fn sent(
    name: &'static str,
    address: &'static str,
    subject: &'static str,
    ago: i64,
    file: Option<&'static str>,
) -> Sent {
    Sent {
        name,
        address,
        subject,
        ago,
        file,
        genuine: true,
    }
}

const fn bank(subject: &'static str, ago: i64, file: &'static str) -> Sent {
    let address = "estatement@harbourbank.example";
    sent("Harbour Bank", address, subject, ago, Some(file))
}

const fn card(subject: &'static str, ago: i64, file: &'static str) -> Sent {
    let address = "statements@harbourcard.example";
    sent("Harbour Card", address, subject, ago, Some(file))
}

/// The last of these comes only once the senders have been looked for.
const SENT: [Sent; 13] = [
    bank(
        "Your account statement for November 2026",
        24,
        "harbour-bank-2026-11.pdf",
    ),
    bank(
        "Your account statement for October 2026",
        54,
        "harbour-bank-2026-10.pdf",
    ),
    bank(
        "Your account statement for September 2026",
        85,
        "harbour-bank-2026-09.pdf",
    ),
    bank(
        "Your account statement for August 2026",
        115,
        "harbour-bank-2026-08.pdf",
    ),
    bank(
        "Your account statement for July 2026",
        146,
        "harbour-bank-2026-07.pdf",
    ),
    bank(
        "Your account statement for June 2026",
        177,
        "harbour-bank-2026-06.pdf",
    ),
    card(
        "Your card statement for December",
        14,
        "harbour-card-locked-2026-12.pdf",
    ),
    card(
        "Your card statement for November",
        44,
        "harbour-card-locked-2026-11.pdf",
    ),
    card(
        "Your card statement for October",
        75,
        "harbour-card-locked-2026-10.pdf",
    ),
    // Only a link.
    sent(
        "Talkwave Mobile",
        "billing@talkwave.example",
        "Your Talkwave bill has been generated",
        19,
        None,
    ),
    // No statement, though it says so.
    sent(
        "Brightfold Foundation",
        "news@brightfold.example",
        "A statement from our director",
        9,
        None,
    ),
    // Looks like the bank and is not: Google could not tell that it came from there.
    Sent {
        genuine: false,
        ..sent(
            "Harbour Bank",
            "estatement@harb0urbank.example",
            "Your account statement for December 2026",
            2,
            Some("harbour-bank-2026-12.pdf"),
        )
    },
    // The bank writes from an address it has not used before.
    sent(
        "Harbour Bank",
        "alerts@harbourbank.example",
        "Your account statement for December 2026",
        0,
        Some("harbour-bank-2026-12.pdf"),
    ),
];

/// The content of a file, each one its own.
pub(super) fn content(name: &str) -> Vec<u8> {
    format!("%PDF-1.4\n% Invented for the Sandbox: {name}\n%%EOF\n").into_bytes()
}

pub(super) fn mails(now: i64) -> Vec<Found> {
    SENT.iter()
        .zip(1..)
        .map(|(mail, number): (&Sent, u32)| {
            let domain = mail.address.rsplit('@').next().unwrap_or_default();
            let verdict = if mail.genuine { "pass" } else { "fail" };
            let parts = mail.file.map(|name| Part {
                id: "1".into(),
                name: name.into(),
                mime: "application/pdf".into(),
                size: u32::try_from(content(name).len()).unwrap_or(0),
                attachment: Some(name.into()),
                ..Part::default()
            });
            Found {
                id: format!("statement-{number}"),
                thread: format!("t-statement-{number}"),
                at: (now - mail.ago * 24 * 60 * 60) * 1000,
                labels: vec!["INBOX".into()],
                from: vec![format!("{} <{}>", mail.name, mail.address)],
                subject: mail.subject.into(),
                checks: format!("mx.google.com; dmarc={verdict} header.from={domain}"),
                parts: parts.into_iter().collect(),
            }
        })
        .collect()
}

/// What a search finds, newest first. `arrived`: the last mail has come.
pub(super) fn search(now: i64, wanted: &Wanted, arrived: bool) -> Vec<String> {
    let mut found: Vec<Found> = mails(now)
        .into_iter()
        .take(SENT.len() - usize::from(!arrived))
        .filter(|m| {
            let from = |a: &String| m.from.iter().any(|f| f.contains(&format!("<{a}>")));
            says(&m.subject)
                && (wanted.senders.is_empty() || wanted.senders.iter().any(from))
                && m.at / 1000 >= wanted.since
                && (!wanted.files || !m.parts.is_empty())
        })
        .collect();
    found.sort_by_key(|m| std::cmp::Reverse(m.at));
    found.into_iter().map(|m| m.id).collect()
}
