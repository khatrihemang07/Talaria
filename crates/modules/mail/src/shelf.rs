//! What is read of folders and records: conversations and things as items.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use talaria_core::{AppError, ComingUp, Figure, FreshRow, HomeContribution, ItemRef};

use crate::dates::{Date, WEEKDAYS};
use crate::folders::{self, Folder};
use crate::items::{
    MailAiUse, MailBig, MailFolder, MailFolderInput, MailFolderView, MailInbox, MailItem,
    MailOverview, MailReading, MailRecord, MailSearch, MailSection, MailSectionItems, MailSender,
    MailSorted, MailSorting, MailSortingFolder, MailStep, MailThing,
};
use crate::place::{OVERDUE, OWED};
use crate::record::{Need, Record};
use crate::run::Run;
use crate::service::Letter;
use crate::store::{Kind, Phase};
use crate::{icons, place, read, record, store, talk, views};

mod digest;

const SECTION: usize = 100;
const UNSURE: usize = 200;
/// How many of what waits stand in the inbox.
const NEWEST: usize = 20;
const FOUND: usize = 100;
const PAGE: usize = 50;
const WEEK: i64 = 7 * 24 * 60 * 60;
/// How long a code is given.
pub(crate) use crate::views::{CODE_GOOD, PARCEL_GOOD};
/// Days after which news, and warnings of a sign-in or of credit, no longer need the user.
const NEWS: i64 = 7;
/// Days after which a person or a task that named no day no longer does.
const UNDATED: i64 = 21;

#[derive(Debug, Clone)]
struct Thing {
    kind: String,
    title: String,
    who: String,
    state: String,
    steps: Vec<(String, String, bool)>,
}

/// Everything held and recorded, read at once.
struct Shelf<'a> {
    run: &'a Run,
    address: String,
    /// The user turned sorting on.
    sorted: bool,
    today: String,
    folders: Vec<Folder>,
    records: HashMap<String, Record>,
    things: HashMap<String, Thing>,
    /// Held conversations, without what is in the trash.
    held: HashMap<String, Vec<Letter>>,
    /// Mails of the user's that could not be sent.
    failed: HashSet<String>,
    ignored: Vec<String>,
    /// What was asked when a conversation was archived, by conversation.
    seen: HashMap<String, String>,
    /// Conversations whose need a newer one of the same sort stands for.
    older: HashSet<String>,
}

/// One row: a thing and its conversations, or one conversation.
#[derive(Debug, Clone)]
struct Unit {
    thing: Option<String>,
    /// Oldest first.
    threads: Vec<String>,
    /// When its newest mail came, in seconds.
    at: i64,
    /// Where its newest member lies, once sorting is on.
    section: Option<String>,
    /// Whether a mail of it is still held.
    held: bool,
}

impl Unit {
    fn id(&self) -> &str {
        self.thing
            .as_deref()
            .or_else(|| self.threads.first().map(String::as_str))
            .unwrap_or_default()
    }
}

fn things(db: &Connection, address: &str) -> rusqlite::Result<HashMap<String, Thing>> {
    let mut statement =
        db.prepare("SELECT id, kind, title, who, state, steps FROM thing WHERE address = ?1")?;
    let found = statement.query_map([address], |r| {
        let steps: String = r.get(5)?;
        Ok((
            r.get(0)?,
            Thing {
                kind: r.get(1)?,
                title: r.get(2)?,
                who: r.get(3)?,
                state: r.get(4)?,
                steps: serde_json::from_str(&steps).unwrap_or_default(),
            },
        ))
    })?;
    found.collect()
}

fn steps(thing: &Thing) -> Vec<MailStep> {
    thing
        .steps
        .iter()
        .map(|(name, at, done)| MailStep {
            name: name.clone(),
            at: at.clone(),
            done: *done,
        })
        .collect()
}

fn fact<'a>(record: &'a Record, label: &str) -> Option<&'a str> {
    record
        .facts
        .iter()
        .find(|(l, _)| l.eq_ignore_ascii_case(label))
        .map(|(_, v)| v.as_str())
}

fn company(record: &Record) -> &str {
    record
        .application
        .as_ref()
        .map(|a| a.company.as_str())
        .filter(|c| !c.is_empty())
        .unwrap_or(&record.who)
}

