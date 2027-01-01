//! What Mail hands to Transactions once the user allowed it: who sends statements, their statement
//! mails, and one file of one of them. Read from the mailbox at that moment, at Mail's pace, and
//! only read. A mail is written by strangers, so nothing is offered unless Google says it came from
//! the domain it names. See ADR 0019 and the last section of `docs/modules/mail.md`.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use talaria_core::{AppError, ErrorCode, Note, OfferWork, Offered, registered_domain};

use crate::run::Run;
use crate::service::{Fault, Letter, Part};
use crate::{codes, compose, files, handover, parse, quota};

/// The offer's name in the manifest.
pub(crate) const OFFER: &str = "statements";
/// What the subject of a statement mail says, whoever sends it. Words, never a bank's name.
const SUBJECTS: [&str; 10] = [
    "statement",
    "statements",
    "estatement",
    "estatements",
    "e-statement",
    "account statement",
    "card statement",
    "monthly statement",
    "credit card bill",
    "bill has been generated",
];
/// The endings of a file that can be a statement, and what Gmail may say each is. Banks often say
/// no more than "a file".
const KINDS: [(&str, &[&str]); 4] = [
    ("pdf", &["application/pdf", "application/x-pdf"]),
    (
        "xls",
        &[
            "application/vnd.ms-excel",
            "application/msexcel",
            "application/x-msexcel",
            "application/xls",
        ],
    ),
    (
        "xlsx",
        &[
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "application/vnd.ms-excel",
        ],
    ),
    (
        "csv",
        &[
            "text/csv",
            "text/plain",
            "text/x-csv",
            "text/comma-separated-values",
            "application/csv",
            "application/vnd.ms-excel",
        ],
    ),
];
const UNSAID: &str = "application/octet-stream";
/// The largest file handed over.
const BIGGEST: usize = 20 * 1024 * 1024;
/// The most mails with a file looked at to find who sends statements, the newest.
const LOOKED: usize = 600;
/// The most of those that have none: only to say who sends no more than a link.
const LINKS: usize = 100;
/// The most ids listed of either.
const LISTED: usize = 5000;
/// The most of them that only sorting put with the statements.
const SORTED: usize = 100;
/// The most mails answered at once.
const MOST: usize = 25;
/// The most addresses searched for at once.
const SENDERS: usize = 100;
/// How long an ask may take, in Mail's minutes. The first look goes through many mails; the others
/// are given up by the asker after three minutes.
const FIRST: u32 = 8;
const NEXT: u32 = 2;
/// How often a lost or busy answer is asked for again.
const TRIES: u32 = 3;
/// Mails with one of these labels are not received ones to hand over.
const OUT: [&str; 4] = ["TRASH", "SPAM", "DRAFT", "SENT"];
/// What Sorting calls the place of statements.
const PLACE: &str = "banking/statements";

/// What is searched for.
#[derive(Debug, Default, Clone)]
pub(crate) struct Wanted {
    /// Only from these; from anyone when there are none.
    pub senders: Vec<String>,
    /// Only from this moment on, in seconds since 1970.
    pub since: i64,
    /// Only mails with a file of a kind that is handed over.
    pub files: bool,
}

/// The search as Gmail takes it. Every address in it has been checked by `searchable`.
pub(crate) fn query(wanted: &Wanted) -> String {
    let subjects: Vec<String> = SUBJECTS
        .iter()
        .map(|s| {
            if s.contains([' ', '-']) {
                format!("subject:\"{s}\"")
            } else {
                format!("subject:{s}")
            }
        })
        .collect();
    let mut query = format!(
        "{{{}}} -from:me -in:trash -in:spam -in:drafts",
        subjects.join(" ")
    );
    if !wanted.senders.is_empty() {
        let from: Vec<String> = wanted.senders.iter().map(|a| format!("from:{a}")).collect();
        query = format!("{query} {{{}}}", from.join(" "));
    }
    if wanted.files {
        let names: Vec<String> = KINDS.iter().map(|k| format!("filename:{}", k.0)).collect();
        query = format!("{query} has:attachment {{{}}}", names.join(" "));
    }
    if wanted.since > 0 {
        query = format!("{query} after:{}", wanted.since - 1);
    }
    query
}

