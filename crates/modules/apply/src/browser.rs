//! STUB: the real [`Reach`] (the user's browser and Claude) is written elsewhere and replaces this
//! file. Until then the browser counts as missing, so nothing runs.

use std::path::PathBuf;
use std::sync::Arc;

use talaria_core::{AppError, ModuleContext};

use crate::reach::{Brief, Desk, Halt, Posting, Reach};
use crate::types::ApplyMissing;

struct Stub;

pub(crate) fn reach(_program: PathBuf, _ctx: ModuleContext) -> Arc<dyn Reach> {
    Arc::new(Stub)
}

fn absent() -> AppError {
    AppError::validation("The browser is not set up.")
}

impl Reach for Stub {
    fn missing(&self) -> Vec<ApplyMissing> {
        vec![ApplyMissing::Browser]
    }

    fn read(&self, _brief: &Brief, _halt: &Halt) -> Result<Posting, AppError> {
        Err(absent())
    }

    fn attempt(&self, _brief: &Brief, _desk: Arc<dyn Desk>, _halt: &Halt) -> Result<(), AppError> {
        Err(absent())
    }

    fn show(&self, _space: &str) -> Result<(), AppError> {
        Err(absent())
    }

    fn close(&self, _space: &str) {}
}