/// Whether a character turns the writing around it.
fn turns(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl<'a> Shelf<'a> {
    /// What is shown: of the records whose mail is gone, only those that can still be a row or
    /// part of one. There are years of the others, and only a search looks through them.
    fn load(run: &'a Run) -> Result<Self, AppError> {
        Self::read(run, record::shown)
    }

    fn read(
        run: &'a Run,
        records: fn(&Connection, &str) -> rusqlite::Result<Vec<Record>>,
    ) -> Result<Self, AppError> {
        let address = run.known_address().unwrap_or_default().to_lowercase();
        let today: String = run.local(run.now()).chars().take(10).collect();
        let failed = run
            .db(store::outbox)?
            .into_iter()
            .filter(|e| e.kind == Kind::Send && matches!(e.state, Phase::Failed | Phase::Held))
            .map(|e| e.target)
            .collect();
        let mut held: HashMap<String, Vec<Letter>> = HashMap::new();
        for letter in run.db(store::heads)? {
            held.entry(letter.thread.clone()).or_default().push(letter);
        }
        held.retain(|_, letters| !letters.iter().all(|l| l.has("TRASH")));
        run.db(|db| {
            if !address.is_empty() {
                folders::start(db, &address)?;
                place::settle(db, &address, &today)?;
            }
            let records = records(db, &address)?
                .into_iter()
                .map(|r| (r.thread.clone(), r))
                .collect();
            let mut shelf = Shelf {
                run,
                sorted: record::sorting(db, &address)?,
                folders: folders::all(db, &address)?,
                things: things(db, &address)?,
                ignored: record::ignored(db, &address)?,
                seen: record::flags(db, &address, "seen:")?,
                records,
                held,
                failed,
                today: today.clone(),
                address: address.clone(),
                older: HashSet::new(),
            };
            shelf.older = shelf.superseded();
            Ok(shelf)
        })
    }

    fn record(&self, thread: &str) -> Option<&Record> {
        self.records.get(thread)
    }

    /// When the newest mail of a conversation came, in seconds.
    fn at(&self, thread: &str) -> i64 {
        self.held
            .get(thread)
            .and_then(|l| l.last())
            .map(|l| l.at.div_euclid(1000))
            .or_else(|| self.record(thread).map(|r| r.at))
            .unwrap_or(0)
    }

    /// Every conversation that is held or recorded and not out of sight, newest first; with
    /// `group`, those of one thing as one.
    fn units(&self, group: bool) -> Vec<Unit> {
        let gone = self
            .records
            .values()
            .filter(|r| !r.trashed && !self.held.contains_key(&r.thread))
            .map(|r| r.thread.as_str())
            .filter(|_| self.sorted);
        let mut threads: Vec<&str> = self.held.keys().map(String::as_str).chain(gone).collect();
        threads.sort_by_key(|t| (self.at(t), *t));
        let mut units: Vec<Unit> = Vec::new();
        let mut of_thing: HashMap<&str, usize> = HashMap::new();
        for thread in threads {
            let thing = self
                .record(thread)
                .and_then(|r| r.thing.as_deref())
                .filter(|t| group && self.sorted && self.things.contains_key(*t));
            if let Some(thing) = thing {
                if let Some(&at) = of_thing.get(thing) {
                    units[at].threads.push(thread.into());
                    continue;
                }
                of_thing.insert(thing, units.len());
            }
            units.push(Unit {
                thing: thing.map(Into::into),
                threads: vec![thread.into()],
                at: 0,
                section: None,
                held: false,
            });
        }
        // Worked out once: every section and every sort asks.
        for unit in &mut units {
            unit.at = unit.threads.iter().map(|t| self.at(t)).max().unwrap_or(0);
            unit.held = unit.threads.iter().any(|t| self.held.contains_key(t));
            unit.section = self
                .record(self.lead(unit))
                .filter(|_| self.sorted)
                .and_then(|r| r.section.as_deref())
                .and_then(|s| folders::place(&self.folders, s))
                .map(String::from);
        }
        units.sort_by(|a, b| (b.at, b.id()).cmp(&(a.at, a.id())));
        units
    }

    /// The member whose words the row shows: the newest.
    fn lead<'u>(&self, unit: &'u Unit) -> &'u str {
        unit.threads
            .iter()
            .max_by_key(|t| self.at(t))
            .map_or("", String::as_str)
    }

    fn is_ignored(&self, record: &Record) -> bool {
        let company = company(record).to_lowercase();
        self.ignored.contains(&company)
    }

    /// What a record still asks of the user. Money of a bill stays owed after its day; the rest
    /// passes.
    fn open_need<'r>(&self, record: &'r Record) -> Option<&'r Need> {
        let need = record.need.as_ref()?;
        (!record.done
            && !record.dropped
            && !record.trashed
            && !self.passed(record, need)
            && !self.older.contains(&record.thread)
            && self
                .seen
                .get(&record.thread)
                .is_none_or(|s| *s != record::text(need))
            && !self.is_ignored(record))
        .then_some(need)
    }

    /// Whether every held mail of a conversation has been read by the user.
    fn opened(&self, thread: &str) -> bool {
        self.held
            .get(thread)
            .is_some_and(|l| !l.iter().any(|l| l.has("UNREAD")))
    }

    /// Of several needs of one sort of mail from one sender, all but the newest. Bills, orders
    /// and applications are each their own.
    fn superseded(&self) -> HashSet<String> {
        let mut newest: HashMap<(&str, &str), &Record> = HashMap::new();
        let mut older = HashSet::new();
        for r in self.records.values() {
            // What has a day of its own, such as a bill or a test, stands for itself.
            let dated = r.need.as_ref().is_some_and(|n| n.by.is_some());
            let own = dated
                || r.thing.is_some()
                || r.section.as_deref().is_some_and(|s| {
                    ["banking/to-pay", "jobs/applications"].contains(&s)
                        || s.starts_with("shopping/")
                });
            // One in the trash stands for nothing.
            if own || r.trashed || r.need.is_none() || r.sender.is_empty() || r.sort.is_empty() {
                continue;
            }
            let sort = (r.sender.as_str(), r.sort.as_str());
            let Some(other) = newest.insert(sort, r) else {
                continue;
            };
            if (other.at, &other.thread) > (r.at, &r.thread) {
                newest.insert(sort, other);
                older.insert(r.thread.clone());
            } else {
                older.insert(other.thread.clone());
            }
        }
        older
    }

    /// Whether the time of a need is over.
    fn passed(&self, record: &Record, need: &Need) -> bool {
        let Some(today) = Date::parse(&self.today).map(Date::days) else {
            return false;
        };
        let by = need.by.as_deref().and_then(Date::parse).map(Date::days);
        let age = Date::parse(&self.run.local(record.at)).map_or(0, |d| today - d.days());
        let section = record.section.as_deref();
        let said = format!("{} {}", record.headline, need.say).to_lowercase();
        let failed = ["fail", "declin"].iter().any(|w| said.contains(w));
        let signin = section == Some("accounts/signins");
        // A bill or a payment that failed; other money is a warning.
        let bill = need.why == "money"
            && !signin
            && (section == Some("banking/to-pay") || by.is_some() || failed);
        if bill {
            let chased = if said.contains("overdue") {
                OVERDUE
            } else {
                OWED
            };
            return by.is_some_and(|by| today - by > chased);
        }
        // News that was opened, or read in Gmail, is known.
        if need.why == "news" && !signin && self.opened(&record.thread) {
            return true;
        }
        if by.is_some_and(|by| by < today) {
            return true;
        }
        match need.why.as_str() {
            _ if signin => age > NEWS,
            "news" | "money" => age > NEWS,
            _ => by.is_none() && age > UNDATED,
        }
    }

    fn need(&self, unit: &Unit) -> Option<&Need> {
        if !self.sorted {
            return None;
        }
        unit.threads
            .iter()
            .filter_map(|t| self.open_need(self.record(t)?))
            .min_by_key(|n| (n.by.is_none(), n.by.clone()))
    }

    fn any(&self, unit: &Unit, label: &str) -> bool {
        unit.threads
            .iter()
            .filter_map(|t| self.held.get(t))
            .flatten()
            .any(|l| l.has(label))
    }

    fn unsent(&self, unit: &Unit) -> bool {
        unit.threads
            .iter()
            .filter_map(|t| self.held.get(t))
            .flatten()
            .any(|l| self.failed.contains(&l.id))
    }

    #[allow(clippy::too_many_lines)] // One field after another.
    fn item(&self, unit: &Unit) -> MailItem {
        let lead = self.lead(unit);
        let letters = self.held.get(lead).map_or(&[][..], Vec::as_slice);
        let record = self.record(lead).filter(|_| self.sorted);
        let thing = unit.thing.as_ref().and_then(|t| self.things.get(t));
        let all: Vec<&Letter> = unit
            .threads
            .iter()
            .filter_map(|t| self.held.get(t))
            .flatten()
            .collect();
        // A mail's own words stand in where nothing was read, and turn no writing around.
        let said = |text: Option<&String>, other: Option<&String>| {
            text.filter(|t| !t.is_empty())
                .or(other)
                .map(|t| t.chars().filter(|&c| !turns(c)).collect::<String>())
                .unwrap_or_default()
        };
        let headline = said(
            record.map(|r| &r.headline),
            letters.first().map(|l| &l.head.subject),
        );
        // Under a line that was recorded stands what was recorded, never the start of the mail.
        let line = record.filter(|r| !r.headline.is_empty());
        let detail = match line {
            Some(r) => said(Some(&r.detail), None),
            None => said(None, letters.last().map(|l| &l.head.snippet)),
        };
        let who = record.map(|r| r.who.clone()).filter(|w| !w.is_empty());
        let who = who.unwrap_or_else(|| views::who(letters, &self.address));
        let domain = place::sort_of(letters, &self.address)
            .and_then(|(sender, _)| sender.rsplit_once('@').map(|(_, d)| d.to_string()))
            .or_else(|| self.record(lead).map(|r| r.domain.clone()))
            .unwrap_or_default();
        let need = self.need(unit).cloned();
        let amount = record.and_then(|r| fact(r, "amount")).map(String::from);
        let section = unit.section.clone();
        let code = record
            .filter(|r| {
                // A parcel on its way carries the password its delivery asks for.
                let good = match section.as_deref() {
                    Some(s) if folders::holds_codes(&self.folders, s) => CODE_GOOD,
                    Some("shopping/arriving") if r.state != "delivered" => PARCEL_GOOD,
                    _ => return false,
                };
                self.run.now() - r.at <= good
            })
            .and_then(|r| fact(r, "code"))
            .map(String::from);
        let big = |over: &str, big: &str, tone: &str| MailBig {
            over: over.into(),
            big: big.into(),
            under: detail.clone(),
            tone: tone.into(),
        };
        let money = need
            .as_ref()
            .filter(|n| n.why == "money")
            .zip(amount.as_deref());
        let large = if let Some(code) = &code {
            Some(big(&headline, code, "none"))
        } else if let Some((n, amount)) = money {
            Some(big(&n.say, amount, "wait"))
        } else if let Some((r, amount)) = record.zip(amount.as_deref()).filter(|(_, _)| {
            matches!(
                section.as_deref(),
                Some("banking/payments" | "banking/statements")
            )
        }) {
            match r.direction.as_str() {
                "out" => Some(big("Paid", amount, "ok")),
                "in" => Some(big("Received", amount, "ok")),
                _ => Some(big("Amount", amount, "none")),
            }
        } else {
            record
                .and_then(|r| self.when(r, section.as_deref(), need.as_ref()))
                .map(|(over, when)| {
                    let tone = if need.is_some() { "wait" } else { "none" };
                    big(&over, &when, tone)
                })
        };
        let facts = if thing.is_some() {
            self.facts_of(unit)
        } else {
            Vec::new()
        };
        let direction = record
            .map(|r| r.direction.clone())
            .filter(|d| !d.is_empty());
        let person = self.person(letters, section.as_deref(), need.as_ref());
        let members = || {
            unit.threads
                .iter()
                .filter_map(|t| self.record(t))
                .filter(|_| self.sorted)
        };
        MailItem {
            id: unit.id().into(),
            thing: unit.thing.clone(),
            who,
            domain,
            at: self.run.local(unit.at),
            unread: self.any(unit, "UNREAD"),
            starred: self.any(unit, "STARRED"),
            files: all.iter().any(|l| l.head.files.iter().any(|p| !p.inline)),
            count: count(all.len()),
            need,
            amount,
            big: large,
            steps: thing.map(steps).filter(|s| !s.is_empty()),
            state: thing
                .map(|t| t.state.clone())
                .or_else(|| record.map(|r| r.state.clone()))
                .unwrap_or_default(),
            code,
            place: section,
            done: members().next().is_some() && members().all(|r| r.done),
            dropped: members().next().is_some() && members().all(|r| r.dropped),
            unsent: self.unsent(unit),
            ignored: record.is_some_and(|r| self.is_ignored(r)),
            facts,
            direction,
            person,
            headline,
            detail,
        }
    }

    /// What is large beside a day that matters: what it is, and when. Nothing for what is past
    /// or has no day of its own.
    fn when(
        &self,
        r: &Record,
        section: Option<&str>,
        need: Option<&Need>,
    ) -> Option<(String, String)> {
        let day = Date::parse(&r.moment)?;
        let today = Date::parse(&self.today)?;
        let away = day.days() - today.days();
        if away < 0 {
            return None;
        }
        let words = format!("{} {}", r.headline, r.detail).to_lowercase();
        let says = |w: &str| words.contains(w);
        let over = match section {
            _ if says("interview") => "Interview".to_string(),
            _ if says("appointment") || says("check-up") => "Appointment".to_string(),
            Some("shopping/arriving") => "Arrives".to_string(),
            Some("travel/coming") => "Coming up".to_string(),
            _ => match (need?, away) {
                (_, 0) => "Due today".to_string(),
                (_, 1) => "Due tomorrow".to_string(),
                (_, n) => format!("Due in {n} days"),
            },
        };
        let mut when = match away {
            0 => "Today".to_string(),
            1 => "Tomorrow".to_string(),
            _ => {
                let weekday: String = WEEKDAYS[day.weekday()].chars().take(3).collect();
                format!("{weekday} {}", day.short())
            }
        };
        if let Some(time) = r.moment.get(11..) {
            let (from, to) = time.split_once('/').unwrap_or((time, ""));
            when = format!("{when}, {from}");
            if !to.is_empty() {
                when = format!("{when} to {to}");
            }
        }
        Some((over, when))
    }

    /// What the mails of a thing say of it, the newest first to speak of each.
    fn facts_of(&self, unit: &Unit) -> Vec<(String, String)> {
        let mut records: Vec<&Record> = unit
            .threads
            .iter()
            .filter_map(|t| self.record(t))
            .filter(|_| self.sorted)
            .collect();
        records.sort_by_key(|r| Reverse(r.at));
        let mut out: Vec<(String, String)> = Vec::new();
        let title = records
            .iter()
            .filter_map(|r| r.application.as_ref())
            .find(|a| !a.title.is_empty())
            .map(|a| ("Job title".to_string(), a.title.clone()));
        let said = records.iter().flat_map(|r| r.facts.iter().cloned());
        for (label, value) in title.into_iter().chain(said) {
            let known = out.iter().any(|(l, _)| l.eq_ignore_ascii_case(&label));
            if !known && !label.eq_ignore_ascii_case("code") {
                out.push((label, value));
            }
        }
        out
    }

    /// Whether a person wrote a conversation, as far as its mail shows.
    fn person(&self, letters: &[Letter], section: Option<&str>, need: Option<&Need>) -> bool {
        let Some(mail) = place::theirs(letters, &self.address) else {
            return false;
        };
        if mail.head.bulk {
            return false;
        }
        let address = mail.head.from.address.to_lowercase();
        let (local, domain) = address.split_once('@').unwrap_or((&address, ""));
        let role = [
            "no-reply", "noreply", "info", "alerts", "news", "support", "team", "hello", "jobs",
        ]
        .contains(&local);
        // `priya.nair@` for Priya, and not `copperleaf@copperleaf.example`.
        let name = mail.head.from.name.to_lowercase();
        let first = name.split([' ', ',']).next().unwrap_or_default();
        let named = first.len() > 2 && local.contains(first) && !domain.contains(first);
        section == Some("people")
            || need.is_some_and(|n| n.why == "person")
            || !role && (icons::free(domain) || named)
    }

    fn items(&self, units: &[&Unit], most: usize) -> (Vec<MailItem>, u32) {
        let items = units.iter().take(most).map(|u| self.item(u)).collect();
        (items, count(units.len().saturating_sub(most)))
    }

    /// Conversations not read in their newest state.
    fn left(&self) -> u32 {
        let left = self.held.iter().filter(|(thread, letters)| {
            // The user's own alone are never read.
            let theirs =
                place::theirs(letters, &self.address).is_some_and(|l| !l.id.starts_with("local-"));
            let newest = letters.iter().rev().find(|l| !l.id.starts_with("local-"));
            theirs
                && newest
                    .is_some_and(|newest| self.record(thread).is_none_or(|r| r.mail != newest.id))
        });
        count(left.count())
    }

    /// What is in the inbox and lies in no folder, apart from needs: what was read and could not
    /// be placed or is held in doubt, and what is still to be read. Nothing else of the inbox is
    /// anywhere but in a folder, so none of it is out of sight, however old.
    fn loose<'u>(&self, units: &'u [Unit], needs: &[&Unit]) -> (Vec<&'u Unit>, Vec<&'u Unit>) {
        let read = |u: &Unit| {
            let lead = self.lead(u);
            let record = self.record(lead);
            // The user's own alone are never read.
            let theirs = self
                .held
                .get(lead)
                .and_then(|l| place::theirs(l, &self.address));
            !self.sorted || theirs.is_none() || record.is_some_and(|r| !r.mail.is_empty())
        };
        units
            .iter()
            .filter(|u| {
                self.any(u, "INBOX")
                    && u.section.is_none()
                    && !needs.iter().any(|n| n.id() == u.id())
            })
            .partition(|u| read(u))
    }

    /// How many hidden folders and sections hold mail.
    fn hidden(&self, units: &[Unit]) -> u32 {
        if !self.sorted {
            return 0;
        }
        let holds = |id: &str| !Self::within(units, id).is_empty();
        let folders = self
            .top()
            .filter(|f| f.hidden && (holds(&f.id) || self.sections(&f.id).any(|s| holds(&s.id))));
        let sections = self
            .top()
            .flat_map(|f| self.sections(&f.id))
            .filter(|s| s.hidden && holds(&s.id));
        count(folders.count() + sections.count())
    }

    /// The units of a section that hold mail.
    fn within<'u>(units: &'u [Unit], section: &str) -> Vec<&'u Unit> {
        units
            .iter()
            .filter(|u| u.held && u.section.as_deref() == Some(section))
            .collect()
    }

    fn top(&self) -> impl Iterator<Item = &Folder> {
        self.folders
            .iter()
            .filter(|f| f.parent.is_empty() && f.merged.is_none())
    }

    fn sections<'s>(&'s self, folder: &'s str) -> impl Iterator<Item = &'s Folder> {
        self.folders
            .iter()
            .filter(move |f| f.parent == folder && f.merged.is_none())
    }

    /// Whether nothing of it is in the inbox any more.
    fn away(&self, unit: &Unit) -> bool {
        !self.any(unit, "INBOX")
    }

    fn fresh(&self, units: &[&Unit]) -> u32 {
        let new = |u: &&&Unit| self.any(u, "UNREAD") && !self.away(u);
        count(units.iter().filter(new).count())
    }

    fn folder(&self, units: &[Unit], folder: &Folder) -> MailFolder {
        let mut all = Self::within(units, &folder.id);
        let sections: Vec<MailSection> = self
            .sections(&folder.id)
            .map(|s| {
                let within = Self::within(units, &s.id);
                let section = MailSection {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    about: s.about.clone(),
                    form: s.form.clone(),
                    folded: s.folded,
                    hidden: s.hidden,
                    count: count(within.len()),
                    fresh: self.fresh(&within),
                };
                all.extend(within);
                section
            })
            .collect();
        all.sort_by_key(|u| Reverse(u.at));
        let mut senders: Vec<MailSender> = Vec::new();
        for unit in all.iter().filter(|u| u.at > self.run.now() - WEEK) {
            let item = self.item(unit);
            if senders.len() < 6 && !senders.iter().any(|s| s.who == item.who) {
                senders.push(MailSender {
                    who: item.who,
                    domain: item.domain,
                });
            }
        }
        MailFolder {
            id: folder.id.clone(),
            name: folder.name.clone(),
            about: folder.about.clone(),
            icon: folder.icon.clone(),
            form: folder.form.clone(),
            folded: folder.folded,
            hidden: folder.hidden,
            count: count(all.len()),
            fresh: self.fresh(&all),
            line: digest::line(self, &folder.id, &all),
            senders,
            sections,
        }
    }

    /// What needs the user: what was not sent first, then soonest first.
    fn needs<'u>(&self, units: &'u [Unit]) -> Vec<&'u Unit> {
        let mut needs: Vec<&Unit> = units
            .iter()
            .filter(|u| self.unsent(u) || self.need(u).is_some())
            .collect();
        needs.sort_by_key(|u| {
            let by = self.need(u).and_then(|n| n.by.clone());
            (!self.unsent(u), by.is_none(), by)
        });
        needs
    }
}

