//! A Google of our own on 127.0.0.1, and an engine with the real Mail pointed at it.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code, missing_docs)]

use std::collections::{BTreeSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use talaria_core::{
    AiAnswer, AiFound, AiRequest, AiRunner, AiStop, AiTarget, AppError, Caller, Change, Device,
    Engine, ErrorCode, Manifest, Module, ModuleContext, Now, Platform, SettingControl, SettingDef,
    SettingValue, Take, api,
};
use talaria_mail::{Clock, Endpoints, Mail, Pace, Setup};

/// 2026-12-26T10:20 on a clock without a time zone.
pub const NOW: i64 = 1_798_280_400;
pub const ME: &str = "sam@example.com";
pub const SCOPE: &str = "https://www.googleapis.com/auth/gmail.modify";
pub const CLIENT: &str =
    r#"{"installed":{"client_id":"id-1","client_secret":"SECRET-OF-THE-CLIENT"}}"#;

pub fn b64(text: &str) -> String {
    URL_SAFE.encode(text)
}

pub fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            b'+' => out.push(b' '),
            other => out.push(other),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn pairs(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.into(), percent_decoded(v)))
        .collect()
}

pub fn value_of(query: &str, name: &str) -> String {
    pairs(query)
        .into_iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
        .unwrap_or_default()
}

/// A message as `format=full` gives it.
#[derive(Clone)]
pub struct Message {
    pub id: String,
    pub thread: String,
    /// Minutes before now.
    pub ago: i64,
    pub labels: Vec<String>,
    pub headers: Vec<(String, String)>,
    pub text: String,
    pub html: Option<String>,
    /// (part id, name, type, content)
    pub files: Vec<(String, String, String, Vec<u8>)>,
}