/// One mail as read for this, from its headers alone or whole.
#[derive(Debug, Clone, Default)]
pub(crate) struct Found {
    pub id: String,
    pub thread: String,
    /// When Gmail received it, in milliseconds since 1970.
    pub at: i64,
    pub labels: Vec<String>,
    /// Every `From` header, as written.
    pub from: Vec<String>,
    pub subject: String,
    /// The topmost `Authentication-Results`, the only one Google wrote.
    pub checks: String,
    /// The parts that have a file name; none when only the headers were read.
    pub parts: Vec<Part>,
}

/// A message as Gmail gives it, with `format=full` or only its headers.
pub(crate) fn found(message: &Value) -> Option<Found> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let payload = &message["payload"];
    let headers = |name: &'static str| {
        payload["headers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(move |h| {
                h["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .map(move |h| text(&h["value"]))
    };
    let mut parts = Vec::new();
    let mut left = vec![(payload, 0_u32)];
    while let Some((node, depth)) = left.pop() {
        let mime = text(&node["mimeType"]).to_ascii_lowercase();
        // A mail inside a mail is somebody else's, whoever passed it on.
        if mime.starts_with("message/") {
            continue;
        }
        if let Some(inner) = node["parts"].as_array() {
            if depth < 20 {
                left.extend(inner.iter().rev().map(|part| (part, depth + 1)));
            }
            continue;
        }
        let name = text(&node["filename"]);
        if name.is_empty() {
            continue;
        }
        let body = &node["body"];
        parts.push(Part {
            id: text(&node["partId"]),
            name: parse::words(&name),
            mime,
            size: u32::try_from(body["size"].as_u64().unwrap_or(0)).unwrap_or(u32::MAX),
            attachment: body["attachmentId"].as_str().map(Into::into),
            data: body["data"].as_str().map(Into::into),
            ..Part::default()
        });
    }
    Some(Found {
        id: message["id"].as_str().filter(|id| !id.is_empty())?.into(),
        thread: text(&message["threadId"]),
        at: message["internalDate"].as_str()?.parse().ok()?,
        labels: message["labelIds"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect(),
        from: headers("From").collect(),
        subject: compose::one_line(&parse::words(
            &headers("Subject").next().unwrap_or_default(),
        )),
        checks: headers("Authentication-Results").next().unwrap_or_default(),
        parts,
    })
}

/// The words of a subject, lower case, with a space around each.
fn spaced(text: &str) -> String {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    format!(" {} ", words.join(" "))
}

/// Whether a subject says it is a statement.
pub(crate) fn says(subject: &str) -> bool {
    let subject = spaced(subject);
    SUBJECTS.iter().any(|s| subject.contains(&spaced(s)))
}

/// Seconds before a mail that came is told of: Gmail's search, where Transactions' question ends
/// up, may not find it at once.
const SETTLED: i64 = 60;

/// Whether a mail looks like it brings a statement's file. Whose it is, is only looked at once it
/// is asked for.
pub(crate) fn brings(letter: &Letter) -> bool {
    !OUT.iter().any(|l| letter.has(l))
        && says(&letter.head.subject)
        && letter.head.files.iter().any(offered)
}

/// A statement came: that is said once Gmail finds it.
pub(crate) fn came(run: &Run) {
    let due = run.now() + SETTLED;
    let _ = run.memory(|m| m.statement_due = Some(due));
}

/// Says that there may be a new statement, when it is time.
pub(crate) fn news(run: &Run) {
    let now = run.now();
    let due = run.memory(|m| m.statement_due.take_if(|at| *at <= now));
    if due.is_ok_and(|due| due.is_some()) {
        run.ctx.offers().news(OFFER);
    }
}

/// An address that can be compared and searched for: plain letters, so that none passes for
/// another, and nothing a search would read as its own.
fn searchable(address: &str) -> bool {
    compose::is_address(address)
        && address.is_ascii()
        && !address.contains(['{', '}', '|', '*', '"'])
        && address
            .rsplit('@')
            .next()
            .is_some_and(|domain| !domain.split('.').any(|l| l.starts_with("xn--")))
}

struct Sender {
    /// The whole address, lower case.
    address: String,
    name: String,
}

/// Who a mail is from, when its `From` can be read in one way only.
fn sender(headers: &[String]) -> Option<Sender> {
    let [header] = headers else {
        return None;
    };
    let line = compose::one_line(header);
    let (name, address) = match line.split_once('<') {
        None => ("", line.as_str()),
        Some((name, rest)) => {
            let address = rest.strip_suffix('>')?;
            if address.contains(['<', '>']) || name.contains('>') {
                return None;
            }
            (name.trim(), address)
        }
    };
    let name = match name.strip_prefix('"').and_then(|n| n.strip_suffix('"')) {
        Some(inside) => {
            let inside = inside.replace("\\\\", "").replace("\\\"", "'");
            if inside.contains('"') {
                return None;
            }
            inside
        }
        // Bare, these would name a second sender.
        None if name.contains([',', ':', ';', '"']) => return None,
        None => name.to_string(),
    };
    let address = address.to_ascii_lowercase();
    if !searchable(&address) {
        return None;
    }
    let name = compose::one_line(&parse::words(&name));
    // A name that reads like an address could pass for the sender's, and is not shown. Some banks
    // write their own that way, so the mail is no less theirs.
    let name = if name.contains(['<', '>']) {
        String::new()
    } else {
        parse::display_name(&name, &address)
    };
    Some(Sender { address, name })
}

/// Whose a domain is: the organisation that registered it.
fn organisation(domain: &str) -> Option<String> {
    let registered = registered_domain(domain)?;
    // Endings under which each bank or firm registers its own.
    if registered == "bank.in" || registered == "fin.in" {
        let domain = domain.trim_end_matches('.').to_ascii_lowercase();
        let own = domain.strip_suffix(&format!(".{registered}"))?;
        return Some(format!("{}.{registered}", own.rsplit('.').next()?));
    }
    Some(registered)
}

/// A header without its comments and quoted values; `None` when it cannot be told where they end.
/// Google quotes a value with a sign like `/` or `=` in it, such as a signature or a return
/// address. Such a value is accepted whole and says nothing here; any other quote is not believed.
fn uncommented(header: &str) -> Option<String> {
    let mut depth = 0_u32;
    let mut out = String::new();
    let mut chars = header.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => return None,
            '"' => {
                if depth > 0 || !out.ends_with('=') {
                    return None;
                }
                loop {
                    match chars.next()? {
                        '"' => break,
                        c if c.is_ascii_graphic() && !matches!(c, ';' | '(' | ')' | '\\') => {}
                        _ => return None,
                    }
                }
                if !matches!(
                    chars.clone().next(),
                    None | Some(' ' | '\t' | '\r' | '\n' | ';')
                ) {
                    return None;
                }
                out.push('"');
            }
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                out.push(' ');
            }
            c if depth == 0 => out.push(if c.is_control() { ' ' } else { c }),
            _ => {}
        }
    }
    (depth == 0).then_some(out)
}

