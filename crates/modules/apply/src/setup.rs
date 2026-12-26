//! What the host provides.

use std::path::PathBuf;
use std::sync::Arc;

/// The time, as the host tells it.
#[derive(Clone)]
pub struct Clock {
    /// Seconds since 1970.
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// A moment as the engine's local time, such as `2026-12-26T09:42`.
    pub local: Arc<dyn Fn(i64) -> String + Send + Sync>,
}

/// Shows the user one notification: a title and a line.
pub type Teller = Arc<dyn Fn(&str, &str) + Send + Sync>;

#[derive(Clone)]
enum World {
    /// The program that carries `talaria-apply` for a session: this app's own.
    Real(PathBuf),
    #[cfg(feature = "invented")]
    Invented,
}

/// Everything [`crate::Apply`] needs from its host.
#[derive(Clone)]
pub struct Setup {
    world: World,
    pub(crate) clock: Clock,
    pub(crate) tell: Teller,
}

impl Setup {
    /// The user's browser and AI. `program` is this app, which answers to `talaria-apply` as well.
    pub fn real(program: PathBuf, clock: Clock, tell: Teller) -> Self {
        Self {
            world: World::Real(program),
            clock,
            tell,
        }
    }

    /// The invented jobs of the Sandbox.
    #[cfg(feature = "invented")]
    pub fn invented(clock: Clock) -> Self {
        Self {
            world: World::Invented,
            clock,
            tell: Arc::new(|_, _| {}),
        }
    }
}
