//! What is read: the list, one conversation and what Home shows.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use talaria_core::{AppError, Figure, FreshRow, HomeContribution, ItemRef, Timed, WaitingItem};

use crate::fetch::{self, Job};
use crate::run::{Run, wall};
use crate::service::{Letter, Part};
use crate::store::{self, Entry, Kind, Phase};
use crate::types::{
    MailConversation, MailDelivery, MailFile, MailFileState, MailFilter, MailImages, MailList,
    MailListInput, MailMessage, MailPerson, MailRow, Mailbox, MailboxState,
};
use crate::{ai, codes, compose, files, html, icons, marks, parse, send, shelf};

const PAGE: usize = 50;
/// The most image data one conversation carries, so an answer stays well within a phone's limit.
const IMAGE_BUDGET: usize = 9 * 1024 * 1024;
/// And the most its documents weigh together: an older mail beyond it is shown as plain text.
const DOCUMENT_BUDGET: usize = 12 * 1024 * 1024;
/// And the most pixels their pictures unpack to together.
const PIXEL_BUDGET: u64 = 200_000_000;

pub(crate) fn name_of(person: &MailPerson) -> Cow<'_, str> {
    if person.name.is_empty() {
        Cow::Owned(parse::shown(&person.address))
    } else {
        Cow::Borrowed(&person.name)
    }
}

/// What a sender with no name is called: by its domain, `Quill Bank` for `quill.bank.in`.
/// Nothing for an address anyone can have.
pub(crate) fn company_of(address: &str) -> Option<String> {
    let domain = address.rsplit_once('@')?.1.to_lowercase();
    if icons::free(&domain) {
        return None;
    }
    let mut labels: Vec<&str> = domain.split('.').filter(|l| !l.is_empty()).collect();
    labels.pop();
    if labels.len() > 1 && ["co", "com", "net", "org", "gov", "ac", "edu"].contains(labels.last()?)
    {
        labels.pop();
    }
    let last = labels.pop()?;
    let words = match labels.pop() {
        Some(before) if last == "bank" => vec![before, last],
        _ => vec![last],
    };
    let titled = words.iter().map(|w| {
        let mut chars = w.chars();
        let first = chars.next().map(|c| c.to_ascii_uppercase());
        format!(
            "{}{}",
            first.into_iter().collect::<String>(),
            chars.as_str()
        )
    });
    Some(capitals(&titled.collect::<Vec<_>>().join(" "), address))
}

