//! Placing a conversation: who says where it lives, and whose word counts.
//!
//! [`place`] is the one way codes, rules and AI give a reading. The first answer wins, in this
//! order: the user's move, a code, the user's correction for this sort of mail, a rule, AI.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use talaria_core::AppError;

use crate::dates::Date;
use crate::record::{Application, Need, Record};
use crate::run::Run;
use crate::service::Letter;
use crate::{actions, folders, marks, record, store};

/// Who read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    /// A one-time code or a password reset, recognised on the Mac.
    Codes,
    Rule,
    #[default]
    Ai,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Step {
    pub name: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub done: bool,
}

/// The order, application or bill a mail is about.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ThingKey {
    /// `order`, `application` or `bill`.
    pub kind: String,
    /// What tells it from others of its kind, such as an order number.
    pub key: String,
    pub title: String,
    pub steps: Vec<Step>,
}

/// Everything read from a conversation, already checked against its words.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Reading {
    /// A section or a folder without sections; none, or one there is not, is unsure.
    pub section: Option<String>,
    pub headline: String,
    pub detail: String,
    pub summary: String,
    pub facts: Vec<(String, String)>,
    pub who: String,
    pub need: Option<Need>,
    pub state: String,
    pub thing: Option<ThingKey>,
    pub application: Option<Application>,
    /// The day it happens, `2026-12-26`: a trip after it is over.
    pub day: Option<String>,
    /// The day, or day and hour, that matters: `2026-12-30T11:00`, `…T10:00/14:00`.
    pub moment: String,
    /// What the reader would likely ask and the mail answers.
    pub questions: Vec<String>,
    /// Of a payment: `out` or `in`; empty when it cannot be told.
    pub direction: String,
    /// A rule's, without the whole of the line: AI still has to say it.
    pub partial: bool,
    /// Kept as it is, and still to be read.
    pub unfinished: bool,
    /// Held because it could not be told: read by AI once a day old.
    pub doubt: bool,
    pub source: Source,
    /// Of the instructions it was read with.
    pub version: u32,
    /// The newest mail that was read; the newest held when absent.
    pub mail: Option<String>,
}

/// The shape of a subject: lower case, numbers as `#`, quoted names as `*`.
pub(crate) fn shape(subject: &str) -> String {
    let lower = subject.to_lowercase();
    let mut rest = lower.trim();
    while let Some(after) = ["re:", "fw:", "fwd:"]
        .iter()
        .find_map(|p| rest.strip_prefix(p))
    {
        rest = after.trim_start();
    }
    let chars: Vec<char> = rest.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let close = match c {
            '"' => Some('"'),
            '“' => Some('”'),
            '‘' => Some('’'),
            // An apostrophe inside a word opens nothing.
            '\'' if i == 0 || !chars[i - 1].is_alphanumeric() => Some('\''),
            _ => None,
        };
        let end = close.and_then(|close| {
            (i + 1..chars.len()).find(|&j| {
                chars[j] == close && !chars.get(j + 1).is_some_and(|n| n.is_alphanumeric())
            })
        });
        if let Some(end) = end {
            out.push('*');
            i = end + 1;
        } else if c.is_numeric() {
            out.push('#');
            i += 1;
            while i < chars.len()
                && (chars[i].is_numeric()
                    || (",.:/-".contains(chars[i])
                        && chars.get(i + 1).is_some_and(|n| n.is_numeric())))
            {
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The newest mail of a conversation that somebody else sent.
pub(crate) fn theirs<'a>(letters: &'a [Letter], me: &str) -> Option<&'a Letter> {
    letters.iter().rev().find(|l| !l.mine(me))
}

/// The sort of mail a conversation is: its sender's address and its subject's shape. None for one
/// of the user's own, which no correction applies to.
pub(crate) fn sort_of(letters: &[Letter], me: &str) -> Option<(String, String)> {
    let sender = theirs(letters, me)?.head.from.address.to_lowercase();
    let subject = letters.first().map(|l| l.head.subject.as_str());
    Some((sender, shape(subject.unwrap_or_default())))
}

/// The record of a conversation, or an empty one with what its mails say of it.
pub(crate) fn blank(db: &Connection, address: &str, thread: &str) -> rusqlite::Result<Record> {
    if let Some(found) = record::one(db, address, thread)? {
        return Ok(found);
    }
    let letters = store::thread(db, thread)?;
    let mut new = Record {
        thread: thread.into(),
        at: letters.last().map_or(0, |l| l.at.div_euclid(1000)),
        ..Record::default()
    };
    signed(&mut new, &letters, address);
    Ok(new)
}

fn signed(record: &mut Record, letters: &[Letter], me: &str) {
    if let Some((sender, sort)) = sort_of(letters, me) {
        record.domain = sender
            .rsplit_once('@')
            .map(|(_, d)| d.to_string())
            .unwrap_or_default();
        record.sender = sender;
        record.sort = sort;
    }
}

/// Where the state of a thing, or the day, takes a section.
fn onward(section: &str, state: &str, day: Option<&str>, today: &str) -> Option<&'static str> {
    let state = state.to_lowercase();
    match (section, state.as_str()) {
        ("banking/to-pay", "paid") => Some("banking/statements"),
        ("shopping/arriving", "delivered") => Some("shopping/delivered"),
        ("shopping/arriving" | "shopping/delivered", "returning" | "returned" | "refunded") => {
            Some("shopping/returns")
        }
        ("travel/coming", _) if day.is_some_and(|d| d.get(..10).unwrap_or(d) < today) => {
            Some("travel/past")
        }
        _ => None,
    }
}