/// Whether Google says the mail came from the organisation of `domain`: DMARC passed, or, where it
/// says nothing against it, a DKIM signature of that organisation did.
fn genuine(checks: &str, domain: &str) -> bool {
    let Some(plain) = uncommented(checks) else {
        return false;
    };
    let Some(ours) = organisation(domain) else {
        return false;
    };
    let mut results = plain.split(';');
    let by = results
        .next()
        .and_then(|first| first.split_whitespace().next());
    if by != Some("mx.google.com") {
        return false;
    }
    let same = |other: &str| organisation(other).is_some_and(|o| o == ours);
    let (mut dmarc, mut signed) = (Vec::new(), false);
    for result in results {
        let words: Vec<&str> = result.split_whitespace().collect();
        let property = |name: &str| words.iter().find_map(|w| w.strip_prefix(name));
        for word in &words {
            if let Some(verdict) = word.strip_prefix("dmarc=") {
                let from = property("header.from=").is_some_and(same);
                dmarc.push((verdict, from));
            }
        }
        if words.first() == Some(&"dkim=pass") {
            let by = property("header.d=")
                .or_else(|| property("header.i=").and_then(|i| i.rsplit_once('@').map(|i| i.1)));
            signed |= by.is_some_and(same);
        }
    }
    match dmarc.as_slice() {
        [("pass", from)] => *from,
        [] => signed,
        [(verdict, _)] => *verdict != "fail" && signed,
        _ => false,
    }
}

