//! The record of requests to AI, `ai.db`: when each was made, for what, how it went and what it
//! cost. Never the text of a prompt or an answer, a person's name or an address.
//!
//! The hub writes it, so no module can forget to. Its lock is a leaf: it is held only inside this
//! file.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use serde_json::{Map, Value};

use super::runner::{AiAccess, AiFate, AiReport, AiRequest, AiTrigger};
use super::types::{
    AiRequestPage, AiRequestRow, AiTarget, AiTool, AiTotals, AiUsageRow, AiUsageView,
};
use crate::db;
use crate::{AppError, Caller, ItemRef};

const PAGE: usize = 50;
/// The purpose of a connection's test, which no module has.
pub(crate) const TEST: &str = "connection_test";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS request (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    module TEXT,
    purpose TEXT NOT NULL,
    job TEXT,
    attempt INTEGER NOT NULL,
    trigger_by TEXT NOT NULL,
    item_module TEXT,
    item_id TEXT,
    device_id TEXT,
    device TEXT,
    connection_id TEXT NOT NULL,
    connection TEXT NOT NULL,
    service TEXT NOT NULL,
    tool_version TEXT,
    model_asked TEXT,
    model TEXT,
    access TEXT NOT NULL,
    prompt_version INTEGER NOT NULL,
    asked_at TEXT NOT NULL,
    asked_local TEXT NOT NULL,
    started_at TEXT,
    first_output_at TEXT,
    ended_at TEXT,
    outcome TEXT,
    code INTEGER,
    fresh_input INTEGER,
    cache_read INTEGER,
    cache_write INTEGER,
    output INTEGER,
    reasoning INTEGER,
    usd REAL,
    usd_reported INTEGER NOT NULL DEFAULT 0,
    raw TEXT,
    facts TEXT,
    fate TEXT,
    edited INTEGER
);
CREATE INDEX IF NOT EXISTS request_time ON request (asked_local);
PRAGMA user_version = 1;
";

const PROBE: &str = "SELECT id, module, purpose, job, attempt, trigger_by, item_module, item_id,
    device_id, device, connection_id, connection, service, tool_version, model_asked, model,
    access, prompt_version, asked_at, asked_local, started_at, first_output_at, ended_at, outcome,
    code, fresh_input, cache_read, cache_write, output, reasoning, usd, usd_reported, raw, facts,
    fate, edited FROM request";

/// The tokens read, when any part of them was reported.
const TOKENS_IN: &str = "CASE WHEN COALESCE(fresh_input, cache_read, cache_write) IS NOT NULL
    THEN IFNULL(fresh_input, 0) + IFNULL(cache_read, 0) + IFNULL(cache_write, 0) END";
/// Dollars the service said. An estimate is kept beside them and never shown as what was paid.
const USD: &str = "CASE WHEN usd_reported THEN usd END";
const SECONDS: &str = "ROUND((julianday(ended_at) - julianday(started_at)) * 86400.0, 3)";
/// Milliseconds since 1970 as `2026-12-26T10:20:00.000Z`.
const UTC: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', ?, 'unixepoch')";

thread_local! {
    /// Who asked for the change this thread is making.
    static ASKING: RefCell<Option<(Option<String>, String)>> = const { RefCell::new(None) };
}

/// Who asked for what this thread is doing: the device's id and name.
pub(crate) fn asking() -> Option<(Option<String>, String)> {
    ASKING.with_borrow(Clone::clone)
}

/// Runs `work`, noting that what it asks AI is asked from `caller`'s device.
pub(crate) fn asking_from<T>(caller: &Caller, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<(Option<String>, String)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ASKING.set(self.0.take());
        }
    }
    let _restore = Restore(ASKING.replace(Some((caller.device_id.clone(), caller.device.clone()))));
    work()
}

/// What is known of a request when it is made.
pub(crate) struct Asked<'a> {
    pub(crate) module: Option<&'a str>,
    pub(crate) request: &'a AiRequest,
    pub(crate) connection_id: &'a str,
    pub(crate) connection: &'a str,
    pub(crate) target: &'a AiTarget,
    /// The engine's local date and time.
    pub(crate) local: &'a str,
}

/// How a request ended.
pub(crate) struct Ended<'a> {
    /// `done`, `stopped` or a kind of failure.
    pub(crate) outcome: &'static str,
    pub(crate) started: Option<SystemTime>,
    pub(crate) report: &'a AiReport,
}

