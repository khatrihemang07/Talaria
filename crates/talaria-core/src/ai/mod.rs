//! AI connections: ways to reach AI, set up once and shared by every module.

mod runner;
mod types;

pub use runner::{AiAnswer, AiRequest, AiRunner, AiStop, AiUsage};
pub use types::*;
