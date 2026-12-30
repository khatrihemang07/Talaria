//! Talaria's engine. It knows nothing about Tauri: hosts call [`api::dispatch`].

mod activity;
mod ai;
pub mod api;
pub mod bindings;
mod changes;
mod contracts;
mod db;
mod domain;
mod engine;
mod error;
mod launch;
mod module;
mod offers;
mod settings;
mod slot;
mod touched;
mod types;

pub use ai::*;
pub use domain::registered_domain;
pub use engine::{Device, Engine};
pub use error::{AppError, ErrorCode};
pub use module::{
    Asker, Change, HomeContribution, Manifest, Module, ModuleContext, PrerequisiteDef, Timed,
};
pub use offers::{OfferWork, Offered, Offers, Progress, Take, Tell};
pub use touched::{Changes, Touched};
pub use types::*;
