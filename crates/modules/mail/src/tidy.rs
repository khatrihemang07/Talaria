//! What the user does with conversations and things, many at once, each as one change with one
//! Undo.

use std::collections::HashSet;
use std::sync::Arc;

use rusqlite::Connection;
use talaria_core::{AppError, Change, ErrorCode};

use crate::codes::has;
use crate::items::{MailMoveInput, MailSayInput};
use crate::record::{self, Record};
use crate::run::Run;
use crate::service::Letter;
use crate::undo::{self, Step};
use crate::{actions, ai, folders, marks, place, shelf, store, talk, views};

const MOST: usize = 200;
const WORDS: usize = 2_000;
const NO_REMINDERS: &str = "Reminders are not there yet. Your words are kept as a note.";

/// What can be done to conversations.
#[derive(Debug, Clone)]
pub(crate) enum Deed {
    Done,
    Drop(String),
    Reopen,
    Archive,
    ToInbox,
    Trash,
    Restore,
    Star(bool),
    Unread(bool),
}

/// One conversation the user chose.
pub(crate) struct Chosen {
    pub thread: String,
    /// The mails held of it, oldest first.
    pub letters: Vec<Letter>,
}

/// What an action was asked about.
pub(crate) struct Choice {
    pub address: String,
    pub chosen: Vec<Chosen>,
    /// How many rows were asked for.
    pub rows: usize,
    /// The first of them, which Activity opens.
    pub first: String,
    /// Sender and subject, for Activity and the answers.
    pub about: String,
}

pub(crate) fn address(run: &Run) -> Result<String, AppError> {
    run.known_address()
        .map(|a| a.to_lowercase())
        .ok_or_else(|| AppError::new(ErrorCode::Prerequisite, "Connect a Google account first."))
}

fn missing() -> AppError {
    AppError::not_found("That conversation is not here any more.")
}

/// The conversations behind ids of conversations and things. One that is not there refuses all.
pub(crate) fn choose(run: &Run, ids: &[String]) -> Result<Choice, AppError> {
    let address = address(run)?;
    if ids.is_empty() {
        return Err(AppError::validation("Choose a conversation first."));
    }
    if ids.len() > MOST {
        return Err(AppError::validation(format!(
            "Choose at most {MOST} at a time."
        )));
    }
    let mut seen = HashSet::new();
    let mut chosen = Vec::new();
    let mut about = String::new();
    for id in ids {
        let threads = if id.starts_with("thing-") {
            // What is in the trash is restored by the same id, when nothing else is left of it.
            let shown = shelf::of_thing(run, id)?;
            if shown.is_empty() {
                run.db(|db| record::of_thing(db, &address, id))?
            } else {
                shown
            }
        } else {
            vec![run.resolve(id)?]
        };
        if threads.is_empty() {
            return Err(missing());
        }
        for thread in threads {
            let (letters, held) = run.db(|db| {
                Ok((
                    store::thread(db, &thread)?,
                    record::one(db, &address, &thread)?,
                ))
            })?;
            if letters.is_empty() && held.is_none() {
                return Err(missing());
            }
            if about.is_empty() {
                about = match held {
                    Some(held) if letters.is_empty() => held.who,
                    _ => views::about(&letters, &address),
                };
            }
            if seen.insert(thread.clone()) {
                chosen.push(Chosen { thread, letters });
            }
        }
    }
    if ids.len() > 1 {
        about = format!("{about} and {} more", ids.len() - 1);
    }
    Ok(Choice {
        address,
        chosen,
        rows: ids.len(),
        first: ids[0].clone(),
        about,
    })
}

/// Sets a label, keeping how it was for Undo.
fn label(
    db: &Connection,
    about: &str,
    letter: &Letter,
    label: &str,
    on: bool,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    if letter.id.starts_with("local-") || letter.has(label) == on {
        return Ok(());
    }
    marks::set(db, &letter.id, &letter.thread, label, on, about)?;
    steps.push(Step::Label {
        mail: letter.id.clone(),
        thread: letter.thread.clone(),
        label: label.into(),
        on: !on,
    });
    Ok(())
}

