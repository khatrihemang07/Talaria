//! What the host provides.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use talaria_core::ModuleContext;

use crate::reach::Reach;
use crate::resumes;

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

/// Reads the text of a PDF, or says why not. It must come back within seconds.
pub type PdfReader = Arc<dyn Fn(&Path) -> Result<String, String> + Send + Sync>;

#[derive(Clone)]
enum World {
    /// The program that carries `talaria-apply` for a session: this app's own.
    Real(PathBuf),
    #[cfg(feature = "invented")]
    Invented(crate::invented::Invented),
    #[cfg(test)]
    Given(Arc<dyn Reach>),
}

/// Everything [`crate::Apply`] needs from its host.
#[derive(Clone)]
pub struct Setup {
    world: World,
    pub(crate) clock: Clock,
    pub(crate) tell: Teller,
    pub(crate) read_pdf: PdfReader,
    /// How long a resume from Resume is waited for.
    pub(crate) resume_wait: Duration,
}

impl Setup {
    /// The user's browser and AI. `program` is this app, which answers to `talaria-apply` as well.
    pub fn real(program: PathBuf, clock: Clock, tell: Teller, read_pdf: PdfReader) -> Self {
        Self {
            world: World::Real(program),
            clock,
            tell,
            read_pdf,
            resume_wait: resumes::WAIT,
        }
    }

    /// The invented jobs of the Sandbox.
    #[cfg(feature = "invented")]
    pub fn invented(clock: Clock) -> Self {
        Self {
            world: World::Invented(crate::invented::Invented::default()),
            clock,
            tell: Arc::new(|_, _| {}),
            read_pdf: Arc::new(crate::invented::read_pdf),
            resume_wait: resumes::WAIT,
        }
    }

    /// How long the invented browser takes over each step.
    #[cfg(feature = "invented")]
    #[must_use]
    pub fn pace(mut self, step: std::time::Duration) -> Self {
        if let World::Invented(invented) = &mut self.world {
            invented.step = step;
        }
        self
    }

    /// A browser and AI of a test's own.
    #[cfg(test)]
    pub(crate) fn given(
        reach: Arc<dyn Reach>,
        clock: Clock,
        tell: Teller,
        read_pdf: PdfReader,
    ) -> Self {
        Self {
            world: World::Given(reach),
            clock,
            tell,
            read_pdf,
            resume_wait: resumes::WAIT,
        }
    }

    /// Waits this long for Resume instead.
    #[cfg(test)]
    pub(crate) fn resume_wait(mut self, wait: Duration) -> Self {
        self.resume_wait = wait;
        self
    }

    /// The browser and AI of one start.
    pub(crate) fn reach(&self, ctx: &ModuleContext) -> Arc<dyn Reach> {
        match &self.world {
            World::Real(program) => crate::browser::reach(program.clone(), ctx.clone()),
            #[cfg(feature = "invented")]
            World::Invented(invented) => Arc::new(crate::invented::Invented {
                mails: Arc::new(ctx.clone()),
                now: self.clock.now.clone(),
                ..invented.clone()
            }),
            #[cfg(test)]
            World::Given(reach) => reach.clone(),
        }
    }

    /// Whether the jobs are the invented ones.
    #[cfg(feature = "invented")]
    pub(crate) fn is_invented(&self) -> bool {
        matches!(self.world, World::Invented(_))
    }
}
