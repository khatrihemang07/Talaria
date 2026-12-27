//! Resume. What it does and why is in `docs/modules/resume.md`.

mod contracts;
pub mod paper;
mod types;

pub use contracts::RESUME as CONTRACT;
pub use types::{ACTS, QUERIES, types};
