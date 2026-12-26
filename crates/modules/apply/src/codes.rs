//! Codes and links sent by mail. Mail hands over the newest mails of the site that asks, and
//! plain code picks the code or the link out of them: no AI ever reads a mail here.

use std::collections::HashSet;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;
use talaria_core::{AppError, ErrorCode, ModuleContext, registered_domain};

use crate::reach::Halt;

/// What Mail calls its offer.
pub(crate) const FROM: &str = "mail";
pub(crate) const OFFER: &str = "mails_from_site";
/// The setting of ours that allows it.
pub(crate) const SETTING: &str = "mail_codes";
/// What a stopped job says when the link is not allowed.
const NOT_ALLOWED: &str = "Allow Auto Apply to get codes from Mail, or enter it yourself";

/// How long to wait for a mail.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Patience {
    /// In all.
    pub total: Duration,
    /// Between two asks.
    pub every: Duration,
    /// For one ask.
    pub ask: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            total: Duration::from_secs(90),
            every: Duration::from_secs(8),
            ask: Duration::from_secs(20),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Link {
    pub words: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Mail {
    pub sender: String,
    pub subject: String,
    /// Seconds since 1970.
    pub at: i64,
    pub text: String,
    pub links: Vec<Link>,
}

/// Where mails come from.
pub(crate) trait Mails: Send + Sync {
    /// Whether the user has allowed it.
    fn allowed(&self) -> bool;
    /// The newest mails from `site`'s senders since `since`, each given once. Waits.
    fn newest(
        &self,
        site: &str,
        since: i64,
        limit: Duration,
        halt: &Halt,
    ) -> Result<Vec<Mail>, AppError>;
}

impl Mails for ModuleContext {
    fn allowed(&self) -> bool {
        self.offers().allowed(FROM, OFFER)
    }

    fn newest(
        &self,
        site: &str,
        since: i64,
        limit: Duration,
        halt: &Halt,
    ) -> Result<Vec<Mail>, AppError> {
        #[derive(Deserialize)]
        struct Given {
            mails: Vec<Mail>,
        }
        let stopped = || AppError::validation("Stopped.");
        let (done, answered) = mpsc::channel();
        let input = json!({"site": site, "since": since});
        self.offers()
            .ask(FROM, OFFER, input, limit, move |result| {
                let _ = done.send(result);
            })?;
        loop {
            match answered.recv_timeout(Duration::from_millis(100)) {
                Ok(result) => {
                    return serde_json::from_value::<Given>(result?)
                        .map(|given| given.mails)
                        .map_err(|_| {
                            AppError::new(ErrorCode::Internal, "Mail's answer was not understood.")
                        });
                }
                Err(RecvTimeoutError::Timeout) if !halt.halted() => {}
                Err(_) => return Err(stopped()),
            }
        }
    }
}

/// Where there is no Mail to ask.
pub(crate) struct NoMails;

impl Mails for NoMails {
    fn allowed(&self) -> bool {
        false
    }

    fn newest(&self, _: &str, _: i64, _: Duration, _: &Halt) -> Result<Vec<Mail>, AppError> {
        Ok(Vec::new())
    }
}

/// The time, in seconds since 1970.
pub(crate) fn clock() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

/// A code or a link picked from a mail.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Found {
    Code(String),
    Link(String),
}

/// How a wait ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Found(Found),
    /// Mail could not be asked: the line a stopped job says.
    Missing(String),
    /// No mail with a code or a link arrived in time.
    Nothing,
}

/// The mails handed over in one attempt, and what was taken from them.
#[derive(Default)]
pub(crate) struct Inbox {
    mails: Vec<Mail>,
    given: HashSet<Found>,
}