/// Who a mail is from, if it is one that may be offered: received, not the user's own, and really
/// from where it says.
fn believed(mail: &Found, own: &str) -> Option<Sender> {
    if mail.labels.iter().any(|l| OUT.contains(&l.as_str())) {
        return None;
    }
    let sender = sender(&mail.from)?;
    let domain = sender.address.rsplit('@').next()?;
    (!sender.address.eq_ignore_ascii_case(own) && genuine(&mail.checks, domain)).then_some(sender)
}

/// Whether a mail can never be offered, whatever changes in the mailbox: it does not say from whom
/// it is, or Google does not, or it has no file of a kind that is handed over.
fn hopeless(mail: &Found) -> bool {
    let genuine = sender(&mail.from).is_some_and(|s| {
        let domain = s.address.rsplit('@').next();
        domain.is_some_and(|domain| genuine(&mail.checks, domain))
    });
    !genuine || !mail.parts.iter().any(offered)
}

/// The ending of a file that may be a statement, told by its name and what Gmail says it is.
fn kind(part: &Part) -> Option<&'static str> {
    let name = files::clean_name(&part.name);
    let (_, ending) = name.rsplit_once('.')?;
    let mime = part.mime.to_ascii_lowercase();
    KINDS
        .iter()
        .find(|(k, mimes)| {
            ending.eq_ignore_ascii_case(k) && (mime == UNSAID || mimes.contains(&mime.as_str()))
        })
        .map(|(k, _)| *k)
}

fn offered(part: &Part) -> bool {
    kind(part).is_some()
        && usize::try_from(part.size).is_ok_and(|size| size <= BIGGEST)
        && part.id.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Whether the content is of the kind the name says. A locked workbook is an old Office file, and
/// some banks name a table of text or HTML `.xls`.
fn is(kind: &str, bytes: &[u8]) -> bool {
    let zip = bytes.starts_with(b"PK\x03\x04");
    let office = bytes.starts_with(b"\xd0\xcf\x11\xe0");
    let pdf = bytes
        .get(..bytes.len().min(1024))
        .is_some_and(|start| start.windows(5).any(|w| w == b"%PDF-"));
    let wide = bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff");
    let text = !zip && !pdf && !office && (wide || !bytes.contains(&0));
    match kind {
        "pdf" => pdf,
        "xlsx" => zip || office,
        "xls" => office || zip || text,
        "csv" => text,
        _ => false,
    }
}

fn failed(run: &Run, fault: Fault) -> AppError {
    let code = if fault == Fault::SignedOut {
        run.signed_out();
        ErrorCode::Prerequisite
    } else {
        ErrorCode::Io
    };
    AppError::new(code, fault.reason())
}

/// A record of sorting's that puts a mail with the statements.
struct Sorted {
    thread: String,
    mail: String,
    sender: String,
    /// Seconds since 1970.
    at: i64,
}

/// What asking for one mail came to.
enum Seen {
    /// Time was up, so it was not asked for.
    Late,
    /// There is none of this id.
    Gone,
    Mail(Box<Found>),
}

/// One ask under way, with no lock held.
struct Look<'a> {
    run: &'a Run,
    /// When it answers with what it has.
    by: Instant,
    /// Something was not asked for because time was up.
    late: Cell<bool>,
    /// A search found more than were to be listed.
    cut: Cell<bool>,
    /// It asks nothing while mails or a file are asked for: both share Gmail's allowance, and a
    /// search taking a little at a time would leave no room for a whole mail.
    steps_aside: bool,
}

