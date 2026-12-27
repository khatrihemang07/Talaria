//! A posting as it was read: its sections, the facts and things to watch for that a page says,
//! how the profile meets what it asks, and the company's own version once the job led there.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::claims;
use crate::store::Job;
use crate::types::{ApplyFit, ApplyNeed, ApplyNeedMet, ApplyNoted, ApplyPosting};

/// The keys the interface words.
pub(crate) const FACTS: [&str; 10] = [
    "pay",
    "experience",
    "place",
    "office",
    "kind",
    "posted",
    "closes",
    "contact",
    "applicants",
    "process",
];
pub(crate) const WATCH: [&str; 6] = ["bond", "shifts", "travel", "fee", "unpaid", "other"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Reading {
    /// The site of the version that leads.
    pub site: String,
    pub summary: String,
    pub duties: Vec<String>,
    pub must: Vec<String>,
    pub nice: Vec<String>,
    pub skills: Vec<String>,
    /// About the company.
    pub company: String,
    pub differences: Vec<String>,
    /// The page's own words, without what surrounds them.
    pub original: String,
    pub facts: Vec<ApplyNoted>,
    pub watch: Vec<ApplyNoted>,
    pub fit: Vec<ApplyNeed>,
    /// The version read first, kept when the company's own leads.
    pub first: Option<Box<Reading>>,
}

/// What is held of a job's reading.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    pub reading: Option<Reading>,
    /// How often its old text was given to be cleaned.
    pub tries: u32,
    /// The company's own version was asked for.
    pub company_asked: bool,
    /// The sections were made from an old job's stored text, which stays as it was: a session is
    /// given them, and what is claimed is still held to the text itself.
    pub cleaned: bool,
}

impl Reading {
    /// The first value of a fact.
    fn fact(&self, name: &str) -> Option<&str> {
        let found = self.facts.iter().find(|f| f.name == name);
        found.map(|f| f.value.as_str())
    }

    /// Holds the fit to what may be said of the user: a skill the resume only stretches to is
    /// met in part at most (ADR 0011), and what is missing is only what nothing says.
    pub fn cap(&mut self, stretched: &[String]) {
        for need in &mut self.fit {
            let skill = stretched.iter().find(|s| claims::names(&need.need, s));
            if let Some(skill) = skill {
                if need.how == ApplyNeedMet::Met {
                    need.how = ApplyNeedMet::Partly;
                }
                need.why =
                    format!("Your resume lists {skill}, a stretched skill you have not used");
            } else if need.how == ApplyNeedMet::Missing {
                need.why = "Neither your profile nor your resume says so".into();
            }
        }
    }

    /// Puts what a row says of the job on it: pay, experience and how much of it is met.
    pub fn mark(&self, job: &mut Job) {
        job.pay = self.fact("pay").map(String::from);
        job.experience = self.fact("experience").map(String::from);
        let of = u32::try_from(self.fit.len()).unwrap_or(u32::MAX);
        let met = self
            .fit
            .iter()
            .filter(|n| n.how == ApplyNeedMet::Met)
            .count();
        job.fit = (of > 0).then(|| ApplyFit {
            met: u32::try_from(met).unwrap_or(u32::MAX),
            of,
        });
    }

    /// The company's version leads this one: its facts come first, and this one is kept.
    pub fn led_by(self, mut theirs: Reading) -> Reading {
        for fact in &self.facts {
            if theirs.fact(&fact.name).is_none() {
                theirs.facts.push(fact.clone());
            }
        }
        for noted in &self.watch {
            if !theirs.watch.iter().any(|w| w.name == noted.name) {
                theirs.watch.push(noted.clone());
            }
        }
        if theirs.fit.is_empty() {
            theirs.fit.clone_from(&self.fit);
        }
        theirs.first = Some(Box::new(self));
        theirs
    }

    pub fn shown(&self) -> ApplyPosting {
        ApplyPosting {
            site: self.site.clone(),
            summary: self.summary.clone(),
            duties: self.duties.clone(),
            must: self.must.clone(),
            nice: self.nice.clone(),
            skills: self.skills.clone(),
            company: self.company.clone(),
            differences: self.differences.clone(),
            original: self.original.clone(),
        }
    }

    /// The posting as a session is given it: in its sections, or else its own words.
    pub fn text(&self) -> String {
        let list = |title: &str, items: &[String]| {
            if items.is_empty() {
                String::new()
            } else {
                format!("\n\n{title}\n- {}", items.join("\n- "))
            }
        };
        let sections = [
            self.summary.clone(),
            list("What you will do", &self.duties),
            list("What you must have", &self.must),
            list("Good to have", &self.nice),
            list("Skills", &self.skills),
        ]
        .concat();
        sections.trim().to_string()
    }
}

pub(crate) fn kept(db: &Connection, job: i64) -> rusqlite::Result<Option<Kept>> {
    let data: Option<String> = db
        .query_row("SELECT data FROM reading WHERE job = ?1", [job], |r| {
            r.get(0)
        })
        .optional()?;
    // One that cannot be read is as none.
    Ok(data.map(|d| serde_json::from_str(&d).unwrap_or_default()))
}

pub(crate) fn keep(db: &Connection, job: i64, kept: &Kept) -> rusqlite::Result<()> {
    let data = serde_json::to_string(kept)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    db.execute(
        "INSERT OR REPLACE INTO reading VALUES (?1, ?2)",
        params![job, data],
    )?;
    Ok(())
}
