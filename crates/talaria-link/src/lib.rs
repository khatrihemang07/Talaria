//! The companion link: how a phone or a browser reaches the engine. No Tauri.
//!
//! The engine side is [`Link`], the companion side [`Companion`]. The contract between them is
//! `docs/companion-link.md`.

mod companion;
mod engine;
mod hosts;
pub mod net;
mod pace;
pub mod pair;

pub use companion::{Companion, CompanionStatus, Saved};
pub use engine::{Link, LinkConfig};
pub use hosts::{
    Addresses, SystemAddresses, Tailscale, TailscaleCli, TailscaleError, Vault, WebFile, WebFiles,
};
pub use pace::Pace;