pub(crate) fn overview(run: &Run) -> Result<MailOverview, AppError> {
    let shelf = Shelf::load(run)?;
    let units = shelf.units(true);
    let folders = if shelf.sorted {
        shelf.top().map(|f| shelf.folder(&units, f)).collect()
    } else {
        Vec::new()
    };
    Ok(MailOverview {
        mailbox: views::mailbox(run)?,
        sorting: MailSorted {
            not_started: not_started(run, &shelf.address)?,
            turned_off: turned_off(run, &shelf.address)?,
            on: shelf.sorted,
            left: shelf.left(),
        },
        needs: count(shelf.needs(&units).len()),
        folders,
        reading: reading(run)?,
    })
}

fn not_started(run: &Run, address: &str) -> Result<bool, AppError> {
    run.db(|db| Ok(record::flag(db, address, read::STARTED)?.is_none()))
}

/// What Home shows while sorting is on: what needs the user, and what is coming.
pub(crate) fn home(run: &Run) -> Result<Option<HomeContribution>, AppError> {
    let shelf = Shelf::load(run)?;
    if !shelf.sorted {
        return Ok(None);
    }
    let units = shelf.units(true);
    let mut needs: Vec<&Unit> = shelf.needs(&units);
    needs.sort_by_key(|u| Reverse(u.at));
    let newest: Vec<MailItem> = needs.iter().take(3).map(|u| shelf.item(u)).collect();
    let names: Vec<&str> = newest.iter().map(|i| i.who.as_str()).collect();
    let detail = match needs.len() {
        0 => "Nothing needs you.".into(),
        n if n > 3 => format!("From {} and {} more", names.join(", "), n - 3),
        _ => format!("From {}", names.join(", ")),
    };
    let today = Date::parse(&shelf.today).map_or(0, Date::days);
    let mut coming: Vec<ComingUp> = needs
        .iter()
        .filter_map(|u| {
            let date = Date::parse(shelf.need(u)?.by.as_deref()?)?;
            (0..=14).contains(&(date.days() - today)).then(|| ComingUp {
                date: date.iso(),
                title: shelf.item(u).headline,
                item: Some(ItemRef::new("mail", u.id())),
            })
        })
        .collect();
    coming.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(Some(HomeContribution {
        figures: vec![Figure {
            value: needs.len().to_string(),
            unit: "need you".into(),
            detail: Some(detail),
            bar: None,
            link: None,
        }],
        fresh: Some((
            "Needs you".into(),
            newest
                .iter()
                .zip(&needs)
                .map(|(i, unit)| FreshRow {
                    item: ItemRef::new("mail", i.id.as_str()),
                    title: i.who.clone(),
                    subtitle: i.headline.clone(),
                    when: views::when(run, unit.at),
                })
                .collect(),
        )),
        coming_up: coming,
        ..HomeContribution::default()
    }))
}

