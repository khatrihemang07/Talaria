//! What Mail hands to a module the user allowed to follow replies: the records of mails about
//! job applications, never the mail itself. Which mails those are is decided here, by code, from
//! what the asker names. See ADR 0014.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, ItemRef, Note, OfferWork, Offered};

use crate::record::{self, Record};
use crate::run::Run;
use crate::service::Letter;
use crate::{codes, compose, icons, marks, read, store, views};

/// The offers' names in the manifest.
pub(crate) const ABOUT: &str = "about";
pub(crate) const PLACED: &str = "placed";
/// The most records handed over at once.
const MOST: usize = 100;
/// The folder whose sections a record is handed over from, and the one of them that is not.
const JOBS: &str = "jobs/";
const JUNK: &str = "jobs/junk";

/// Words that are in many addresses, so that a company of that name is not found in one.
const COMMON: [&str; 8] = [
    "mail", "com", "info", "team", "jobs", "careers", "hr", "noreply",
];

/// Services that write for many companies: that one wrote says nothing of which company it was
/// for, so something else has to.
const HIRING: [&str; 40] = [
    "ashbyhq.com",
    "bamboohr.com",
    "breezy.hr",
    "codesignal.com",
    "codility.com",
    "cutshort.io",
    "darwinbox.in",
    "foundit.in",
    "freshteam.com",
    "greenhouse.io",
    "greenhouse-mail.io",
    "hackerearth.com",
    "hackerrank.com",
    "hackerrankforwork.com",
    "hirist.tech",
    "icims.com",
    "indeed.com",
    "indeedemail.com",
    "instahyre.com",
    "internshala.com",
    "jobvite.com",
    "keka.com",
    "lever.co",
    "linkedin.com",
    "mettl.com",
    "myworkday.com",
    "myworkdayjobs.com",
    "naukri.com",
    "oraclecloud.com",
    "personio.com",
    "recruitee.com",
    "smartrecruiters.com",
    "successfactors.com",
    "successfactors.eu",
    "taleo.net",
    "teamtailor-mail.com",
    "teamtailor.com",
    "unstop.com",
    "wellfound.com",
    "workable.com",
];

/// What a company's name may end in that says nothing of which company it is.
const FORMS: [&str; 8] = [
    "inc", "ltd", "llc", "llp", "pvt", "private", "limited", "gmbh",
];

#[derive(Deserialize, Default)]
#[serde(default)]
struct Asked {
    companies: Vec<String>,
    /// Hosts of the sites the jobs were applied to.
    sites: Vec<String>,
    numbers: Vec<String>,
    /// Counted only for a mail of a hiring system.
    titles: Vec<String>,
    /// Conversations already known to be about one.
    threads: Vec<String>,
    /// Only what arrived from this moment on, in seconds since 1970.
    since: i64,
    /// And none that arrived after this one, to ask on where a page ended.
    before: Option<i64>,
}

#[derive(Serialize)]
struct Told {
    thread: String,
    mail: String,
    sender: String,
    subject: String,
    /// Seconds since 1970.
    at: i64,
    kind: &'static str,
    company: String,
    title: String,
    number: String,
    asks: Option<String>,
    by: Option<String>,
    sentence: String,
    /// Of the sender, for Activity only.
    #[serde(skip)]
    address: String,
}

#[derive(Deserialize)]
struct Placed {
    thread: String,
    job: Option<String>,
    #[serde(default)]
    state: Option<String>,
}

/// Why nothing of a mail has been read for anyone.
pub(crate) fn ready(run: &Run) -> Result<(), AppError> {
    let why = |why: &str| Err(AppError::new(ErrorCode::Prerequisite, why));
    let Some(address) = run.known_address().map(|a| a.to_lowercase()) else {
        return why("No Google account is connected in Mail.");
    };
    if run
        .db(|db| record::flag(db, &address, read::STARTED))?
        .is_none()
    {
        return why("Press Start in Mail first, so that your mail is read.");
    }
    Ok(())
}

/// Tells whoever follows replies that there may be something new for them.
pub(crate) fn news(run: &Run) {
    run.ctx.offers().news(ABOUT);
}

/// Lower case words, each between two spaces, so that only whole words are found in them.
fn words(text: &str) -> String {
    let mut out = String::from(" ");
    for word in text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        out.push_str(word);
        out.push(' ');
    }
    out
}