/// Keeps what was read of a conversation. `false` when there is no such conversation any more.
pub(crate) fn place(run: &Run, thread: &str, reading: Reading) -> Result<bool, AppError> {
    let Some(address) = run.known_address().map(|a| a.to_lowercase()) else {
        return Ok(false);
    };
    let today = run.local(run.now()).chars().take(10).collect::<String>();
    let thread = run.resolve(thread)?;
    let new_thing = format!("thing-{}", actions::random()?);
    let local = |at: i64| run.local(at).chars().take(10).collect::<String>();
    run.db(|db| {
        let all = db.unchecked_transaction()?;
        let placed = keep(&all, &address, &thread, reading, &today, &new_thing, &local)?;
        all.commit()?;
        Ok(placed)
    })
}

#[allow(clippy::too_many_lines)] // One field after another.
fn keep(
    db: &Connection,
    address: &str,
    thread: &str,
    reading: Reading,
    today: &str,
    new_thing: &str,
    local: &dyn Fn(i64) -> String,
) -> rusqlite::Result<bool> {
    let letters = store::thread(db, thread)?;
    let read = reading
        .mail
        .as_ref()
        .and_then(|id| letters.iter().find(|l| &l.id == id))
        .or_else(|| letters.iter().rev().find(|l| !l.id.starts_with("local-")));
    let Some(read) = read else {
        return Ok(false);
    };
    let at = read.at.div_euclid(1000);
    folders::start(db, address)?;
    let old = blank(db, address, thread)?;
    // Of an older state than the one already read. When that mail is gone from Gmail, this is
    // the newest state there is.
    if at < old.at && letters.iter().any(|l| l.id == old.mail) {
        return Ok(true);
    }
    let folders = folders::all(db, address)?;
    let found = |id: &str| folders::place(&folders, id).map(String::from);
    let mut new = old.clone();
    signed(&mut new, &letters, address);
    let named = reading.section.as_deref().and_then(found);
    let corrected = record::correction(db, address, &new.sender, &new.sort)?
        .as_deref()
        .and_then(found);
    (new.section, new.how) = if old.how == "user" {
        (old.section.clone(), old.how.clone())
    } else if reading.source == Source::Codes {
        (named, "rule".into())
    } else if let Some(section) = corrected {
        (Some(section), "rule".into())
    } else if reading.source == Source::Rule {
        (named, "rule".into())
    } else if old.how == "rule"
        && old.mail == read.id
        // What was only held in doubt has no place of a rule's to keep.
        && record::flag(db, address, &format!("doubt:{thread}"))?.is_none()
    {
        (old.section.clone(), old.how.clone())
    } else {
        (named, "ai".into())
    };
    new.at = at;
    new.mail = if reading.unfinished {
        String::new()
    } else {
        read.id.clone()
    };
    new.version = reading.version;
    new.headline = reading.headline;
    new.detail = reading.detail;
    new.summary = reading.summary;
    new.facts = reading.facts;
    new.who = reading.who;
    new.state = reading.state;
    new.application = reading.application;
    new.day = reading.day;
    new.moment = reading.moment;
    new.direction = reading.direction;
    // What is where offers are asks for nothing, wherever it was read to be.
    let offer = new
        .section
        .as_deref()
        .is_some_and(|s| folders.iter().any(|f| f.id == s && f.form == "offer"));
    // A parcel is news when it arrives today or tomorrow, and an order that was placed is none.
    let shop = new
        .section
        .as_deref()
        .is_some_and(|s| s.starts_with("shopping/"));
    let soon = |day: &str| {
        let day = day.get(..10).and_then(Date::parse).map(Date::days);
        let came = Date::parse(&local(at)).map(Date::days);
        day.zip(came)
            .is_some_and(|(d, c)| (0..=1).contains(&(d - c)))
    };
    let early = |need: &Need| {
        shop && need.why == "news"
            && new.state != "out for delivery"
            && !need.by.as_deref().is_some_and(soon)
            && !soon(&new.moment)
    };
    let need = reading.need.filter(|n| !offer && !early(n));
    // Done or dropped comes back only when a newer mail asks for something else.
    let asks_anew = at > old.at && need.is_some() && need != old.need;
    if asks_anew {
        (new.done, new.dropped) = (false, false);
        new.reason = String::new();
    }
    if need.is_some() || offer || !(new.done || new.dropped) {
        new.need = need;
    }
    new.questions = if new.need.is_some() {
        reading.questions
    } else {
        Vec::new()
    };
    if let Some(thing) = reading.thing.filter(|t| !t.key.is_empty()) {
        new.thing = Some(keep_thing(
            db,
            address,
            &thing,
            &new,
            new_thing,
            &local(at),
        )?);
    }
    if new.how != "user"
        && let Some(section) = &new.section
        && let Some(next) = onward(section, &new.state, new.day.as_deref(), today).and_then(found)
    {
        new.section = Some(next);
    }
    record::put(db, address, &new)?;
    let doubt = reading.doubt.then_some(new.mail.as_str());
    record::set_flag(db, address, &format!("doubt:{thread}"), doubt)?;
    // It was read, so it is not one that could not be.
    record::set_flag(db, address, &format!("unreadable:{thread}"), None)?;
    // What is over asks for nothing that was asked before, whichever of the two was read first.
    if let Some(thing) = &new.thing {
        db.execute(
            "UPDATE record SET need = NULL, questions = '[]'
             WHERE address = ?1 AND thing = ?2 AND need IS NOT NULL AND EXISTS (
                 SELECT 1 FROM record AS over WHERE over.address = ?1 AND over.thing = ?2
                 AND over.thread != record.thread AND over.at >= record.at AND over.state IN
                 ('paid', 'delivered', 'refunded', 'rejected', 'closed', 'cancelled'))",
            params![address, thing],
        )?;
    }
    if let Some(thing) = &new.thing {
        gather(db, address, thing)?;
    }
    Ok(true)
}