impl Inbox {
    /// Waits for a code or a link for `site`, the host of the page that asks, in a mail received
    /// from `since` on.
    pub fn wait(
        &mut self,
        mails: &dyn Mails,
        site: &str,
        since: i64,
        patience: Patience,
        halt: &Halt,
    ) -> Outcome {
        if !mails.allowed() {
            return Outcome::Missing(NOT_ALLOWED.into());
        }
        let end = Instant::now() + patience.total;
        let unreachable = loop {
            let unreachable = match mails.newest(site, since, patience.ask, halt) {
                Ok(new) => {
                    self.mails.extend(new);
                    None
                }
                Err(e) if e.code == ErrorCode::Io => Some(e.message),
                Err(e) => return missing(&e.message),
            };
            let fresh = self.mails.iter().filter(|m| m.at >= since);
            if let Some(found) = pick(fresh, site, &self.given) {
                self.given.insert(found.clone());
                return Outcome::Found(found);
            }
            let next = Instant::now() + patience.every;
            if next > end || halt.halted() {
                break unreachable;
            }
            while Instant::now() < next && !halt.halted() {
                thread::sleep(Duration::from_millis(100).min(patience.every));
            }
        };
        unreachable.map_or(Outcome::Nothing, |why| missing(&why))
    }
}

fn missing(why: &str) -> Outcome {
    Outcome::Missing(format!("{why} Or enter the code yourself."))
}

/// The code, or else the link, these mails hold for a page of `site`. What was `given` before is
/// passed over.
pub(crate) fn pick<'a>(
    mails: impl IntoIterator<Item = &'a Mail>,
    site: &str,
    given: &HashSet<Found>,
) -> Option<Found> {
    let mut mails: Vec<&Mail> = mails.into_iter().collect();
    mails.sort_by_key(|m| std::cmp::Reverse(m.at));
    // The likeliest code of all; of two as likely, the one of the newer mail.
    let mut best: Option<(u8, String)> = None;
    for mail in &mails {
        if let Some((score, code)) = code(mail)
            && !given.contains(&Found::Code(code.clone()))
            && best.as_ref().is_none_or(|(held, _)| score > *held)
        {
            best = Some((score, code));
        }
    }
    if let Some((_, code)) = best {
        return Some(Found::Code(code));
    }
    mails
        .iter()
        .find_map(|mail| link(mail, site, given))
        .map(Found::Link)
}

/// The host of a web address, if it is written so that no browser could read it otherwise.
pub(crate) fn host(url: &str) -> Option<&str> {
    let odd = |c: char| !c.is_ascii_graphic() || c == '\\';
    if url.chars().any(odd) {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
    let plain = !authority.contains('@') && port.bytes().all(|b| b.is_ascii_digit());
    plain.then_some(host)
}

/// The link of a mail that verifies, confirms, activates or resets, to the site itself or to
/// the job system that sent the mail.
fn link(mail: &Mail, site: &str, given: &HashSet<Found>) -> Option<String> {
    const ASKS: [&str; 5] = ["verif", "confirm", "activat", "reset", "password"];
    const OTHER: [&str; 8] = [
        "unsubscribe",
        "preferences",
        "privacy",
        "not you",
        "wasn't",
        "didn't",
        "did not",
        "report",
    ];
    let site = registered_domain(site)?;
    let sender = mail
        .sender
        .rsplit_once('@')
        .and_then(|(_, host)| registered_domain(host));
    let theirs = |url: &str| {
        host(url)
            .and_then(registered_domain)
            .is_some_and(|domain| domain == site || sender.as_ref() == Some(&domain))
    };
    let score = |link: &Link| {
        let words = link.words.to_lowercase();
        let url = link.url.to_lowercase();
        if OTHER.iter().any(|w| words.contains(w) || url.contains(w)) || !theirs(&link.url) {
            return 0;
        }
        if ASKS.iter().any(|w| words.contains(w)) {
            2
        } else {
            u8::from(ASKS.iter().any(|w| url.contains(w)))
        }
    };
    let mut links: Vec<(u8, &Link)> = mail
        .links
        .iter()
        .map(|l| (score(l), l))
        .filter(|(score, l)| *score > 0 && !given.contains(&Found::Link(l.url.clone())))
        .collect();
    // Stable: of two as good, the first in the mail.
    links.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    links.first().map(|(_, l)| l.url.clone())
}

/// One word of a mail.
struct Word {
    /// As written, with its signs.
    raw: String,
    /// Without the signs around it, in lower case.
    plain: String,
    /// Without the signs around it.
    bare: String,
    line: usize,
}

fn words(mail: &Mail) -> Vec<Word> {
    let text = format!("{}\n{}", mail.subject, mail.text);
    let mut out = Vec::new();
    for (line, content) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        // What is not seen could hide a word or part one.
        let content: String = content
            .chars()
            .filter(|c| {
                !matches!(
                    c,
                    '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'
                )
            })
            .collect();
        for raw in content.split(|c: char| c.is_whitespace() || ":=：".contains(c)) {
            let bare = raw.trim_matches(|c: char| !c.is_alphanumeric());
            if !bare.is_empty() || raw == "#" {
                out.push(Word {
                    raw: raw.into(),
                    plain: bare.to_lowercase(),
                    bare: bare.into(),
                    line,
                });
            }
        }
    }
    out
}

