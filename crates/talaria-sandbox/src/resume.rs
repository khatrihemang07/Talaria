//! Sample resume versions.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::{Type, Types};
use talaria_core::{AppError, Change, Figure, HomeContribution, Manifest, Module, ModuleContext};

use crate::contracts;
use crate::support::{self, Journal};

pub const QUERIES: &[(&str, &str, &str)] = &[
    ("list", "null", "ResumeList"),
    ("detail", "ResumeIdInput", "ResumeDetail"),
];
pub const ACTS: &[(&str, &str)] = &[("use_for_new", "ResumeIdInput")];

pub fn types(types: Types) -> Types {
    types
        .register::<ResumeList>()
        .register::<ResumeIdInput>()
        .register::<ResumeDetail>()
}

#[derive(Serialize, Type)]
struct ResumeList {
    versions: Vec<Version>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct Version {
    id: String,
    name: String,
    edited: String,
    used_by: u32,
    is_default: bool,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct ResumeDetail {
    id: String,
    name: String,
    edited: String,
    used_by: u32,
    is_default: bool,
    paper: Paper,
}

#[derive(Serialize, Type)]
#[specta(inline)]
struct Paper {
    name: String,
    title: String,
    summary: String,
    experience: String,
    skills: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct ResumeIdInput {
    id: String,
}

struct Sample {
    id: &'static str,
    name: &'static str,
    edited: &'static str,
    used_by: u32,
    title: &'static str,
    summary: &'static str,
    skills: &'static str,
}

const SAMPLES: [Sample; 2] = [
    Sample {
        id: "r1",
        name: "General",
        edited: "20 Dec",
        used_by: 8,
        title: "Software engineer",
        summary: "Five years building web products.",
        skills: "Web applications, APIs, testing",
    },
    Sample {
        id: "r2",
        name: "Product engineering",
        edited: "23 Dec",
        used_by: 4,
        title: "Product engineer",
        summary: "Builds web products from first sketch to support, and has led small teams.",
        skills: "Product discovery, interface engineering, mentoring",
    },
];

fn sample(id: &str) -> Result<&'static Sample, AppError> {
    SAMPLES
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| AppError::not_found("That resume is not here any more."))
}

pub struct Resume {
    default: &'static str,
    journal: Journal<&'static str>,
}

impl Default for Resume {
    fn default() -> Self {
        Self {
            default: "r2",
            journal: Journal::new("resume"),
        }
    }
}

impl Resume {
    fn version(&self, s: &Sample) -> Version {
        Version {
            id: s.id.into(),
            name: s.name.into(),
            edited: s.edited.into(),
            used_by: s.used_by,
            is_default: s.id == self.default,
        }
    }
}

impl Module for Resume {
    fn manifest(&self) -> Manifest {
        Manifest {
            contract: contracts::RESUME,
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[],
            id: "resume",
            name: "Resume",
            description: "Keeps tailored versions of your resume",
            prerequisites: Vec::new(),
            settings: Vec::new(),
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        if support::fresh_folder(&ctx)? {
            *self = Self::default();
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        let default = sample(self.default)?;
        Ok(HomeContribution {
            figures: vec![Figure {
                value: SAMPLES.len().to_string(),
                unit: "resumes".into(),
                detail: Some(format!("{} is used for new applications", default.name)),
                bar: None,
                link: None,
            }],
            ..HomeContribution::default()
        })
    }

    fn query(&self, name: &str, value: Value) -> Result<Value, AppError> {
        match name {
            "list" => support::output(ResumeList {
                versions: SAMPLES.iter().map(|s| self.version(s)).collect(),
            }),
            "detail" => {
                let s = sample(&support::input::<ResumeIdInput>(value)?.id)?;
                let v = self.version(s);
                support::output(ResumeDetail {
                    id: v.id,
                    name: v.name,
                    edited: v.edited,
                    used_by: v.used_by,
                    is_default: v.is_default,
                    paper: Paper {
                        name: "Sam".into(),
                        title: s.title.into(),
                        summary: s.summary.into(),
                        experience:
                            "Led a team of three through a rebuild that halved response times."
                                .into(),
                        skills: s.skills.into(),
                    },
                })
            }
            _ => Err(AppError::not_found(format!(
                "Resume has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, value: Value) -> Result<Change, AppError> {
        if name != "use_for_new" {
            return Err(AppError::not_found(format!("Resume cannot {name}.")));
        }
        let s = sample(&support::input::<ResumeIdInput>(value)?.id)?;
        if s.id == self.default {
            return Err(AppError::validation("That version is already the default."));
        }
        let before = std::mem::replace(&mut self.default, s.id);
        Ok(self.journal.record(
            before,
            format!("{} is now the default.", s.name),
            "Default resume",
            s.name.into(),
            Some(s.id),
        ))
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        self.default = self.journal.take(token)?;
        Ok(support::undone())
    }
}