fn turned_off(run: &Run, address: &str) -> Result<bool, AppError> {
    run.db(|db| Ok(record::flag(db, address, "sorting")?.as_deref() == Some("off")))
}

/// How long reading what is left takes at the pace so far.
fn minutes((requests, mails, seconds): (u32, u32, f64), left: u32) -> Option<u32> {
    if requests < 2 || mails == 0 {
        return None;
    }
    let minutes = (f64::from(left) * seconds / f64::from(mails) / 60.0).ceil();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Small and above zero.
    Some(minutes.clamp(0.0, 100_000.0) as u32)
}

/// Whether AI reads now.
fn reading(run: &Run) -> Result<MailReading, AppError> {
    if !read::switched_on(run, "reading") {
        return Ok(MailReading::Off);
    }
    if let Err(e) = run.ctx.ai().ready() {
        return Ok(MailReading::NoConnection { reason: e.message });
    }
    let now = run.now();
    if run.memory(|m| m.headers.left > 0 && m.headers.unanswered && !m.headers.overdue(now))? {
        return Ok(MailReading::WaitingForGmail);
    }
    Ok(run
        .memory(|m| m.failing.clone())?
        .map_or(MailReading::On, |reason| MailReading::Failing { reason }))
}

pub(crate) fn inbox(run: &Run) -> Result<MailInbox, AppError> {
    let shelf = Shelf::load(run)?;
    let units = shelf.units(true);
    let needs = shelf.needs(&units);
    let (unsure, pending) = shelf.loose(&units, &needs);
    let (unsure, more) = shelf.items(&unsure, UNSURE);
    let newest = shelf.items(&pending, NEWEST).0;
    let (mut waiting, mut unread_yet, mut unsorted, mut unsorted_yet) =
        (0, Vec::new(), 0, Vec::new());
    if reads(run, &shelf.address)? {
        (waiting, unread_yet) = (count(pending.len()), newest);
    } else {
        (unsorted, unsorted_yet) = (count(pending.len()), newest);
    }
    Ok(MailInbox {
        waiting,
        unread_yet,
        unsorted,
        unsorted_yet,
        hidden: shelf.hidden(&units),
        needs: needs.iter().map(|u| shelf.item(u)).collect(),
        unsure,
        more,
    })
}

