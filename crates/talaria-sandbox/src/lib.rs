//! Four sample modules filled with invented data. Never part of a production build.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

use specta::Types;
use talaria_core::{AiRunner, AppError, Device, Engine, ItemRef, Module, Note, Now, Platform};

mod apply;
mod contracts;
mod mail;
mod money;
mod resume;
mod sample_ai;
#[cfg(feature = "serve")]
pub mod serve;
mod support;

pub use sample_ai::SampleAi;

/// The sample day.
const TODAY: &str = "2026-12-26";
const TIME: &str = "10:20";
const FIRST_LAUNCH: [&str; 3] = ["mail", "apply", "money"];

/// Modules that are real, and keep their contract in their own crate.
pub const OWN_CRATE: [&str; 1] = ["mail"];

/// What the sample modules had done before today.
fn past() -> Vec<(&'static str, &'static str, Note)> {
    let done = |module: &'static str, id: &str, title: &str, detail: &str| Note {
        kind: "action".into(),
        title: title.into(),
        detail: detail.into(),
        item: Some(ItemRef::new(module, id)),
        failed: false,
    };
    vec![
        (
            "apply",
            "2026-12-18T16:05",
            done("apply", "a2", "Interview", "Frontend Engineer at Fieldnote"),
        ),
        (
            "apply",
            "2026-12-23T11:30",
            done("apply", "a6", "Applied", "UI Engineer at Pinecrest"),
        ),
        (
            "money",
            "2026-12-24T18:40",
            done("money", "t2", "Corner Market", "84.35, Groceries"),
        ),
    ]
}

/// The sample modules, in the order they are shown.
pub fn modules() -> Vec<Box<dyn Module>> {
    vec![
        Box::new(mail::Mail::default()),
        Box::new(apply::Apply::default()),
        Box::new(money::Money::default()),
        Box::new(resume::Resume::default()),
    ]
}

/// The Sandbox engine, for any host. It runs on the device itself on every platform.
pub fn engine(
    data_dir: impl Into<PathBuf>,
    platform: Platform,
    version: &str,
    device_name: &str,
    ai: Arc<dyn AiRunner>,
) -> Result<Engine, AppError> {
    let device = Device {
        version: version.into(),
        sandbox: true,
        device_name: device_name.into(),
        platform,
        can_be_engine: true,
        capabilities: BTreeSet::from(["mail_account".into()]),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: TODAY.into(),
            time: TIME.into(),
        }),
    };
    let engine = Engine::with_ai(data_dir, modules(), device, ai)?;
    if engine.first_launch() {
        for id in FIRST_LAUNCH {
            engine.sample_enable(id)?;
        }
    }
    // The sample data is in memory and starts afresh with the app, so Activity does too.
    engine.sample_activity(past())?;
    Ok(engine)
}

/// Each module's `types.ts`, as (module id, file text).
pub fn bindings() -> Result<Vec<(&'static str, String)>, String> {
    Ok(module_types()?
        .into_iter()
        .map(|(id, text)| (id, talaria_core::bindings::stamp(&text)))
        .collect())
}

/// The generated `contracts.rs` of this crate, or of `module` when it has a crate of its own.
pub fn contracts_rs(module: Option<&str>) -> Result<String, String> {
    let types = module_types()?;
    let constants: Vec<_> = types
        .iter()
        .filter(|(id, _)| match module {
            Some(module) => *id == module,
            None => !OWN_CRATE.contains(id),
        })
        .map(|(id, text)| {
            let what = format!("`{id}/types.ts`");
            (
                id.to_uppercase(),
                what,
                talaria_core::bindings::contract(text),
            )
        })
        .collect();
    let constants: Vec<_> = constants
        .iter()
        .map(|(name, what, hash)| (name.as_str(), what.as_str(), hash.clone()))
        .collect();
    Ok(talaria_core::bindings::contracts(&constants))
}

fn module_types() -> Result<Vec<(&'static str, String)>, String> {
    [
        (
            "mail",
            "Mail",
            talaria_mail::types(Types::default()),
            talaria_mail::QUERIES,
            talaria_mail::ACTS,
        ),
        (
            "apply",
            "Apply",
            apply::types(Types::default()),
            apply::QUERIES,
            apply::ACTS,
        ),
        (
            "money",
            "Money",
            money::types(Types::default()),
            money::QUERIES,
            money::ACTS,
        ),
        (
            "resume",
            "Resume",
            resume::types(Types::default()),
            resume::QUERIES,
            resume::ACTS,
        ),
    ]
    .into_iter()
    .map(|(id, prefix, types, queries, acts)| {
        let mut out = talaria_core::bindings::export(&types)?;
        out.push_str("\n/** `module_query` names, inputs and results. */\n");
        // Writing to a String cannot fail.
        let _ = writeln!(out, "export type {prefix}Queries = {{");
        for (name, input, result) in queries {
            let _ = writeln!(out, "\t{name}: {{ input: {input}; result: {result} }};");
        }
        out.push_str("};\n\n/** `module_act` names and inputs. Each returns an `Outcome`. */\n");
        let _ = writeln!(out, "export type {prefix}Acts = {{");
        for (name, input) in acts {
            let _ = writeln!(out, "\t{name}: {{ input: {input} }};");
        }
        out.push_str("};\n");
        Ok((id, out))
    })
    .collect()
}
