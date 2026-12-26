//! The browser work against the practice pages in `tests/practice`, served from this computer.
//! The tests marked `ignore` drive ego-browser: run them with `make test-browser`. The whole
//! module with the installed `claude` is in [`super::whole`].
//!
//! `TALARIA_TEST_WINDOW=left,top` puts the browser window there.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::{BufRead, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use serde_json::{Value, json};
use talaria_core::AppError;

use super::commands::{Reply, Work, space_name};
use super::ego::Ego;
use super::serve::{Folder, Server};
use super::snapshot::element;
use super::{bounds, posting, resume_name};
use crate::reach::{Brief, Claim, Desk, Gate, Halt, Login, Posting, Proposed, Ruling, Seen};

const PASSWORD: &str = "Invented-pw@9x";

/// The practice pages on one port, and again on another for frames of another site.
pub(super) struct Site {
    address: String,
}

fn practice() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/practice")
}

fn serve(listener: TcpListener, other: String) {
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let other = other.clone();
            thread::spawn(move || {
                let mut reader = BufReader::new(stream);
                let mut first = String::new();
                reader.read_line(&mut first).ok()?;
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).ok()?;
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap_or(0);
                    }
                }
                std::io::copy(&mut (&mut reader).take(length), &mut std::io::sink()).ok()?;
                let name = first.split(' ').nth(1)?.split(['?', '#']).next()?;
                let file = practice().join(name.trim_start_matches('/'));
                let body = fs::read_to_string(file).map(|b| b.replace("{{OTHER}}", &other));
                let (status, body) = match body {
                    Ok(body) => ("200 OK", body),
                    Err(_) => ("404 Not Found", "Not found".into()),
                };
                reader
                    .get_mut()
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .ok()
            });
        }
    });
}

impl Site {
    pub fn new() -> Self {
        let one = TcpListener::bind("127.0.0.1:0").unwrap();
        let two = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://127.0.0.1:{}", one.local_addr().unwrap().port());
        // The same computer under another name is another site to the browser.
        let other = format!("http://localhost:{}", two.local_addr().unwrap().port());
        serve(one, other.clone());
        serve(two, other);
        Self { address }
    }

    pub fn page(&self, name: &str) -> String {
        format!("{}/{name}", self.address)
    }
}

/// What a desk was told.
#[derive(Default)]
struct Told {
    seen: Vec<(String, String, usize)>,
    answers: Vec<(u32, Proposed)>,
    clicks: Vec<(u32, String, bool, bool)>,
    claims: Vec<String>,
    steps: Vec<String>,
    looked: u32,
    new_logins: Vec<usize>,
}

/// A desk with the few rules the work can run into.
#[derive(Default)]
struct Fake(Mutex<Told>);

impl Fake {
    fn told(&self) -> std::sync::MutexGuard<'_, Told> {
        self.0.lock().unwrap()
    }
}