/// Whether AI reads what waits: it was let start, and can.
fn reads(run: &Run, address: &str) -> Result<bool, AppError> {
    Ok(!not_started(run, address)?
        && matches!(
            reading(run)?,
            MailReading::On | MailReading::WaitingForGmail | MailReading::Failing { .. }
        ))
}

pub(crate) fn folder(run: &Run, input: &MailFolderInput) -> Result<MailFolderView, AppError> {
    let (id, archived_of) = (input.id.as_str(), input.archived.as_deref());
    let before = input.before.as_deref().and_then(|b| {
        let (at, id) = b.split_once(':')?;
        Some((at.parse::<i64>().ok()?, id))
    });
    let shelf = Shelf::load(run)?;
    let Some(folder) = shelf.top().find(|f| f.id == id) else {
        return Err(AppError::not_found("There is no such folder."));
    };
    let units = shelf.units(true);
    let mut sections: Vec<&Folder> = shelf.sections(id).collect();
    if sections.is_empty() {
        sections.push(folder);
    }
    // One section, further down.
    if let Some(only) = &input.section {
        sections.retain(|s| s.id == *only);
    }
    Ok(MailFolderView {
        id: folder.id.clone(),
        name: folder.name.clone(),
        about: folder.about.clone(),
        sections: sections
            .into_iter()
            .map(|s| {
                let mut within = Shelf::within(&units, &s.id);
                let mut archived = 0;
                // What is paid, bought or followed is shown whole, archived or not.
                if matches!(s.form.as_str(), "mail" | "offer" | "code") {
                    let wanted = archived_of == Some(s.id.as_str());
                    archived = count(within.iter().filter(|u| shelf.away(u)).count());
                    within.retain(|u| shelf.away(u) == wanted);
                }
                if input.section.is_some()
                    && let Some(before) = before
                {
                    within.retain(|u| (u.at, u.id()) < before);
                }
                let (items, more) = shelf.items(&within, SECTION);
                let next = within
                    .get(..SECTION)
                    .and_then(|page| page.last())
                    .filter(|_| more > 0)
                    .map(|u| format!("{}:{}", u.at, u.id()));
                MailSectionItems {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    about: s.about.clone(),
                    form: s.form.clone(),
                    folded: s.folded,
                    items,
                    more,
                    next,
                    archived,
                }
            })
            .collect(),
    })
}