fn inbox(
    db: &Connection,
    about: &str,
    chosen: &Chosen,
    on: bool,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    for letter in &chosen.letters {
        // The user's own stay out of the inbox unless they are all there is.
        if on && letter.has("SENT") && chosen.letters.iter().any(|l| !l.has("SENT")) {
            continue;
        }
        label(db, about, letter, marks::INBOX, on, steps)?;
    }
    Ok(())
}

pub(crate) fn marks_of(r: &Record) -> Step {
    Step::Marks {
        thread: r.thread.clone(),
        done: r.done,
        dropped: r.dropped,
        trashed: r.trashed,
        reason: r.reason.clone(),
        offer: r.offer.clone(),
    }
}

fn mark(
    db: &Connection,
    address: &str,
    thread: &str,
    steps: &mut Vec<Step>,
    set: impl FnOnce(&mut Record),
) -> rusqlite::Result<()> {
    let mut r = place::blank(db, address, thread)?;
    let before = marks_of(&r);
    let was = (
        r.done,
        r.dropped,
        r.trashed,
        r.reason.clone(),
        r.offer.clone(),
    );
    set(&mut r);
    if was
        != (
            r.done,
            r.dropped,
            r.trashed,
            r.reason.clone(),
            r.offer.clone(),
        )
    {
        record::put(db, address, &r)?;
        steps.push(before);
    }
    Ok(())
}

fn one(
    db: &Connection,
    choice: &Choice,
    chosen: &Chosen,
    deed: &Deed,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    let (about, address) = (&choice.about, &choice.address);
    let thread = &chosen.thread;
    let letters = &chosen.letters;
    match deed {
        Deed::Done => {
            mark(db, address, thread, steps, |r| {
                (r.done, r.dropped) = (true, false);
            })?;
            inbox(db, about, chosen, false, steps)?;
        }
        Deed::Drop(reason) => {
            mark(db, address, thread, steps, |r| {
                (r.done, r.dropped) = (false, true);
                r.reason.clone_from(reason);
            })?;
            inbox(db, about, chosen, false, steps)?;
        }
        Deed::Reopen => {
            seen(db, address, thread, false, steps)?;
            mark(db, address, thread, steps, |r| {
                (r.done, r.dropped) = (false, false);
                r.reason = String::new();
            })?;
            inbox(db, about, chosen, true, steps)?;
        }
        Deed::Archive => {
            seen(db, address, thread, true, steps)?;
            inbox(db, about, chosen, false, steps)?;
        }
        Deed::ToInbox => {
            seen(db, address, thread, false, steps)?;
            inbox(db, about, chosen, true, steps)?;
        }
        Deed::Star(true) => {
            // Gmail stars one mail; the newest stands for the conversation.
            if !letters.iter().any(|l| l.has(marks::STARRED))
                && let Some(newest) = letters.iter().rev().find(|l| !l.id.starts_with("local-"))
            {
                label(db, about, newest, marks::STARRED, true, steps)?;
            }
        }
        Deed::Star(false) => {
            for letter in letters {
                label(db, about, letter, marks::STARRED, false, steps)?;
            }
        }
        Deed::Unread(true) => {
            if !letters.iter().any(|l| l.has(marks::UNREAD))
                && let Some(newest) = place::theirs(letters, address)
            {
                label(db, about, newest, marks::UNREAD, true, steps)?;
            }
        }
        Deed::Unread(false) => {
            for letter in letters {
                label(db, about, letter, marks::UNREAD, false, steps)?;
            }
        }
        Deed::Trash => {
            if !thread.starts_with("local-") && !letters.is_empty() {
                mark(db, address, thread, steps, |r| r.trashed = true)?;
                marks::trash(db, thread, about)?;
                steps.push(Step::Untrash {
                    thread: thread.clone(),
                });
            }
        }
        Deed::Restore => {
            let trashed = record::one(db, address, thread)?.is_some_and(|r| r.trashed);
            if trashed || letters.iter().any(|l| l.has(marks::TRASH)) {
                steps.push(Step::Trash {
                    thread: thread.clone(),
                });
                mark(db, address, thread, steps, |r| r.trashed = false)?;
                marks::untrash(db, thread, about)?;
            }
        }
    }
    Ok(())
}

