//! The invented mailbox of the Sandbox: nothing of it is real and nothing leaves the device.
//!
//! Sending works, except to `fail@example.com`, which is refused. Connecting and disconnecting
//! work without Google.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use talaria_core::AppError;

use crate::service::{Arrived, Body, Fault, Head, History, Letter, Part, Service, SignIn};
use crate::statements::{Found, Wanted};
use crate::{compose, parse};

mod icons;
pub(crate) mod records;
mod samples;
mod statements;

/// The account of the invented mailbox.
const ADDRESS: &str = "sam@example.com";
const PAGE: usize = 25;

struct State {
    letters: Vec<Letter>,
    connected: bool,
    history: u64,
    changed: Vec<(u64, String)>,
    sent: u32,
    drafts: Vec<Draft>,
    /// Who sends statements has been searched for, so the next invented one has come.
    sought: bool,
}

struct Draft {
    id: String,
    thread: String,
    raw: String,
}

pub(crate) struct Invented {
    now: i64,
    state: Mutex<State>,
}

impl State {
    fn touch(&mut self, thread: &str) {
        self.history += 1;
        let history = self.history;
        self.changed.push((history, thread.into()));
    }
}

impl Invented {
    pub fn new(now: i64) -> Self {
        Self {
            now,
            state: Mutex::new(State {
                letters: samples::letters(now),
                connected: true,
                history: 1,
                changed: Vec::new(),
                sent: 0,
                drafts: Vec::new(),
                sought: false,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The mails a sign-up waits for, as having arrived `at`: one with a code, and one whose link is
/// only written out.
fn waiting(at: i64) -> Vec<Arrived> {
    vec![
        Arrived {
            id: format!("code-{at}"),
            at,
            from: "Globex Careers <no-reply@globex.example>".into(),
            subject: "Your verification code".into(),
            text: "Your verification code is 482913. It works for ten minutes.".into(),
            html: None,
        },
        Arrived {
            id: format!("activate-{at}"),
            at,
            from: "Initech Careers <no-reply@initech.example>".into(),
            subject: "Activate your account".into(),
            text: String::new(),
            html: Some(
                "<p>To activate your account, open this address:</p>\
                 <p>https://jobs.initech.example/activate?token=invented</p>"
                    .into(),
            ),
        },
    ]
}

/// A header of a mail Talaria wrote, unfolded and decoded.
fn header(head: &str, name: &str) -> String {
    let unfolded = head.replace("\r\n ", " ");
    let value = unfolded
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "));
    parse::words(value.unwrap_or_default())
}

impl Service for Invented {
    fn address(&self) -> Option<String> {
        self.state().connected.then(|| ADDRESS.into())
    }

    fn sign_in(self: Arc<Self>, client: &str, known: Option<String>) -> Result<SignIn, AppError> {
        if client.trim().is_empty() {
            return Err(AppError::validation("Choose the client file from Google."));
        }
        let parsed = serde_json::from_str::<serde_json::Value>(client).unwrap_or_default();
        if parsed.get("web").is_some() {
            return Err(AppError::validation(
                "That is a Web application client. Create a Desktop app client in the same \
                 project and choose its file.",
            ));
        }
        let _ = known;
        Ok(Box::new(move |cancel: &AtomicBool| {
            let until = Instant::now() + Duration::from_secs(2);
            while Instant::now() < until {
                if cancel.load(Ordering::SeqCst) {
                    return Err(None);
                }
                thread::sleep(Duration::from_millis(20));
            }
            let mut state = self.state();
            if cancel.load(Ordering::SeqCst) {
                return Err(None);
            }
            state.connected = true;
            drop(state);
            Ok(ADDRESS.into())
        }))
    }

    fn sign_out(&self) {
        self.state().connected = false;
    }

    fn now(&self) -> Result<String, Fault> {
        Ok(self.state().history.to_string())
    }

    fn list(&self, page: Option<&str>) -> Result<(Vec<String>, Option<String>), Fault> {
        let state = self.state();
        let mut threads: Vec<(i64, &str)> = state
            .letters
            .iter()
            .filter(|l| !l.has("TRASH"))
            .map(|l| (l.at, l.thread.as_str()))
            .collect();
        threads.sort_by(|a, b| b.cmp(a));
        let mut seen = BTreeSet::new();
        let ids: Vec<String> = threads
            .into_iter()
            .filter(|(_, id)| seen.insert(*id))
            .map(|(_, id)| id.into())
            .collect();
        let from: usize = page.and_then(|p| p.parse().ok()).unwrap_or(0);
        let next = (from + PAGE < ids.len()).then(|| (from + PAGE).to_string());
        Ok((ids.into_iter().skip(from).take(PAGE).collect(), next))
    }

    fn bulk(&self, id: &str) -> Result<Option<bool>, Fault> {
        let state = self.state();
        Ok(state
            .letters
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.head.bulk))
    }

    fn thread(&self, id: &str) -> Result<Option<Vec<Letter>>, Fault> {
        let found: Vec<_> = self
            .state()
            .letters
            .iter()
            .filter(|l| l.thread == id && !l.has("TRASH"))
            .cloned()
            .collect();
        Ok((!found.is_empty()).then_some(found))
    }

    fn history(&self, since: &str) -> Result<Option<History>, Fault> {
        let state = self.state();
        let Ok(since) = since.parse::<u64>() else {
            return Ok(None);
        };
        if since > state.history {
            return Ok(None);
        }
        Ok(Some(History {
            threads: state
                .changed
                .iter()
                .filter(|(at, _)| *at > since)
                .map(|(_, thread)| thread.clone())
                .collect(),
            now: state.history.to_string(),
        }))
    }

    fn label_thread(&self, id: &str, add: &[&str], remove: &[&str]) -> Result<(), Fault> {
        let mut state = self.state();
        for letter in state.letters.iter_mut().filter(|l| l.thread == id) {
            letter
                .labels
                .retain(|l| !remove.contains(&l.as_str()) && !add.contains(&l.as_str()));
            letter.labels.extend(add.iter().map(|l| (*l).to_string()));
        }
        state.touch(id);
        Ok(())
    }

    fn label_mails(&self, mails: &[String], add: &[&str], remove: &[&str]) -> Result<(), Fault> {
        let mut state = self.state();
        let mut threads = BTreeSet::new();
        for letter in &mut state.letters {
            if mails.contains(&letter.id) {
                letter
                    .labels
                    .retain(|l| !remove.contains(&l.as_str()) && !add.contains(&l.as_str()));
                letter.labels.extend(add.iter().map(|l| (*l).to_string()));
                threads.insert(letter.thread.clone());
            }
        }
        for thread in threads {
            state.touch(&thread);
        }
        Ok(())
    }

    fn trash(&self, thread: &str) -> Result<(), Fault> {
        self.label_thread(thread, &["TRASH"], &[])
    }

    fn untrash(&self, thread: &str) -> Result<(), Fault> {
        self.label_thread(thread, &[], &["TRASH"])
    }

    /// Whoever waits for mail has it at once.
    fn recent(&self, since: i64, most: usize) -> Result<Vec<Arrived>, Fault> {
        if !self.state().connected {
            return Ok(Vec::new());
        }
        let at = since.max(self.now * 1000);
        let mut mails = waiting(at);
        mails.truncate(most);
        Ok(mails)
    }

    fn arrived(&self, id: &str) -> Result<Option<Arrived>, Fault> {
        // The id says when the mail arrived, so nothing has to be kept.
        let at = id.rsplit('-').next().and_then(|at| at.parse().ok());
        Ok(at
            .filter(|_| self.state().connected)
            .and_then(|at| waiting(at).into_iter().find(|mail| mail.id == id)))
    }

    fn name(&self) -> String {
        "Sam Carter".into()
    }

    fn draft_create(&self, raw: &[u8], thread: Option<&str>) -> Result<(String, String), Fault> {
        let mut state = self.state();
        state.sent += 1;
        let id = format!("draft-{}", state.sent);
        let thread = thread.map_or_else(|| format!("new-{}", state.sent), Into::into);
        state.drafts.push(Draft {
            id: id.clone(),
            thread: thread.clone(),
            raw: String::from_utf8_lossy(raw).into_owned(),
        });
        Ok((id, thread))
    }

    fn draft_find(
        &self,
        message_id: &str,
        _thread: Option<&str>,
    ) -> Result<Option<(String, String)>, Fault> {
        Ok(self
            .state()
            .drafts
            .iter()
            .find(|d| header(&d.raw, "Message-ID") == message_id)
            .map(|d| (d.id.clone(), d.thread.clone())))
    }

    fn draft_send(&self, draft: &str) -> Result<Option<(String, String)>, Fault> {
        let mut state = self.state();
        let Some(at) = state.drafts.iter().position(|d| d.id == draft) else {
            return Ok(None);
        };
        let raw = &state.drafts[at].raw;
        let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((raw, ""));
        let to = compose::people(&header(head, "To"));
        let cc = compose::people(&header(head, "Cc"));
        if to
            .iter()
            .chain(&cc)
            .any(|p| p.address == "fail@example.com")
        {
            return Err(Fault::Refused(400));
        }
        let text = STANDARD
            .decode(body.replace("\r\n", ""))
            .map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n"))
            .unwrap_or_default();
        let thread = state.drafts[at].thread.clone();
        let id = draft.replace("draft", "sent");
        let letter = Letter {
            id: id.clone(),
            thread: thread.clone(),
            at: self.now * 1000,
            labels: vec!["SENT".into()],
            head: Head {
                from: samples::person("Sam Carter", ADDRESS),
                to,
                cc,
                subject: header(head, "Subject"),
                snippet: crate::actions::snippet(&text),
                message_id: header(head, "Message-ID"),
                references: header(head, "References"),
                ..Head::default()
            },
            body: Body { text, html: None },
        };
        state.drafts.remove(at);
        state.letters.push(letter);
        state.touch(&thread);
        Ok(Some((id, thread)))
    }

    fn draft_delete(&self, draft: &str) -> Result<(), Fault> {
        self.state().drafts.retain(|d| d.id != draft);
        Ok(())
    }

    fn find_sent(
        &self,
        message_id: &str,
        _thread: Option<&str>,
    ) -> Result<Option<(String, String)>, Fault> {
        Ok(self
            .state()
            .letters
            .iter()
            .find(|l| l.has("SENT") && l.head.message_id == message_id)
            .map(|l| (l.id.clone(), l.thread.clone())))
    }

    fn part(&self, _message: &str, part: &Part) -> Result<Vec<u8>, Fault> {
        part.attachment
            .as_deref()
            .and_then(samples::content)
            .ok_or(Fault::Refused(404))
    }

    fn image(&self, url: &str) -> Option<Vec<u8>> {
        samples::content(url.rsplit('/').next().unwrap_or_default())
    }

    fn local(&self) -> bool {
        true
    }

    fn reset(&self) {
        let mut state = self.state();
        state.letters = samples::letters(self.now);
        state.changed.clear();
        state.drafts.clear();
        state.sought = false;
    }

    /// The mails with statements are kept apart from the mailbox shown.
    fn statement_ids(
        &self,
        wanted: &Wanted,
        _page: Option<&str>,
    ) -> Result<(Vec<String>, Option<String>), Fault> {
        let mut state = self.state();
        let ids = if state.connected {
            statements::search(self.now, wanted, state.sought)
        } else {
            Vec::new()
        };
        // The search for every sender ends with the mails with no file: what comes after is new.
        state.sought |= wanted.senders.is_empty() && !wanted.files;
        Ok((ids, None))
    }

    fn statement_mail(&self, id: &str, _whole: bool) -> Result<Option<Found>, Fault> {
        Ok(statements::mails(self.now)
            .into_iter()
            .find(|m| m.id == id && self.state().connected))
    }

    fn statement_file(&self, _mail: &str, part: &Part) -> Result<Vec<u8>, Fault> {
        part.attachment
            .as_deref()
            .map(statements::content)
            .ok_or(Fault::Refused(404))
    }
}
