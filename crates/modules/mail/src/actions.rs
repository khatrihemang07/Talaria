//! What the user asks for. Everything is kept and shown at once; the mailbox is told later.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use talaria_core::api::read;
use talaria_core::{AppError, Change, ErrorCode, ItemRef};

use crate::fetch::{self, Job};
use crate::items::{MailDropInput, MailFlagInput, MailIdsInput, MailTakeInput};
#[cfg(feature = "steps")]
use crate::place;
use crate::run::{Run, wall};
use crate::service::{Body, Head, Letter, Part, SignIn};
use crate::store::{self, Entry, Kind, Payload, Phase};
use crate::tidy::Deed;
use crate::types::{
    MailConnectInput, MailFileInput, MailIdInput, MailPerson, MailReplyInput, MailSendInput,
    MailWriteReplyInput,
};
use crate::{ai, compose, files, parse, send, shelving, tidy, undo, views};

const TEXT_LIMIT: usize = 100_000;
pub(crate) const NOTHING: &str = "Nothing to archive.";

pub(crate) fn change(message: &str, title: &str, detail: String) -> Change {
    Change {
        message: message.into(),
        undo: None,
        title: title.into(),
        detail,
        item: None,
    }
}

/// The same, about a conversation.
pub(crate) fn about(message: &str, title: &str, detail: String, thread: &str) -> Change {
    Change {
        item: Some(ItemRef::new("mail", thread)),
        ..change(message, title, detail)
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        // Writing to a String cannot fail.
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(crate) fn random() -> Result<String, AppError> {
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| AppError::new(ErrorCode::Internal, "Mail could not make a random number."))?;
    Ok(hex(&bytes))
}

fn gone() -> AppError {
    AppError::not_found("That conversation is not here any more.")
}

fn thread(run: &Run, id: &str) -> Result<Vec<Letter>, AppError> {
    let letters = run.db(|db| store::thread(db, id))?;
    if letters.is_empty() {
        Err(gone())
    } else {
        Ok(letters)
    }
}

/// The account, when there is mail to act on.
fn account(run: &Run) -> Result<String, AppError> {
    run.known_address()
        .ok_or_else(|| AppError::new(ErrorCode::Prerequisite, "Connect a Google account first."))
}

/// The account, when it can send.
fn sender(run: &Run) -> Result<String, AppError> {
    let address = account(run)?;
    if run.connected() {
        Ok(address)
    } else {
        Err(AppError::new(
            ErrorCode::Prerequisite,
            "Connect Google again to send.",
        ))
    }
}

pub(crate) fn act(run: &Arc<Run>, name: &str, value: Value) -> Result<Change, AppError> {
    match name {
        "opened" => opened(run, &read::<MailIdInput>(value)?.id),
        "archive" => file_or(run, read(value)?, false),
        "to_inbox" => file_or(run, read(value)?, true),
        "done" => tidy::deed(run, &read::<MailIdsInput>(value)?.ids, &Deed::Done),
        "drop" => {
            let input: MailDropInput = read(value)?;
            let reason = input.reason.trim().chars().take(2_000).collect();
            tidy::deed(run, &input.ids, &Deed::Drop(reason))
        }
        "reopen" => tidy::deed(run, &read::<MailIdsInput>(value)?.ids, &Deed::Reopen),
        "trash" => tidy::deed(run, &read::<MailIdsInput>(value)?.ids, &Deed::Trash),
        "restore" => tidy::deed(run, &read::<MailIdsInput>(value)?.ids, &Deed::Restore),
        "star" => {
            let input: MailFlagInput = read(value)?;
            tidy::deed(run, &input.ids, &Deed::Star(input.on))
        }
        "unread" => {
            let input: MailFlagInput = read(value)?;
            tidy::deed(run, &input.ids, &Deed::Unread(input.on))
        }
        "say" => tidy::say(run, read(value)?),
        "move" => tidy::move_to(run, read(value)?),
        "ignore" => shelving::ignore(run, read(value)?, true),
        "unignore" => shelving::ignore(run, read(value)?, false),
        "folder_save" => shelving::save(run, read(value)?),
        "folder_merge" => shelving::merge(run, read(value)?),
        "folder_order" => shelving::order(run, read(value)?),
        "folder_hide" => shelving::hide(run, read(value)?),
        "folder_remove" => shelving::remove(run, read(value)?),
        "sorting_on" => shelving::sorting_on(run),
        "sorting_off" => shelving::sorting_off(run),
        "sorting_start" => shelving::sorting_start(run),
        "sorting_again" => shelving::read_again(run, None),
        "keep_from_ai" => shelving::keep_from_ai(run, read(value)?),
        "read_again" => shelving::read_again(run, Some(&read::<MailIdInput>(value)?.id)),
        #[cfg(feature = "steps")]
        "test_place" => test_place(run, read(value)?),
        "reply" => reply(run, read(value)?),
        "send" => send(run, read(value)?),
        "send_again" => send_again(run, &read::<MailIdInput>(value)?.id),
        "discard_unsent" => discard(run, &read::<MailIdInput>(value)?.id),
        "write_reply" => ai::write(run, read::<MailWriteReplyInput>(value)?),
        "stop_writing" => ai::stop(run, &read::<MailIdInput>(value)?.id),
        "file_get" => file(run, read(value)?, false),
        "file_save" => file(run, read(value)?, true),
        "check_now" => {
            account(run)?;
            run.memory(|m| m.check_now = true)?;
            Ok(change(
                "Checking for mail.",
                "Check for mail",
                String::new(),
            ))
        }
        "connect" => connect(run, &read::<MailConnectInput>(value)?.client),
        "connect_cancel" => {
            if let Some(cancel) = run.memory(|m| m.connecting.take())? {
                cancel.store(true, Ordering::SeqCst);
            }
            run.set_meta("connect_failed", None)?;
            Ok(change(
                "Stopped connecting.",
                "Stopped connecting",
                String::new(),
            ))
        }
        _ => Err(AppError::not_found(format!("Mail cannot {name}."))),
    }
}

/// One conversation as before, or many as one change.
fn file_or(run: &Run, input: MailTakeInput, to_inbox: bool) -> Result<Change, AppError> {
    let deed = if to_inbox {
        Deed::ToInbox
    } else {
        Deed::Archive
    };
    match (input.id, input.ids) {
        // One conversation is filed in one call to Gmail.
        (Some(id), None) => {
            tidy::still_there(run, &id)?;
            let changed = file_away(run, &id, to_inbox)?;
            tidy::put_away(run, &id, !to_inbox)?;
            Ok(changed)
        }
        // An empty section has nothing to archive, however often it is asked.
        (None, Some(ids)) if ids.is_empty() && !to_inbox => {
            Ok(change(NOTHING, "Nothing to archive", String::new()))
        }
        (None, Some(ids)) => tidy::deed(run, &ids, &deed),
        _ => Err(AppError::validation("Choose a conversation first.")),
    }
}

/// A reading given by a test, which codes, rules and AI give otherwise.
#[cfg(feature = "steps")]
#[derive(serde::Deserialize)]
struct TestPlace {
    id: String,
    reading: place::Reading,
}

#[cfg(feature = "steps")]
fn test_place(run: &Run, input: TestPlace) -> Result<Change, AppError> {
    if !place::place(run, &input.id, input.reading)? {
        return Err(gone());
    }
    Ok(change("Placed.", "Placed", String::new()))
}

/// Marks a conversation read and begins fetching its images.
fn opened(run: &Run, id: &str) -> Result<Change, AppError> {
    let id = &run.resolve(id)?;
    let letters = thread(run, id)?;
    let me = run.known_address().unwrap_or_default();
    let payload = Payload {
        about: views::about(&letters, &me),
        thread: id.into(),
        ..Payload::default()
    };
    let due = wall() + i64::try_from(run.setup.pace.read.as_millis()).unwrap_or(0);
    run.with(|db, memory| {
        for letter in &letters {
            let mut read = letter.clone();
            if read.has("UNREAD") {
                read.labels.retain(|l| l != "UNREAD");
                store::set_labels(db, &read)?;
                store::queue(db, Kind::Read, &letter.id, &payload, due)?;
            }
            // Those that failed are tried again.
            db.execute(
                "DELETE FROM image WHERE mail = ?1 AND data IS NULL",
                [&letter.id],
            )?;
            let held: i64 = db.query_row(
                "SELECT COUNT(*) FROM image WHERE mail = ?1",
                [&letter.id],
                |r| r.get(0),
            )?;
            if usize::try_from(held).unwrap_or(0) < fetch::wanted(letter).len() {
                fetch::queue(memory, Job::Images(letter.id.clone()));
            }
        }
        Ok(())
    })?;
    Ok(about("", "Opened", payload.about, id))
}

/// Shows a conversation in or out of the inbox, and lines the same up for the mailbox.
fn move_thread(run: &Run, id: &str, to_inbox: bool, payload: &Payload) -> Result<(), AppError> {
    let (kind, opposite) = if to_inbox {
        (Kind::ToInbox, Kind::Archive)
    } else {
        (Kind::Archive, Kind::ToInbox)
    };
    run.db(|db| {
        store::label(db, id, "INBOX", to_inbox)?;
        let pending = store::outbox(db)?.into_iter().find(|e| {
            e.kind == opposite && e.target == id && e.tries == 0 && e.state == Phase::Queued
        });
        match pending {
            // Never made there, so there is nothing to take back.
            Some(entry) => store::remove(db, entry.id),
            None => store::queue(db, kind, id, payload, wall()),
        }
    })
}

fn file_away(run: &Run, id: &str, to_inbox: bool) -> Result<Change, AppError> {
    let id = &run.resolve(id)?;
    let me = account(run)?;
    let letters = thread(run, id)?;
    if id.starts_with("local-") {
        return Err(AppError::validation("That mail has not been sent yet."));
    }
    if letters.iter().any(|l| l.has("INBOX")) == to_inbox {
        return Err(AppError::validation(if to_inbox {
            "That is in the inbox already."
        } else {
            "That is archived already."
        }));
    }
    let detail = views::about(&letters, &me);
    let payload = Payload {
        about: detail.clone(),
        thread: id.into(),
        ..Payload::default()
    };
    move_thread(run, id, to_inbox, &payload)?;
    let subject = letters.first().map(|l| l.head.subject.as_str());
    let subject = subject.unwrap_or_default();
    let (message, title, token) = if to_inbox {
        (
            format!("Moved “{subject}” to the inbox."),
            "Moved to inbox",
            format!("inbox:{id}"),
        )
    } else {
        ai::dropped(run, id)?;
        (
            format!("Archived “{subject}”."),
            "Archived",
            format!("archive:{id}"),
        )
    };
    Ok(Change {
        undo: Some(token),
        ..about(&message, title, detail, id)
    })
}

pub(crate) fn undo(run: &Run, token: &str) -> Result<Change, AppError> {
    let late = || AppError::not_found("That can no longer be undone.");
    if token.starts_with("u:") {
        return undo::apply(run, token);
    }
    let (kind, id) = token.split_once(':').ok_or_else(late)?;
    let change_back = match kind {
        "archive" | "inbox" => {
            let id = &run.resolve(id)?;
            let letters = thread(run, id)?;
            let me = run.known_address().unwrap_or_default();
            let payload = Payload {
                about: views::about(&letters, &me),
                thread: id.into(),
                ..Payload::default()
            };
            move_thread(run, id, kind == "archive", &payload)?;
            // What it asked comes back with it.
            tidy::put_away(run, id, kind != "archive")?;
            about("Undone.", "Undone", payload.about, id)
        }
        "send" => hold(run, id)?,
        _ => return Err(late()),
    };
    Ok(change_back)
}

/// What Undo of a send finds.
enum Taken {
    /// Held now, or held already.
    Back {
        thread: String,
        about: String,
    },
    /// Gmail may have it.
    TooLate,
    /// Gmail has it.
    Sent,
    Discarded,
    /// Nothing is known of it any more.
    Unknown,
}

/// Takes a mail back while nothing of it can have been sent, also while a try is under way. It
/// stays, with its text, until it is sent again or discarded: the undo may come from Activity,
/// another device or a later day. Once this has answered, only `send_again` can send it.
fn hold(run: &Run, id: &str) -> Result<Change, AppError> {
    // One transaction: the try's own writes go only to an entry still marked as its own, so none
    // of them can follow this one.
    let taken = run.db(|db| {
        let all = db.unchecked_transaction()?;
        let entry = store::outbox(&all)?
            .into_iter()
            .find(|e| e.kind == Kind::Send && e.target == id);
        let Some(mut entry) = entry else {
            return Ok(match store::gone(&all, id)?.as_deref() {
                Some("sent") => Taken::Sent,
                Some(_) => Taken::Discarded,
                None => Taken::Unknown,
            });
        };
        if entry.payload.unknown && entry.state != Phase::Held {
            return Ok(Taken::TooLate);
        }
        if entry.state != Phase::Held {
            entry.state = Phase::Held;
            entry.payload.reason = String::new();
            // The draft made for it must not be left to be sent by hand.
            let draft = std::mem::take(&mut entry.payload.draft);
            if let Some(letter) = store::one(&all, id)? {
                let payload = &entry.payload;
                let ours = &letter.head.message_id;
                send::queue_cleanup(&all, ours, &draft, &payload.gmail_thread, payload.stray)?;
            }
            store::update(&all, &entry)?;
        }
        let thread = store::one(&all, id)?.map(|letter| letter.thread);
        all.commit()?;
        Ok(thread.map_or(Taken::Unknown, |thread| Taken::Back {
            thread,
            about: entry.payload.about,
        }))
    })?;
    match taken {
        Taken::Back {
            thread,
            about: detail,
        } => {
            ai::given_back(run, id)?;
            // Offered until the engine has marked it undone.
            run.ctx
                .amend(&format!("send:{id}"), Some("Taken back"), true)?;
            Ok(about("Not sent. It is kept.", "Undone", detail, &thread))
        }
        // A refusal, not "not found": the engine keeps the token, by which the entry is found.
        Taken::TooLate => Err(AppError::validation(
            "Too late: it may already have been sent.",
        )),
        Taken::Sent => Err(AppError::not_found("That has already been sent.")),
        Taken::Discarded => Err(AppError::not_found("That was discarded.")),
        Taken::Unknown => Err(AppError::not_found("That can no longer be undone.")),
    }
}

/// A new mail of the user's, held until it is sent.
struct Outgoing {
    thread: Option<String>,
    subject: String,
    text: String,
    to: Vec<MailPerson>,
    cc: Vec<MailPerson>,
    in_reply_to: String,
    references: String,
    /// The AI reply it answers with: its record and how much was changed.
    ai: Option<(i64, Option<u8>)>,
}

/// Keeps a mail and lines it up to be sent once the time to take it back has passed.
fn queue(run: &Run, address: &str, mail: Outgoing) -> Result<(String, String, String), AppError> {
    let id = format!("local-{}", random()?);
    let thread = mail.thread.clone().unwrap_or_else(|| id.clone());
    let names = mail
        .to
        .iter()
        .map(views::name_of)
        .collect::<Vec<_>>()
        .join(", ");
    let detail = format!("{names}, {}", mail.subject);
    let letter = Letter {
        id: id.clone(),
        thread: thread.clone(),
        at: run.now() * 1000,
        labels: vec!["SENT".into()],
        head: Head {
            from: MailPerson {
                name: run.service.name(),
                address: address.into(),
            },
            to: mail.to.clone(),
            cc: mail.cc.clone(),
            subject: mail.subject,
            snippet: snippet(&mail.text),
            message_id: format!("<{}@talaria.mail>", random()?),
            references: mail.references,
            ..Head::default()
        },
        body: Body {
            text: mail.text,
            html: None,
        },
    };
    let payload = Payload {
        about: detail.clone(),
        thread: mail.thread.unwrap_or_default(),
        to: mail.to,
        cc: mail.cc,
        in_reply_to: mail.in_reply_to,
        record: mail.ai.map(|(record, _)| record),
        changed: mail.ai.and_then(|(_, changed)| changed),
        ..Payload::default()
    };
    let due = wall() + i64::try_from(run.setup.pace.send.as_millis()).unwrap_or(0);
    run.db(|db| {
        let all = db.unchecked_transaction()?;
        store::put(&all, &letter, 0)?;
        store::queue(&all, Kind::Send, &id, &payload, due)?;
        all.commit()
    })?;
    Ok((id, thread, detail))
}

pub(crate) fn snippet(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect()
}

fn body(text: &str, empty: &str) -> Result<String, AppError> {
    if text.trim().is_empty() {
        return Err(AppError::validation(empty));
    }
    if text.chars().count() > TEXT_LIMIT {
        return Err(AppError::validation("That is too long to send."));
    }
    Ok(text.replace("\r\n", "\n"))
}

/// The names of who a mail goes to, with the address of those in `elsewhere`.
fn named(people: &[MailPerson], elsewhere: &[String]) -> String {
    let names: Vec<_> = people
        .iter()
        .map(|p| {
            let spelled = elsewhere.iter().any(|a| a.eq_ignore_ascii_case(&p.address));
            if spelled && !p.name.is_empty() {
                format!("{} <{}>", p.name, parse::shown(&p.address))
            } else {
                views::name_of(p).into_owned()
            }
        })
        .collect();
    names.join(", ")
}

fn sending(people: &[MailPerson], elsewhere: &[String]) -> String {
    format!("Sending to {}.", named(people, elsewhere))
}

fn reply(run: &Run, input: MailReplyInput) -> Result<Change, AppError> {
    let MailReplyInput {
        id,
        text,
        all,
        to: shown,
        written,
    } = input;
    let id = run.resolve(&id)?;
    let text = body(&text, "Write a reply before sending.")?;
    let me = sender(run)?;
    let letters = thread(run, &id)?;
    let last = letters.iter().rev().find(|l| !l.id.starts_with("local-"));
    let Some(last) = last else {
        return Err(AppError::validation("That mail has not been sent yet."));
    };
    let (one, everyone) = views::recipients(&letters, &me);
    let to = if all { everyone } else { one };
    if to.is_empty() {
        return Err(AppError::validation("There is nobody to reply to."));
    }
    compose::sendable(&to)?;
    // Compared as the interface was given them.
    let seen: BTreeSet<String> = shown.iter().map(|a| a.to_ascii_lowercase()).collect();
    let now: BTreeSet<String> = to
        .iter()
        .map(|p| parse::shown(&p.address).to_ascii_lowercase())
        .collect();
    if seen != now {
        return Err(AppError::validation(
            "This conversation has changed. Check who the reply goes to, then send again.",
        ));
    }
    let first = letters.first().map(|l| l.head.subject.as_str());
    let first = compose::one_line(first.unwrap_or_default());
    let answered = first
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("re:"));
    let subject = if answered {
        first.clone()
    } else {
        format!("Re: {first}")
    };
    let references = format!("{} {}", last.head.references, last.head.message_id);
    // The newest twenty are enough to keep it in its conversation.
    let mut references: Vec<_> = references.split_whitespace().rev().take(20).collect();
    references.reverse();
    // Where a mail asks for replies elsewhere than it came from, the address is named.
    let elsewhere = views::elsewhere(&letters, &me);
    let message = sending(&to, &elsewhere);
    let detail_about = if elsewhere.is_empty() {
        views::about(&letters, &me)
    } else {
        format!("{}, {first}", named(&to, &elsewhere))
    };
    let mail = Outgoing {
        thread: Some(id.clone()),
        subject,
        text: text.clone(),
        to,
        cc: Vec::new(),
        in_reply_to: last.head.message_id.clone(),
        references: references.join(" "),
        ai: ai::taken(run, &id, written, &text)?,
    };
    let (local, ..) = queue(run, &me, mail)?;
    if let Some(written) = written {
        ai::queued(run, &id, written, &local)?;
    }
    Ok(Change {
        undo: Some(format!("send:{local}")),
        ..about(&message, "Sending a reply", detail_about, &id)
    })
}