impl Message {
    pub fn new(id: &str, thread: &str, from: &str, subject: &str, text: &str) -> Self {
        Self {
            id: id.into(),
            thread: thread.into(),
            ago: 60,
            labels: vec!["INBOX".into(), "UNREAD".into()],
            headers: vec![
                ("From".into(), from.into()),
                ("To".into(), ME.into()),
                ("Subject".into(), subject.into()),
                ("Message-ID".into(), format!("<{id}@mail.example.com>")),
            ],
            text: text.into(),
            html: None,
            files: Vec::new(),
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.retain(|(n, _)| n != name);
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Another header of the same name, after those already there.
    pub fn and_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn html(mut self, html: &str) -> Self {
        self.html = Some(html.into());
        self
    }

    pub fn labels(mut self, labels: &[&str]) -> Self {
        self.labels = labels.iter().map(|l| (*l).into()).collect();
        self
    }

    pub fn ago(mut self, minutes: i64) -> Self {
        self.ago = minutes;
        self
    }

    fn json(&self) -> Value {
        let headers: Vec<_> = self
            .headers
            .iter()
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect();
        let mut parts = vec![json!({
            "partId": "0", "mimeType": "text/plain", "filename": "",
            "headers": [{"name": "Content-Type", "value": "text/plain; charset=UTF-8"}],
            "body": {"size": self.text.len(), "data": b64(&self.text)},
        })];
        if let Some(html) = &self.html {
            parts.push(json!({
                "partId": "1", "mimeType": "text/html", "filename": "",
                "body": {"size": html.len(), "data": b64(html)},
            }));
        }
        for (id, name, mime, content) in &self.files {
            parts.push(json!({
                "partId": id, "mimeType": mime, "filename": name,
                "body": {"size": content.len(), "attachmentId": format!("att-{id}")},
            }));
        }
        json!({
            "id": self.id, "threadId": self.thread, "labelIds": self.labels,
            "snippet": self.text.chars().take(80).collect::<String>(),
            "internalDate": ((NOW - self.ago * 60) * 1000).to_string(),
            "payload": {"mimeType": "multipart/mixed", "headers": headers, "parts": parts},
        })
    }
}

#[derive(Default)]
pub struct Google {
    pub address: String,
    pub messages: Vec<Message>,
    history: u64,
    changes: Vec<(u64, String)>,
    /// History older than this is gone.
    pub floor: u64,
    /// `METHOD path?query body` of every request.
    pub log: Vec<String>,
    /// Answers to give instead, by a piece of `METHOD path`.
    pub failures: VecDeque<(String, u16, String)>,
    /// Units allowed in each such time, counted as Gmail does.
    pub allow: Option<(u32, Duration)>,
    asked: VecDeque<(Instant, u32)>,
    /// How often more was asked.
    pub refused: usize,
    /// Do what is asked, then hang up without answering: once for each piece of `METHOD path?`.
    pub lose: Vec<String>,
    /// Gmail puts a `Message-ID` of its own on what is sent.
    pub rewrite_ids: bool,
    drafts: Vec<(String, String, String)>,
    drafted: usize,
    pub page: usize,
    pub scope: String,
    pub refresh_refused: bool,
    pub delay: Duration,
    /// Takes this much longer over requests that hold this piece of `METHOD path`.
    pub slow: Option<(String, Duration)>,
    /// Raw mails that were accepted, decoded.
    pub sent: Vec<String>,
    /// Raw mails the user sent from a draft by hand in Gmail.
    pub hand_sent: Vec<String>,
}

impl Google {
    pub fn add(&mut self, message: Message) {
        self.history += 1;
        self.changes.push((self.history, message.thread.clone()));
        self.messages.push(message);
    }

    pub fn touch(&mut self, thread: &str) {
        self.history += 1;
        self.changes.push((self.history, thread.into()));
    }

    pub fn forget_history(&mut self) {
        self.history += 10;
        self.floor = self.history;
        self.changes.clear();
    }

    pub fn drafts_left(&self) -> usize {
        self.drafts.len()
    }

    /// The user deletes a draft in Gmail.
    pub fn delete_by_hand(&mut self, nth: usize) {
        if nth < self.drafts.len() {
            let (id, ..) = self.drafts.remove(nth);
            self.messages.retain(|m| m.id != format!("dm{id}"));
        }
    }

    /// The user sends a draft from Gmail.
    pub fn send_by_hand(&mut self, nth: usize) {
        if nth < self.drafts.len() {
            let (id, thread, raw) = self.drafts.remove(nth);
            self.messages.retain(|m| m.id != format!("dm{id}"));
            let sent = format!("hand-{}", self.hand_sent.len() + 1);
            let message = Message::new(&sent, &thread, ME, &header_of(&raw, "Subject: "), "sent")
                .labels(&["SENT"])
                .ago(0)
                .header("To", &header_of(&raw, "To: "))
                .header("Message-ID", &header_of(&raw, "Message-ID: "));
            self.add(message);
            self.hand_sent.push(raw);
        }
    }

    pub fn labels_of(&self, id: &str) -> Vec<String> {
        self.messages
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .labels
            .clone()
    }

    pub fn count(&self, piece: &str) -> usize {
        self.log.iter().filter(|l| l.contains(piece)).count()
    }

    fn answer(
        &mut self,
        method: &str,
        path: &str,
        query: &str,
        body: &str,
    ) -> Option<(u16, String)> {
        let line = format!("{method} {path}?{query}");
        let lost = self
            .lose
            .iter()
            .position(|piece| line.contains(piece.as_str()));
        let answer = self.respond(method, path, query, body);
        if let Some(at) = lost {
            self.lose.remove(at);
            return None;
        }
        answer
    }

    #[allow(clippy::too_many_lines)] // One route after another.
    fn respond(
        &mut self,
        method: &str,
        path: &str,
        query: &str,
        body: &str,
    ) -> Option<(u16, String)> {
        let line = format!("{method} {path}?{query} {body}");
        self.log.push(line.clone());
        let failure = self
            .failures
            .iter()
            .position(|(piece, ..)| line.contains(piece.as_str()));
        if let Some(at) = failure {
            let (_, status, body) = self.failures.remove(at).unwrap();
            return Some((status, body));
        }
        if let Some((most, time)) = self.allow.filter(|_| path != "/token") {
            let units = match path.rsplit("/me/").next().unwrap_or_default() {
                p if method == "GET" && p.starts_with("threads/") => 120,
                "history" => 2,
                _ => 10,
            };
            self.asked.retain(|(at, _)| at.elapsed() < time);
            if self.asked.iter().map(|(_, u)| u).sum::<u32>() + units > most {
                self.refused += 1;
                return Some((429, String::new()));
            }
            self.asked.push_back((Instant::now(), units));
        }
        let ok = |value: Value| Some((200, value.to_string()));
        if path == "/token" {
            if value_of(body, "grant_type") == "refresh_token" && self.refresh_refused {
                return Some((
                    400,
                    r#"{"error":"invalid_grant","error_description":"GOOGLE-WORDS"}"#.into(),
                ));
            }
            return ok(json!({
                "access_token": "ACCESS-TOKEN", "refresh_token": "REFRESH-TOKEN",
                "expires_in": 3600, "scope": self.scope,
            }));
        }
        if path == "/revoke" {
            return ok(json!({}));
        }
        let rest = path.strip_prefix("/gmail/v1/users/me/")?;
        let parts: Vec<_> = rest.split('/').collect();
        match (method, parts.as_slice()) {
            ("GET", ["profile"]) => {
                ok(json!({"emailAddress": self.address, "historyId": self.history.to_string()}))
            }
            ("GET", ["threads"]) => {
                let mut ids: Vec<&str> = Vec::new();
                for message in &self.messages {
                    if message.ago < 30 * 24 * 60 && !ids.contains(&message.thread.as_str()) {
                        ids.push(&message.thread);
                    }
                }
                let from: usize = value_of(query, "pageToken").parse().unwrap_or(0);
                let mut out = json!({"threads": ids.iter().skip(from).take(self.page).map(|id| json!({"id": id})).collect::<Vec<_>>()});
                if from + self.page < ids.len() {
                    out["nextPageToken"] = json!((from + self.page).to_string());
                }
                ok(out)
            }
            ("GET", ["threads", id]) => {
                let found: Vec<_> = self
                    .messages
                    .iter()
                    .filter(|m| m.thread == *id)
                    .map(Message::json)
                    .collect();
                if found.is_empty() {
                    Some((404, "{}".into()))
                } else {
                    ok(json!({"id": id, "messages": found}))
                }
            }
            ("POST", ["threads", id, "modify"]) => {
                let body: Value = serde_json::from_str(body).unwrap();
                let list = |key: &str| -> Vec<String> {
                    serde_json::from_value(body[key].clone()).unwrap_or_default()
                };
                let (add, remove) = (list("addLabelIds"), list("removeLabelIds"));
                for message in self.messages.iter_mut().filter(|m| m.thread == *id) {
                    message
                        .labels
                        .retain(|l| !remove.contains(l) && !add.contains(l));
                    message.labels.extend(add.clone());
                }
                self.touch(id);
                ok(json!({}))
            }
            ("POST", ["threads", id, way @ ("trash" | "untrash")]) => {
                for message in self.messages.iter_mut().filter(|m| m.thread == *id) {
                    message.labels.retain(|l| l != "TRASH");
                    if *way == "trash" {
                        message.labels.push("TRASH".into());
                    }
                }
                self.touch(id);
                ok(json!({}))
            }
            ("POST", ["messages", "batchModify"]) => {
                let body: Value = serde_json::from_str(body).unwrap();
                let ids: Vec<String> = serde_json::from_value(body["ids"].clone()).unwrap();
                let list = |key: &str| -> Vec<String> {
                    serde_json::from_value(body[key].clone()).unwrap_or_default()
                };
                let (add, remove) = (list("addLabelIds"), list("removeLabelIds"));
                let mut threads = BTreeSet::new();
                for message in &mut self.messages {
                    if ids.contains(&message.id) {
                        message
                            .labels
                            .retain(|l| !remove.contains(l) && !add.contains(l));
                        message.labels.extend(add.clone());
                        threads.insert(message.thread.clone());
                    }
                }
                for thread in threads {
                    self.touch(&thread);
                }
                Some((204, String::new()))
            }
            ("GET", ["settings", "sendAs"]) => ok(json!({"sendAs": [
                {"sendAsEmail": "old@example.com", "displayName": "Old", "isDefault": false},
                {"sendAsEmail": self.address, "displayName": "Sam Reed", "isDefault": true},
            ]})),
            ("POST", ["drafts"]) => {
                let body: Value = serde_json::from_str(body).unwrap();
                let raw = URL_SAFE_NO_PAD
                    .decode(
                        body["message"]["raw"]
                            .as_str()
                            .unwrap()
                            .trim_end_matches('='),
                    )
                    .unwrap();
                let raw = String::from_utf8(raw).unwrap();
                self.drafted += 1;
                let id = format!("d{}", self.drafted);
                let thread = body["message"]["threadId"]
                    .as_str()
                    .map_or_else(|| format!("new-{}", self.drafted), Into::into);
                self.drafts.push((id.clone(), thread.clone(), raw.clone()));
                let mut message =
                    Message::new(&format!("dm{id}"), &thread, ME, "draft", "DRAFT-TEXT")
                        .labels(&["DRAFT"])
                        .ago(0);
                message = message.header("Message-ID", &header_of(&raw, "Message-ID: "));
                self.add(message);
                ok(json!({"id": id, "message": {"id": format!("dm{id}"), "threadId": thread}}))
            }
            ("GET", ["drafts"]) => ok(json!({"drafts": self.drafts.iter().map(|(id, thread, _)| {
                json!({"id": id, "message": {"id": format!("dm{id}"), "threadId": thread}})
            }).collect::<Vec<_>>()})),
            ("GET", ["drafts", id]) => {
                let Some((_, thread, raw)) = self.drafts.iter().find(|d| d.0 == *id) else {
                    return Some((404, "{}".into()));
                };
                ok(
                    json!({"id": id, "message": {"threadId": thread, "payload": {"headers": [
                        {"name": "Message-Id", "value": header_of(raw, "Message-ID: ")},
                    ]}}}),
                )
            }
            ("DELETE", ["drafts", id]) => {
                self.drafts.retain(|d| d.0 != *id);
                self.messages.retain(|m| m.id != format!("dm{id}"));
                Some((204, String::new()))
            }
            ("POST", ["drafts", "send"]) => {
                let body: Value = serde_json::from_str(body).unwrap();
                let id = body["id"].as_str().unwrap();
                let Some(at) = self.drafts.iter().position(|d| d.0 == id) else {
                    return Some((404, "{}".into()));
                };
                let (id, thread, raw) = self.drafts.remove(at);
                self.messages.retain(|m| m.id != format!("dm{id}"));
                let sent = format!("sent-{}", self.sent.len() + 1);
                let mut message =
                    Message::new(&sent, &thread, ME, &header_of(&raw, "Subject: "), "sent")
                        .labels(&["SENT"])
                        .ago(0)
                        .header("To", &header_of(&raw, "To: "));
                let ours = header_of(&raw, "Message-ID: ");
                message = if self.rewrite_ids {
                    message
                        .header("Message-ID", "<gmail-made-this@mail.gmail.com>")
                        .header("X-Google-Original-Message-ID", &ours)
                } else {
                    message.header("Message-ID", &ours)
                };
                self.add(message);
                self.sent.push(raw);
                ok(json!({"id": sent, "threadId": thread}))
            }
            ("GET", ["messages"]) if value_of(query, "labelIds").is_empty() => {
                let trash = value_of(query, "includeSpamTrash") == "true";
                let mut held: Vec<_> = self
                    .messages
                    .iter()
                    .filter(|m| trash || !m.labels.iter().any(|l| l == "SPAM" || l == "TRASH"))
                    .collect();
                held.sort_by_key(|m| m.ago);
                let listed: Vec<_> = held
                    .iter()
                    .take(value_of(query, "maxResults").parse().unwrap_or(100))
                    .map(|m| json!({"id": m.id, "threadId": m.thread}))
                    .collect();
                ok(json!({ "messages": listed }))
            }
            ("GET", ["messages"]) => {
                assert_eq!(value_of(query, "labelIds"), "SENT");
                let sent: Vec<_> = self
                    .messages
                    .iter()
                    .rev()
                    .filter(|m| m.labels.iter().any(|l| l == "SENT"))
                    .take(25)
                    .map(|m| json!({"id": m.id, "threadId": m.thread}))
                    .collect();
                ok(json!({ "messages": sent }))
            }
            ("GET", ["messages", id]) => {
                let Some(message) = self.messages.iter().find(|m| m.id == *id) else {
                    return Some((404, "{}".into()));
                };
                ok(message.json())
            }
            ("GET", ["messages", id, "attachments", attachment]) => {
                let message = self.messages.iter().find(|m| m.id == *id)?;
                let part = attachment.strip_prefix("att-")?;
                let file = message.files.iter().find(|f| f.0 == part)?;
                ok(json!({"size": file.3.len(), "data": URL_SAFE.encode(&file.3)}))
            }
            ("GET", ["history"]) => {
                let since: u64 = value_of(query, "startHistoryId").parse().unwrap_or(0);
                if since < self.floor {
                    return Some((404, "{}".into()));
                }
                let messages: Vec<_> = self
                    .changes
                    .iter()
                    .filter(|(at, _)| *at > since)
                    .map(|(_, t)| json!({"messages": [{"id": "x", "threadId": t}]}))
                    .collect();
                ok(json!({"history": messages, "historyId": self.history.to_string()}))
            }
            _ => Some((404, "{}".into())),
        }
    }
}

fn header_of(raw: &str, name: &str) -> String {
    raw.lines()
        .find_map(|l| l.strip_prefix(name))
        .unwrap_or_default()
        .to_string()
}

/// A request as read off the wire.
pub fn read_request(stream: &TcpStream) -> Option<(String, String, String, String)> {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let mut parts = first.split(' ');
    let (method, target) = (parts.next()?.to_string(), parts.next()?.to_string());
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        if line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    Some((
        method,
        path.into(),
        query.into(),
        String::from_utf8_lossy(&body).into_owned(),
    ))
}

/// Serves `answer` on a port of its own until the test ends. `None` hangs up.
pub fn serve(
    answer: impl Fn(&str, &str, &str, &str) -> Option<(u16, Vec<(String, String)>, Vec<u8>)>
    + Send
    + Sync
    + 'static,
) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let answer = answer.clone();
            thread::spawn(move || {
                let Some((method, path, query, body)) = read_request(&stream) else {
                    return;
                };
                if let Some((status, headers, body)) = answer(&method, &path, &query, &body) {
                    let mut head = format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                        body.len()
                    );
                    for (name, value) in headers {
                        head = head + &name + ": " + &value + "\r\n";
                    }
                    let _ = stream.write_all(format!("{head}\r\n").as_bytes());
                    let _ = stream.write_all(&body);
                }
                let _ = stream.shutdown(Shutdown::Both);
            });
        }
    });
    address
}

