//! Talaria's engine. It knows nothing about Tauri: hosts call [`api::dispatch`].

pub mod api;
pub mod bindings;
mod engine;
mod error;
mod module;
mod settings;
mod types;

pub use engine::{Engine, Host};
pub use error::{AppError, ErrorCode};
pub use module::{Change, HomeContribution, Manifest, Module, ModuleContext, Requirement, Timed};
pub use types::*;
