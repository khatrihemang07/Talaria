//! Gmail, over its API, with the user's own Google project.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use talaria_core::{AppError, ErrorCode};

use crate::parse::percent;
use crate::quota::{self, Meter};
use crate::service::{Arrived, Fault, History, Letter, Part, Service, SignIn};
use crate::setup::{Endpoints, Opener};
use crate::statements::{Found, Wanted};
use crate::{actions, files, gmail, statements};

const SCOPE: &str = "https://www.googleapis.com/auth/gmail.modify";
const SECRETS: &str = "google.json";
const PATIENCE: Duration = Duration::from_secs(30);
/// The most an answer of the API may weigh: a conversation with its bodies.
const MOST: u64 = 60 * 1024 * 1024;

/// What is kept in the owner-only file.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Secrets {
    client_id: String,
    client_secret: String,
    refresh_token: String,
    address: String,
    #[serde(default)]
    name: String,
}

struct Shared {
    file: PathBuf,
    endpoints: Endpoints,
    open: Opener,
    patience: Duration,
    agent: ureq::Agent,
    secrets: Mutex<Option<Secrets>>,
    /// The token of this hour, and when it runs out.
    access: Mutex<Option<(String, Instant)>>,
    meter: Meter,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unpercent(text: &str) -> String {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let pair = [bytes.next(), bytes.next()];
                let hex = pair.map(|b| b.and_then(|b| char::from(b).to_digit(16)));
                if let [Some(high), Some(low)] = hex {
                    out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
                }
            }
            other => out.push(other),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What a status means. A 403 that names a rate limit is one to wait out.
fn fault(status: u16, body: &str) -> Fault {
    match status {
        429 => Fault::TooFast,
        403 if body.contains("ateLimitExceeded") => Fault::TooFast,
        500..=599 => Fault::Busy,
        403 if body.contains("accessNotConfigured") || body.contains("SERVICE_DISABLED") => {
            Fault::ApiOff
        }
        other => Fault::Refused(other),
    }
}

pub(crate) struct Google(Arc<Shared>);

impl Google {
    pub fn new(
        dir: &std::path::Path,
        endpoints: Endpoints,
        open: Opener,
        patience: Duration,
        meter: Meter,
    ) -> Self {
        let file = dir.join(SECRETS);
        let secrets = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(PATIENCE))
            .build()
            .new_agent();
        Self(Arc::new(Shared {
            file,
            endpoints,
            open,
            patience,
            agent,
            secrets: Mutex::new(secrets),
            access: Mutex::default(),
            meter,
        }))
    }
}

/// An answer of the sign-in's address: the status and what it said.
fn form(shared: &Shared, url: &str, fields: &[(&str, &str)]) -> Result<(u16, String), Fault> {
    let response = shared
        .agent
        .post(url)
        .send_form(fields.iter().copied())
        .map_err(|_| Fault::Offline)?;
    let status = response.status().as_u16();
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|_| Fault::Offline)?;
    Ok((status, body))
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_in: u64,
    #[serde(default)]
    scope: String,
}

impl Shared {
    fn token(&self) -> Result<String, Fault> {
        if let Some((token, until)) = lock(&self.access).clone()
            && Instant::now() < until
        {
            return Ok(token);
        }
        let secrets = lock(&self.secrets).clone().ok_or(Fault::SignedOut)?;
        let (status, body) = form(
            self,
            &self.endpoints.token,
            &[
                ("grant_type", "refresh_token"),
                ("client_id", &secrets.client_id),
                ("client_secret", &secrets.client_secret),
                ("refresh_token", &secrets.refresh_token),
            ],
        )?;
        if status != 200 {
            let refused = ["invalid_grant", "invalid_client", "unauthorized_client"]
                .iter()
                .any(|e| body.contains(e));
            return Err(if refused {
                Fault::SignedOut
            } else {
                fault(status, &body)
            });
        }
        let tokens: Tokens = serde_json::from_str(&body).map_err(|_| Fault::Offline)?;
        let life = Duration::from_secs(tokens.expires_in.saturating_sub(60));
        *lock(&self.access) = Some((tokens.access_token.clone(), Instant::now() + life));
        Ok(tokens.access_token)
    }