/// What a test answers a request with.
pub type Script = Box<dyn FnMut(&AiRequest, &AiStop) -> Result<AiAnswer, AppError> + Send>;

/// An AI that keeps what it was asked.
#[derive(Default)]
pub struct Recorder {
    pub asked: Mutex<Vec<AiRequest>>,
    pub script: Mutex<Option<Script>>,
}

impl AiRunner for Recorder {
    fn tools(&self) -> bool {
        true
    }
    fn found(&self) -> Vec<AiFound> {
        Vec::new()
    }
    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError> {
        Ok(target.clone())
    }
    fn models(&self, _: &str, _: Option<&str>) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }
    fn has_key(&self, _: &str) -> bool {
        false
    }
    fn key(&self, _: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }
    fn set_key(&self, _: &str, _: Option<&str>) -> Result<(), AppError> {
        Ok(())
    }
    fn run(
        &self,
        _: &str,
        _: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        self.asked.lock().unwrap().push(request.clone());
        if let Some(script) = self.script.lock().unwrap().as_mut() {
            return script(request, stop);
        }
        Ok(AiAnswer {
            text: "Tuesday at two suits me.".into(),
            record: Some(7),
            ..AiAnswer::default()
        })
    }
}

pub fn pace() -> Pace {
    Pace {
        send: Duration::from_millis(600),
        read: Duration::from_millis(250),
        images: Duration::from_secs(30),
        retry: Duration::from_millis(30),
        sign_in: Duration::from_secs(3),
        quota: 6_000_000,
        minute: Duration::from_millis(300),
    }
}