impl<'a> Look<'a> {
    fn new(run: &'a Run, minutes: u32) -> Self {
        let by = Instant::now() + run.setup.pace.minute * minutes;
        let (late, cut) = (Cell::new(false), Cell::new(false));
        Self {
            run,
            by,
            late,
            cut,
            steps_aside: false,
        }
    }

    /// Asks the mailbox once there is room for `units`; `None` when time is up.
    fn call<T>(
        &self,
        units: u32,
        ask: impl Fn() -> Result<T, Fault>,
    ) -> Result<Option<T>, AppError> {
        let mut tries = 0;
        loop {
            if self.run.stopped() {
                return Err(AppError::validation("Mail is turned off."));
            }
            let wait = if self.steps_aside && self.run.checking() {
                Duration::from_millis(100)
            } else {
                self.run.service.room_for(units)
            };
            if Instant::now() + wait >= self.by {
                self.late.set(true);
                return Ok(None);
            }
            if !wait.is_zero() {
                thread::sleep(wait.min(Duration::from_millis(100)));
                continue;
            }
            match ask() {
                Ok(answer) => return Ok(Some(answer)),
                // The meter now knows how long to wait.
                Err(Fault::TooFast) => thread::sleep(self.run.setup.pace.retry),
                Err(Fault::Offline | Fault::Busy) if tries < TRIES => {
                    tries += 1;
                    thread::sleep(self.run.setup.pace.retry);
                }
                Err(fault) => return Err(failed(self.run, fault)),
            }
        }
    }

    /// Why nothing could be looked at in the time there was.
    fn too_late(&self) -> AppError {
        failed(self.run, Fault::TooFast)
    }

    /// The ids found, newest first, at most `most`.
    fn ids(&self, wanted: &Wanted, most: usize) -> Result<Vec<String>, AppError> {
        let mut ids = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let cost = quota::cost("messages", false);
            let listed = self.call(cost, || {
                self.run.service.statement_ids(wanted, page.as_deref())
            })?;
            let Some((found, next)) = listed else {
                return Ok(ids);
            };
            ids.extend(found);
            page = next;
            if page.is_none() || ids.len() >= most {
                if page.is_some() || ids.len() > most {
                    self.cut.set(true);
                }
                ids.truncate(most);
                return Ok(ids);
            }
        }
    }

    fn mail(&self, id: &str, whole: bool) -> Result<Seen, AppError> {
        let path = if whole {
            "messages/x"
        } else {
            "messages/x?format=metadata"
        };
        let seen = self.call(quota::cost(path, false), || {
            self.run.service.statement_mail(id, whole)
        })?;
        Ok(match seen {
            None => Seen::Late,
            Some(None) => Seen::Gone,
            Some(Some(mail)) => Seen::Mail(Box::new(mail)),
        })
    }

    /// What sorting put with the statements, the newest first.
    fn sorted(&self) -> Result<Vec<Sorted>, AppError> {
        let address = self.run.service.address().unwrap_or_default();
        self.run.db(|db| {
            let mut statement = db.prepare(
                "SELECT thread, mail, sender, at FROM rec.record WHERE address = ?1 \
                 AND section = ?2 AND trashed = 0 AND mail <> '' ORDER BY at DESC",
            )?;
            let rows = statement.query_map([address.as_str(), PLACE], |r| {
                Ok(Sorted {
                    thread: r.get(0)?,
                    mail: r.get(1)?,
                    sender: r.get(2)?,
                    at: r.get(3)?,
                })
            })?;
            rows.collect()
        })
    }

    fn own(&self) -> String {
        self.run.service.address().unwrap_or_default()
    }
}

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
enum Asked {
    Senders {
        #[serde(default)]
        since: i64,
    },
    Mails {
        senders: Vec<String>,
        #[serde(default)]
        since: i64,
        #[serde(default)]
        skip: Vec<String>,
    },
    File {
        id: String,
        part: String,
        senders: Vec<String>,
    },
}