fn send(run: &Run, input: MailSendInput) -> Result<Change, AppError> {
    let MailSendInput {
        to,
        subject,
        body: text,
    } = input;
    let to = compose::recipients(&to)?;
    let text = body(&text, "The message is empty.")?;
    let me = sender(run)?;
    let message = sending(&to, &[]);
    let mail = Outgoing {
        thread: None,
        subject: compose::one_line(&subject).chars().take(500).collect(),
        text,
        to,
        cc: Vec::new(),
        in_reply_to: String::new(),
        references: String::new(),
        ai: None,
    };
    let (local, thread, detail) = queue(run, &me, mail)?;
    Ok(Change {
        undo: Some(format!("send:{local}")),
        ..about(&message, "Sending a mail", detail, &thread)
    })
}

/// The outbox entry of a mail that was not sent: it failed, or was taken back.
fn unsent(run: &Run, mail: &str) -> Result<(Entry, Letter), AppError> {
    let entry = run.db(store::outbox)?.into_iter().find(|e| {
        e.kind == Kind::Send && e.target == mail && matches!(e.state, Phase::Failed | Phase::Held)
    });
    let letter = run.db(|db| store::one(db, mail))?;
    entry
        .zip(letter)
        .ok_or_else(|| AppError::not_found("That mail is not waiting to be sent."))
}

