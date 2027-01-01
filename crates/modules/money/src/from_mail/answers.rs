//! What Mail answers, checked. A mail is written by strangers: everything is bounded and
//! cleaned before it is kept.

use serde::Deserialize;

use crate::mask::mask;
use crate::text::{clean, days};

const MOST_SENDERS: usize = 200;
const MOST_MAILS: usize = 25;
const MOST_FILES: usize = 10;
const MOST_PASSED: usize = 500;
/// Base64 of the 20 MB a file may be, and a little over.
pub(crate) const MOST_DATA: usize = 28_000_000;

#[allow(clippy::struct_field_names)] // As the contract names them.
#[derive(Default, Deserialize)]
pub(crate) struct Senders {
    #[serde(default)]
    pub senders: Vec<Sender>,
    /// Not every mail was looked at, for time or their number.
    #[serde(default)]
    pub partial: bool,
    /// It ran out of time.
    #[serde(default)]
    pub late: bool,
}

#[derive(Deserialize)]
pub(crate) struct Sender {
    pub address: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mails: u32,
    #[serde(default)]
    pub without_file: u32,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub subject: String,
}

#[allow(clippy::struct_field_names)] // As the contract names them.
#[derive(Default, Deserialize)]
pub(crate) struct Mails {
    #[serde(default)]
    pub mails: Vec<Mail>,
    #[serde(default)]
    pub more: bool,
    /// Mails that can never be offered.
    #[serde(default)]
    pub passed_over: Vec<String>,
}

#[derive(Deserialize)]
pub(crate) struct Mail {
    pub id: String,
    pub sender: String,
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub files: Vec<File>,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub(crate) struct File {
    pub part: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Default, Deserialize)]
pub(crate) struct Handed {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub data: String,
    #[serde(default)]
    pub gone: bool,
}

/// An address as it is compared: whole, lower case, with nothing that could pass for another.
pub(crate) fn address(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    let (local, domain) = text.split_once('@')?;
    let plain = text.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.contains('@')
        && text.chars().all(|c| c.is_ascii_graphic());
    plain.then_some(text)
}

/// A line from a stranger, as it may be shown.
fn shown(text: &str, limit: usize) -> String {
    mask(&clean(text, limit), None)
}

pub(crate) fn senders(all: Senders) -> Vec<Sender> {
    let date = |d: Option<String>| d.filter(|d| days(d).is_some());
    all.senders
        .into_iter()
        .filter_map(|s| {
            Some(Sender {
                address: address(&s.address)?,
                name: shown(&s.name, 80),
                mails: s.mails,
                without_file: s.without_file.min(s.mails),
                from: date(s.from),
                to: date(s.to),
                subject: shown(&s.subject, 200),
            })
        })
        .take(MOST_SENDERS)
        .collect()
}

fn id(text: &str) -> bool {
    !text.is_empty() && text.len() <= 200 && text.chars().all(|c| c.is_ascii_graphic())
}

/// The mails of the one sender asked about, with the files worth asking for, and those passed
/// over for good.
pub(crate) fn mails(all: Mails, from: &str) -> (Vec<Mail>, Vec<String>, bool) {
    let passed = all
        .passed_over
        .into_iter()
        .take(MOST_PASSED)
        .filter(|passed| id(passed))
        .collect();
    let mails = all
        .mails
        .into_iter()
        .take(MOST_MAILS)
        .filter(|m| id(&m.id) && address(&m.sender).as_deref() == Some(from))
        .map(|mut m| {
            m.files
                .retain(|f| id(&f.part) && f.size <= 20 * 1024 * 1024);
            m.files.truncate(MOST_FILES);
            for f in &mut m.files {
                f.name = clean(&f.name, 120);
            }
            m
        })
        .collect();
    (mails, passed, all.more)
}
