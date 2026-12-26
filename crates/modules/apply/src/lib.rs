//! Auto Apply. What it does and why is in `docs/modules/apply.md`.

use talaria_core::{AiPurpose, AppError, Manifest, Module, ModuleContext};

// Used once the desk is wired to it.
#[cfg_attr(not(test), allow(dead_code))]
mod browser;
mod contracts;
mod reach;
mod session;
mod setup;
mod tool;
mod types;

pub use contracts::APPLY as CONTRACT;
pub use setup::{Clock, Setup, Teller};
pub use tool::command;
pub use types::{ACTS, QUERIES, types};

/// The Auto Apply module.
pub struct Apply {
    setup: Setup,
}

impl Apply {
    /// Auto Apply as the host sets it up.
    pub fn new(setup: Setup) -> Self {
        Self { setup }
    }
}

impl Module for Apply {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "apply",
            name: "Auto Apply",
            description: "Applies to jobs from the links you give it",
            prerequisites: Vec::new(),
            settings: Vec::new(),
            contract: CONTRACT,
            undo_survives_restart: true,
            ai_purposes: vec![
                AiPurpose {
                    id: "read",
                    label: "Reading postings",
                },
                AiPurpose {
                    id: "apply",
                    label: "Filling forms",
                },
            ],
            quiet_acts: &["open_browser"],
        }
    }

    fn start(&mut self, _ctx: ModuleContext) -> Result<(), AppError> {
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }
}