    /// One call of the API, with a new token should the held one be refused.
    fn call(&self, path: &str, body: Option<&Value>, delete: bool) -> Result<Value, Fault> {
        let url = format!("{}/gmail/v1/users/me/{path}", self.endpoints.api);
        for again in [false, true] {
            let bearer = format!("Bearer {}", self.token()?);
            self.meter
                .spend(quota::cost(path, body.is_some() || delete));
            let response = match body {
                Some(body) => self
                    .agent
                    .post(&url)
                    .header("authorization", &bearer)
                    .header("content-type", "application/json")
                    .send(body.to_string()),
                None if delete => self
                    .agent
                    .delete(&url)
                    .header("authorization", &bearer)
                    .call(),
                None => self.agent.get(&url).header("authorization", &bearer).call(),
            }
            .map_err(|_| Fault::Offline)?;
            let status = response.status().as_u16();
            let asked = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()?.trim().parse().ok())
                .map(Duration::from_secs);
            let text = response
                .into_body()
                .into_with_config()
                .limit(MOST)
                .read_to_string()
                .map_err(|_| Fault::Offline)?;
            match status {
                401 if !again => *lock(&self.access) = None,
                401 => return Err(Fault::SignedOut),
                200..=299 if text.is_empty() => return Ok(Value::Null),
                // A cut answer is a lost one.
                200..=299 => return serde_json::from_str(&text).map_err(|_| Fault::Offline),
                other => {
                    let fault = fault(other, &text);
                    if fault == Fault::TooFast {
                        self.meter.slow_down(asked);
                    }
                    return Err(fault);
                }
            }
        }
        Err(Fault::SignedOut)
    }

    fn get(&self, path: &str) -> Result<Value, Fault> {
        self.call(path, None, false)
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, Fault> {
        self.call(path, Some(body), false)
    }
}