/// Lines a mail that was not sent up again, as a new one is: it waits, and can be taken back,
/// before the outbox sends it the one way there is.
fn send_again(run: &Run, id: &str) -> Result<Change, AppError> {
    sender(run)?;
    let (mut entry, letter) = unsent(run, id)?;
    compose::sendable(&entry.payload.to)?;
    compose::sendable(&entry.payload.cc)?;
    entry.state = Phase::Queued;
    entry.tries = 0;
    entry.due = wall() + i64::try_from(run.setup.pace.send.as_millis()).unwrap_or(0);
    entry.payload.reason = String::new();
    run.db(|db| store::update(db, &entry))?;
    // The addresses are named: it may be long since they were seen.
    let all: Vec<_> = entry.payload.to.iter().map(|p| p.address.clone()).collect();
    let message = sending(&entry.payload.to, &all);
    Ok(Change {
        // Not where an earlier try may have reached Gmail.
        undo: (!entry.payload.unknown).then(|| format!("send:{id}")),
        ..about(
            &message,
            "Sending again",
            entry.payload.about,
            &letter.thread,
        )
    })
}

/// Lets a mail that was not sent go for good. Safe to ask twice, as a quiet action must be.
fn discard(run: &Run, id: &str) -> Result<Change, AppError> {
    let done = |thread: &str| about("Discarded.", "Discarded", String::new(), thread);
    if run.db(|db| store::gone(db, id))?.as_deref() == Some("discarded") {
        return Ok(done(""));
    }
    let (entry, letter) = unsent(run, id)?;
    run.db(|db| {
        let all = db.unchecked_transaction()?;
        store::remove(&all, entry.id)?;
        let payload = &entry.payload;
        send::queue_cleanup(
            &all,
            &letter.head.message_id,
            &payload.draft,
            &payload.gmail_thread,
            payload.stray,
        )?;
        store::set_gone(&all, id, "discarded")?;
        all.execute("DELETE FROM mail WHERE id = ?1", [id])?;
        all.commit()
    })?;
    if let Some(record) = entry.payload.record {
        ai::discarded(run, &letter.thread, record)?;
    }
    // One send, one line: a mail taken back says so already.
    if entry.state == Phase::Failed {
        run.ctx
            .amend(&format!("send:{id}"), Some("Discarded"), false)?;
    }
    Ok(done(&letter.thread))
}