/// Finds or makes the thing a record is about. What it says of the thing holds unless a newer
/// mail of it has been read.
fn keep_thing(
    db: &Connection,
    address: &str,
    thing: &ThingKey,
    record: &Record,
    new_id: &str,
    day: &str,
) -> rusqlite::Result<String> {
    // The day is known of the step this mail reached, and of no other.
    let reached = thing.steps.iter().rposition(|s| s.done);
    let mut fresh: Vec<(String, String, bool)> = thing
        .steps
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let at = if Some(n) == reached { day } else { &s.at };
            (s.name.clone(), at.to_string(), s.done)
        })
        .collect();
    let mut before: Vec<(String, String, bool)> = db
        .query_row(
            "SELECT steps FROM thing WHERE address = ?1 AND kind = ?2 AND key = ?3",
            [address, &thing.kind, &thing.key],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    // Each step keeps the first day it was reached, whatever order the mails are read in.
    let first = |a: &str, b: &str| match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (false, true) => a.to_string(),
        _ => a.min(b).to_string(),
    };
    for step in &mut fresh {
        if let Some(old) = before.iter().find(|o| o.0 == step.0) {
            step.1 = first(&step.1, &old.1);
        }
    }
    for old in &mut before {
        if let Some(step) = fresh.iter().find(|s| s.0 == old.0) {
            old.1.clone_from(&step.1);
        }
    }
    let steps = record::text(&fresh);
    // For one that stays as it is, being newer: only the days.
    db.execute(
        "UPDATE thing SET steps = ?4 WHERE address = ?1 AND kind = ?2 AND key = ?3",
        params![address, thing.kind, thing.key, record::text(&before)],
    )?;
    db.execute(
        "INSERT OR IGNORE INTO thing VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            address,
            new_id,
            thing.kind,
            thing.key,
            thing.title,
            record.who,
            steps,
            record.state
        ],
    )?;
    let id: String = db.query_row(
        "SELECT id FROM thing WHERE address = ?1 AND kind = ?2 AND key = ?3",
        [address, &thing.kind, &thing.key],
        |r| r.get(0),
    )?;
    db.execute(
        "UPDATE thing SET title = ?3, who = ?4, steps = ?5, state = ?6
         WHERE address = ?1 AND id = ?2 AND NOT EXISTS (
             SELECT 1 FROM record WHERE address = ?1 AND thing = ?2 AND at > ?7)",
        params![
            address,
            id,
            thing.title,
            record.who,
            steps,
            record.state,
            record.at
        ],
    )?;
    Ok(id)
}