/// A word of a code, id or model name: no spaces, so no prose.
fn code<'a>(text: &'a str, also: &str, limit: usize) -> Option<&'a str> {
    let fits = !text.is_empty()
        && text.len() <= limit
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c) || also.contains(c));
    fits.then_some(text)
}

/// An item's or a job's id. Without `@`, so never an address.
fn id(text: &str) -> Option<&str> {
    code(text, ".:", 200)
}

fn model(text: &str) -> Option<&str> {
    code(text, ".:/+@[]", 120)
}

/// `value` with only its numbers and short codes.
fn numbers(value: &Value) -> Option<Value> {
    match value {
        Value::Bool(_) | Value::Number(_) => Some(value.clone()),
        Value::String(s) => code(s, "", 32).map(Into::into),
        Value::Array(all) => Some(all.iter().filter_map(numbers).collect()),
        Value::Object(all) => Some(Value::Object(
            all.iter()
                .filter_map(|(name, v)| Some((code(name, ".", 64)?.to_owned(), numbers(v)?)))
                .collect::<Map<_, _>>(),
        )),
        Value::Null => None,
    }
}

fn facts(all: &BTreeMap<&'static str, f64>) -> String {
    let kept: Map<_, _> = all
        .iter()
        .filter_map(|(name, value)| Some((code(name, ".", 64)?.to_owned(), Value::from(*value))))
        .collect();
    Value::Object(kept).to_string()
}

/// Seconds since 1970, to the millisecond.
fn seconds(at: SystemTime) -> f64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn service(target: &AiTarget) -> (&'static str, Option<&str>) {
    match target {
        AiTarget::Endpoint { model, .. } => ("endpoint", Some(model)),
        AiTarget::Tool { tool, model, .. } => (
            match tool {
                AiTool::Claude => "claude",
                AiTool::Codex => "codex",
                AiTool::CommandCode => "command_code",
            },
            model.as_deref(),
        ),
    }
}

fn unrecorded(cause: impl std::fmt::Display) -> AppError {
    AppError::io(
        "Talaria could not record this, so nothing was sent to AI.",
        cause,
    )
}

fn unreadable(cause: impl std::fmt::Display) -> AppError {
    AppError::io("The record of AI requests could not be read.", cause)
}

/// Which requests the totals are of.
pub(crate) enum Period<'a> {
    /// The month that `2026-12` names, by the engine's clock.
    Month(&'a str),
    All,
}

/// A module's or purpose's name, for a reader.
pub(crate) type Names<'a> = dyn Fn(Option<&str>, &str) -> (usize, String, String) + 'a;

pub(crate) struct Record {
    db: Mutex<Option<Connection>>,
    /// Set when something was recovered, or could not be.
    pub(crate) notice: Option<String>,
}