/// `None` for a thing that is not there.
fn found(answer: Result<Value, Fault>) -> Result<Option<Value>, Fault> {
    match answer {
        Ok(value) => Ok(Some(value)),
        Err(Fault::Refused(404)) => Ok(None),
        Err(fault) => Err(fault),
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// The id an answer names something by. One that names nothing tells nothing: it is taken as
/// lost, so that nothing is believed to have happened by it.
fn named(value: &Value) -> Result<String, Fault> {
    value
        .as_str()
        .filter(|id| !id.is_empty())
        .map(Into::into)
        .ok_or(Fault::Offline)
}

fn pair(message: &Value) -> Result<(String, String), Fault> {
    Ok((named(&message["id"])?, named(&message["threadId"])?))
}

fn decode(data: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(data.trim_end_matches('=')).ok()
}

impl Service for Google {
    fn address(&self) -> Option<String> {
        lock(&self.0.secrets).as_ref().map(|s| s.address.clone())
    }

    /// Gmail's search lags, so the newest mails are listed and read instead.
    fn recent(&self, since: i64, most: usize) -> Result<Vec<Arrived>, Fault> {
        let answer = self.0.get("messages?maxResults=25&includeSpamTrash=true")?;
        let mut out = Vec::new();
        // Listed newest first, though not to the second: a few older ones end the reading.
        let mut older = 0;
        for listed in answer["messages"].as_array().into_iter().flatten() {
            if out.len() == most {
                break;
            }
            let id = named(&listed["id"])?;
            let path = format!(
                "messages/{}?format=metadata&metadataHeaders=From&metadataHeaders=Subject",
                percent(&id)
            );
            let Some(message) = found(self.0.get(&path))? else {
                continue;
            };
            let at = message["internalDate"].as_str();
            if at.and_then(|at| at.parse::<i64>().ok()).unwrap_or(0) < since {
                older += 1;
                if older == 3 {
                    break;
                }
                continue;
            }
            // Without their words there is nothing more to fetch.
            out.extend(gmail::arrived(&message, &|_, _| Ok(Vec::new()))?);
        }
        Ok(out)
    }

    fn arrived(&self, id: &str) -> Result<Option<Arrived>, Fault> {
        let path = format!("messages/{}?format=full", percent(id));
        let message = match found(self.0.get(&path)) {
            // What it says of an id that is not one.
            Err(Fault::Refused(400)) => None,
            other => other?,
        };
        let Some(message) = message else {
            return Ok(None);
        };
        let fetch = |mail: &str, attachment: &str| self.attachment(mail, attachment);
        gmail::arrived(&message, &fetch)
    }

    fn name(&self) -> String {
        lock(&self.0.secrets)
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_default()
    }

    fn sign_in(self: Arc<Self>, client: &str, known: Option<String>) -> Result<SignIn, AppError> {
        let secrets = client_of(client)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|l| l.set_nonblocking(true).map(|()| l))
            .map_err(unstarted)?;
        let port = listener.local_addr().map_err(unstarted)?.port();
        let redirect = format!("http://127.0.0.1:{port}");
        let state = actions::random()?;
        let verifier = actions::random()? + &actions::random()?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let page = format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={challenge}\
             &code_challenge_method=S256&state={state}&access_type=offline&prompt=consent",
            self.0.endpoints.auth,
            percent(&secrets.client_id),
            percent(&redirect),
            percent(SCOPE),
        );
        if !(self.0.open)(&page) {
            // Refused, not failed: Mail itself is well.
            return Err(AppError::new(
                ErrorCode::Prerequisite,
                "The browser could not be opened.",
            ));
        }
        let shared = self.0.clone();
        Ok(Box::new(move |cancel: &AtomicBool| {
            let until = Instant::now() + shared.patience;
            loop {
                if cancel.load(Ordering::SeqCst) {
                    return Err(None);
                }
                if Instant::now() >= until {
                    return Err(Some("Signing in took too long.".into()));
                }
                let Ok((stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(20));
                    continue;
                };
                let Some(query) = request(&stream) else {
                    continue;
                };
                let value = |name: &str| {
                    query
                        .split('&')
                        .filter_map(|p| p.split_once('='))
                        .find(|(k, _)| *k == name)
                        .map(|(_, v)| unpercent(v))
                };
                if value("state").as_deref() != Some(state.as_str()) {
                    answer(&stream, 400, "That page does not belong to this sign-in.");
                    continue;
                }
                let result = match value("code") {
                    Some(code) => shared.exchange(
                        secrets.clone(),
                        &code,
                        &verifier,
                        &redirect,
                        known.as_deref(),
                        cancel,
                    ),
                    None => Err(Some("Google did not allow the connection.".into())),
                };
                match &result {
                    Ok(_) => answer(&stream, 200, "Connected."),
                    Err(Some(reason)) => answer(&stream, 200, &format!("Not connected. {reason}")),
                    Err(None) => answer(&stream, 200, "Not connected."),
                }
                return result;
            }
        }))
    }

    /// The token is deleted here and never revoked: Google's permission is per user and project,
    /// so revoking ours could end that of the user's other tools.
    fn sign_out(&self) {
        let mut secrets = lock(&self.0.secrets);
        *secrets = None;
        *lock(&self.0.access) = None;
    }

    fn now(&self) -> Result<String, Fault> {
        Ok(text(&self.0.get("profile")?["historyId"]))
    }

    fn room(&self) -> Duration {
        self.0.meter.room(quota::CONVERSATION)
    }

    fn list(&self, page: Option<&str>) -> Result<(Vec<String>, Option<String>), Fault> {
        let mut path = "threads?maxResults=100&q=newer_than%3A30d".to_string();
        if let Some(page) = page {
            path.push_str("&pageToken=");
            path.push_str(&percent(page));
        }
        let answer = self.0.get(&path)?;
        let ids = answer["threads"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| named(&t["id"]))
            .collect::<Result<_, _>>()?;
        Ok((ids, answer["nextPageToken"].as_str().map(Into::into)))
    }

    fn bulk(&self, id: &str) -> Result<Option<bool>, Fault> {
        let path = format!(
            "messages/{}?format=metadata&metadataHeaders=List-Unsubscribe&metadataHeaders=Precedence",
            percent(id)
        );
        Ok(found(self.0.get(&path))?.map(|message| gmail::sent_to_many(&message)))
    }

    fn thread(&self, id: &str) -> Result<Option<Vec<Letter>>, Fault> {
        let path = format!("threads/{}?format=full", percent(id));
        let Some(answer) = found(self.0.get(&path))? else {
            return Ok(None);
        };
        let mut letters = Vec::new();
        for message in answer["messages"].as_array().into_iter().flatten() {
            let fetch = |mail: &str, attachment: &str| self.attachment(mail, attachment);
            if let Some(letter) = gmail::letter(message, &fetch)? {
                letters.push(letter);
            }
        }
        Ok(Some(letters))
    }

    fn history(&self, since: &str) -> Result<Option<History>, Fault> {
        let mut threads = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut path = format!("history?maxResults=500&startHistoryId={}", percent(since));
            if let Some(page) = &page {
                path.push_str("&pageToken=");
                path.push_str(&percent(page));
            }
            let Some(answer) = found(self.0.get(&path))? else {
                return Ok(None);
            };
            for change in answer["history"].as_array().into_iter().flatten() {
                for message in change["messages"].as_array().into_iter().flatten() {
                    threads.push(named(&message["threadId"])?);
                }
            }
            page = answer["nextPageToken"].as_str().map(Into::into);
            if page.is_none() {
                let now = text(&answer["historyId"]);
                return Ok(Some(History { threads, now }));
            }
        }
    }

    fn label_thread(&self, id: &str, add: &[&str], remove: &[&str]) -> Result<(), Fault> {
        let body = json!({"addLabelIds": add, "removeLabelIds": remove});
        match self
            .0
            .post(&format!("threads/{}/modify", percent(id)), &body)
        {
            // Gone from there, so there is nothing to change.
            Err(Fault::Refused(404)) | Ok(_) => Ok(()),
            Err(fault) => Err(fault),
        }
    }

    fn label_mails(&self, mails: &[String], add: &[&str], remove: &[&str]) -> Result<(), Fault> {
        let mut body = json!({ "ids": mails });
        if !add.is_empty() {
            body["addLabelIds"] = json!(add);
        }
        if !remove.is_empty() {
            body["removeLabelIds"] = json!(remove);
        }
        self.0.post("messages/batchModify", &body).map(drop)
    }

    fn trash(&self, thread: &str) -> Result<(), Fault> {
        let path = format!("threads/{}/trash", percent(thread));
        match self.0.post(&path, &json!({})) {
            // Gone from there, so there is nothing to move.
            Err(Fault::Refused(404)) | Ok(_) => Ok(()),
            Err(fault) => Err(fault),
        }
    }

    fn untrash(&self, thread: &str) -> Result<(), Fault> {
        let path = format!("threads/{}/untrash", percent(thread));
        self.0.post(&path, &json!({})).map(drop)
    }

    fn draft_create(&self, raw: &[u8], thread: Option<&str>) -> Result<(String, String), Fault> {
        let mut message = json!({"raw": URL_SAFE.encode(raw)});
        if let Some(thread) = thread {
            message["threadId"] = json!(thread);
        }
        let draft = self.0.post("drafts", &json!({ "message": message }))?;
        Ok((named(&draft["id"])?, named(&draft["message"]["threadId"])?))
    }

    fn draft_find(
        &self,
        message_id: &str,
        thread: Option<&str>,
    ) -> Result<Option<(String, String)>, Fault> {
        // Gmail's search lags, so the newest drafts are read instead.
        let answer = self.0.get("drafts?maxResults=50")?;
        for draft in answer["drafts"].as_array().into_iter().flatten() {
            let its = named(&draft["message"]["threadId"])?;
            if thread.is_some_and(|t| t != its) {
                continue;
            }
            let id = named(&draft["id"])?;
            let path = format!("drafts/{}?format=metadata", percent(&id));
            let Some(whole) = found(self.0.get(&path))? else {
                continue;
            };
            if gmail::marked(&whole["message"], message_id) {
                return Ok(Some((id, its)));
            }
        }
        Ok(None)
    }

    fn draft_send(&self, draft: &str) -> Result<Option<(String, String)>, Fault> {
        let sent = found(self.0.post("drafts/send", &json!({ "id": draft })))?;
        sent.map(|message| pair(&message)).transpose()
    }

    fn draft_delete(&self, draft: &str) -> Result<(), Fault> {
        found(
            self.0
                .call(&format!("drafts/{}", percent(draft)), None, true),
        )
        .map(drop)
    }

    fn find_sent(
        &self,
        message_id: &str,
        thread: Option<&str>,
    ) -> Result<Option<(String, String)>, Fault> {
        let ours = |m: &Value| {
            let sent = m["labelIds"]
                .as_array()
                .is_some_and(|l| l.iter().any(|l| l == "SENT"));
            sent && gmail::marked(m, message_id)
        };
        if let Some(thread) = thread {
            let path = format!("threads/{}?format=metadata", percent(thread));
            let Some(answer) = found(self.0.get(&path))? else {
                return Ok(None);
            };
            let mut messages = answer["messages"].as_array().into_iter().flatten();
            return messages.find(|m| ours(m)).map(pair).transpose();
        }
        // Gmail's search lags, so the newest sent mails are read instead.
        let answer = self.0.get("messages?labelIds=SENT&maxResults=25")?;
        for message in answer["messages"].as_array().into_iter().flatten() {
            let path = format!(
                "messages/{}?format=metadata",
                percent(&text(&message["id"]))
            );
            if let Some(whole) = found(self.0.get(&path))?
                && ours(&whole)
            {
                return pair(&whole).map(Some);
            }
        }
        Ok(None)
    }

    fn part(&self, message: &str, part: &Part) -> Result<Vec<u8>, Fault> {
        let attachment = part.attachment.as_deref().ok_or(Fault::Refused(404))?;
        match self.attachment(message, attachment) {
            // Gmail's ids for attachments change: ask the mail for the one it has now.
            Err(Fault::Refused(_)) => {
                let path = format!("messages/{}?format=full", percent(message));
                let whole = self.0.get(&path)?;
                let now =
                    gmail::attachment_of(&whole["payload"], &part.id).ok_or(Fault::Refused(404))?;
                self.attachment(message, &now)
            }
            other => other,
        }
    }

    fn room_for(&self, units: u32) -> Duration {
        self.0.meter.room(units)
    }

    fn statement_ids(
        &self,
        wanted: &Wanted,
        page: Option<&str>,
    ) -> Result<(Vec<String>, Option<String>), Fault> {
        let mut path = format!(
            "messages?maxResults=500&q={}",
            percent(&statements::query(wanted))
        );
        if let Some(page) = page {
            path.push_str("&pageToken=");
            path.push_str(&percent(page));
        }
        let answer = self.0.get(&path)?;
        let ids = answer["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| named(&m["id"]))
            .collect::<Result<_, _>>()?;
        Ok((ids, answer["nextPageToken"].as_str().map(Into::into)))
    }

    fn statement_mail(&self, id: &str, whole: bool) -> Result<Option<Found>, Fault> {
        let form = if whole {
            "full"
        } else {
            "metadata&metadataHeaders=From&metadataHeaders=Subject\
             &metadataHeaders=Authentication-Results"
        };
        let path = format!("messages/{}?format={form}", percent(id));
        match found(self.0.get(&path)) {
            // What it says of an id that is not one.
            Err(Fault::Refused(400)) => Ok(None),
            answer => Ok(answer?.as_ref().and_then(statements::found)),
        }
    }
}