/// Stands where Auto Apply does: a module Mail may hand mails to, when allowed.
pub struct Asker(pub Arc<Mutex<Option<ModuleContext>>>);

impl Module for Asker {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "apply",
            name: "Auto Apply",
            description: "Asks",
            prerequisites: Vec::new(),
            settings: ["mail_codes", "replies"]
                .map(|key| SettingDef {
                    key: key.into(),
                    label: key.into(),
                    help: None,
                    group: None,
                    control: SettingControl::Toggle { default: false },
                })
                .into(),
            contract: "",
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[
                Take {
                    from: "mail",
                    offer: "recent_mails",
                    setting: "mail_codes",
                },
                Take {
                    from: "mail",
                    offer: "about",
                    setting: "replies",
                },
                Take {
                    from: "mail",
                    offer: "placed",
                    setting: "replies",
                },
            ],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        *self.0.lock().unwrap() = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }
}

/// Mail, with a setting it accepted stored only after a while.
struct StoredLate(Mail, Duration);

impl Module for StoredLate {
    fn manifest(&self) -> Manifest {
        self.0.manifest()
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        self.0.start(ctx)
    }

    fn stop(&mut self) -> Result<(), AppError> {
        self.0.stop()
    }

    fn query(&self, name: &str, input: Value) -> Result<Value, AppError> {
        self.0.query(name, input)
    }