impl Record {
    /// Opens the database. What was open when Talaria last stopped was interrupted.
    pub(crate) fn open(dir: &Path) -> Self {
        let kind = db::Kind {
            file: "ai",
            version: 1,
            schema: SCHEMA,
            probe: PROBE,
            name: "The record of AI requests",
            without: "AI cannot be used",
        };
        let (db, notice) = db::open_or_replace(dir, &kind);
        if let Some(db) = &db {
            // Left open if this fails, and then read as running.
            let _ = db.execute(
                "UPDATE request SET outcome = 'interrupted' WHERE outcome IS NULL",
                [],
            );
        }
        Self {
            db: Mutex::new(db),
            notice,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Connection>> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with<T>(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
        let db = self.lock();
        let db = db.as_ref().ok_or("there is no database")?;
        work(db).map_err(|e| e.to_string())
    }

    /// Writes what has happened either way, so a failure is only reported.
    fn keep(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<usize>) {
        if let Err(e) = self.with(work) {
            eprintln!("The AI request could not be recorded in full: {e}");
        }
    }

    /// Stores a request as asked and returns its number.
    pub(crate) fn asked(&self, asked: &Asked) -> Result<i64, AppError> {
        let request = asked.request;
        let item: Option<&ItemRef> = request
            .item
            .as_ref()
            .filter(|i| id(&i.module).is_some() && id(&i.id).is_some());
        let (service, wanted) = service(asked.target);
        let device = ASKING.with_borrow(Clone::clone);
        let (device_id, device) = device.map_or((None, None), |(id, name)| (id, Some(name)));
        self.with(|db| {
            db.execute(
                &format!(
                    "INSERT INTO request (module, purpose, job, attempt, trigger_by, item_module,
                         item_id, device_id, device, connection_id, connection, service,
                         model_asked, access, prompt_version, asked_local, facts, asked_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                         ?16, ?17, {})",
                    UTC.replace('?', "?18")
                ),
                params![
                    asked.module,
                    request.purpose,
                    request.job.as_deref().and_then(id),
                    request.attempt,
                    match request.trigger {
                        AiTrigger::User => "user",
                        AiTrigger::Module => "module",
                    },
                    item.map(|i| &i.module),
                    item.map(|i| &i.id),
                    device_id,
                    device,
                    asked.connection_id,
                    asked.connection,
                    service,
                    wanted.and_then(model),
                    match request.access {
                        AiAccess::Answer => "answer",
                        AiAccess::Full => "full",
                    },
                    request.prompt_version,
                    asked.local,
                    facts(&request.facts),
                    seconds(SystemTime::now()),
                ],
            )?;
            Ok(db.last_insert_rowid())
        })
        .map_err(unrecorded)
    }

    /// Completes a request.
    pub(crate) fn ended(&self, number: i64, ended: &Ended) {
        let report = ended.report;
        let usage = report.usage.clone().unwrap_or_default();
        // SQLite's integers; no count of tokens comes near the top.
        let count = |n: Option<u64>| n.map(|n| i64::try_from(n).unwrap_or(i64::MAX));
        let raw = usage.raw.as_ref().and_then(numbers).map(|v| v.to_string());
        self.keep(|db| {
            db.execute(
                &format!(
                    "UPDATE request SET outcome = ?2, code = ?3, tool_version = ?4, model = ?5,
                         fresh_input = ?6, cache_read = ?7, cache_write = ?8, output = ?9,
                         reasoning = ?10, usd = ?11, usd_reported = ?11 IS NOT NULL AND NOT ?16,
                         raw = ?12,
                         started_at = {}, first_output_at = {}, ended_at = {}
                     WHERE id = ?1",
                    UTC.replace('?', "?13"),
                    UTC.replace('?', "?14"),
                    UTC.replace('?', "?15"),
                ),
                params![
                    number,
                    ended.outcome,
                    report.code,
                    report.version.as_deref().and_then(model),
                    report.model.as_deref().and_then(model),
                    count(usage.fresh_input_tokens.or_else(|| {
                        let cached = usage.cache_read_tokens.unwrap_or(0)
                            + usage.cache_write_tokens.unwrap_or(0);
                        usage.input_tokens.map(|all| all.saturating_sub(cached))
                    })),
                    count(usage.cache_read_tokens),
                    count(usage.cache_write_tokens),
                    count(usage.output_tokens),
                    count(usage.reasoning_tokens),
                    usage.usd,
                    raw,
                    ended.started.map(seconds),
                    report.first_output.map(seconds),
                    seconds(SystemTime::now()),
                    usage.estimated,
                ],
            )
        });
    }

    /// Keeps what became of an answer, if the request was this module's.
    pub(crate) fn fate(&self, module: &str, number: i64, fate: AiFate) {
        let (fate, edited) = match fate {
            AiFate::Used => ("used", None),
            AiFate::Edited(share) => ("edited", Some(share.min(100))),
            AiFate::Dropped => ("dropped", None),
        };
        self.keep(|db| {
            db.execute(
                "UPDATE request SET fate = ?3, edited = ?4 WHERE id = ?1 AND module = ?2",
                params![number, module, fate, edited],
            )
        });
    }

    /// A module's data is gone: its requests stay, without what they were about.
    pub(crate) fn unlink(&self, module: &str) {
        self.keep(|db| {
            db.execute(
                "UPDATE request SET job = NULL, item_module = NULL, item_id = NULL
                 WHERE module = ?1 OR item_module = ?1",
                [module],
            )
        });
    }

    /// The totals, and one row per module and purpose. `names` gives a row its place and names.
    pub(crate) fn usage(&self, period: &Period, names: &Names) -> Result<AiUsageView, AppError> {
        let month = match period {
            Period::Month(month) => Some(*month),
            Period::All => None,
        };
        let groups = self
            .with(|db| {
                let mut statement = db.prepare(&format!(
                    "SELECT module, purpose, outcome, {TOKENS_IN}, output, {USD}, {SECONDS}
                     FROM request WHERE ?1 IS NULL OR substr(asked_local, 1, 7) = ?1"
                ))?;
                let mut rows = statement.query([month])?;
                let mut groups: BTreeMap<(Option<String>, String), Group> = BTreeMap::new();
                while let Some(row) = rows.next()? {
                    let one = One {
                        outcome: row.get(2)?,
                        tokens_in: row.get(3)?,
                        tokens_out: row.get(4)?,
                        usd: row.get(5)?,
                        seconds: row.get(6)?,
                    };
                    groups
                        .entry((row.get(0)?, row.get(1)?))
                        .or_default()
                        .add(&one);
                }
                Ok(groups)
            })
            .map_err(unreadable)?;
        let mut total = AiTotals::default();
        let mut rows: Vec<_> = groups
            .into_iter()
            .map(|((module, purpose), group)| {
                add(&mut total, &group.total);
                let (place, name, label) = names(module.as_deref(), &purpose);
                (
                    place,
                    AiUsageRow {
                        module,
                        name,
                        purpose,
                        label,
                        total: group.total,
                        median_seconds: median(group.seconds),
                    },
                )
            })
            .collect();
        rows.sort_by(|a, b| (a.0, &a.1.label).cmp(&(b.0, &b.1.label)));
        Ok(AiUsageView {
            total,
            rows: rows.into_iter().map(|(_, row)| row).collect(),
            models: Vec::new(),
            connections: Vec::new(),
            days: Vec::new(),
            unpriced: Vec::new(),
        })
    }

    /// A page of requests older than `before`, newest first.
    pub(crate) fn requests(
        &self,
        before: Option<u32>,
        names: &Names,
    ) -> Result<AiRequestPage, AppError> {
        let mut requests = self
            .with(|db| {
                db.prepare(&format!(
                    "SELECT id, asked_local, module, purpose, connection,
                         COALESCE(model, model_asked), COALESCE(outcome, 'running'), {TOKENS_IN},
                         output, {USD}, {SECONDS}, fate, edited
                     FROM request WHERE ?1 IS NULL OR id < ?1 ORDER BY id DESC LIMIT {}",
                    PAGE + 1
                ))?
                .query_map([before], |row| {
                    let module: Option<String> = row.get(2)?;
                    let (_, name, label) = names(module.as_deref(), &row.get::<_, String>(3)?);
                    Ok(AiRequestRow {
                        id: row.get(0)?,
                        at: row.get(1)?,
                        name,
                        label,
                        connection: row.get(4)?,
                        model: row.get(5)?,
                        outcome: row.get(6)?,
                        tokens_in: row.get(7)?,
                        tokens_out: row.get(8)?,
                        usd: row.get(9)?,
                        worked_out: false,
                        seconds: row.get(10)?,
                        fate: row.get(11)?,
                        edited: row.get(12)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(unreadable)?;
        let more = requests.len() > PAGE;
        requests.truncate(PAGE);
        let next = requests.last().filter(|_| more).map(|r| r.id);
        Ok(AiRequestPage { requests, next })
    }
}

/// One request, for the totals.
struct One {
    outcome: Option<String>,
    tokens_in: Option<f64>,
    tokens_out: Option<f64>,
    usd: Option<f64>,
    seconds: Option<f64>,
}

#[derive(Default)]
struct Group {
    total: AiTotals,
    /// Of those that answered.
    seconds: Vec<f64>,
}

impl Group {
    fn add(&mut self, one: &One) {
        let outcome = one.outcome.as_deref();
        let ended = outcome.is_some();
        add(
            &mut self.total,
            &AiTotals {
                requests: 1,
                failed: u32::from(!matches!(outcome, None | Some("done" | "stopped"))),
                tokens_in: one.tokens_in,
                tokens_out: one.tokens_out,
                usd: one.usd,
                no_cost: u32::from(ended && one.usd.is_none()),
                ..AiTotals::default()
            },
        );
        if outcome == Some("done") {
            self.seconds.extend(one.seconds);
        }
    }
}

fn add(total: &mut AiTotals, more: &AiTotals) {
    let sum = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
    };
    total.requests += more.requests;
    total.failed += more.failed;
    total.tokens_in = sum(total.tokens_in, more.tokens_in);
    total.tokens_out = sum(total.tokens_out, more.tokens_out);
    total.usd = sum(total.usd, more.usd);
    total.no_cost += more.no_cost;
}

fn median(mut all: Vec<f64>) -> Option<f64> {
    all.sort_by(f64::total_cmp);
    let middle = all.len() / 2;
    let upper = *all.get(middle)?;
    Some(if all.len().is_multiple_of(2) {
        f64::midpoint(all[middle - 1], upper)
    } else {
        upper
    })
}
