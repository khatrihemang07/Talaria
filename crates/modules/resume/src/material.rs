//! What a page is written from, as it stands at one moment.

use std::fmt::Write;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use talaria_core::AppError;

use crate::check;
use crate::model::{About, Entry, Highlight, Preferred, Skill, Strike};
use crate::store::Db;
use crate::types::{ResumeEntryKind, ResumeMark};

pub(crate) struct Material {
    pub about: About,
    /// Newest first.
    pub entries: Vec<Entry>,
    /// Those a page may rest on, with an estimate only once accepted.
    pub highlights: Vec<Highlight>,
    pub skills: Vec<String>,
    /// Those of them the user named.
    pub named_skills: Vec<String>,
    pub struck: Vec<String>,
    pub preferred: Vec<Preferred>,
}

/// What a highlight tells a writer: its facts and nothing that is not yet so.
pub(crate) fn told(h: &Highlight) -> Value {
    let mut told = json!({"id": h.id, "title": h.title, "before": h.before, "did": h.did,
        "with": h.with, "result": h.result, "details": h.details});
    if let Some(estimate) = h.estimate.as_ref().filter(|e| e.accepted) {
        told["estimate"] = estimate.text.as_str().into();
    }
    told
}

/// Where an entry goes among those of its sort: what goes on first, then the newest.
pub(crate) fn newest(entry: &Entry) -> (bool, String, String) {
    (
        entry.current,
        entry.end.clone().unwrap_or_default(),
        entry.start.clone().unwrap_or_default(),
    )
}

impl Material {
    pub fn read(db: &Db) -> Result<Self, AppError> {
        let mut entries = db.all::<Entry>()?;
        entries.sort_by_key(|e| std::cmp::Reverse(newest(e)));
        let mut highlights = db.all::<Highlight>()?;
        highlights.retain(Highlight::usable);
        for h in &mut highlights {
            if h.estimate.as_ref().is_some_and(|e| !e.accepted) {
                h.estimate = None;
            }
        }
        let skills = skills(db)?;
        Ok(Self {
            about: db.about()?,
            entries,
            named_skills: skills.iter().filter(|s| s.2).map(|s| s.0.clone()).collect(),
            skills: skills.into_iter().map(|s| s.0).collect(),
            struck: db.all::<Strike>()?.into_iter().map(|s| s.name).collect(),
            preferred: db.all::<Preferred>()?,
            highlights,
        })
    }

    pub fn highlight(&self, id: &str) -> Option<&Highlight> {
        self.highlights.iter().find(|h| h.id == id)
    }

    /// The wording the user gave a line that rests on this highlight.
    pub fn preference(&self, highlight: &str) -> Option<&Preferred> {
        self.preferred.iter().find(|p| p.covers(highlight))
    }

    pub fn has_skill(&self, name: &str) -> Option<&str> {
        let wanted = check::norm(name);
        self.skills
            .iter()
            .map(String::as_str)
            .find(|s| check::norm(s) == wanted)
    }

    /// The headline where a written one may not stand: what they call themselves, or their
    /// latest role. Never a posting's title.
    pub fn headline(&self) -> String {
        let role = |job: bool| {
            self.entries
                .iter()
                .find(|e| (!job || e.kind == ResumeEntryKind::Job) && !e.role.is_empty())
                .map(|e| e.role.clone())
        };
        Some(self.about.title.clone())
            .filter(|t| !t.is_empty())
            .or_else(|| role(true))
            .or_else(|| role(false))
            .unwrap_or_default()
    }

    pub fn is_struck(&self, name: &str) -> bool {
        let wanted = check::norm(name);
        self.struck.iter().any(|s| check::norm(s) == wanted)
    }

    /// Months of work in jobs, each month once.
    pub fn months(&self, today: &str) -> u32 {
        // Where only the year is known, no more than what is sure: from its end, or to its start.
        let count = |date: &str, unknown: u32| {
            let year: u32 = date.get(..4)?.parse().ok()?;
            let month: u32 = match date.get(5..7) {
                Some(month) => month.parse().ok()?,
                None => unknown,
            };
            Some(year * 12 + month.checked_sub(1)?)
        };
        let now = count(today, 1);
        let mut months: Vec<u32> = self
            .entries
            .iter()
            .filter(|e| e.kind == ResumeEntryKind::Job)
            .filter_map(|e| {
                let start = count(e.start.as_deref()?, 12)?;
                let end = if e.current {
                    now?
                } else {
                    count(e.end.as_deref()?, 1)?
                };
                Some(start..=end)
            })
            .flatten()
            .collect();
        months.sort_unstable();
        months.dedup();
        u32::try_from(months.len()).unwrap_or(0)
    }

    /// A mark of all of it, to tell whether a page is behind.
    pub fn print(&self) -> String {
        let mut hash = Sha256::new();
        let a = &self.about;
        hash.update(format!(
            "{:?}",
            (&a.name, &a.title, &a.place, &a.email, &a.phone, &a.links)
        ));
        let mut struck = self.struck.clone();
        struck.sort();
        hash.update(format!("{struck:?}"));
        let mut entries: Vec<_> = self.entries.iter().collect();
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        for e in entries {
            hash.update(format!(
                "{:?}",
                (
                    &e.id, e.kind, &e.name, &e.role, &e.place, &e.start, &e.end, e.current, &e.link
                )
            ));
        }
        let mut highlights = self.highlights.clone();
        highlights.sort_by(|a, b| a.id.cmp(&b.id));
        for mut h in highlights {
            h.mark = ResumeMark::None;
            h.question = None;
            h.suggestion = None;
            h.reads_as.clear();
            hash.update(format!("{:?}", (&h.id, &h.entry, h.facts())));
        }
        hash.finalize().iter().fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
    }
}

/// Every skill there is, told or shown by a highlight, as first written, with how many highlights
/// show it and whether the user named it.
pub(crate) fn skills(db: &Db) -> Result<Vec<(String, u32, bool)>, AppError> {
    let mut all: Vec<(String, u32, bool)> = db
        .all::<Skill>()?
        .into_iter()
        .map(|s| (s.name, 0, true))
        .collect();
    for h in db.all::<Highlight>()?.into_iter().filter(Highlight::usable) {
        let mut seen = Vec::new();
        for name in h.with {
            let norm = check::norm(&name);
            if seen.contains(&norm) {
                continue;
            }
            match all.iter_mut().find(|s| check::norm(&s.0) == norm) {
                Some(skill) => skill.1 += 1,
                None => all.push((name, 1, false)),
            }
            seen.push(norm);
        }
    }
    Ok(all)
}