impl Google {
    fn attachment(&self, message: &str, attachment: &str) -> Result<Vec<u8>, Fault> {
        let path = format!(
            "messages/{}/attachments/{}",
            percent(message),
            percent(attachment)
        );
        let answer = self.0.get(&path)?;
        decode(&text(&answer["data"])).ok_or(Fault::Offline)
    }
}

impl Shared {
    /// Turns the code from the browser into a signed-in account, or says why not.
    fn exchange(
        &self,
        mut secrets: Secrets,
        code: &str,
        verifier: &str,
        redirect: &str,
        known: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<String, Option<String>> {
        let said = |fault: Fault| {
            Some(match fault {
                Fault::ApiOff => format!("{} Then connect again.", fault.reason()),
                _ => fault.reason().to_string(),
            })
        };
        let refused = || Some("Google did not accept the sign-in.".to_string());
        let (status, body) = form(
            self,
            &self.endpoints.token,
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect),
                ("client_id", &secrets.client_id),
                ("client_secret", &secrets.client_secret),
            ],
        )
        .map_err(said)?;
        let tokens: Tokens = serde_json::from_str(&body)
            .ok()
            .filter(|_| status == 200)
            .ok_or_else(refused)?;
        if !tokens.scope.split_whitespace().any(|s| s == SCOPE) {
            return Err(Some(
                "Talaria was not allowed to read and send your mail. Connect again and leave \
                 that box ticked."
                    .into(),
            ));
        }
        if tokens.refresh_token.is_empty() {
            return Err(refused());
        }
        let life = Duration::from_secs(tokens.expires_in.saturating_sub(60));
        let token = tokens.access_token.clone();
        let read = |path: &str| -> Result<Value, Fault> {
            let response = self
                .agent
                .get(format!("{}/gmail/v1/users/me/{path}", self.endpoints.api))
                .header("authorization", format!("Bearer {token}"))
                .call()
                .map_err(|_| Fault::Offline)?;
            let status = response.status().as_u16();
            let body = response
                .into_body()
                .read_to_string()
                .map_err(|_| Fault::Offline)?;
            if status == 200 {
                serde_json::from_str(&body).map_err(|_| Fault::Offline)
            } else {
                Err(fault(status, &body))
            }
        };
        let profile = read("profile").map_err(said)?;
        secrets.address = text(&profile["emailAddress"]);
        if secrets.address.is_empty() {
            return Err(refused());
        }
        if let Some(known) = known
            && !known.eq_ignore_ascii_case(&secrets.address)
        {
            return Err(Some(format!(
                "Mail holds the mail of {known}. Disconnect it before connecting another account."
            )));
        }
        // A name is welcome, not needed.
        secrets.name = read("settings/sendAs")
            .ok()
            .and_then(|all| {
                let default = all["sendAs"]
                    .as_array()?
                    .iter()
                    .find(|a| a["isDefault"] == true)?;
                Some(text(&default["displayName"]))
            })
            .unwrap_or_default();
        secrets.refresh_token = tokens.refresh_token;
        let kept = serde_json::to_vec(&secrets).map_err(|_| refused())?;
        // Nothing is written once Mail has given the sign-in up: stopping raises `cancel` before
        // anything is deleted, and deleting waits for this lock.
        let mut held = lock(&self.secrets);
        if cancel.load(Ordering::SeqCst) {
            return Err(None);
        }
        files::write_private(&self.file, &kept)
            .map_err(|_| Some("The sign-in could not be kept.".to_string()))?;
        let address = secrets.address.clone();
        *held = Some(secrets);
        *lock(&self.access) = Some((tokens.access_token, Instant::now() + life));
        Ok(address)
    }
}