/// A page of the conversations of a place, newest first.
pub(crate) fn list(
    run: &Run,
    place: &str,
    before: Option<&str>,
) -> Result<(Vec<MailItem>, Option<String>), AppError> {
    let shelf = Shelf::load(run)?;
    let label = match place {
        "unread" => Some("UNREAD"),
        "starred" => Some("STARRED"),
        "sent" => Some("SENT"),
        _ => None,
    };
    let before = before.and_then(|b| {
        let (at, id) = b.split_once(':')?;
        Some((at.parse::<i64>().ok()?, id))
    });
    // What lies in no folder is listed as the inbox has it, things as one row.
    let loose = matches!(place, "waiting" | "unsorted" | "unsure");
    let units = shelf.units(loose);
    let chosen: Vec<&Unit> = if loose {
        let needs = shelf.needs(&units);
        let (unsure, pending) = shelf.loose(&units, &needs);
        match place {
            "unsure" => unsure,
            _ if reads(run, &shelf.address)? == (place == "waiting") => pending,
            _ => Vec::new(),
        }
    } else {
        units.iter().collect()
    };
    let mut matching = chosen
        .into_iter()
        .filter(|u| u.held)
        .filter(|u| label.is_none_or(|l| shelf.any(u, l)))
        .filter(|u| before.is_none_or(|before| (u.at, u.id()) < before));
    let page: Vec<&Unit> = matching.by_ref().take(PAGE).collect();
    let next = matching
        .next()
        .and(page.last())
        .map(|u| format!("{}:{}", u.at, u.id()));
    Ok((page.iter().map(|u| shelf.item(u)).collect(), next))
}