    fn act(&mut self, name: &str, input: Value) -> Result<Change, AppError> {
        self.0.act(name, input)
    }

    fn check_setting(&self, key: &str, value: &SettingValue) -> Result<(), AppError> {
        let checked = self.0.check_setting(key, value);
        thread::sleep(self.1);
        checked
    }
}

/// Everything a test drives.
pub struct World {
    pub dir: tempfile::TempDir,
    pub google: Arc<Mutex<Google>>,
    pub url: String,
    pub engine: Option<Engine>,
    pub opened: Arc<Mutex<Vec<String>>>,
    pub now: Arc<AtomicI64>,
    pub ai: Arc<Recorder>,
    pub pace: Pace,
    pub reach: Option<talaria_mail::Reach>,
    pub site: Option<talaria_mail::Sites>,
    pub mark: Option<talaria_mail::Marker>,
    pub clock: Option<Arc<dyn Fn() -> i64 + Send + Sync>>,
    pub steps: Option<talaria_mail::Steps>,
    /// A module beside Mail that may ask it, and where its context is left.
    pub asker: Option<Arc<Mutex<Option<ModuleContext>>>>,
    /// The Sandbox's mailbox instead of the Google of our own.
    pub invented: bool,
    /// How long a setting takes to be stored after Mail accepted it.
    pub stored_late: Option<Duration>,
}