/// Words a code stands near.
fn cue(word: &str) -> bool {
    word.contains("code")
        || word.contains("código")
        || word.contains("codigo")
        || word.starts_with("verif")
        || word.starts_with("vérif")
        || ["otp", "pin", "one-time", "onetime", "kode", "codice"].contains(&word)
}

/// The cue at `i`, unless it is a code of another kind, such as a postal one.
fn cue_at(words: &[Word], i: usize) -> bool {
    const OTHERS: [&str; 13] = [
        "area", "country", "coupon", "discount", "dress", "gift", "offer", "pin", "postal",
        "promo", "referral", "source", "zip",
    ];
    let word = words[i].plain.as_str();
    let before = i.checked_sub(1).map(|j| words[j].plain.as_str());
    let other = word.starts_with("code") && before.is_some_and(|b| OTHERS.contains(&b));
    // "PIN code" is a postal code; "PIN" alone is not.
    let postal = word == "pin" && words.get(i + 1).is_some_and(|w| w.plain == "code");
    let time = word == "time" && before == Some("one");
    time || cue(word) && !other && !postal && word != "postcode" && word != "zipcode"
}

/// Words after which a number is something else.
fn names_a_number(word: &str) -> bool {
    [
        "account",
        "application",
        "booking",
        "box",
        "call",
        "case",
        "contact",
        "dial",
        "ending",
        "fax",
        "helpline",
        "id",
        "invoice",
        "job",
        "mobile",
        "no",
        "number",
        "order",
        "phone",
        "postcode",
        "ref",
        "reference",
        "req",
        "requisition",
        "room",
        "suite",
        "tel",
        "ticket",
        "tracking",
        "zip",
        "zipcode",
        "postal",
    ]
    .contains(&word)
}

fn money(word: &str) -> bool {
    ["aed", "chf", "eur", "gbp", "inr", "rs", "sgd", "usd"].contains(&word)
}

/// Whether a word is written as a code is.
fn shaped(word: &str) -> bool {
    let signs = word.chars().filter(char::is_ascii_alphanumeric).count();
    let plain = word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !plain || !(4..=8).contains(&signs) {
        return false;
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let capitals = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    };
    let has_digit = word.bytes().any(|b| b.is_ascii_digit());
    match word.split('-').collect::<Vec<_>>().as_slice() {
        [one] if digits(one) => {
            let year = one.len() == 4 && ("1900"..="2099").contains(one);
            !year
        }
        [one] => {
            const UNITS: [&str; 16] = [
                "AM", "PM", "ST", "ND", "RD", "TH", "GB", "MB", "TB", "KM", "KG", "HRS", "USD",
                "INR", "EUR", "LPA",
            ];
            let measure = UNITS
                .iter()
                .any(|unit| one.strip_suffix(unit).is_some_and(digits));
            has_digit && capitals(one) && !measure
        }
        // 123-456, G-123456.
        [first, second] => {
            let halves =
                digits(first) && digits(second) && first.len() == second.len() && first.len() >= 3;
            let prefixed = (1..=3).contains(&first.len())
                && first.bytes().all(|b| b.is_ascii_uppercase())
                && digits(second)
                && second.len() >= 4;
            let mixed = first.len() == second.len()
                && first.len() >= 3
                && has_digit
                && capitals(first)
                && capitals(second)
                && !digits(first)
                && !digits(second);
            halves || prefixed || mixed
        }
        _ => false,
    }
}