/// Keeps, or forgets, that what a conversation asked was put away with it: seen, not done.
fn seen(
    db: &Connection,
    address: &str,
    thread: &str,
    away: bool,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    let key = format!("seen:{thread}");
    let before = record::flag(db, address, &key)?;
    let need = record::one(db, address, thread)?.and_then(|r| r.need);
    let now = need.filter(|_| away).map(|n| record::text(&n));
    if now != before {
        record::set_flag(db, address, &key, now.as_deref())?;
        steps.push(Step::Flag { key, before });
    }
    Ok(())
}

/// The same for one conversation filed by itself.
pub(crate) fn put_away(run: &Run, id: &str, away: bool) -> Result<(), AppError> {
    let (address, thread) = (address(run)?, run.resolve(id)?);
    run.db(|db| seen(db, &address, &thread, away, &mut Vec::new()))
}

/// Refuses a conversation that was trashed meanwhile.
pub(crate) fn still_there(run: &Run, id: &str) -> Result<(), AppError> {
    there(run, &choose(run, &[id.to_string()])?)
}

/// Whether a conversation is out of sight in the trash.
fn gone(db: &Connection, address: &str, chosen: &Chosen) -> rusqlite::Result<bool> {
    Ok(if chosen.letters.is_empty() {
        record::one(db, address, &chosen.thread)?.is_some_and(|r| r.trashed)
    } else {
        chosen.letters.iter().all(|l| l.has(marks::TRASH))
    })
}

/// Refuses all when one of them was trashed meanwhile.
fn there(run: &Run, choice: &Choice) -> Result<(), AppError> {
    for chosen in &choice.chosen {
        if run.db(|db| gone(db, &choice.address, chosen))? {
            return Err(missing());
        }
    }
    Ok(())
}

/// Activity's title and the answer's words.
fn words(deed: &Deed) -> (&'static str, &'static str) {
    match deed {
        Deed::Done => ("Done", "Done"),
        Deed::Drop(_) => ("Not doing it", "Not doing it"),
        Deed::Reopen => ("Reopened", "Opened again"),
        Deed::Archive => ("Archived", "Archived"),
        Deed::ToInbox => ("Moved to inbox", "Moved to the inbox"),
        Deed::Trash => ("Trashed", "Moved to the trash"),
        Deed::Restore => ("Restored", "Restored"),
        Deed::Star(true) => ("Starred", "Starred"),
        Deed::Star(false) => ("Unstarred", "Unstarred"),
        Deed::Unread(true) => ("Marked unread", "Marked unread"),
        Deed::Unread(false) => ("Marked read", "Marked read"),
    }
}

/// Finishes a change: keeps its Undo and says what was done.
pub(crate) fn finished(
    db: &Connection,
    choice: &Choice,
    message: &str,
    title: &str,
    steps: Vec<Step>,
    random: &str,
) -> rusqlite::Result<Change> {
    let token = undo::keep(db, &choice.about, Some(&choice.first), steps, random)?;
    Ok(Change {
        undo: token,
        ..actions::about(message, title, choice.about.clone(), &choice.first)
    })
}

