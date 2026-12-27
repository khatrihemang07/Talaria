//! What the host provides.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::google::Google;
use crate::quota::Meter;
use crate::service::Service;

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
    /// The Gmail API.
    pub api: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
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
    /// How long all the images of one mail may take.
    pub images: Duration,
    /// How long signing in may take.
    pub sign_in: Duration,
    /// Units of Gmail's that may be spent in a `minute`: less than the 6,000 it allows, for other
    /// tools may share them.
    pub quota: u32,
    /// A minute, as Gmail counts it.
    pub minute: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            send: Duration::from_secs(10),
            read: Duration::from_secs(3),
            images: Duration::from_secs(30),
            retry: Duration::from_secs(2),
            sign_in: Duration::from_mins(5),
            quota: 4_500,
            minute: Duration::from_mins(1),
        }
    }
}

/// Opens a web page in the engine's browser.
pub type Opener = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Marks a saved file as downloaded; `false` when it could not.
pub type Marker = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

/// Whether an image may be fetched from an address.
pub type Reach = Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>;

/// Where the site of a domain is.
pub type Sites = Arc<dyn Fn(&str) -> String + Send + Sync>;

#[derive(Clone)]
enum Account {
    Google(Endpoints, Opener),
    #[cfg(feature = "invented")]
    Invented(Arc<crate::invented::Invented>),
}

/// Everything [`crate::Mail`] needs from its host.
#[derive(Clone)]
pub struct Setup {
    account: Account,
    pub(crate) documents: PathBuf,
    pub(crate) clock: Clock,
    pub(crate) pace: Pace,
    pub(crate) reach: Reach,
    pub(crate) site: Sites,
    pub(crate) mark: Marker,
    #[cfg(feature = "steps")]
    pub(crate) steps: Option<Steps>,
}

/// Told the name of each step of a send as it is reached.
#[cfg(feature = "steps")]
pub type Steps = Arc<dyn Fn(&str) + Send + Sync>;

impl Setup {
    /// Gmail. Files are saved to `documents`; `open` shows Google's page in the browser.
    pub fn google(documents: PathBuf, clock: Clock, open: Opener) -> Self {
        Self::new(
            Account::Google(Endpoints::default(), open),
            documents,
            clock,
        )
    }

    /// Another Google, for tests.
    #[must_use]
    pub fn endpoints(mut self, endpoints: Endpoints) -> Self {
        match &mut self.account {
            Account::Google(held, _) => *held = endpoints,
            #[cfg(feature = "invented")]
            Account::Invented(_) => {}
        }
        self
    }

    /// The invented mailbox of the Sandbox. Files are saved to `documents`.
    #[cfg(feature = "invented")]
    pub fn invented(documents: PathBuf, clock: Clock) -> Self {
        let mailbox = Arc::new(crate::invented::Invented::new((clock.now)()));
        Self::new(Account::Invented(mailbox), documents, clock)
    }

    /// The mailbox of one start, which keeps its secrets in `dir`.
    pub(crate) fn service(&self, dir: &Path) -> Arc<dyn Service> {
        match &self.account {
            Account::Google(endpoints, open) => Arc::new(Google::new(
                dir,
                endpoints.clone(),
                open.clone(),
                self.pace.sign_in,
                Meter::new(self.pace.quota, self.pace.minute),
            )),
            #[cfg(feature = "invented")]
            Account::Invented(mailbox) => mailbox.clone(),
        }
    }

    /// Whether the mailbox is the invented one.
    #[cfg(feature = "invented")]
    pub(crate) fn invented_mailbox(&self) -> bool {
        matches!(self.account, Account::Invented(_))
    }

    fn new(account: Account, documents: PathBuf, clock: Clock) -> Self {
        Self {
            account,
            documents,
            clock,
            pace: Pace::default(),
            reach: Arc::new(crate::images::public),
            site: Arc::new(|domain| format!("https://{domain}")),
            mark: Arc::new(crate::files::quarantine),
            #[cfg(feature = "steps")]
            steps: None,
        }
    }

    /// Other waits.
    #[must_use]
    pub fn pace(mut self, pace: Pace) -> Self {
        self.pace = pace;
        self
    }

    /// Runs `steps` at each step of a send.
    #[cfg(feature = "steps")]
    #[must_use]
    pub fn steps(mut self, steps: Steps) -> Self {
        self.steps = Some(steps);
        self
    }

    /// Another way of marking saved files.
    #[must_use]
    pub fn mark(mut self, mark: Marker) -> Self {
        self.mark = mark;
        self
    }

    /// Other places for the sites icons come from, for tests.
    #[must_use]
    pub fn sites(mut self, site: Sites) -> Self {
        self.site = site;
        self
    }

    /// Another rule for which addresses images may come from.
    #[must_use]
    pub fn reach(mut self, reach: Reach) -> Self {
        self.reach = reach;
        self
    }
}