/// A company's name as it is looked for; empty when too short to mean anything.
fn name(company: &str) -> String {
    let said = words(company);
    let mut kept: Vec<&str> = said.split_whitespace().collect();
    while kept.len() > 1 && kept.last().is_some_and(|w| FORMS.contains(w)) {
        kept.pop();
    }
    let name = kept.join(" ");
    if name.chars().count() < 2 {
        String::new()
    } else {
        format!(" {name} ")
    }
}

/// Too short or too common a name to be looked for anywhere but in the record's own company.
fn weak(name: &str) -> bool {
    let name = name.trim();
    name.chars().filter(|c| c.is_alphanumeric()).count() < 4 || COMMON.contains(&name)
}

struct Wanted {
    companies: Vec<String>,
    domains: HashSet<String>,
    numbers: Vec<String>,
    titles: Vec<String>,
    threads: HashSet<String>,
}

impl Wanted {
    fn of(asked: &Asked) -> Self {
        let kept = |all: &[String], to: fn(&str) -> String| -> Vec<String> {
            all.iter().map(|s| to(s)).filter(|s| s.len() > 1).collect()
        };
        Self {
            companies: kept(&asked.companies, name),
            domains: asked
                .sites
                .iter()
                .filter_map(|site| icons::registrable(site))
                .filter(|domain| !icons::free(domain))
                .collect(),
            // One without a digit is no number, and a very short one is in every mail.
            numbers: asked
                .numbers
                .iter()
                .filter(|n| n.len() > 2 && n.chars().any(|c| c.is_ascii_digit()))
                .map(|n| words(n))
                .collect(),
            titles: kept(&asked.titles, words)
                .into_iter()
                .filter(|t| t.len() > 2)
                .collect(),
            threads: asked.threads.iter().cloned().collect(),
        }
    }

    fn matches(&self, record: &Record, letter: &Letter) -> bool {
        let Some(application) = &record.application else {
            return false;
        };
        if self.threads.contains(&record.thread) {
            return true;
        }
        let from = &letter.head.from;
        let subject = words(&letter.head.subject);
        let held = [
            words(&format!("{} {}", from.name, from.address)),
            subject.clone(),
            words(&application.company),
            words(&application.sentence),
        ];
        let company = self.companies.iter().any(|c| {
            if weak(c) {
                held[2].contains(c.as_str())
            } else {
                held.iter().any(|h| h.contains(c.as_str()))
            }
        });
        let number = self.numbers.iter().any(|n| {
            words(&application.number) == *n
                || subject.contains(n.as_str())
                || held[3].contains(n.as_str())
        });
        if company || number {
            return true;
        }
        let domain = from
            .address
            .rsplit_once('@')
            .and_then(|(_, d)| icons::registrable(d))
            .unwrap_or_default();
        if HIRING.contains(&domain.as_str()) {
            // One the record says is another company's is not taken by its title.
            let named = name(&application.company);
            let another = !named.is_empty()
                && !self
                    .companies
                    .iter()
                    .any(|c| c.contains(&named) || named.contains(c.as_str()));
            let title = words(&application.title);
            return !another
                && self
                    .titles
                    .iter()
                    .any(|t| title == *t || subject.contains(t.as_str()));
        }
        self.domains.contains(&domain)
    }
}

/// The mail a record was read from: the newest somebody else had sent by then.
fn read_from<'a>(letters: &'a [Letter], me: &str, record: &Record) -> Option<&'a Letter> {
    letters
        .iter()
        .rev()
        .find(|l| !l.mine(me) && !l.id.starts_with("local-") && l.at.div_euclid(1000) <= record.at)
}

/// Whether any mail the record was made from, up to the one it was read from, holds a code or a
/// sign-in link, or what could be one: its words may be in the record.
fn any_held(letters: &[Letter], me: &str, record: &Record) -> bool {
    letters
        .iter()
        .filter(|l| !l.mine(me) && l.at.div_euclid(1000) <= record.at)
        .any(|l| codes::look(&l.head.subject, &l.said()).is_some())
}

/// Without web addresses: any of them may be the key to an account.
fn bare(text: &str) -> String {
    codes::unlinked(text)
}

