//! What the host provides.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::service::Source;

/// The time, as the host tells it.
#[derive(Clone)]
pub struct Clock {
    /// Seconds since 1970.
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// A moment as the engine's local time, such as `2026-12-26T09:42`.
    pub local: Arc<dyn Fn(i64) -> String + Send + Sync>,
}

/// Where Google is. Tests point these at a server of their own.
#[derive(Debug, Clone)]
pub struct Endpoints {
    /// The page the user signs in on.
    pub auth: String,
    /// Where codes and refresh tokens are exchanged.
    pub token: String,
    /// Where a token is given up.
    pub revoke: String,
    /// The Gmail API.
    pub api: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            api: "https://gmail.googleapis.com".into(),
        }
    }
}

/// How long things wait. Tests shorten them.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// How long a send can be undone.
    pub send: Duration,
    /// How long read marks are collected.
    pub read: Duration,
    /// The first pause before trying again; it doubles.
    pub retry: Duration,
    /// How long signing in may take.
    pub sign_in: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            send: Duration::from_secs(10),
            read: Duration::from_secs(3),
            retry: Duration::from_secs(2),
            sign_in: Duration::from_mins(5),
        }
    }
}

/// Opens a web page in the engine's browser.
pub type Opener = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Whether an image may be fetched from an address.
pub type Reach = Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>;

/// Everything [`crate::Mail`] needs from its host.
#[derive(Clone)]
pub struct Setup {
    pub(crate) source: Source,
    pub(crate) documents: PathBuf,
    pub(crate) clock: Clock,
    pub(crate) pace: Pace,
    pub(crate) reach: Reach,
}

impl Setup {
    /// The invented mailbox of the Sandbox. Files are saved to `documents`.
    #[cfg(feature = "invented")]
    pub fn invented(documents: PathBuf, clock: Clock) -> Self {
        let mailbox = Arc::new(crate::invented::Invented::new((clock.now)()));
        Self::new(
            Arc::new(move |_| mailbox.clone()),
            documents,
            clock,
        )
    }

    pub(crate) fn new(source: Source, documents: PathBuf, clock: Clock) -> Self {
        Self {
            source,
            documents,
            clock,
            pace: Pace::default(),
            reach: Arc::new(crate::images::public),
        }
    }

    /// Other waits.
    #[must_use]
    pub fn pace(mut self, pace: Pace) -> Self {
        self.pace = pace;
        self
    }

    /// Another rule for which addresses images may come from.
    #[must_use]
    pub fn reach(mut self, reach: Reach) -> Self {
        self.reach = reach;
        self
    }
}
