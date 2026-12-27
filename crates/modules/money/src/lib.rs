//! Transactions. What it does and why is in `docs/modules/money.md`.
#![allow(dead_code)] // Until the engine reads and answers with these types.

mod contracts;
mod derive;
mod types;

pub use contracts::MONEY as CONTRACT;
pub use types::{ACTS, QUERIES, types};