fn file(run: &Run, input: MailFileInput, save: bool) -> Result<Change, AppError> {
    let MailFileInput { message, file } = input;
    let letter = run.db(|db| store::one(db, &message))?;
    let part: Option<(Part, String)> = letter.and_then(|l| {
        let part = l.head.files.into_iter().find(|p| p.id == file)?;
        Some((part, l.thread))
    });
    let (part, thread) = part.ok_or_else(|| AppError::not_found("That file is not here."))?;
    let name = files::clean_name(&part.name);
    run.db(|db| {
        db.execute(
            "DELETE FROM file WHERE mail = ?1 AND part = ?2 AND failed IS NOT NULL",
            (&message, &file),
        )
    })?;
    // Both go to the worker: a disk that will not take it must not stop Mail, and Activity says
    // what really happened.
    if !save {
        run.memory(|m| fetch::queue(m, Job::Get(message, file)))?;
        return Ok(about("", "Sent a file to a device", name, &thread));
    }
    run.memory(|m| fetch::queue(m, Job::Save(message, file)))?;
    let text = format!("Saving {name} to Documents/Talaria.");
    Ok(about(&text, "Saved a file", name, &thread))
}

fn connect(run: &Arc<Run>, client: &str) -> Result<Change, AppError> {
    if run.memory(|m| m.connecting.is_some())? {
        return Err(AppError::validation(
            "Already connecting. Finish signing in in the browser, or cancel first.",
        ));
    }
    run.set_meta("connect_failed", None)?;
    let known = run.known_address();
    let sign_in = run.service.clone().sign_in(client, known)?;
    let cancel = Arc::new(AtomicBool::new(false));
    run.memory(|m| m.connecting = Some(cancel.clone()))?;
    let waiting = run.clone();
    thread::Builder::new()
        .name("talaria-mail-connect".into())
        .spawn(move || finish(&waiting, sign_in, &cancel))
        .map_err(|_| AppError::validation("Signing in could not be started."))?;
    Ok(change(
        "Finish connecting in the browser.",
        "Started connecting Google",
        String::new(),
    ))
}

/// What becomes of a sign-in, on its own thread.
fn finish(run: &Run, sign_in: SignIn, cancel: &Arc<AtomicBool>) {
    let result = sign_in(cancel);
    let current = run.memory(|m| {
        let current = m
            .connecting
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, cancel));
        if current {
            m.connecting = None;
        }
        current
    });
    if !matches!(current, Ok(true)) {
        return;
    }
    match result {
        Ok(address) => {
            // At once, so that the workers never see the account without the check it asks for,
            // and check the mailbox twice.
            let _ = run.with(|db, m| {
                store::set_meta(db, "address", Some(&address))?;
                store::set_meta(db, "signed_out", None)?;
                m.check_now = true;
                Ok(())
            });
            run.note("action", "Connected", &address, None, false);
        }
        Err(Some(reason)) => {
            let key = if matches!(run.meta("signed_out"), Ok(Some(_))) {
                "signed_out"
            } else {
                "connect_failed"
            };
            let _ = run.set_meta(key, Some(&reason));
        }
        Err(None) => {}
    }
    run.changed();
}