/// A name with its bank's short word in capitals: `ICICI Bank` for `icici.bank.in`.
pub(crate) fn capitals(name: &str, address: &str) -> String {
    let bank = address
        .rsplit_once('@')
        .and_then(|(_, d)| d.to_lowercase().strip_suffix(".bank.in").map(String::from));
    let Some(bank) = bank else {
        return name.into();
    };
    let bank = bank.rsplit('.').next().unwrap_or_default();
    name.split(' ')
        .map(|word| {
            if word.len() <= 5 && word.eq_ignore_ascii_case(bank) {
                word.to_uppercase()
            } else {
                word.into()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A sender as a row names them: by name, else by company, never by part of an address.
pub(crate) fn called(person: &MailPerson) -> String {
    Some(&person.name)
        .filter(|n| !n.is_empty())
        .map(|n| capitals(n, &person.address))
        .or_else(|| company_of(&person.address))
        .unwrap_or_else(|| name_of(person).into_owned())
}

/// People as the interface is given them.
fn people(people: &[MailPerson]) -> Vec<MailPerson> {
    people
        .iter()
        .map(|p| MailPerson {
            name: p.name.clone(),
            address: parse::shown(&p.address),
        })
        .collect()
}

/// Adds those not there yet, leaving out `but`.
fn add(into: &mut Vec<MailPerson>, people: &[MailPerson], but: &str) {
    for person in people {
        let known = |p: &MailPerson| p.address.eq_ignore_ascii_case(&person.address);
        if !person.address.eq_ignore_ascii_case(but) && !into.iter().any(known) {
            into.push(person.clone());
        }
    }
}

/// Who a reply and a reply to all go to.
pub(crate) fn recipients(letters: &[Letter], me: &str) -> (Vec<MailPerson>, Vec<MailPerson>) {
    let theirs = letters.iter().rev().find(|l| !l.mine(me));
    let Some(last) = theirs.or_else(|| letters.last()) else {
        return (Vec::new(), Vec::new());
    };
    let mut reply = Vec::new();
    if theirs.is_some() {
        let back = if last.head.reply_to.is_empty() {
            std::slice::from_ref(&last.head.from)
        } else {
            &last.head.reply_to
        };
        add(&mut reply, back, "");
    } else {
        add(&mut reply, &last.head.to, me);
        // Written to nobody but the user.
        if reply.is_empty() {
            add(&mut reply, &last.head.to, "");
        }
    }
    let usable = |p: &MailPerson| compose::is_address(&p.address);
    // Of what the user wrote to, what cannot be written to is left out while something can.
    if theirs.is_none() && reply.iter().any(usable) {
        reply.retain(usable);
    }
    let mut others = Vec::new();
    add(&mut others, &last.head.to, me);
    add(&mut others, &last.head.cc, me);
    // One of the others that cannot be written to does not stop a reply to all.
    others.retain(usable);
    let mut all = reply.clone();
    add(&mut all, &others, me);
    (reply, all)
}

/// The addresses a reply goes to that the mail it answers did not come from.
pub(crate) fn elsewhere(letters: &[Letter], me: &str) -> Vec<String> {
    let Some(last) = letters.iter().rev().find(|l| !l.mine(me)) else {
        return Vec::new();
    };
    last.head
        .reply_to
        .iter()
        .filter(|p| !p.address.eq_ignore_ascii_case(&last.head.from.address))
        .map(|p| p.address.clone())
        .collect()
}

/// The names of who takes part, without the user unless nobody else does.
pub(crate) fn who(letters: &[Letter], me: &str) -> String {
    let mut people = Vec::new();
    for letter in letters.iter().filter(|l| !l.mine(me)) {
        add(&mut people, std::slice::from_ref(&letter.head.from), me);
    }
    if people.is_empty() {
        for letter in letters {
            add(&mut people, &letter.head.to, me);
        }
    }
    if people.is_empty() {
        add(
            &mut people,
            &letters
                .first()
                .map(|l| l.head.from.clone())
                .into_iter()
                .collect::<Vec<_>>(),
            "",
        );
    }
    people.iter().map(called).collect::<Vec<_>>().join(", ")
}

/// A sender and a subject, as Activity names a conversation.
pub(crate) fn about(letters: &[Letter], me: &str) -> String {
    let from = letters
        .iter()
        .rev()
        .find(|l| !l.mine(me))
        .map_or_else(|| who(letters, me), |l| name_of(&l.head.from).to_string());
    let subject = letters.first().map(|l| l.head.subject.as_str());
    let subject = subject.unwrap_or_default();
    // Activity keeps this: no code goes with it.
    let holds = letters
        .iter()
        .any(|l| codes::look(&l.head.subject, &l.said()).is_some());
    if holds {
        format!("{from}, {}", codes::masked(subject))
    } else {
        format!("{from}, {subject}")
    }
}

fn moment(run: &Run, at: i64) -> String {
    run.local(at.div_euclid(1000))
}

pub(crate) fn mailbox(run: &Run) -> Result<Mailbox, AppError> {
    let address = run.known_address();
    let signed_out = run.meta("signed_out")?;
    let loaded = run.meta("loaded")?.as_deref() == Some("1");
    let checked = run.meta("checked_at")?.and_then(|t| t.parse().ok());
    let (connecting, behind, have) =
        run.memory(|m| (m.connecting.is_some(), m.behind.clone(), m.have))?;
    let status = if connecting {
        MailboxState::Connecting
    } else if address.is_none() {
        MailboxState::Disconnected {
            reason: run.meta("connect_failed")?,
        }
    } else if let Some(reason) = signed_out {
        MailboxState::SignedOut { reason }
    } else if run.service.address().is_none() {
        MailboxState::SignedOut {
            reason: crate::service::Fault::SignedOut.reason().into(),
        }
    } else if !loaded && checked.is_none() {
        // Nothing has been complete yet: an empty list must not look like an empty inbox.
        MailboxState::Loading {
            have,
            reason: behind,
        }
    } else if let Some(reason) = behind {
        MailboxState::Behind { reason }
    } else if loaded {
        MailboxState::Ready
    } else {
        MailboxState::Loading { have, reason: None }
    };
    Ok(Mailbox {
        address,
        status,
        checked_at: checked.map(|at| run.local(at)),
    })
}

/// The held conversations, newest first, each with its mails.
fn conversations(run: &Run) -> Result<Vec<(String, Vec<Letter>)>, AppError> {
    let heads = run.db(store::heads)?;
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut threads: Vec<(String, Vec<Letter>)> = Vec::new();
    for letter in heads {
        let index = *at.entry(letter.thread.clone()).or_insert_with(|| {
            threads.push((letter.thread.clone(), Vec::new()));
            threads.len() - 1
        });
        threads[index].1.push(letter);
    }
    threads.retain(|(_, letters)| !letters.iter().all(|l| l.has(marks::TRASH)));
    threads.sort_by(|a, b| key(b).cmp(&key(a)));
    Ok(threads)
}

fn key(thread: &(String, Vec<Letter>)) -> (i64, &str) {
    (thread.1.last().map_or(0, |l| l.at), &thread.0)
}

fn any(letters: &[Letter], label: &str) -> bool {
    letters.iter().any(|l| l.has(label))
}

fn row(run: &Run, id: &str, letters: &[Letter], me: &str, failed: &HashSet<String>) -> MailRow {
    let last = letters.last();
    MailRow {
        id: id.into(),
        who: who(letters, me),
        subject: letters
            .first()
            .map(|l| l.head.subject.clone())
            .unwrap_or_default(),
        snippet: last.map(|l| l.head.snippet.clone()).unwrap_or_default(),
        at: last.map(|l| moment(run, l.at)).unwrap_or_default(),
        unread: any(letters, "UNREAD"),
        in_inbox: any(letters, "INBOX"),
        count: u32::try_from(letters.len()).unwrap_or(u32::MAX),
        files: letters
            .iter()
            .any(|l| l.head.files.iter().any(|p| !p.inline)),
        unsent: letters.iter().any(|l| failed.contains(&l.id)),
    }
}

fn unread_in_inbox(letters: &[Letter]) -> bool {
    any(letters, "INBOX") && any(letters, "UNREAD")
}

pub(crate) fn list(run: &Run, input: MailListInput) -> Result<MailList, AppError> {
    let mailbox = mailbox(run)?;
    if let Some(place) = input.place {
        let (items, next) = shelf::list(run, place.word(), input.before.as_deref())?;
        let unread = conversations(run)?;
        let unread = unread.iter().filter(|(_, l)| unread_in_inbox(l)).count();
        return Ok(MailList {
            mailbox,
            unread: u32::try_from(unread).unwrap_or(u32::MAX),
            rows: Vec::new(),
            items,
            next,
        });
    }
    let me = mailbox.address.clone().unwrap_or_default();
    let failed: HashSet<String> = run
        .db(store::outbox)?
        .into_iter()
        .filter(|e| e.kind == Kind::Send && matches!(e.state, Phase::Failed | Phase::Held))
        .map(|e| e.target)
        .collect();
    let threads = conversations(run)?;
    let unread = threads.iter().filter(|(_, l)| unread_in_inbox(l)).count();
    let before = input.before.as_deref().and_then(|b| {
        let (at, id) = b.split_once(':')?;
        Some((at.parse::<i64>().ok()?, id))
    });
    let mut matching = threads
        .iter()
        .filter(|(_, letters)| match input.filter {
            // What was not sent is there too, whatever its labels, until it is dealt with.
            MailFilter::Inbox => {
                any(letters, "INBOX") || letters.iter().any(|l| failed.contains(&l.id))
            }
            MailFilter::Unread => unread_in_inbox(letters),
            MailFilter::All => true,
        })
        .filter(|thread| before.is_none_or(|before| key(thread) < before));
    let page: Vec<_> = matching.by_ref().take(PAGE).collect();
    let next = matching.next().and(page.last()).map(|last| {
        let (at, id) = key(last);
        format!("{at}:{id}")
    });
    Ok(MailList {
        rows: page
            .iter()
            .map(|(id, letters)| row(run, id, letters, &me, &failed))
            .collect(),
        unread: u32::try_from(unread).unwrap_or(u32::MAX),
        items: Vec::new(),
        next,
        mailbox,
    })
}

/// Where a mail stands. `sending` only while a try runs; otherwise what it waits for.
fn delivery(entry: Option<&Entry>, connected: bool) -> MailDelivery {
    let Some(entry) = entry else {
        return MailDelivery::Sent;
    };
    let reason = || entry.payload.reason.clone();
    match entry.state {
        Phase::Looking => MailDelivery::Queued {
            reason: "Checking whether this was sent".into(),
        },
        Phase::Sending => MailDelivery::Sending,
        Phase::Held => MailDelivery::Held,
        Phase::Failed => MailDelivery::Failed { reason: reason() },
        // Untried: still in its time to be taken back, or about to be picked up.
        Phase::Queued if entry.tries == 0 && (connected || entry.due > wall()) => {
            MailDelivery::Waiting
        }
        Phase::Queued => MailDelivery::Queued {
            reason: if !connected {
                "Waiting until you connect Google again".into()
            } else if entry.payload.reason.is_empty() {
                "Waiting to be sent".into()
            } else {
                reason()
            },
        },
    }
}

/// What the database says about one mail's images and files.
struct Kept {
    /// The data of each image and what it unpacks to; none for one that could not be had.
    images: HashMap<String, Option<(String, u64)>>,
    files: HashMap<String, (Option<String>, Option<String>)>,
}

fn kept(run: &Run, mail: &str) -> Result<Kept, AppError> {
    run.db(|db| {
        let mut images = db.prepare("SELECT key, data, pixels FROM image WHERE mail = ?1")?;
        let mut files = db.prepare("SELECT part, saved, failed FROM file WHERE mail = ?1")?;
        Ok(Kept {
            images: images
                .query_map([mail], |r| {
                    let data: Option<String> = r.get(1)?;
                    let pixels: i64 = r.get(2)?;
                    let pixels = u64::try_from(pixels).unwrap_or(u64::MAX);
                    Ok((r.get(0)?, data.map(|d| (d, pixels))))
                })?
                .collect::<rusqlite::Result<_>>()?,
            files: files
                .query_map([mail], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
                .collect::<rusqlite::Result<_>>()?,
        })
    })
}

fn file(run: &Run, mail: &str, part: &Part, kept: &Kept, busy: &HashSet<Job>) -> MailFile {
    let mine = |job: fn(String, String) -> Job| busy.contains(&job(mail.into(), part.id.clone()));
    let marked = kept.files.get(&part.id);
    let state = if mine(Job::Get) || mine(Job::Save) {
        MailFileState::Fetching
    } else if let Some((Some(name), _)) = marked {
        MailFileState::Saved { name: name.clone() }
    } else if part.data.is_some() || files::held(run.ctx.data_dir(), mail, &part.id).exists() {
        MailFileState::Here
    } else if let Some((_, Some(reason))) = marked {
        MailFileState::Failed {
            reason: reason.clone(),
        }
    } else {
        MailFileState::Remote
    };
    MailFile {
        id: part.id.clone(),
        name: files::clean_name(&part.name),
        mime: part.mime.clone(),
        size: part.size,
        state,
    }
}

/// The mail as a document with the images that fit, and where its images stand. Every use of
/// an image counts against the data there is room for: a mail can name one thousands of times.
/// Its pixels count once.
fn document(letter: &Letter, kept: &Kept, room: &mut Room) -> (Option<String>, MailImages) {
    let Some(source) = &letter.body.html else {
        return (None, MailImages::None);
    };
    let wanted = fetch::wanted(letter);
    let waiting = wanted.iter().any(|key| !kept.images.contains_key(key));
    let missing = Cell::new(
        wanted
            .iter()
            .any(|key| matches!(kept.images.get(key), Some(None))),
    );
    let data = Cell::new(room.data);
    let pixels = Cell::new(room.pixels);
    let counted = RefCell::new(HashSet::new());
    let html = html::document(source, &|key| {
        let (image, size) = kept.images.get(key)?.as_ref()?;
        let first = !counted.borrow().contains(key);
        let unpacked = if first { *size } else { 0 };
        let (Some(data_left), Some(pixels_left)) = (
            data.get().checked_sub(image.len()),
            pixels.get().checked_sub(unpacked),
        ) else {
            missing.set(true);
            return None;
        };
        data.set(data_left);
        pixels.set(pixels_left);
        counted.borrow_mut().insert(key.to_string());
        Some(image.clone())
    });
    room.data = data.get();
    room.pixels = pixels.get();
    let state = if wanted.is_empty() {
        MailImages::None
    } else if waiting {
        MailImages::Loading
    } else if missing.get() {
        MailImages::Partly
    } else {
        MailImages::Loaded
    };
    (Some(html), state)
}

/// What one answer can still carry of images.
struct Room {
    data: usize,
    pixels: u64,
}

/// One conversation, or all of a thing's, oldest first.
pub(crate) fn conversation(run: &Run, asked: &str) -> Result<MailConversation, AppError> {
    let thing = asked.starts_with("thing-");
    let threads = if thing {
        shelf::of_thing(run, asked)?
    } else {
        vec![run.resolve(asked)?]
    };
    let gone = || AppError::not_found("That conversation is not here any more.");
    // What is replied to, written and recorded is the newest of them.
    let id = threads.last().ok_or_else(gone)?;
    let mut letters = Vec::new();
    for thread in &threads {
        letters.extend(run.db(|db| store::thread(db, thread))?);
    }
    letters.retain(|l| !l.has(marks::TRASH));
    letters.sort_by_key(|l| l.at);
    let (record, about_thing) = shelf::beside(run, id)?;
    // A record outlives its mail, and is still read.
    let subject = match (letters.first(), &record) {
        (Some(first), _) => first.head.subject.clone(),
        (None, Some(record)) => record.headline.clone(),
        (None, None) => return Err(gone()),
    };
    let me = run.known_address().unwrap_or_default();
    let outbox = run.db(store::outbox)?;
    let connected = run.connected();
    let busy = run.memory(|m| m.busy.clone())?;
    let mut budget = Room {
        data: IMAGE_BUDGET,
        pixels: PIXEL_BUDGET,
    };
    let mut room = DOCUMENT_BUDGET;
    let mut messages = Vec::new();
    // Newest first, so that they get their images.
    for letter in letters.iter().rev() {
        let kept = kept(run, &letter.id)?;
        let (html, images) = document(letter, &kept, &mut budget);
        let html = html.filter(|h| h.len() <= room);
        room -= html.as_ref().map_or(0, String::len);
        let send = outbox
            .iter()
            .find(|e| e.kind == Kind::Send && e.target == letter.id);
        messages.push(MailMessage {
            id: letter.id.clone(),
            from: people(std::slice::from_ref(&letter.head.from)).remove(0),
            to: people(&letter.head.to),
            cc: people(&letter.head.cc),
            at: moment(run, letter.at),
            mine: letter.mine(&me),
            snippet: letter.head.snippet.clone(),
            text: letter.body.text.clone(),
            html,
            images,
            files: letter
                .head
                .files
                .iter()
                .filter(|p| !p.inline)
                .map(|p| file(run, &letter.id, p, &kept, &busy))
                .collect(),
            delivery: delivery(send, connected),
        });
    }
    messages.reverse();
    let (reply_to, reply_all) = recipients(&letters, &me);
    let (reply_to, reply_all) = (people(&reply_to), people(&reply_all));
    let (writing, written) = ai::standing(run, id)?;
    let account = parse::percent(&me);
    let place = if id.starts_with("local-") {
        "sent".into()
    } else {
        format!("all/{id}")
    };
    Ok(MailConversation {
        id: if thing { asked.into() } else { id.clone() },
        record,
        thing: about_thing,
        subject,
        unread: any(&letters, "UNREAD"),
        in_inbox: any(&letters, "INBOX"),
        messages,
        reply_to,
        reply_all,
        writing,
        written,
        gmail_url: format!("https://mail.google.com/mail/?authuser={account}#{place}"),
    })
}

/// How Home says when: a time today, `Yesterday`, or the day.
pub(crate) fn when(run: &Run, at: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let then = moment(run, at);
    let (date, time) = then.split_once('T').unwrap_or_default();
    let day = |seconds| run.local(seconds).get(..10).unwrap_or_default().to_string();
    if date == day(run.now()) {
        time.into()
    } else if date == day(run.now() - 24 * 60 * 60) {
        "Yesterday".into()
    } else {
        let month = date.get(5..7).and_then(|m| m.parse::<usize>().ok());
        let month = month
            .and_then(|m| MONTHS.get(m.checked_sub(1)?))
            .unwrap_or(&"");
        let number = date.get(8..10).unwrap_or_default().trim_start_matches('0');
        format!("{number} {month}")
    }
}

/// How long ago, as a waiting item says it.
fn since(run: &Run, at: i64) -> String {
    let minutes = (run.now() - at.div_euclid(1000)).max(60) / 60;
    match minutes {
        0..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        _ => format!("{} d", minutes / 1440),
    }
}

/// The mails that failed for good: they cannot move on without the user. One a conversation.
fn not_sent(
    run: &Run,
    threads: &[(String, Vec<Letter>)],
) -> Result<Vec<Timed<WaitingItem>>, AppError> {
    let failed: HashMap<String, &str> = run
        .db(store::outbox)?
        .into_iter()
        .filter(|e| e.kind == Kind::Send && e.state == Phase::Failed)
        .map(|e| {
            let unsure = e.payload.reason == send::UNSURE;
            let title = if unsure {
                "May not have been sent"
            } else {
                "Not sent"
            };
            (e.target, title)
        })
        .collect();
    Ok(threads
        .iter()
        .filter_map(|(id, letters)| {
            let (letter, title) = letters
                .iter()
                .rev()
                .find_map(|l| Some((l, *failed.get(&l.id)?)))?;
            let to: Vec<_> = letter.head.to.iter().map(name_of).collect();
            Some(Timed {
                at: moment(run, letter.at),
                value: WaitingItem {
                    item: ItemRef::new("mail", id.as_str()),
                    title: title.into(),
                    subtitle: format!("{}, {}", to.join(", "), letter.head.subject),
                    since: since(run, letter.at),
                    action: "Open".into(),
                    quick_act: None,
                },
            })
        })
        .collect())
}

/// How long a code is given.
pub(crate) const CODE_GOOD: i64 = 30 * 60;
/// How long a parcel's password is, while the parcel is not there.
pub(crate) const PARCEL_GOOD: i64 = 2 * 24 * 60 * 60;

pub(crate) fn home(run: &Run) -> Result<HomeContribution, AppError> {
    let Some(me) = run.known_address() else {
        return Ok(HomeContribution::default());
    };
    let threads = conversations(run)?;
    if let Some(mut sorted) = shelf::home(run)? {
        sorted.waiting = not_sent(run, &threads)?;
        return Ok(sorted);
    }
    let unread: Vec<_> = threads.iter().filter(|(_, l)| unread_in_inbox(l)).collect();
    // One name for each: who wrote last.
    let names: Vec<_> = unread
        .iter()
        .take(3)
        .filter_map(|(_, l)| l.iter().rev().find(|l| !l.mine(&me)))
        .map(|l| name_of(&l.head.from))
        .collect();
    let detail = match unread.len() {
        0 => "Nothing unread.".into(),
        n if n > 3 => format!("From {} and {} more", names.join(", "), n - 3),
        _ => format!("From {}", names.join(", ")),
    };
    Ok(HomeContribution {
        waiting: not_sent(run, &threads)?,
        figures: vec![Figure {
            value: unread.len().to_string(),
            unit: "unread".into(),
            detail: Some(detail),
            bar: None,
            link: None,
        }],
        fresh: Some((
            "New mail".into(),
            unread
                .iter()
                .take(3)
                .map(|(id, letters)| FreshRow {
                    item: ItemRef::new("mail", id.as_str()),
                    title: who(letters, &me),
                    subtitle: letters
                        .first()
                        .map(|l| l.head.subject.clone())
                        .unwrap_or_default(),
                    when: letters.last().map(|l| when(run, l.at)).unwrap_or_default(),
                })
                .collect(),
        )),
        ..HomeContribution::default()
    })
}
