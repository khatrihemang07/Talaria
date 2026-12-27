//! What the host provides.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Five and a half minutes to tailor, out of a little under the ten the asker waits.
const TAILOR: Duration = Duration::from_secs(330);
const OFFER: Duration = Duration::from_secs(585);

/// The time, as the host tells it.
#[derive(Clone)]
pub struct Clock {
    /// Seconds since 1970.
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// A moment as the engine's local time, such as `2026-12-26T09:42`.
    pub local: Arc<dyn Fn(i64) -> String + Send + Sync>,
}

/// Reads the text of a PDF, or says why not. It must come back within seconds.
pub type PdfReader = Arc<dyn Fn(&Path) -> Result<String, String> + Send + Sync>;

/// Everything [`crate::Resume`] needs from its host.
#[derive(Clone)]
pub struct Setup {
    pub(crate) clock: Clock,
    pub(crate) read_pdf: PdfReader,
    /// Repositories must be folders inside this one.
    pub(crate) home: PathBuf,
    /// The Sandbox's invented data, where no folder on the Mac is looked at.
    pub(crate) invented: bool,
    /// How long the offer may spend tailoring, and in all. The asker waits ten minutes.
    pub(crate) tailor_time: Duration,
    pub(crate) offer_time: Duration,
}

impl Setup {
    /// The user's own Mac.
    pub fn real(clock: Clock, read_pdf: PdfReader) -> Self {
        Self {
            clock,
            read_pdf,
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default(),
            invented: false,
            tailor_time: TAILOR,
            offer_time: OFFER,
        }
    }

    /// The same with another home folder, for tests.
    #[must_use]
    pub fn home(mut self, home: PathBuf) -> Self {
        self.home = home;
        self
    }

    /// Other times for the offer, for tests.
    #[must_use]
    pub fn offer_time(mut self, tailor: Duration, all: Duration) -> Self {
        self.tailor_time = tailor;
        self.offer_time = all;
        self
    }

    /// The invented work of the Sandbox.
    #[cfg(feature = "invented")]
    pub fn invented(clock: Clock) -> Self {
        Self {
            clock,
            read_pdf: Arc::new(crate::invented::read_pdf),
            home: PathBuf::new(),
            invented: true,
            tailor_time: TAILOR,
            offer_time: OFFER,
        }
    }
}