/// A thing is in one place: where the user put it, or else where its newest mail is.
fn gather(db: &Connection, address: &str, thing: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE record SET section = (
             SELECT section FROM record WHERE address = ?1 AND thing = ?2
             ORDER BY how = 'user' DESC, at DESC LIMIT 1)
         WHERE address = ?1 AND thing = ?2 AND how != 'user'",
        [address, thing],
    )?;
    Ok(())
}

/// What a conversation that was just read from Gmail means for its record: gone from sight, back,
/// or a sort of mail the user has corrected.
pub(crate) fn arrived(db: &Connection, address: &str, thread: &str) -> rusqlite::Result<()> {
    let letters = store::thread(db, thread)?;
    let hidden = letters.iter().all(|l| l.has(marks::TRASH));
    if let Some(mut held) = record::one(db, address, thread)?
        && held.trashed != hidden
    {
        held.trashed = hidden;
        record::put(db, address, &held)?;
    }
    let (Some(newest), Some((sender, sort))) =
        (theirs(&letters, address), sort_of(&letters, address))
    else {
        return Ok(());
    };
    let Some(section) = record::correction(db, address, &sender, &sort)? else {
        return Ok(());
    };
    let folders = folders::all(db, address)?;
    let Some(section) = folders::place(&folders, &section) else {
        return Ok(());
    };
    let mut new = blank(db, address, thread)?;
    // What the user placed stays, and so does what was read of this very mail.
    if new.how == "user" || new.mail == newest.id {
        return Ok(());
    }
    signed(&mut new, &letters, address);
    new.section = Some(section.into());
    new.how = "rule".into();
    record::put(db, address, &new)
}