/// The records asked about, newest first, and whether there are more.
fn found(run: &Run, asked: &Asked) -> Result<(Vec<Told>, bool), AppError> {
    let Some(address) = run.known_address().map(|a| a.to_lowercase()) else {
        return Ok((Vec::new(), false));
    };
    let wanted = Wanted::of(asked);
    let mut told = run.db(|db| {
        let mut told = Vec::new();
        for record in record::all(db, &address)? {
            let section = record.section.as_deref().unwrap_or_default();
            // Where it lies decides, so that the user's move out of Jobs does.
            let in_jobs = section.starts_with(JOBS) && section != JUNK;
            if record.application.is_none() || record.trashed || !in_jobs {
                continue;
            }
            let letters = store::thread(db, &record.thread)?;
            let Some(letter) = read_from(&letters, &address, &record) else {
                continue;
            };
            let at = letter.at.div_euclid(1000);
            if at < asked.since
                || asked.before.is_some_and(|before| at > before)
                || letter.has(marks::TRASH)
                || letter.has("SPAM")
                || record::quiet(db, &address, &letter.head.from.address)?
                || any_held(&letters, &address, &record)
                || !wanted.matches(&record, letter)
            {
                continue;
            }
            let kind = read::heard(&record.state, record.need.as_ref(), section);
            let need = record
                .need
                .as_ref()
                .filter(|n| n.why == "job" || n.why == "person");
            let application = record.application.clone().unwrap_or_default();
            told.push(Told {
                thread: record.thread.clone(),
                mail: letter.id.clone(),
                sender: views::name_of(&letter.head.from).into_owned(),
                subject: codes::unlinked(&compose::one_line(&letter.head.subject)),
                at,
                kind,
                company: bare(&application.company),
                title: bare(&application.title),
                number: bare(&application.number),
                // Never a link, and without what could be a code, as Activity keeps a subject.
                asks: need.map(|n| codes::masked(&bare(&n.say))),
                by: need.and_then(|n| n.by.clone()),
                sentence: codes::masked(&bare(&application.sentence)),
                address: letter.head.from.address.clone(),
            });
        }
        Ok(told)
    })?;
    told.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.mail.cmp(&a.mail)));
    let more = told.len() > MOST;
    told.truncate(MOST);
    Ok((told, more))
}

/// The key of the mark that a mail was handed to `to`, so that it is recorded once.
fn mark(to: &str, mail: &str) -> String {
    format!("handed:{to}:{mail}")
}

/// Each mail is recorded as it is first handed over, by who sent it and its subject.
fn record_given(run: &Run, to: &str, given: &[(String, String, String)]) -> Result<(), AppError> {
    let address = run.known_address().unwrap_or_default().to_lowercase();
    // Oldest first, so that Activity has the newest on top.
    for (mail, thread, detail) in given.iter().rev() {
        let key = mark(to, mail);
        if run.db(|db| record::flag(db, &address, &key))?.is_some() {
            continue;
        }
        run.ctx.record(Note {
            kind: "handed".into(),
            title: format!("Handed a mail to {to}"),
            detail: detail.clone(),
            item: Some(ItemRef::new("mail", thread)),
            failed: false,
        })?;
        run.db(|db| record::set_flag(db, &address, &key, Some("yes")))?;
    }
    Ok(())
}

pub(crate) fn about(run: &Arc<Run>, to: &str, input: Value) -> Result<OfferWork, AppError> {
    ready(run)?;
    let asked: Asked = talaria_core::api::read(input)?;
    let (run, to) = (run.clone(), to.to_owned());
    Ok(Box::new(move || {
        let (told, more) = found(&run, &asked)?;
        let given: Vec<(String, String, String)> = told
            .iter()
            .map(|t| {
                let detail = format!("{}: {}", t.address, codes::masked(&t.subject));
                (t.mail.clone(), t.thread.clone(), detail)
            })
            .collect();
        Ok(Offered::new(
            json!({ "mails": told, "more": more }),
            move || record_given(&run, &to, &given),
        ))
    }))
}

/// What became of a conversation's mail: the job it is on, or none.
pub(crate) fn placed(run: &Arc<Run>, input: Value) -> Result<OfferWork, AppError> {
    let placed: Placed = talaria_core::api::read(input)?;
    let run = run.clone();
    Ok(Box::new(move || {
        Ok(Offered::new(json!({}), move || {
            let address = run.known_address().unwrap_or_default().to_lowercase();
            let value = placed
                .job
                .as_ref()
                .map(|job| format!("{job} {}", placed.state.as_deref().unwrap_or_default()));
            run.db(|db| {
                if record::one(db, &address, &placed.thread)?.is_none() {
                    return Ok(());
                }
                let key = format!("placed:{}", placed.thread);
                record::set_flag(db, &address, &key, value.as_deref())
            })
        }))
    }))
}