fn plain(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl Desk for Fake {
    fn seen(&self, page: Seen) -> Result<u32, AppError> {
        let mut told = self.told();
        told.seen
            .push((page.address, page.text, page.picture.len()));
        Ok(u32::try_from(told.seen.len()).unwrap())
    }

    fn answer(&self, page: u32, proposed: Vec<Proposed>) -> Result<Vec<String>, AppError> {
        let mut told = self.told();
        let problems = proposed
            .iter()
            .filter(|p| p.value.is_none() && p.required)
            .map(|p| format!("\"{}\" is left for the user.", p.question))
            .collect();
        told.answers.extend(proposed.into_iter().map(|p| (page, p)));
        Ok(problems)
    }

    fn click(&self, page: u32, label: &str, last: bool) -> Result<Gate, AppError> {
        let mut told = self.told();
        let open = told
            .answers
            .iter()
            .any(|(_, p)| p.value.is_none() && p.required);
        told.clicks.push((page, label.to_owned(), last, !open));
        Ok(if open {
            Gate::Refused("A required question is open. Stop with questions.".into())
        } else {
            Gate::Go
        })
    }

    fn not_sent(&self, words: &str) -> Result<Gate, AppError> {
        let told = self.told();
        let shown = told
            .seen
            .last()
            .is_some_and(|(_, text, _)| plain(text).contains(&plain(words)));
        Ok(if shown {
            Gate::Go
        } else {
            Gate::Refused("The page does not show that.".into())
        })
    }

    fn unmade(&self) -> Result<(), AppError> {
        Ok(())
    }

    fn end(&self, claim: Claim) -> Result<Ruling, AppError> {
        let mut told = self.told();
        if let Claim::Applied(words) = &claim {
            let page = told.seen.last().map(|(_, text, _)| plain(text));
            if !page.is_some_and(|page| page.contains(&plain(words))) {
                return Ok(Ruling::NotYet("Those words are not on the page.".into()));
            }
        }
        told.claims.push(format!("{claim:?}"));
        Ok(Ruling::Over)
    }

    fn looked(&self) {
        self.told().looked += 1;
    }

    fn step(&self, text: &str, _trouble: bool) {
        self.told().steps.push(text.to_owned());
    }

    fn login(&self, _address: &str) -> Option<Login> {
        None
    }

    fn new_login(&self, _address: &str, length: usize) -> Result<Login, AppError> {
        self.told().new_logins.push(length);
        let mut password = PASSWORD.to_owned();
        while password.len() < length {
            password.push('k');
        }
        Ok(Login {
            username: "sam@example.com".into(),
            password: Some(password),
        })
    }
}

const PROFILE: &str = "Name: Sam Example
Email: sam@example.com
Phone: +91 90000 00000
Current city: Pune, India
Country: India
Date of birth: 2001-04-12
Highest degree: Bachelor's in Computer Science, 2023
Years of professional experience: 2
Notice period: 30 days
Earliest start date: 1 March 2027
Work permit: Citizen of India, needs no sponsorship in India";

pub(super) const RESUME: &str = "Sam Example. Software engineer, 2 years. Built backend services in Rust and Python at Invented Works; a React dashboard; CI pipelines with containers. B.Tech Computer Science, Invented Institute, 2023.";

fn brief(name: &str, link: String, resume: Option<PathBuf>) -> Brief {
    Brief {
        job: format!("job-{name}"),
        space: format!("test-{name}"),
        link,
        title: String::new(),
        company: String::new(),
        description: String::new(),
        profile: PROFILE.into(),
        resume,
        resume_text: RESUME.into(),
        told: Vec::new(),
        before: Vec::new(),
        answered: Vec::new(),
        review: false,
        approved: false,
        attempt: 1,
    }
}

/// A one-page PDF that says nothing much.
fn pdf(folder: &Path) -> PathBuf {
    let path = folder.join("r1.pdf");
    fs::write(&path, "%PDF-1.4\n1 0 obj<</Type/Catalog>>endobj\n%%EOF\n").unwrap();
    path
}

pub(super) fn window() -> Option<Value> {
    let place = std::env::var("TALARIA_TEST_WINDOW").ok()?;
    let (left, top) = place.split_once(',')?;
    Some(json!({
        "left": left.parse::<i32>().ok()?,
        "top": top.parse::<i32>().ok()?,
        "width": 1100,
        "height": 760,
    }))
}

/// Closes a test's space, also when the test fails.
struct Space(String);

impl Drop for Space {
    fn drop(&mut self) {
        let folder = Folder::new().unwrap();
        let config = json!({"cmd": "close", "space": space_name(&self.0), "create": false});
        let _ = Ego::find()
            .unwrap()
            .round(config, folder.path(), &Halt::default());
    }
}

/// An attempt driven by hand, with no AI.
struct Hand {
    work: Work,
    desk: Arc<Fake>,
    printed: String,
    _space: Space,
    _folder: Folder,
    _site: Site,
}

impl Hand {
    fn open(name: &str, file: &str) -> Self {
        let site = Site::new();
        let folder = Folder::new().unwrap();
        let resume = pdf(folder.path());
        let brief = brief(name, site.page(file), None);
        let desk = Arc::new(Fake::default());
        let mut work = Work::new(
            Ego::find().expect("ego-browser"),
            desk.clone(),
            Halt::default(),
            brief.clone(),
            folder.path().to_owned(),
            Some(resume),
        );
        work.window = window();
        let mut hand = Self {
            work,
            desk,
            printed: String::new(),
            _space: Space(brief.space),
            _folder: folder,
            _site: site,
        };
        hand.say(&["page"], "");
        hand
    }

    fn say(&mut self, args: &[&str], input: &str) -> Reply {
        let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        let started = Instant::now();
        let reply = self.work.handle(&args, input);
        println!(
            "--- {} {input} ({:.1}s, {})\n{}",
            args.join(" "),
            started.elapsed().as_secs_f32(),
            if reply.ok { "ok" } else { "no" },
            reply.text
        );
        // A refusal prints no page: the refs held are still those of the last one.
        if reply.ok {
            self.printed.clone_from(&reply.text);
        }
        reply
    }

    fn must(&mut self, args: &[&str], input: &str) -> String {
        let reply = self.say(args, input);
        assert!(reply.ok, "{}", reply.text);
        reply.text
    }

    fn refs(&self) -> impl Iterator<Item = &str> {
        self.printed
            .split("[ref=")
            .skip(1)
            .filter_map(|rest| rest.split([',', ']']).next())
    }

    /// The ref of the element with this name or these words.
    fn named(&self, label: &str) -> String {
        self.refs()
            .find(|r| element(&self.printed, r).is_some_and(|e| e.label == label))
            .unwrap_or_else(|| panic!("nothing is called {label}:\n{}", self.printed))
            .to_owned()
    }

    /// The ref of the first element after these words.
    fn after(&self, words: &str) -> String {
        let (_, rest) = self
            .printed
            .split_once(&format!("\"{words}"))
            .unwrap_or_else(|| panic!("{words} is not there:\n{}", self.printed));
        rest.split("[ref=")
            .nth(1)
            .and_then(|r| r.split([',', ']']).next())
            .unwrap()
            .to_owned()
    }

    fn fill(&mut self, pairs: &[(&str, &str)]) {
        let actions: Vec<Value> = pairs
            .iter()
            .map(|(label, value)| json!({"ref": self.after(label), "act": "fill", "value": value}))
            .collect();
        let text = self.must(&["do"], &Value::from(actions).to_string());
        assert!(!text.contains("failed"), "{text}");
    }

    fn applied(&mut self, company: &str) {
        let words = format!("Thank you for applying to {company}");
        assert!(self.printed.contains(&words), "{}", self.printed);
        self.must(&["done", "applied", &words], "");
    }
}

const ANSWERED: &str =
    r#"[{"question": "Full name", "answer": "Sam Example", "basis": "stated", "required": true}]"#;

#[test]
#[ignore = "drives ego-browser"]
fn a_plain_form_of_two_pages() {
    let mut hand = Hand::open("two", "twopage.html");
    let link = hand.named("Apply now");
    let refused = hand.say(&["do"], &format!(r#"[{{"ref": {link}, "act": "click"}}]"#));
    assert!(
        !refused.ok && refused.text.contains("next"),
        "{}",
        refused.text
    );
    hand.must(&["next", &link], "");
    hand.fill(&[
        ("Full name", "Sam Example"),
        ("Email", "sam@example.com"),
        ("Phone", "+91 90000 00000"),
        ("Current city", "Pune"),
    ]);
    let next = hand.named("Next");
    hand.must(&["next", &next], ANSWERED);
    assert!(
        hand.printed.contains("options: Choose | Immediately"),
        "{}",
        hand.printed
    );
    assert!(hand.printed.contains("not ticked"), "{}", hand.printed);
    let radio = {
        let before = hand.printed.split_once("text \"Yes\"").unwrap().0;
        before
            .rsplit("[ref=")
            .next()
            .unwrap()
            .split(']')
            .next()
            .unwrap()
            .to_owned()
    };
    let boxes: Vec<String> = hand
        .printed
        .match_indices("checkbox [ref=")
        .map(|(at, found)| {
            hand.printed[at + found.len()..]
                .split(']')
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    let actions = json!([
        {"ref": hand.after("Notice period"), "act": "select", "value": "1 month"},
        {"ref": hand.after("Years of professional"), "act": "fill", "value": "2"},
        {"ref": radio, "act": "check"},
        {"ref": boxes[0], "act": "check"},
        {"ref": boxes[0], "act": "check"},
    ]);
    let text = hand.must(&["do"], &actions.to_string());
    assert!(
        text.contains("already ticked") && !text.contains("failed"),
        "{text}"
    );
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Larkspur Robotics");
    let told = hand.desk.told();
    assert_eq!(told.clicks.len(), 3);
    assert!(told.clicks[2].2, "the last click is marked last");
    assert!(
        told.seen.iter().all(|(_, _, picture)| *picture > 1000),
        "every page has a picture"
    );
    assert_eq!(told.claims.len(), 1);
    assert!(hand.work.over && hand.work.sent);
}

#[test]
#[ignore = "drives ego-browser"]
fn a_form_in_a_frame_of_another_site() {
    let mut hand = Hand::open("frame", "frame.html");
    assert!(hand.printed.contains("iframe"), "{}", hand.printed);
    hand.fill(&[("Full name", "Sam Example"), ("Email", "sam@example.com")]);
    let degree = hand.after("Highest degree");
    let wrong = hand.must(
        &["do"],
        &format!(r#"[{{"ref": {degree}, "act": "select", "value": "B.Tech"}}]"#),
    );
    assert!(wrong.contains("Master's"), "the options are named: {wrong}");
    let agree = {
        let before = hand.printed.split_once("text \"I agree").unwrap().0;
        before
            .rsplit("[ref=")
            .next()
            .unwrap()
            .split(']')
            .next()
            .unwrap()
            .to_owned()
    };
    hand.must(
        &["do"],
        &format!(r#"[{{"ref": {degree}, "act": "select", "value": "Bachelor's"}}, {{"ref": {agree}, "act": "check"}}]"#),
    );
    let send = hand.named("Send application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Quillfeather Labs");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_page_that_is_blank_at_first_is_waited_for() {
    let hand = Hand::open("blank", "blank.html");
    assert!(
        hand.printed.contains("Platform Engineer"),
        "{}",
        hand.printed
    );
}

#[test]
#[ignore = "drives ego-browser"]
fn a_location_prompt_is_answered_with_no() {
    let mut hand = Hand::open("where", "location.html");
    assert!(
        hand.printed.contains("Location not shared"),
        "{}",
        hand.printed
    );
    hand.fill(&[("Full name", "Sam Example")]);
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Cobalt Orchard");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_submit_that_only_shows_a_tab_sends_nothing() {
    let mut hand = Hand::open("tab", "tab.html");
    hand.fill(&[("Full name", "Sam Example"), ("Email", "sam@example.com")]);
    let send = hand.named("Submit");
    hand.must(&["submit", &send], ANSWERED);
    let early = hand.say(&["done", "applied", "Thank you for applying"], "");
    assert!(!early.ok, "{}", early.text);
    let text = hand.must(&["page", "--picture"], "");
    assert!(text.contains("Picture: "), "{text}");
    assert_eq!(hand.desk.told().looked, 1);
    let tick = hand.named_checkbox();
    hand.must(&["do"], &format!(r#"[{{"ref": {tick}, "act": "check"}}]"#));
    let send = hand.named("Send");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Pellworm Studio");
}

impl Hand {
    fn named_checkbox(&self) -> String {
        let (_, rest) = self.printed.split_once("checkbox [ref=").unwrap();
        rest.split(']').next().unwrap().to_owned()
    }
}

#[test]
#[ignore = "drives ego-browser"]
fn a_dropdown_that_ignores_fill() {
    let mut hand = Hand::open("drop", "dropdown.html");
    hand.fill(&[("Full name", "Sam Example")]);
    let country = hand.named("Select a country");
    let filled = hand.must(
        &["do"],
        &format!(r#"[{{"ref": {country}, "act": "fill", "value": "India"}}]"#),
    );
    assert!(filled.contains("failed"), "{filled}");
    hand.must(
        &["do"],
        &format!(r#"[{{"ref": {country}, "act": "click"}}]"#),
    );
    let india = hand.named("India");
    hand.must(&["do"], &format!(r#"[{{"ref": {india}, "act": "click"}}]"#));
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Sorrel and Finch");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_date_box_that_needs_key_presses() {
    let mut hand = Hand::open("date", "date.html");
    hand.fill(&[("Full name", "Sam Example")]);
    let when = hand.after("Earliest start date");
    let typed = hand.must(
        &["do"],
        &format!(r#"[{{"ref": {when}, "act": "type", "value": "01032027"}}]"#),
    );
    assert!(typed.contains("01/03/2027"), "{typed}");
    // Enter in a text box would send the form.
    let entered = hand.say(
        &["do"],
        &format!(r#"[{{"ref": {when}, "act": "press", "value": "Enter"}}]"#),
    );
    assert!(!entered.ok, "{}", entered.text);
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Thistledown Analytics");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_resume_is_uploaded() {
    let mut hand = Hand::open("upload", "upload.html");
    hand.fill(&[("Full name", "Sam Example")]);
    let file = hand.after("Resume");
    let text = hand.must(&["do"], &format!(r#"[{{"ref": {file}, "act": "upload"}}]"#));
    assert!(text.contains("r1.pdf"), "{text}");
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Juniper Tidewater");
}

#[test]
#[ignore = "drives ego-browser"]
fn an_account_gets_a_password_nobody_is_shown() {
    let mut hand = Hand::open("signup", "signup.html");
    let (email, one, two) = (
        hand.after("Email"),
        hand.after("Password *"),
        hand.after("Confirm password"),
    );
    let wrong = hand.say(&["sign-up", &email, &email], "");
    assert!(
        !wrong.ok && wrong.text.contains("nothing was typed"),
        "{}",
        wrong.text
    );
    let typed = hand.must(&["sign-up", &email, &one, &two, "--length", "12"], "");
    assert!(!typed.contains(PASSWORD), "{typed}");
    let create = hand.named("Create account");
    hand.must(&["next", &create], "[]");
    assert!(hand.printed.contains("Account made"), "{}", hand.printed);
    assert_eq!(hand.desk.told().new_logins.last(), Some(&12));
    hand.fill(&[("Full name", "Sam Example")]);
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Harbourlight");
    let told = hand.desk.told();
    assert!(
        told.seen
            .iter()
            .all(|(_, text, _)| !text.contains(PASSWORD))
    );
    assert!(told.steps.iter().all(|s| !s.contains(PASSWORD)));
}

#[test]
#[ignore = "drives ego-browser"]
fn a_dialog_that_asks_before_sending_is_agreed_to() {
    let mut hand = Hand::open("confirm", "confirm.html");
    hand.fill(&[("Full name", "Sam Example")]);
    let send = hand.named("Submit application");
    let text = hand.must(&["submit", &send], ANSWERED);
    assert!(text.contains("Send your application now?"), "{text}");
    hand.applied("Fernweh Transit");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_submit_with_no_confirmation_is_not_called_applied() {
    let mut hand = Hand::open("silent", "silent.html");
    hand.fill(&[("Full name", "Sam Example")]);
    let send = hand.named("Submit application");
    let text = hand.must(&["submit", &send], ANSWERED);
    assert!(!text.contains("Thank you"), "{text}");
    assert!(
        !hand
            .say(&["done", "applied", "application received"], "")
            .ok
    );
    hand.must(&["done", "unclear", "The form came back empty"], "");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_submit_that_shows_an_error_is_made_again_once_said() {
    let mut hand = Hand::open("errors", "errors.html");
    hand.fill(&[("Full name", "Sam Example"), ("Email", "sam@example.com")]);
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    assert!(hand.work.sent);
    assert!(!hand.say(&["not-sent", "These words are nowhere"], "").ok);
    hand.must(&["not-sent", "tell us your current city"], "");
    assert!(!hand.work.sent);
    hand.fill(&[("Current city", "Pune")]);
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    // Had the session died here, the page written down would still have said so.
    assert_eq!(
        hand.work.confirmations(),
        ["Thank you for applying to Foxglove Ledger"]
    );
    hand.applied("Foxglove Ledger");
}

#[test]
#[ignore = "drives ego-browser"]
fn stuck_and_trouble_are_not_taken_at_the_first_word() {
    let mut hand = Hand::open("doubt", "applied.html");
    let first = hand.say(&["stop", "trouble", "It will not do."], "");
    assert!(
        !first.ok && first.text.contains("page --restart"),
        "{}",
        first.text
    );
    hand.must(&["stop", "trouble", "It will not do."], "");
}

#[test]
#[ignore = "drives ego-browser"]
fn an_open_required_question_stops_the_click() {
    let mut hand = Hand::open("open", "twopage1.html");
    let next = hand.named("Next");
    let asked =
        r#"[{"question": "Expected pay", "answer": null, "basis": "you", "required": true}]"#;
    let reply = hand.say(&["next", &next], asked);
    assert!(
        !reply.ok && reply.text.contains("Not clicked"),
        "{}",
        reply.text
    );
    hand.must(&["stop", "questions", "What pay do you expect?"], "");
    assert!(!hand.say(&["page"], "").ok, "nothing works after the end");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_space_the_user_holds_is_left_alone() {
    let mut hand = Hand::open("held", "applied.html");
    assert!(hand.printed.contains("already applied"), "{}", hand.printed);
    let script = format!(
        "const t = await useTaskSpace({}); await t.handOff();",
        json!(space_name("test-held"))
    );
    ego_run(&script);
    let reply = hand.say(&["page"], "");
    assert!(
        !reply.ok && reply.text.contains("with you"),
        "{}",
        reply.text
    );
    // Back, so that the test can close it.
    ego_run(&format!(
        "await takeOverTaskSpace({});",
        json!(space_name("test-held"))
    ));
}

fn ego_run(script: &str) {
    let home = std::env::var("HOME").unwrap();
    let mut child = Command::new(format!("{home}/.local/bin/ego-browser"))
        .arg("nodejs")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(script.as_bytes())
        .unwrap();
    child.wait().unwrap();
}

/// `talaria-apply` as the app is for a session: the example of the same name.
pub(super) fn program() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let built = exe.parent().and_then(Path::parent).unwrap();
    let program = built.join("examples/talaria_apply");
    assert!(program.exists(), "build it: cargo test builds examples");
    program
}

#[test]
#[ignore = "drives ego-browser"]
fn the_script_in_the_folder_speaks_to_its_attempt_only() {
    let site = Site::new();
    let folder = Folder::new().unwrap();
    let brief = brief("script", site.page("applied.html"), None);
    let _space = Space(brief.space.clone());
    let desk = Arc::new(Fake::default());
    let mut work = Work::new(
        Ego::find().unwrap(),
        desk.clone(),
        Halt::default(),
        brief,
        folder.path().to_owned(),
        None,
    );
    work.window = window();
    let server = Server::start(work, &program()).unwrap();
    let mode = |name: &str| {
        fs::metadata(folder.path().join(name))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    assert_eq!(
        (mode("."), mode("s"), mode("talaria-apply")),
        (0o700, 0o600, 0o700)
    );
    let run = |args: &[&str]| {
        Command::new(folder.path().join("talaria-apply"))
            .args(args)
            .current_dir(folder.path())
            .output()
            .unwrap()
    };
    let page = run(&["page"]);
    let text = String::from_utf8_lossy(&page.stdout);
    assert!(
        page.status.success() && text.contains("Briarcliff"),
        "{text}"
    );
    let stopped = run(&[
        "stop",
        "already_applied",
        "You have already applied to this job.",
    ]);
    assert!(stopped.status.success());
    // Another attempt's token is not taken.
    let script = fs::read_to_string(folder.path().join("talaria-apply")).unwrap();
    let forged = script.replacen("TALARIA_APPLY_TOKEN='", "TALARIA_APPLY_TOKEN='0", 1);
    fs::write(folder.path().join("talaria-apply"), forged).unwrap();
    assert!(!run(&["page"]).status.success());
    let work = server.finish().unwrap();
    assert!(work.over && work.used);
    assert_eq!(desk.told().claims.len(), 1);
}

#[test]
#[ignore = "drives ego-browser"]
fn halting_ends_a_round_in_the_browser() {
    let folder = Folder::new().unwrap();
    let halt = Halt::default();
    let other = halt.clone();
    let site = Site::new();
    let _space = Space("test-halt".into());
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_secs(2));
        other.halt();
    });
    let started = Instant::now();
    let config = json!({"cmd": "look", "space": space_name("test-halt"), "page": "p1", "create": true,
        "link": site.page("blank.html"), "settle": 60_000, "window": window()});
    // A page that never settles within the test: the round is cut short.
    let result = Ego::find().unwrap().round(config, folder.path(), &halt);
    assert!(result.is_err(), "{result:?}");
    assert!(started.elapsed().as_secs() < 6, "{:?}", started.elapsed());
}

#[test]
fn a_sentence_that_is_not_on_the_page_rules_nothing() {
    let read = |sentence: &str| super::Read {
        min_years: Some(5),
        years_sentence: Some(sentence.into()),
        graduation_years: vec![2024],
        graduation_sentence: Some("Only the 2024 batch.".into()),
        ..super::Read::default()
    };
    let page = "Engineer\nAt least 5  years of\nexperience.";
    let kept: Posting = posting(
        read("at least 5 years of experience."),
        page,
        "T".into(),
        "a".into(),
    );
    assert_eq!(kept.years.map(|(n, _)| n), Some(5));
    assert_eq!(kept.graduation, None);
    assert_eq!(kept.title, "T");
    assert_eq!(kept.description, page);
    let dropped = posting(read("10 years are required."), page, "T".into(), "a".into());
    assert_eq!(dropped.years, None);
}

#[test]
fn the_resume_is_filed_under_the_persons_name() {
    let brief = brief("x", "http://example.com".into(), None);
    assert_eq!(
        resume_name(&brief, Path::new("/data/r1.pdf")),
        "Sam Example Resume.pdf"
    );
    let mut odd = brief;
    odd.profile = "Name: ../../etc".into();
    assert_eq!(resume_name(&odd, Path::new("r1")), "etc Resume.pdf");
}

#[test]
fn a_session_is_kept_from_the_modules_folder() {
    let bounds = bounds(Path::new(
        "/Users/sam/Library/Application Support/x/modules/apply",
    ));
    assert_eq!(bounds.tools, ["Bash", "Read"]);
    for rule in [
        "Read(//Users/sam/Library/Application Support/x/modules/apply/**)",
        "Bash(*logins.json*)",
        "Bash(*modules/apply*)",
        "Bash(*sudo *)",
        "Bash(*rm -rf*)",
    ] {
        assert!(bounds.blocked.iter().any(|b| b == rule), "{rule}");
    }
}