pub(crate) fn deed(run: &Run, ids: &[String], deed: &Deed) -> Result<Change, AppError> {
    let choice = choose(run, ids)?;
    if !matches!(deed, Deed::Trash | Deed::Restore) {
        there(run, &choice)?;
    }
    let random = actions::random()?;
    let (title, said) = words(deed);
    let message = if choice.rows == 1 {
        format!("{said}.")
    } else {
        format!("{said}: {} of them.", choice.rows)
    };
    let changed = run.db(|db| {
        let all = db.unchecked_transaction()?;
        let mut steps = Vec::new();
        for chosen in &choice.chosen {
            one(&all, &choice, chosen, deed, &mut steps)?;
        }
        let nothing = steps.is_empty() && matches!(deed, Deed::Archive);
        let message = if nothing { actions::NOTHING } else { &message };
        let changed = finished(&all, &choice, message, title, steps, &random)?;
        all.commit()?;
        Ok(changed)
    })?;
    if matches!(
        deed,
        Deed::Done | Deed::Drop(_) | Deed::Archive | Deed::Trash
    ) {
        for chosen in &choice.chosen {
            ai::dropped(run, &chosen.thread)?;
        }
    }
    Ok(changed)
}

/// Puts a record in a section by the user's hand, keeping where it was for Undo.
pub(crate) fn put(
    db: &Connection,
    address: &str,
    thread: &str,
    section: &str,
    how: &str,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<Record> {
    let mut r = place::blank(db, address, thread)?;
    steps.push(Step::Place {
        thread: thread.into(),
        section: r.section.clone(),
        how: r.how.clone(),
    });
    r.section = Some(section.into());
    r.how = how.into();
    record::put(db, address, &r)?;
    Ok(r)
}

/// Moves to a section. Unless it is only these, mail of the same sort goes there too, now and
/// later.
pub(crate) fn move_to(run: &Run, input: MailMoveInput) -> Result<Change, AppError> {
    let choice = choose(run, &input.ids)?;
    there(run, &choice)?;
    let random = actions::random()?;
    let found = run.db(|db| {
        let folders = folders::all(db, &choice.address)?;
        Ok(folders::place(&folders, &input.section)
            .filter(|id| *id == input.section)
            .and_then(|id| folders.iter().find(|f| f.id == id))
            .map(|f| f.name.clone()))
    })?;
    let Some(name) = found else {
        return Err(AppError::validation("There is no such section."));
    };
    run.db(|db| {
        let all = db.unchecked_transaction()?;
        let mut steps = Vec::new();
        let mut sorts = HashSet::new();
        // A thing is one row, so all of it moves.
        let records = record::all(&all, &choice.address)?;
        let things: HashSet<&String> = records
            .iter()
            .filter(|r| choice.chosen.iter().any(|c| c.thread == r.thread))
            .filter_map(|r| r.thing.as_ref())
            .collect();
        let with = records
            .iter()
            .filter(|r| r.thing.as_ref().is_some_and(|t| things.contains(t)))
            .filter(|r| choice.chosen.iter().all(|c| c.thread != r.thread));
        for r in with {
            put(
                &all,
                &choice.address,
                &r.thread,
                &input.section,
                "user",
                &mut steps,
            )?;
        }
        for chosen in &choice.chosen {
            let r = put(
                &all,
                &choice.address,
                &chosen.thread,
                &input.section,
                "user",
                &mut steps,
            )?;
            if !input.only && !r.sender.is_empty() {
                sorts.insert((r.sender, r.sort));
            }
        }
        for (sender, shape) in &sorts {
            steps.push(Step::Correction {
                sender: sender.clone(),
                shape: shape.clone(),
                section: record::correction(&all, &choice.address, sender, shape)?,
            });
            record::set_correction(&all, &choice.address, sender, shape, Some(&input.section))?;
        }
        let along = take_along(&all, &choice, &sorts, &input.section, &mut steps)?;
        let more = match along {
            0 => String::new(),
            n => format!(" {n} more like it too."),
        };
        let message = format!("Moved to {name}.{more}");
        let changed = finished(&all, &choice, &message, "Moved", steps, &random)?;
        all.commit()?;
        Ok(changed)
    })
}

/// The held conversations of the sorts just corrected, but for those the user placed.
fn take_along(
    db: &Connection,
    choice: &Choice,
    sorts: &HashSet<(String, String)>,
    section: &str,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<usize> {
    if sorts.is_empty() {
        return Ok(0);
    }
    let mut held = std::collections::BTreeMap::<String, Vec<Letter>>::new();
    for letter in store::heads(db)? {
        held.entry(letter.thread.clone()).or_default().push(letter);
    }
    let mut along = 0;
    for (thread, letters) in held {
        let chosen = choice.chosen.iter().any(|c| c.thread == thread);
        let same = place::sort_of(&letters, &choice.address).is_some_and(|s| sorts.contains(&s));
        if chosen || !same || letters.iter().all(|l| l.has(marks::TRASH)) {
            continue;
        }
        let r = place::blank(db, &choice.address, &thread)?;
        if r.how != "user" && r.section.as_deref() != Some(section) {
            put(db, &choice.address, &thread, section, "rule", steps)?;
            along += 1;
        }
    }
    Ok(along)
}

/// Words that make a refusal something else: a question, another time, or its opposite.
const OTHERWISE: [&str; 13] = [
    "remind", "tell", "what", "when", "how", "show", "yet", "today", "tomorrow", "later", "mat",
    "nahi", "nahin",
];

/// Words that open a question, also where no mark closes it.
const OPENS: [&str; 17] = [
    "what", "when", "who", "where", "why", "how", "which", "is", "are", "do", "does", "did", "can",
    "could", "should", "will", "would",
];

/// Whether words ask something: they can be answered, and decide nothing.
pub(crate) fn asks(words: &str) -> bool {
    let lower = words.to_lowercase().replace('’', "'");
    // `Did it.` says what was done.
    if DONE.contains(&lower.trim().trim_end_matches(['.', '!', ' '])) {
        return false;
    }
    let first = lower.split_whitespace().next().unwrap_or_default();
    let first = first.split('\'').next().unwrap_or_default();
    lower.contains('?') || OPENS.contains(&first.trim_matches(|c: char| !c.is_alphabetic()))
}

/// What the user's words ask for, without AI.
enum Meant {
    Done,
    Drop,
    Note,
}

const DONE: [&str; 13] = [
    "done",
    "done it",
    "i did it",
    "did it",
    "finished",
    "finished it",
    "completed",
    "paid",
    "paid it",
    "sorted",
    "handled",
    "taken care of",
    "already done",
];
const DROP: [&str; 9] = [
    "not doing it",
    "not doing this",
    "not interested",
    "skip",
    "ignore",
    "drop it",
    "no thanks",
    "not applying",
    "won't do",
];
/// Said of a company these refuse it, also where there is no AI to say so.
const REFUSING: [&str; 8] = [
    "bad company",
    "terrible",
    "awful",
    "shady",
    "toxic",
    "not good enough",
    "not for me",
    "never again",
];

const AGAINST: [&str; 12] = [
    "not good",
    "not for me",
    "toxic",
    "scam",
    "fraud",
    "fake",
    "spam",
    "terrible",
    "awful",
    "bad company",
    "never again",
    "shady",
];

fn meant(words: &str) -> Meant {
    let lower = words.to_lowercase().replace('’', "'");
    // A question asks for nothing to be done.
    if asks(&lower) {
        return Meant::Note;
    }
    let bare = lower.trim_end_matches(['.', '!', ' ']);
    if DONE.contains(&bare) {
        return Meant::Done;
    }
    // `skip mat karna`, `not doing it today, remind me`: more is said than a refusal.
    let more = lower.contains('?')
        || ["नहीं", "मत "].iter().any(|w| lower.contains(w))
        || OTHERWISE.iter().any(|w| has(&lower, w));
    let drops = !more
        && DROP.iter().any(|phrase| {
            bare.strip_prefix(phrase)
                .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        });
    if drops { Meant::Drop } else { Meant::Note }
}

/// A company the user spoke against is offered to be ignored.
fn offer(
    db: &Connection,
    address: &str,
    thread: &str,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    let r = place::blank(db, address, thread)?;
    let company = r
        .application
        .as_ref()
        .map(|a| a.company.clone())
        .filter(|c| !c.is_empty())
        .unwrap_or(r.who);
    if company.is_empty() {
        return Ok(());
    }
    // Whichever conversation of the thing is open shows the offer.
    let mut threads = match &r.thing {
        Some(thing) => record::of_thing(db, address, thing)?,
        None => Vec::new(),
    };
    if threads.is_empty() {
        threads.push(thread.into());
    }
    for thread in threads {
        mark(db, address, &thread, steps, |r| {
            r.offer = Some(company.clone());
        })?;
    }
    Ok(())
}

/// Does a deed to everything chosen, as the user's words asked for it.
pub(crate) fn apply(
    db: &Connection,
    choice: &Choice,
    deed: &Deed,
    words: &str,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    for chosen in &choice.chosen {
        one(db, choice, chosen, deed, steps)?;
    }
    let lower = words.to_lowercase();
    let against = AGAINST.iter().any(|w| lower.contains(w));
    if let Some(last) = choice.chosen.last()
        && matches!(deed, Deed::Drop(_))
        && against
    {
        offer(db, &choice.address, &last.thread, steps)?;
    }
    Ok(())
}

pub(crate) fn say(run: &Arc<Run>, input: MailSayInput) -> Result<Change, AppError> {
    let words = input.text.trim().to_string();
    if words.is_empty() {
        return Err(AppError::validation("Write something first."));
    }
    if words.chars().count() > WORDS {
        return Err(AppError::validation("That is too long."));
    }
    let ids = [input.id];
    let choice = choose(run, &ids)?;
    // Said of the newest of them.
    let Some(last) = choice.chosen.last().map(|c| c.thread.clone()) else {
        return Err(missing());
    };
    if run.memory(|m| m.asking.get(&last).is_some_and(|a| a.busy))? {
        return Err(AppError::validation("Still answering."));
    }
    there(run, &choice)?;
    let random = actions::random()?;
    let now = run.now();
    let lower = words.to_lowercase();
    let reminder = has(&lower, "remind me")
        && !["remind me what", "remind me of", "remind me who"]
            .iter()
            .any(|w| lower.contains(w));
    let mut meant = meant(&words);
    let refuses = REFUSING.iter().any(|w| has(&lower, w))
        && !asks(&lower)
        && !["not terrible", "not bad", "not toxic"]
            .iter()
            .any(|w| lower.contains(w));
    if matches!(meant, Meant::Note) && refuses && !reminder && run.ctx.ai().ready().is_err() {
        meant = Meant::Drop;
    }
    let (deed, title, message) = match meant {
        Meant::Done => (Some(Deed::Done), "Done", "Marked done."),
        Meant::Drop => (
            Some(Deed::Drop(words.clone())),
            "Not doing it",
            "Not doing it.",
        ),
        Meant::Note if reminder => (None, "Noted", NO_REMINDERS),
        Meant::Note => (None, "Noted", "Kept as a note."),
    };
    let mut changed = run.db(|db| {
        let all = db.unchecked_transaction()?;
        let mut steps = Vec::new();
        let n = record::say(&all, &choice.address, &last, "you", &words, now)?;
        steps.push(Step::Said { n });
        if let Some(deed) = &deed {
            apply(&all, &choice, deed, &words, &mut steps)?;
        }
        if reminder && deed.is_none() {
            let n = record::say(&all, &choice.address, &last, "talaria", NO_REMINDERS, now)?;
            steps.push(Step::Said { n });
        }
        // A thread nothing is recorded of yet still shows its note.
        let r = place::blank(&all, &choice.address, &last)?;
        record::put(&all, &choice.address, &r)?;
        let changed = finished(&all, &choice, message, title, steps, &random)?;
        all.commit()?;
        Ok(changed)
    })?;
    if deed.is_none()
        && !reminder
        && let Some(token) = &changed.undo
        && talk::ask(run, &ids, &choice, &words, token)?
    {
        changed.message = "Asking AI.".into();
    }
    Ok(changed)
}