/// The addresses asked for that can be searched, lower case.
fn approved(senders: &[String]) -> Vec<String> {
    let all: BTreeSet<String> = senders
        .iter()
        .map(|a| a.to_ascii_lowercase())
        .filter(|a| searchable(a))
        .collect();
    all.into_iter().take(SENDERS).collect()
}

#[derive(Serialize)]
struct Correspondent {
    address: String,
    name: String,
    mails: u32,
    without_file: u32,
    from: String,
    to: String,
    subject: String,
    /// Of the oldest and newest mail, in milliseconds.
    #[serde(skip)]
    oldest: i64,
    #[serde(skip)]
    newest: i64,
}

fn senders(mut look: Look, since: i64) -> Result<Value, AppError> {
    look.steps_aside = true;
    let mut wanted = Wanted {
        since,
        files: true,
        ..Wanted::default()
    };
    // Headers do not tell of files, so a second search does. Those with a file come first: they
    // are what is wanted, should the time not do for all.
    let files = look.ids(&wanted, LISTED)?;
    wanted.files = false;
    let listed = look.ids(&wanted, LISTED)?;
    let with: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let links: Vec<&String> = listed
        .iter()
        .filter(|id| !with.contains(id.as_str()))
        .collect();
    let known: BTreeSet<&str> = listed.iter().chain(&files).map(String::as_str).collect();
    let mut sorted: Vec<String> = look
        .sorted()?
        .into_iter()
        .filter(|s| s.at >= since)
        .map(|s| s.mail)
        .filter(|id| !known.contains(id.as_str()))
        .collect();
    // Whether some are left out whatever the time.
    let capped = sorted.len() > SORTED
        || sorted.len().min(SORTED) + files.len() > LOOKED
        || links.len() > LINKS;
    sorted.truncate(SORTED);
    // Those only sorting knows of are read whole, to see their files.
    let all = sorted
        .iter()
        .map(|id| (id, true))
        .chain(files.iter().map(|id| (id, false)))
        .take(LOOKED)
        .chain(links.into_iter().take(LINKS).map(|id| (id, false)));
    let own = look.own();
    let mut found: BTreeMap<String, Correspondent> = BTreeMap::new();
    let mut looked = 0;
    for (id, whole) in all {
        let mail = match look.mail(id, whole)? {
            Seen::Late => break,
            Seen::Gone => None,
            Seen::Mail(mail) => Some(mail),
        };
        looked += 1;
        let Some(mail) = mail else { continue };
        let Some(sender) = believed(&mail, &own) else {
            continue;
        };
        if !whole && !says(&mail.subject) {
            continue;
        }
        let file = if whole {
            mail.parts.iter().any(offered)
        } else {
            with.contains(id.as_str())
        };
        let one = found
            .entry(sender.address.clone())
            .or_insert_with(|| Correspondent {
                address: sender.address,
                name: String::new(),
                mails: 0,
                without_file: 0,
                from: String::new(),
                to: String::new(),
                subject: String::new(),
                oldest: i64::MAX,
                newest: i64::MIN,
            });
        one.mails += 1;
        one.without_file += u32::from(!file);
        one.oldest = one.oldest.min(mail.at);
        if mail.at > one.newest {
            one.newest = mail.at;
            one.name = sender.name;
            one.subject = mail.subject;
        }
    }
    // None found and none looked at are not the same.
    if looked == 0 && look.late.get() {
        return Err(look.too_late());
    }
    let day = |at: i64| look.run.local(at / 1000).chars().take(10).collect();
    let mut senders: Vec<Correspondent> = found.into_values().collect();
    for one in &mut senders {
        one.from = day(one.oldest);
        one.to = day(one.newest);
    }
    let sent = |s: &Correspondent| (s.mails - s.without_file, s.mails);
    senders.sort_by(|a, b| sent(b).cmp(&sent(a)).then(a.address.cmp(&b.address)));
    let late = look.late.get();
    let partial = capped || look.cut.get() || late;
    Ok(json!({ "senders": senders, "partial": partial, "late": late }))
}