/// Every word must be somewhere in what is held or recorded of a conversation or thing.
pub(crate) fn search(run: &Run, text: &str) -> Result<MailSearch, AppError> {
    let shelf = Shelf::read(run, record::all)?;
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let units = shelf.units(true);
    if words.is_empty() {
        return Ok(MailSearch {
            items: Vec::new(),
            more: 0,
        });
    }
    // Read once: asked for each of thousands of conversations they would take a second.
    let said = run.db(|db| record::all_said(db, &shelf.address))?;
    let mut found = Vec::new();
    for unit in &units {
        let mut hay = String::new();
        for thread in &unit.threads {
            let letters = if shelf.held.contains_key(thread) {
                run.db(|db| store::thread(db, thread))?
            } else {
                Vec::new()
            };
            for letter in &letters {
                let head = &letter.head;
                let from = &head.from;
                for part in [&head.subject, &from.name, &from.address, &letter.body.text] {
                    hay.push_str(part);
                    hay.push('\n');
                }
            }
            if let Some(r) = shelf.record(thread).filter(|_| shelf.sorted) {
                for part in [&r.headline, &r.detail, &r.summary, &r.who, &r.reason] {
                    hay.push_str(part);
                    hay.push('\n');
                }
                for (_, value) in r
                    .facts
                    .iter()
                    .filter(|(l, _)| !l.eq_ignore_ascii_case("code"))
                {
                    hay.push_str(value);
                    hay.push('\n');
                }
            }
            for line in said
                .get(thread)
                .filter(|_| shelf.sorted)
                .into_iter()
                .flatten()
            {
                hay.push_str(line);
                hay.push('\n');
            }
        }
        let hay = hay.to_lowercase();
        if words.iter().all(|w| hay.contains(w.as_str())) {
            found.push(unit);
        }
    }
    let (items, more) = shelf.items(&found, FOUND);
    Ok(MailSearch { items, more })
}