fn unstarted(e: std::io::Error) -> AppError {
    AppError {
        details: Some(e.to_string()),
        ..AppError::new(ErrorCode::Prerequisite, "Signing in could not be started.")
    }
}

/// The client of the file downloaded from Google.
fn client_of(text_of_file: &str) -> Result<Secrets, AppError> {
    let bad = || {
        AppError::validation(
            "That is not a client file from Google. Choose the one downloaded for a Desktop app.",
        )
    };
    let file: Value = serde_json::from_str(text_of_file.trim()).map_err(|_| bad())?;
    if file.get("web").is_some() {
        return Err(AppError::validation(
            "That is a Web application client. Create a Desktop app client in the same project \
             and choose its file.",
        ));
    }
    let secrets = Secrets {
        client_id: text(&file["installed"]["client_id"]),
        client_secret: text(&file["installed"]["client_secret"]),
        ..Secrets::default()
    };
    if secrets.client_id.is_empty() || secrets.client_secret.is_empty() {
        return Err(bad());
    }
    Ok(secrets)
}

/// The query of the one request a browser makes, if it is one for us.
fn request(stream: &TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let mut line = String::new();
    BufReader::new(stream.take(16 * 1024))
        .read_line(&mut line)
        .ok()?;
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    let query = target.split_once('?').map(|(_, query)| query.to_string());
    if query.is_none() {
        answer(stream, 404, "Not found.");
    }
    query
}

/// The page shown at the end.
fn answer(mut stream: &TcpStream, status: u16, said: &str) {
    let said = said.replace('&', "&amp;").replace('<', "&lt;");
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Talaria</title>\
         <body style=\"font:16px system-ui;margin:3em\"><p>{said}</p><p>Return to Talaria.</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}