fn mails(look: &Look, asked: &[String], since: i64, skip: &[String]) -> Result<Value, AppError> {
    let senders = approved(asked);
    if senders.is_empty() {
        return Ok(json!({"mails": [], "more": false, "passed_over": []}));
    }
    let skip: BTreeSet<&str> = skip.iter().map(String::as_str).collect();
    let wanted = Wanted {
        senders,
        since,
        files: true,
    };
    let listed = look.ids(&wanted, usize::MAX)?;
    let senders = &wanted.senders;
    let own = look.own();
    let from = since.saturating_mul(1000);
    let given = |mail: &Found, sorted: bool| {
        let sender = believed(mail, &own)?;
        let files: Vec<Value> = mail
            .parts
            .iter()
            .filter(|p| offered(p))
            .map(|p| json!({"part": p.id, "name": files::clean_name(&p.name), "size": p.size}))
            .collect();
        let wanted = senders.contains(&sender.address)
            && (sorted || says(&mail.subject))
            && mail.at >= from
            && !files.is_empty();
        wanted.then(|| {
            let answer = json!({"id": mail.id, "sender": sender.address,
                "subject": mail.subject, "at": mail.at / 1000, "files": files});
            (mail.at, answer)
        })
    };
    let known: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
    let sorted: Vec<String> = look
        .sorted()?
        .into_iter()
        .filter(|s| {
            s.at >= since
                && senders.contains(&s.sender.to_ascii_lowercase())
                && !skip.contains(s.mail.as_str())
                && !known.contains(s.mail.as_str())
        })
        .map(|s| s.mail)
        .take(SORTED)
        .collect();
    let mut out: Vec<(i64, Value)> = Vec::new();
    // Named, so that they are not read again at every ask.
    let mut passed_over: Vec<String> = Vec::new();
    let mut looked = 0;
    for id in &sorted {
        match look.mail(id, true)? {
            Seen::Late => break,
            Seen::Gone => {}
            Seen::Mail(mail) if hopeless(&mail) => passed_over.push(mail.id),
            Seen::Mail(mail) => out.extend(given(&mail, true)),
        }
        looked += 1;
    }
    // Where the oldest end of the search was left, if it was.
    let mut left_at = None;
    let mut taken = 0;
    let mut reached = i64::MIN;
    for id in listed.iter().rev().filter(|id| !skip.contains(id.as_str())) {
        let seen = if taken < MOST {
            look.mail(id, true)?
        } else {
            Seen::Late
        };
        if matches!(seen, Seen::Late) {
            left_at = Some(reached);
            break;
        }
        looked += 1;
        if let Seen::Mail(mail) = seen {
            reached = mail.at;
            if hopeless(&mail) {
                passed_over.push(mail.id);
            } else if let Some(answer) = given(&mail, false) {
                taken += 1;
                out.push(answer);
            }
        }
    }
    // Nothing newer than what was left unread, so that the oldest come first.
    if let Some(left) = left_at.filter(|left| *left > i64::MIN) {
        out.retain(|(at, _)| *at <= left);
    }
    // Also when the search itself was cut short.
    let mut more = left_at.is_some() || look.late.get();
    if looked == 0 && look.late.get() {
        return Err(look.too_late());
    }
    out.sort_by_key(|(at, _)| *at);
    more |= out.len() > MOST;
    out.truncate(MOST);
    let mails: Vec<Value> = out.into_iter().map(|(_, mail)| mail).collect();
    Ok(json!({"mails": mails, "more": more, "passed_over": passed_over}))
}

