//! The statement reader: what runs it, and what it may answer. The contract is
//! `helpers/statement-reader/CONTRACT.md`. What it answers is checked before anything is kept.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use crate::text::{clean, days};

pub(crate) mod process;

/// One file to read.
pub struct Ask<'a> {
    /// Where it is kept.
    pub file: &'a Path,
    /// What the user's file was called.
    pub name: &'a str,
    /// The saved passwords, to be tried in order.
    pub passwords: &'a [String],
    /// Where an unlocked copy of a locked file goes.
    pub unlocked: &'a Path,
}

/// Reads statements. Both calls may take long and are made with no lock held. `stop` is set
/// when the module stops: whatever runs must end soon.
pub trait Reader: Send + Sync {
    /// Gets ready, once, keeping what it needs in the module's folder. The error is for the user.
    fn set_up(&self, data: &Path, stop: &AtomicBool) -> Result<(), String>;

    /// Reads one file, trying the passwords in order, and returns the result's JSON. Where the
    /// file was locked, an unlocked copy goes to `unlocked`. The error is for the user.
    fn read(&self, data: &Path, asked: &Ask, stop: &AtomicBool) -> Result<Vec<u8>, String>;
}

const MOST_STATEMENTS: usize = 100;
const MOST_ROWS: usize = 30_000;
const MOST_PAISE: i64 = 1_000_000_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Read,
    Locked,
    Unsupported,
    NoTable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Statement,
    PaymentHistory,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Answer {
    pub version: u32,
    pub outcome: Outcome,
    #[serde(default)]
    pub unlocked_with: Option<usize>,
    #[serde(default)]
    pub kind: Option<Kind>,
    #[serde(default)]
    pub statements: Vec<Section>,
    #[serde(default)]
    pub diagnostics: Diagnostics,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub(crate) struct Diagnostics {
    /// Why it stopped, such as `no_rows`.
    #[serde(default)]
    pub code: Option<String>,
}

impl Answer {
    /// Why a file that is no statement could not be read, for the user.
    pub fn why_not(&self) -> &'static str {
        match self.diagnostics.code.as_deref().unwrap_or_default() {
            "file_too_large" => "It is larger than 20 MB.",
            "too_many_pages" => "It has more than 500 pages.",
            "too_many_rows" | "too_many_cells" | "unzipped_too_large" => {
                "It holds far more than a statement does."
            }
            "corrupt_file" => "It is damaged and could not be opened.",
            "unreadable_dates" => "Its dates could not be read.",
            _ if self.outcome == Outcome::NoTable => "No list of transactions was found in it.",
            _ => "It is not a statement that can be read. PDF, XLS, XLSX and CSV files are.",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Section {
    pub account: Printed,
    #[serde(default)]
    pub period: Period,
    #[serde(default)]
    pub summary: Summary,
    #[serde(default)]
    pub transactions: Vec<Row>,
    #[serde(default)]
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub(crate) struct Printed {
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub mask: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub(crate) struct Period {
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub(crate) struct Summary {
    #[serde(default)]
    pub opening_paise: Option<i64>,
    #[serde(default)]
    pub closing_paise: Option<i64>,
    #[serde(default)]
    pub total_debit_paise: Option<i64>,
    #[serde(default)]
    pub total_credit_paise: Option<i64>,
    #[serde(default)]
    pub debit_count: Option<i64>,
    #[serde(default)]
    pub credit_count: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Direction {
    Debit,
    Credit,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Row {
    pub date: String,
    #[serde(default)]
    pub time: Option<String>,
    pub description: String,
    pub amount_paise: i64,
    pub direction: Direction,
    #[serde(default)]
    pub balance_paise: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub source_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Check {
    pub name: String,
    /// `passed`, `failed` or `skipped`.
    pub outcome: String,
}

const WRONG: &str = "The reader answered something that could not be understood.";

/// What the reader printed, checked and tidied.
pub(crate) fn answer(bytes: &[u8]) -> Result<Answer, String> {
    let mut answer: Answer = serde_json::from_slice(bytes).map_err(|_| WRONG)?;
    if answer.version != 2 {
        return Err(WRONG.into());
    }
    if answer.outcome != Outcome::Read {
        answer.statements.clear();
        return Ok(answer);
    }
    let rows: usize = answer.statements.iter().map(|s| s.transactions.len()).sum();
    if answer.kind.is_none()
        || answer.statements.is_empty()
        || answer.statements.len() > MOST_STATEMENTS
        || rows > MOST_ROWS
    {
        return Err(WRONG.into());
    }
    let tidy = |text: &mut Option<String>, limit| {
        *text = text
            .take()
            .map(|t| clean(&t, limit))
            .filter(|t| !t.is_empty());
    };
    for section in &mut answer.statements {
        tidy(&mut section.account.issuer, 60);
        tidy(&mut section.account.kind, 20);
        tidy(&mut section.account.mask, 40);
        for end in [&mut section.period.start, &mut section.period.end] {
            if end.as_deref().is_some_and(|d| days(d).is_none()) {
                *end = None;
            }
        }
        if section.period.start > section.period.end && section.period.end.is_some() {
            section.period = Period::default();
        }
        section.checks.truncate(10);
        for row in &mut section.transactions {
            if days(&row.date).is_none() || !(1..=MOST_PAISE).contains(&row.amount_paise) {
                return Err(WRONG.into());
            }
            row.description = clean(&row.description, 600);
            tidy(&mut row.time, 8);
            tidy(&mut row.reference, 64);
            tidy(&mut row.source_id, 80);
        }
    }
    Ok(answer)
}
