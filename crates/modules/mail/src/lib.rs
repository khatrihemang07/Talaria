//! Mail. What it does and why is in `docs/modules/mail.md`.

mod contracts;
mod types;

pub use contracts::MAIL as CONTRACT;
pub use types::{ACTS, QUERIES, types};
