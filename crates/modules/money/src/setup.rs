//! What the host provides.

use std::path::PathBuf;
use std::sync::Arc;

use crate::reader::Reader;
use crate::reader::process::{ProcessReader, find_uv};

/// The time, as the host tells it.
#[derive(Clone)]
pub struct Clock {
    /// Seconds since 1970.
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// A moment as the engine's local time, such as `2026-12-26T09:42`.
    pub local: Arc<dyn Fn(i64) -> String + Send + Sync>,
}

/// Everything [`crate::Money`] needs from its host.
#[derive(Clone)]
pub struct Setup {
    pub(crate) clock: Clock,
    pub(crate) reader: Arc<dyn Reader>,
    /// The real reader needs `uv` on the Mac.
    pub(crate) needs_uv: bool,
    /// The Sandbox's invented data.
    #[cfg(feature = "invented")]
    pub(crate) invented: bool,
}

impl Setup {
    /// The user's own Mac. `source` is the reader's folder, shipped with the app.
    pub fn real(clock: Clock, source: PathBuf) -> Self {
        Self {
            clock,
            reader: Arc::new(ProcessReader::new(source, find_uv())),
            needs_uv: true,
            #[cfg(feature = "invented")]
            invented: false,
        }
    }

    /// Another reader, for tests.
    pub fn with_reader(clock: Clock, reader: Arc<dyn Reader>) -> Self {
        Self {
            clock,
            reader,
            needs_uv: false,
            #[cfg(feature = "invented")]
            invented: false,
        }
    }

    /// The invented statements of the Sandbox.
    #[cfg(feature = "invented")]
    pub fn invented(clock: Clock) -> Self {
        Self {
            clock,
            reader: Arc::new(crate::invented::InventedReader),
            needs_uv: false,
            invented: true,
        }
    }
}