fn gone() -> Offered {
    Offered::new(json!({"gone": true}), || Ok(()))
}

/// Checks everything again, and records only as it is handed over.
fn file(
    run: Arc<Run>,
    to: String,
    id: &str,
    part: &str,
    asked: &[String],
) -> Result<Offered, AppError> {
    // Gmail's ids and the invented mailbox's are of these; no other goes into an address.
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !plain || !part.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Ok(gone());
    }
    let look = Look::new(&run, NEXT);
    let mail = match look.mail(id, true)? {
        Seen::Late => return Err(look.too_late()),
        Seen::Gone => return Ok(gone()),
        Seen::Mail(mail) => mail,
    };
    let Some(sender) = believed(&mail, &look.own()) else {
        return Ok(gone());
    };
    if !approved(asked).contains(&sender.address) {
        return Ok(gone());
    }
    if !says(&mail.subject) && !look.sorted()?.iter().any(|s| s.thread == mail.thread) {
        return Ok(gone());
    }
    let Some(part) = mail.parts.iter().find(|p| p.id == part && offered(p)) else {
        return Ok(gone());
    };
    let bytes = if let Some(data) = &part.data {
        URL_SAFE_NO_PAD.decode(data.trim_end_matches('=')).ok()
    } else {
        let cost = quota::cost("messages/x/attachments/x", false);
        let Some(bytes) = look.call(cost, || match run.service.statement_file(id, part) {
            Err(Fault::Refused(404)) => Ok(Ok(None)),
            // The fault of this file. A 401 or 403 is about the whole account.
            Err(fault @ Fault::Refused(code)) if !matches!(code, 401 | 403) => Ok(Err(fault)),
            other => other.map(|bytes| Ok(Some(bytes))),
        })?
        else {
            return Err(look.too_late());
        };
        bytes.map_err(|fault| AppError::new(ErrorCode::NotFound, fault.reason()))?
    };
    let fits = |bytes: &[u8]| bytes.len() <= BIGGEST && kind(part).is_some_and(|k| is(k, bytes));
    let Some(bytes) = bytes.filter(|bytes| fits(bytes)) else {
        return Ok(gone());
    };
    let answer = json!({"name": files::clean_name(&part.name), "data": STANDARD.encode(bytes)});
    // Never the file's name, which may hold a number.
    let detail = format!("{}: {}", sender.address, codes::masked(&mail.subject));
    Ok(Offered::new(answer, move || {
        run.ctx.record(Note {
            kind: "handed".into(),
            title: format!("Handed a statement to {to}"),
            detail,
            item: None,
            failed: false,
        })
    }))
}

fn answer(value: Value) -> Offered {
    Offered::new(value, || Ok(()))
}

/// The work of one ask, run with no lock held.
pub(crate) fn offer(run: &Arc<Run>, to: &str, input: Value) -> Result<OfferWork, AppError> {
    handover::ready(run)?;
    let asked: Asked = talaria_core::api::read(input)?;
    let (run, to) = (run.clone(), to.to_owned());
    Ok(Box::new(move || match asked {
        Asked::Senders { since } => senders(Look::new(&run, FIRST), since).map(answer),
        Asked::Mails {
            senders,
            since,
            skip,
        } => {
            let _check = run.check();
            mails(&Look::new(&run, NEXT), &senders, since, &skip).map(answer)
        }
        Asked::File { id, part, senders } => {
            let _check = run.check();
            file(run.clone(), to, &id, &part, &senders)
        }
    }))
}
