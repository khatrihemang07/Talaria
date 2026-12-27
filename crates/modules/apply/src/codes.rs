//! Codes and links sent by mail. Mail lists its newest mails and hands over the one the session
//! picks (ADR 0009). What a mail says goes to the session and nowhere else.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ModuleContext};

use crate::reach::Halt;

/// What Mail calls its offer.
pub(crate) const FROM: &str = "mail";
pub(crate) const OFFER: &str = "recent_mails";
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
    /// Once, and once more twenty seconds later.
    fn default() -> Self {
        Self {
            total: Duration::from_secs(30),
            every: Duration::from_secs(20),
            ask: Duration::from_secs(20),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Link {
    pub words: String,
    pub url: String,
}

/// A mail in the list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Head {
    pub id: String,
    pub sender: String,
    pub subject: String,
    /// Seconds since 1970.
    pub at: i64,
}

/// The mail that was picked.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Mail {
    #[serde(flatten)]
    pub head: Head,
    pub text: String,
    pub links: Vec<Link>,
}

/// Where mails come from. Both calls wait.
pub(crate) trait Mails: Send + Sync {
    /// Whether the user has allowed it.
    fn allowed(&self) -> bool;
    /// The newest mails since `since`.
    fn recent(&self, since: i64, limit: Duration, halt: &Halt) -> Result<Vec<Head>, AppError>;
    /// The mail of this id, if it is one since `since`.
    fn read(
        &self,
        since: i64,
        id: &str,
        limit: Duration,
        halt: &Halt,
    ) -> Result<Option<Mail>, AppError>;
}

/// Asks Mail and waits for the answer.
fn ask<T: DeserializeOwned>(
    ctx: &ModuleContext,
    input: Value,
    limit: Duration,
    halt: &Halt,
) -> Result<T, AppError> {
    let stopped = || AppError::validation("Stopped.");
    let (done, answered) = mpsc::channel();
    ctx.offers().ask(FROM, OFFER, input, limit, move |result| {
        let _ = done.send(result);
    })?;
    loop {
        match answered.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => {
                return serde_json::from_value(result?).map_err(|_| {
                    AppError::new(ErrorCode::Internal, "Mail's answer was not understood.")
                });
            }
            Err(RecvTimeoutError::Timeout) if !halt.halted() => {}
            Err(_) => return Err(stopped()),
        }
    }
}

impl Mails for ModuleContext {
    fn allowed(&self) -> bool {
        self.offers().allowed(FROM, OFFER)
    }

    fn recent(&self, since: i64, limit: Duration, halt: &Halt) -> Result<Vec<Head>, AppError> {
        #[derive(Deserialize)]
        struct Given {
            mails: Vec<Head>,
        }
        ask::<Given>(self, json!({"since": since}), limit, halt).map(|given| given.mails)
    }

    fn read(
        &self,
        since: i64,
        id: &str,
        limit: Duration,
        halt: &Halt,
    ) -> Result<Option<Mail>, AppError> {
        #[derive(Deserialize)]
        struct Given {
            mail: Option<Mail>,
        }
        ask::<Given>(self, json!({"since": since, "id": id}), limit, halt).map(|given| given.mail)
    }
}

/// Where there is no Mail to ask.
pub(crate) struct NoMails;

impl Mails for NoMails {
    fn allowed(&self) -> bool {
        false
    }

    fn recent(&self, _: i64, _: Duration, _: &Halt) -> Result<Vec<Head>, AppError> {
        Ok(Vec::new())
    }

    fn read(&self, _: i64, _: &str, _: Duration, _: &Halt) -> Result<Option<Mail>, AppError> {
        Ok(None)
    }
}

/// The time, in seconds since 1970.
pub(crate) fn clock() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

/// How asking ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome<T> {
    Given(T),
    /// Mail could not be asked: the line a stopped job says.
    Missing(String),
    /// There is no such mail.
    Nothing,
}

fn missing<T>(why: &str) -> Outcome<T> {
    Outcome::Missing(format!("{why} Or enter the code yourself."))
}

/// Asks until something is there, as long as `patience` lasts. A network that is away is asked
/// again.
fn until<T>(
    mails: &dyn Mails,
    patience: Patience,
    halt: &Halt,
    mut ask: impl FnMut() -> Result<Option<T>, AppError>,
) -> Outcome<T> {
    if !mails.allowed() {
        return Outcome::Missing(NOT_ALLOWED.into());
    }
    let end = Instant::now() + patience.total;
    loop {
        let unreachable = match ask() {
            Ok(Some(given)) => return Outcome::Given(given),
            Ok(None) => None,
            Err(e) if e.code == ErrorCode::Io => Some(e.message),
            Err(e) => return missing(&e.message),
        };
        let next = Instant::now() + patience.every;
        if next > end || halt.halted() {
            return unreachable.map_or(Outcome::Nothing, |why| missing(&why));
        }
        while Instant::now() < next && !halt.halted() {
            thread::sleep(Duration::from_millis(100).min(patience.every));
        }
    }
}

/// The newest mails since `since`, waiting a little when there is none yet.
pub(crate) fn recent(
    mails: &dyn Mails,
    since: i64,
    patience: Patience,
    halt: &Halt,
) -> Outcome<Vec<Head>> {
    until(mails, patience, halt, || {
        let list = mails.recent(since, patience.ask, halt)?;
        Ok((!list.is_empty()).then_some(list))
    })
}

/// The mail of this id. A mail that is not there will not come by waiting.
pub(crate) fn read(
    mails: &dyn Mails,
    since: i64,
    id: &str,
    patience: Patience,
    halt: &Halt,
) -> Outcome<Mail> {
    let once = Patience {
        total: Duration::ZERO,
        ..patience
    };
    until(mails, once, halt, || {
        mails.read(since, id, patience.ask, halt)
    })
}

/// Whether a web address is out on the internet, by how it is written: not this Mac, a name of
/// the home network or a bare address. A mail may not send the browser to those.
pub(crate) fn public(url: &str) -> bool {
    let Some(host) = host(url) else {
        return false;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let plain = host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_');
    let Some((_, last)) = host.rsplit_once('.') else {
        return false;
    };
    // A browser reads a name that ends in a number as an address, however it is written.
    let numbered = last.bytes().all(|b| b.is_ascii_digit()) || last.starts_with("0x");
    let home = ["local", "localhost", "internal", "lan"].contains(&last);
    plain && !numbered && !home && !host.ends_with(".home.arpa")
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

#[cfg(test)]
mod tests;