/// Whether what stands around the word at `i` says it is a price, a phone number or the number
/// of something.
fn something_else(words: &[Word], i: usize) -> bool {
    let word = &words[i];
    let before = i
        .checked_sub(1)
        .map(|j| &words[j])
        .filter(|w| w.line == word.line);
    let after = words.get(i + 1).filter(|w| w.line == word.line);
    let priced = |raw: &str| raw.contains(['$', '€', '£', '₹', '¥', '%']);
    if priced(&word.raw) || word.raw.starts_with(['#', '+', '(']) {
        return true;
    }
    let grouped = |w: &Word| w.bare.len() >= 3 && w.bare.bytes().all(|b| b.is_ascii_digit());
    if before.is_some_and(|w| {
        priced(&w.raw) || money(&w.plain) || w.raw.starts_with(['+', '(']) || w.raw == "#"
    }) || after.is_some_and(|w| money(&w.plain) || priced(&w.raw))
        // Phone numbers are written in groups.
        || before.is_some_and(grouped)
        || after.is_some_and(grouped)
    {
        return true;
    }
    // The nearest word before that says what kind of number this is.
    for j in (i.saturating_sub(4)..i).rev() {
        if cue_at(words, j) {
            return false;
        }
        let plain = words[j].plain.as_str();
        // A postal code, a promo code.
        if plain.starts_with("code") {
            return true;
        }
        if names_a_number(plain) {
            // "Your code number is 482913".
            let code = j > 0 && cue_at(words, j - 1) && matches!(plain, "number" | "no" | "id");
            return !code;
        }
    }
    false
}

/// How surely the word at `i` is the code: 0 is not at all.
fn likeliness(words: &[Word], i: usize) -> u8 {
    const FILLER: [&str; 14] = [
        "below", "es", "est", "here", "is", "ist", "lautet", "the", "this", "your", "enter", "use",
        "dein", "su",
    ];
    if !shaped(&words[i].bare) || something_else(words, i) {
        return 0;
    }
    let filler = |w: &Word| FILLER.contains(&w.plain.as_str());
    let before = (i.saturating_sub(12)..i).rev().find(|&j| cue_at(words, j));
    let after = (i + 1..words.len().min(i + 7)).find(|&j| cue_at(words, j));
    // "Code: 482913", "your code is 482913".
    let follows = before.is_some_and(|j| words[j + 1..i].iter().all(filler));
    // "482913 is your Globex verification code".
    let leads = after.is_some()
        && words
            .get(i + 1)
            .is_some_and(|w| ["is", "es", "est", "ist"].contains(&w.plain.as_str()));
    let line = words[i].line;
    let alone = words.iter().filter(|w| w.line == line).count() == 1;
    if follows || leads {
        4
    } else if alone && (before.is_some() || after.is_some()) {
        3
    } else {
        u8::from(before.is_some() || after.is_some())
    }
}

/// The one likeliest code of a mail. Two as likely as each other are none.
fn code(mail: &Mail) -> Option<(u8, String)> {
    let words = words(mail);
    let found: Vec<(u8, &str)> = (0..words.len())
        .map(|i| (likeliness(&words, i), words[i].bare.as_str()))
        .filter(|(score, _)| *score > 0)
        .collect();
    let best = found.iter().map(|(score, _)| *score).max()?;
    let mut codes = found.iter().filter(|(score, _)| *score == best);
    let (_, first) = codes.next()?;
    codes
        .all(|(_, other)| other == first)
        .then(|| (best, (*first).to_string()))
}

#[cfg(test)]
mod tests;
