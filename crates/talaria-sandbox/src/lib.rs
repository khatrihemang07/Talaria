//! The real modules on an invented mailbox, invented work and invented statements. Never part of
//! a production build.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use specta::Types;
use talaria_core::{AiRunner, AppError, Device, Engine, ItemRef, Module, Note, Now, Platform};

mod ai_past;
mod contracts;
mod mail_ai;
mod money_ai;
mod resume_ai;
mod sample_ai;
#[cfg(feature = "serve")]
pub mod serve;

pub use sample_ai::SampleAi;

/// The sample day.
const TODAY: &str = "2026-12-26";
const TIME: &str = "10:20";
const FIRST_LAUNCH: [&str; 4] = ["mail", "apply", "money", "resume"];

/// Modules that are real, and keep their contract in their own crate.
pub const OWN_CRATE: [&str; 4] = ["mail", "apply", "resume", "money"];

/// What the modules had done before today.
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
            "2026-12-16T10:20",
            done("apply", "j2", "Applied", "UI Engineer at Maplewood"),
        ),
        (
            "apply",
            "2026-12-23T10:20",
            done("apply", "j5", "Applied", "UI Engineer at Pinecrest"),
        ),
        (
            "money",
            "2026-12-19T09:00",
            // Its statement's number is not known here, so it opens nothing.
            Note {
                item: None,
                ..done(
                    "money",
                    "",
                    "Statement counted",
                    "Harbour Card, 1 to 18 December 2026",
                )
            },
        ),
    ]
}

/// The sample day at [`TIME`], in seconds since 1970. The sample clock has no time zone.
const NOW: i64 = 1_798_280_400;

/// The local date and time of a moment on the sample clock.
fn local(seconds: i64) -> String {
    // Howard Hinnant's days-to-date.
    let days = seconds.div_euclid(86_400) + 719_468;
    let rest = seconds.rem_euclid(86_400);
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{date:02}T{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

/// Mail with the invented mailbox. What it saves stays with the Sandbox's own data.
fn mail(data_dir: &Path) -> talaria_mail::Mail {
    let clock = talaria_mail::Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(local),
    };
    let documents = data_dir.join("Documents").join("Talaria");
    talaria_mail::Mail::new(talaria_mail::Setup::invented(documents, clock))
}

/// Auto Apply with invented jobs.
fn apply() -> talaria_apply::Apply {
    talaria_apply::Apply::new(talaria_apply::Setup::invented(talaria_apply::Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(local),
    }))
}

/// Resume with invented work.
fn resume() -> talaria_resume::Resume {
    talaria_resume::Resume::new(talaria_resume::Setup::invented(talaria_resume::Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(local),
    }))
}

/// Transactions with invented statements.
fn money() -> talaria_money::Money {
    talaria_money::Money::new(talaria_money::Setup::invented(talaria_money::Clock {
        now: Arc::new(|| NOW),
        local: Arc::new(local),
    }))
}

/// The sample modules, in the order they are shown. `data_dir` is the engine's.
pub fn modules(data_dir: &Path) -> Vec<Box<dyn Module>> {
    vec![
        Box::new(mail(data_dir)),
        Box::new(apply()),
        Box::new(money()),
        Box::new(resume()),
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
    let engine = open(data_dir, platform, version, device_name, ai)?;
    start(&engine)?;
    Ok(engine)
}

/// As [`engine`], with no module started yet: the host calls [`start`].
pub fn open(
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
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: TODAY.into(),
            time: TIME.into(),
        }),
    };
    let data_dir = data_dir.into();
    let modules = modules(&data_dir);
    let engine = Engine::open_with_ai(data_dir, modules, device, ai)?;
    if engine.first_launch() {
        for id in FIRST_LAUNCH {
            engine.sample_enable(id)?;
        }
    }
    Ok(engine)
}

/// Starts the modules and fills in the invented past.
pub fn start(engine: &Engine) -> Result<(), AppError> {
    let mut filled = Ok(());
    engine.start_modules_then(|| {
        // The sample data is in memory and starts afresh with the app, so Activity does too.
        filled = engine
            .sample_activity(past())
            .and_then(|()| engine.sample_ai_use(&ai_past::past()));
    });
    filled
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
            talaria_apply::types(Types::default()),
            talaria_apply::QUERIES,
            talaria_apply::ACTS,
        ),
        (
            "money",
            "Money",
            talaria_money::types(Types::default()),
            talaria_money::QUERIES,
            talaria_money::ACTS,
        ),
        (
            "resume",
            "Resume",
            talaria_resume::types(Types::default()),
            talaria_resume::QUERIES,
            talaria_resume::ACTS,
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_sample_clock_reads_as_the_sample_day() {
        assert_eq!(super::local(super::NOW), "2026-12-26T10:20");
        assert_eq!(super::local(super::NOW - 26 * 86_400), "2026-11-30T10:20");
    }
}
