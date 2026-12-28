//! AI connections: ways to reach AI, set up once and shared by every module.

mod connections;
mod handle;
mod hub;
mod record;
mod runner;
mod store;
mod types;

pub use handle::Ai;
pub(crate) use hub::Hub;
pub use record::SampleUse;
pub(crate) use record::{Record, asking, asking_from};
pub(crate) use runner::NoAi;
pub use runner::{
    AiAccess, AiAnswer, AiBounds, AiFate, AiListener, AiPurpose, AiReport, AiRequest, AiRunner,
    AiStop, AiTrigger, AiUsage,
};
pub(crate) use store::usable;
pub use types::*;

/// The prerequisite that is met once a module has a connection to use.
pub(crate) const PREREQUISITE: &str = "ai_connection";