impl World {
    /// Nothing connected yet.
    pub fn new(messages: Vec<Message>) -> Self {
        let mut google = Google {
            address: ME.into(),
            page: 2,
            scope: format!("openid {SCOPE}"),
            ..Google::default()
        };
        for message in messages {
            google.add(message);
        }
        let google = Arc::new(Mutex::new(google));
        let served = google.clone();
        let url = serve(move |method, path, query, body| {
            let delay = {
                let google = served.lock().unwrap();
                let line = format!("{method} {path}");
                let slow = google
                    .slow
                    .as_ref()
                    .filter(|(piece, _)| line.contains(piece.as_str()));
                google.delay + slow.map_or(Duration::ZERO, |(_, more)| *more)
            };
            thread::sleep(delay);
            let answer = served.lock().unwrap().answer(method, path, query, body);
            answer.map(|(status, body)| (status, Vec::new(), body.into_bytes()))
        });
        Self {
            dir: tempfile::tempdir().unwrap(),
            google,
            url,
            engine: None,
            opened: Arc::default(),
            now: Arc::new(AtomicI64::new(NOW)),
            ai: Arc::default(),
            pace: pace(),
            reach: None,
            site: None,
            mark: None,
            clock: None,
            steps: None,
            asker: None,
            invented: false,
            stored_late: None,
        }
    }