/// Nothing is left for the user to do with a conversation, as far as Gmail shows.
pub(crate) fn dealt_with(db: &Connection, address: &str, thread: &str) -> rusqlite::Result<()> {
    if let Some(mut held) = record::one(db, address, thread)?
        && held.need.is_some()
        && !held.dropped
        && !held.done
    {
        held.done = true;
        record::put(db, address, &held)?;
    }
    Ok(())
}

/// A bill that no longer asks, its day long past, lies with the statements.
fn passed_bills(
    db: &Connection,
    address: &str,
    today: &str,
    folders: &[folders::Folder],
) -> rusqlite::Result<()> {
    let (Some(statements), Some(today)) = (
        // Merged into what is owed, a bill has nowhere to go.
        folders::place(folders, "banking/statements").filter(|s| *s != "banking/to-pay"),
        Date::parse(today),
    ) else {
        return Ok(());
    };
    let mut statement = db.prepare(
        "SELECT thread, thing, need, headline, how FROM record
         WHERE address = ?1 AND section = 'banking/to-pay' AND done = 0 AND dropped = 0",
    )?;
    let owed = statement
        .query_map([address], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let past = |need: Option<&String>, headline: &str, how: &str| {
        let need = need.and_then(|n| serde_json::from_str::<Need>(n).ok());
        let Some(need) = need.filter(|n| n.why == "money" && how != "user") else {
            return false;
        };
        let chased = if format!("{headline} {}", need.say)
            .to_lowercase()
            .contains("overdue")
        {
            OVERDUE
        } else {
            OWED
        };
        need.by
            .as_deref()
            .and_then(Date::parse)
            .is_some_and(|by| today.days() - by.days() > chased)
    };
    let gone: Vec<_> = owed
        .iter()
        .map(|o| past(o.2.as_ref(), &o.3, &o.4))
        .collect();
    for (o, _) in owed.iter().zip(&gone).filter(|(_, gone)| **gone) {
        // A bill moves when all that is said of it is past.
        let waits = o.1.is_some()
            && owed
                .iter()
                .zip(&gone)
                .any(|(other, gone)| other.1 == o.1 && !*gone);
        if waits {
            continue;
        }
        db.execute(
            "UPDATE record SET section = ?3, state = 'due date passed'
             WHERE address = ?1 AND thread = ?2",
            [address, &o.0, statements],
        )?;
        if let Some(thing) = &o.1 {
            db.execute(
                "UPDATE thing SET state = 'due date passed' WHERE address = ?1 AND id = ?2",
                [address, thing],
            )?;
        }
    }
    Ok(())
}

/// Days past its day after which a bill is no longer chased, and one a newer mail calls overdue.
pub(crate) const OWED: i64 = 7;
pub(crate) const OVERDUE: i64 = 45;

/// Moves what the day has moved on: a trip that is over, a bill long past. `true` when something
/// moved.
pub(crate) fn settle(db: &Connection, address: &str, today: &str) -> rusqlite::Result<bool> {
    let before = db.total_changes();
    let folders = folders::all(db, address)?;
    passed_bills(db, address, today, &folders)?;
    if let Some(past) = folders::place(&folders, "travel/past") {
        db.execute(
            "UPDATE record SET section = ?2 WHERE address = ?1 AND section = 'travel/coming'
             AND section != ?2 AND how != 'user' AND day IS NOT NULL AND substr(day, 1, 10) < ?3",
            [address, past, today],
        )?;
    }
    Ok(db.total_changes() != before)
}

#[cfg(test)]
mod tests {
    use super::shape;

    #[test]
    fn a_shape_leaves_out_numbers_and_quoted_names() {
        assert_eq!(shape("Re: Order 4,518 has shipped"), "order # has shipped");
        assert_eq!(shape("\"Blue Lamp\" is due on 4/01"), "* is due on #");
        assert_eq!(shape("Sam's 'garden' plan"), "sam's * plan");
    }
}