/// How the sorting came out, shown before it is turned on.
pub(crate) fn sorting(run: &Run) -> Result<MailSorting, AppError> {
    let mut shelf = Shelf::load(run)?;
    let on = std::mem::replace(&mut shelf.sorted, true);
    let units = shelf.units(true);
    let folders = shelf
        .top()
        .map(|folder| {
            let mut within = Shelf::within(&units, &folder.id);
            for section in shelf.sections(&folder.id) {
                within.extend(Shelf::within(&units, &section.id));
            }
            within.sort_by_key(|u| Reverse(u.at));
            MailSortingFolder {
                id: folder.id.clone(),
                name: folder.name.clone(),
                count: count(within.len()),
                items: shelf.items(&within, 5).0,
            }
        })
        .collect();
    let unsure: Vec<&Unit> = units
        .iter()
        .filter(|u| {
            let read = shelf
                .record(shelf.lead(u))
                .is_some_and(|r| !r.mail.is_empty());
            u.held && u.section.is_none() && read && shelf.any(u, "INBOX")
        })
        .collect();
    let unsure_count = count(unsure.len());
    let (headers, pace) = run.memory(|m| (m.headers.clone(), m.pace))?;
    Ok(MailSorting {
        not_started: not_started(run, &shelf.address)?,
        turned_off: turned_off(run, &shelf.address)?,
        on,
        left: shelf.left(),
        folders,
        unsure: shelf.items(&unsure, 5).0,
        unsure_count,
        kept: run.db(|db| record::all_quiet(db, &shelf.address))?,
        reading: reading(run)?,
        checked: headers.total - headers.left.min(headers.total),
        total: headers.total,
        minutes_left: minutes(pace, shelf.left()),
        ai: MailAiUse {
            requests: run
                .meta("ai_requests")?
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
            usd: run.meta("ai_usd")?.and_then(|n| n.parse().ok()),
        },
    })
}

/// The rows of these conversations, newest first.
pub(crate) fn items_of(run: &Run, threads: &[String]) -> Result<Vec<MailItem>, AppError> {
    let shelf = Shelf::load(run)?;
    let units = shelf.units(true);
    Ok(units
        .iter()
        .filter(|u| u.threads.iter().any(|t| threads.contains(t)))
        .map(|u| shelf.item(u))
        .collect())
}

/// The conversations of a thing, oldest first; none when the id names none.
pub(crate) fn of_thing(run: &Run, id: &str) -> Result<Vec<String>, AppError> {
    let shelf = Shelf::load(run)?;
    let mut threads: Vec<String> = shelf
        .records
        .values()
        .filter(|r| !r.trashed && r.thing.as_deref() == Some(id))
        .map(|r| r.thread.clone())
        .collect();
    threads.sort_by_key(|t| (shelf.at(t), t.clone()));
    Ok(threads)
}

/// The record and the thing that go with a conversation.
pub(crate) fn beside(
    run: &Run,
    thread: &str,
) -> Result<(Option<MailRecord>, Option<MailThing>), AppError> {
    let mut shelf = Shelf::load(run)?;
    // One whose mail is gone is opened from a search.
    if !shelf.records.contains_key(thread)
        && let Some(r) = run.db(|db| record::one(db, &shelf.address, thread))?
    {
        shelf.records.insert(thread.into(), r);
    }
    let found = shelf.record(thread).filter(|r| shelf.sorted && !r.trashed);
    let Some(r) = found else {
        return Ok((None, None));
    };
    let (said, kept) = run.db(|db| {
        Ok((
            record::said(db, &shelf.address, thread)?,
            record::quiet(db, &shelf.address, &r.sender)?,
        ))
    })?;
    let ignored = shelf.is_ignored(r);
    let record = MailRecord {
        headline: r.headline.clone(),
        detail: r.detail.clone(),
        summary: r.summary.clone(),
        // A code is given only on the item, and only while it is good.
        facts: r
            .facts
            .iter()
            .filter(|(l, _)| !l.eq_ignore_ascii_case("code"))
            .cloned()
            .collect(),
        who: r.who.clone(),
        sender: r.sender.clone(),
        need: shelf.open_need(r).cloned(),
        state: r.state.clone(),
        place: r
            .section
            .as_deref()
            .and_then(|s| folders::place(&shelf.folders, s))
            .map(String::from),
        how: r.how.clone(),
        done: r.done,
        dropped: r.dropped,
        reason: r.reason.clone(),
        ignored,
        said,
        asking: talk::asking(run, thread)?,
        offer_ignore: r.offer.clone().filter(|_| !ignored),
        kept_from_ai: kept,
        unreadable: run.db(|db| {
            let key = format!("unreadable:{thread}");
            Ok(record::flag(db, &shelf.address, &key)?.is_some())
        })?,
        application: r.application.clone(),
        questions: if kept {
            Vec::new()
        } else {
            r.questions.clone()
        },
    };
    let thing = r.thing.as_ref().and_then(|id| {
        let thing = shelf.things.get(id)?;
        Some((id, thing))
    });
    let thing = match thing {
        Some((id, thing)) => Some(MailThing {
            id: id.clone(),
            kind: thing.kind.clone(),
            title: thing.title.clone(),
            who: thing.who.clone(),
            state: thing.state.clone(),
            steps: steps(thing),
            conversations: of_thing(run, id)?,
        }),
        None => None,
    };
    Ok((Some(record), thing))
}