    /// Connected and loaded.
    pub fn connected(messages: Vec<Message>) -> Self {
        let mut world = Self::new(messages);
        world.start();
        world.connect();
        world.ready();
        world
    }

    pub fn google(&self) -> MutexGuard<'_, Google> {
        self.google.lock().unwrap()
    }

    pub fn engine(&self) -> &Engine {
        self.engine.as_ref().unwrap()
    }

    pub fn documents(&self) -> std::path::PathBuf {
        self.dir.path().join("Documents")
    }

    pub fn module_dir(&self) -> std::path::PathBuf {
        self.dir.path().join("data/modules/mail")
    }

    /// Starts Talaria on the same data, as after a restart.
    pub fn start(&mut self) {
        self.quit();
        let now = self.now.clone();
        let clock = Clock {
            now: self
                .clock
                .clone()
                .unwrap_or_else(|| Arc::new(move || now.load(Ordering::SeqCst))),
            local: Arc::new(local),
        };
        let opened = self.opened.clone();
        let endpoints = Endpoints {
            auth: format!("{}/auth", self.url),
            token: format!("{}/token", self.url),
            api: self.url.clone(),
        };
        let mut setup = Setup::google(
            self.documents(),
            clock.clone(),
            Arc::new(move |url: &str| {
                opened.lock().unwrap().push(url.into());
                true
            }),
        )
        .endpoints(endpoints)
        .pace(self.pace);
        if let Some(reach) = &self.reach {
            setup = setup.reach(reach.clone());
        }
        if let Some(site) = &self.site {
            setup = setup.sites(site.clone());
        }
        if let Some(steps) = &self.steps {
            setup = setup.steps(steps.clone());
        }
        if let Some(mark) = &self.mark {
            setup = setup.mark(mark.clone());
        }
        #[cfg(feature = "invented")]
        if self.invented {
            setup = Setup::invented(self.documents(), clock);
        }
        let device = Device {
            version: "0.0.0".into(),
            sandbox: false,
            device_name: "Test Mac".into(),
            capabilities: BTreeSet::new(),
            platform: Platform::Macos,
            can_be_engine: true,
            engine_prerequisites: Vec::new(),
            clock: Box::new(|| Now {
                date: "2026-12-26".into(),
                time: "10:20".into(),
            }),
        };
        let mail = Mail::new(setup);
        let mail: Box<dyn Module> = match self.stored_late {
            Some(late) => Box::new(StoredLate(mail, late)),
            None => Box::new(mail),
        };
        let mut modules = vec![mail];
        if let Some(asker) = &self.asker {
            modules.push(Box::new(Asker(asker.clone())));
        }
        let engine = Engine::with_ai(
            self.dir.path().join("data"),
            modules,
            device,
            self.ai.clone(),
        )
        .unwrap();
        self.engine = Some(engine);
        self.call("module_set_enabled", json!({"id": "mail", "enabled": true}));
        if self.asker.is_some() {
            self.call(
                "module_set_enabled",
                json!({"id": "apply", "enabled": true}),
            );
        }
    }

    pub fn quit(&mut self) {
        if let Some(engine) = self.engine.take() {
            engine.shutdown();
        }
    }

    pub fn try_call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        api::dispatch(self.engine(), &Caller::here(self.engine()), method, params)
    }

    pub fn call(&self, method: &str, params: Value) -> Value {
        self.try_call(method, params).unwrap()
    }

    pub fn query(&self, name: &str, input: Value) -> Value {
        self.call(
            "module_query",
            json!({"module": "mail", "name": name, "input": input}),
        )
    }

    pub fn try_act(&self, name: &str, input: Value) -> Result<Value, AppError> {
        self.try_call(
            "module_act",
            json!({"module": "mail", "name": name, "input": input}),
        )
    }

    pub fn act(&self, name: &str, input: Value) -> Value {
        self.try_act(name, input).unwrap()
    }

    pub fn undo(&self, outcome: &Value) -> Result<Value, AppError> {
        self.try_call("undo", json!({"undo": outcome["undo"]}))
    }

    pub fn list(&self, filter: &str) -> Value {
        self.query("list", json!({ "filter": filter }))
    }

    pub fn conversation(&self, id: &str) -> Value {
        self.query("conversation", json!({ "id": id }))
    }

    pub fn status(&self) -> Value {
        self.list("all")["mailbox"]["status"].clone()
    }

    pub fn ids(&self, filter: &str) -> Vec<String> {
        self.list(filter)["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().into())
            .collect()
    }

    pub fn activity(&self) -> Vec<Value> {
        self.call("activity_page", json!({}))["entries"]
            .as_array()
            .unwrap()
            .clone()
    }

    pub fn titles(&self) -> Vec<String> {
        self.activity()
            .iter()
            .map(|e| e["title"].as_str().unwrap().into())
            .collect()
    }

    /// The address Google's page was asked for, once it was.
    pub fn sign_in_page(&self, nth: usize) -> String {
        until(|| self.opened.lock().unwrap().get(nth).cloned())
    }

    /// What the browser is sent back to, with `query`. Gives the status and the page.
    pub fn come_back(page: &str, query: &str) -> (u16, String) {
        let query_of_page = page.split_once('?').unwrap().1;
        let redirect = value_of(query_of_page, "redirect_uri");
        let response = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .new_agent()
            .get(format!("{redirect}/?{query}"))
            .call()
            .unwrap();
        let status = response.status().as_u16();
        (status, response.into_body().read_to_string().unwrap())
    }

    pub fn state_of(page: &str) -> String {
        value_of(page.split_once('?').unwrap().1, "state")
    }

    pub fn connect(&self) {
        let nth = self.opened.lock().unwrap().len();
        self.act("connect", json!({ "client": CLIENT }));
        let page = self.sign_in_page(nth);
        let (status, _) =
            Self::come_back(&page, &format!("code=good&state={}", Self::state_of(&page)));
        assert_eq!(status, 200);
    }

    /// Loaded, and the check that loaded it over: when it was checked is stored just after.
    pub fn ready(&self) {
        until(|| {
            let mailbox = self.list("all")["mailbox"].clone();
            let over = mailbox["status"]["state"] == "ready" && !mailbox["checkedAt"].is_null();
            over.then_some(())
        });
    }

    /// Asks for a check and waits for what it brings.
    pub fn check_until<T>(&self, look: impl FnMut() -> Option<T>) -> T {
        self.act("check_now", Value::Null);
        until(look)
    }

    /// Every byte of the files under the data folder whose name contains `name`.
    pub fn bytes_of(folder: &Path, name: &str) -> String {
        let mut out = String::new();
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                out += &Self::bytes_of(&entry.path(), name);
            } else if entry.file_name().to_string_lossy().contains(name) {
                // SQLite may remove its side files as they are listed.
                let bytes = std::fs::read(entry.path()).unwrap_or_default();
                out += &String::from_utf8_lossy(&bytes);
            }
        }
        out
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.quit();
    }
}

fn local(seconds: i64) -> String {
    let day = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    // The tests only look around the sample day.
    let december_first = 20_788;
    let (month, date) = if day >= december_first {
        (12, day - december_first + 1)
    } else {
        (11, day - december_first + 31)
    };
    format!(
        "2026-{month:02}-{date:02}T{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

pub fn until<T>(mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(seen) = look() {
            return seen;
        }
        assert!(Instant::now() < end, "nothing happened");
        thread::sleep(Duration::from_millis(10));
    }
}

pub fn not_found(error: &AppError) {
    assert_eq!(error.code, ErrorCode::NotFound, "{}", error.message);
}
