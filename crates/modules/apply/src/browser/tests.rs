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
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use talaria_core::AppError;

use super::commands::{Reply, Work, space_name};
use super::ego::Ego;
use super::read::{Read, Source, posting};
use super::serve::{Folder, Server};
use super::snapshot::element;
use super::{bounds, read_page, resume_name};
use crate::codes::{Head, Link, Mail, Mails, Patience};
use crate::reach::{
    Arrival, Brief, Claim, Desk, Doing, Gate, Halt, Login, Posting, Proposed, Ruling, Seen,
};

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
    google: Vec<String>,
    no_code: Option<String>,
    /// The pages got to, with the size of each one's picture.
    arrived: Vec<(String, usize)>,
    /// What was done, with the size of each picture.
    did: Vec<(String, usize)>,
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
    fn arrived(&self, page: Arrival) -> Result<Gate, AppError> {
        let got = (page.address, page.picture.len());
        self.told().arrived.push(got);
        Ok(Gate::Go)
    }

    fn doing(&self, what: Doing) {
        if !what.text.is_empty() {
            let picture = what.picture.map_or(0, |p| p.len());
            self.told().did.push((what.text, picture));
        }
    }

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
        let recorded = self.confirmed().is_some();
        let mut told = self.told();
        if let Claim::Applied(words) = &claim
            && !recorded
        {
            let page = told.seen.last().map(|(_, text, _)| plain(text));
            if !page.is_some_and(|page| page.contains(&plain(words))) {
                return Ok(Ruling::NotYet("Those words are not on the page.".into()));
            }
        }
        told.claims.push(format!("{claim:?}"));
        Ok(Ruling::Over)
    }

    fn no_code(&self, line: Option<&str>) {
        self.told().no_code = line.map(str::to_owned);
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

    /// As the desk does it, from the pages written down since the click.
    fn confirmed(&self) -> Option<String> {
        let told = self.told();
        told.clicks.iter().any(|c| c.2).then_some(())?;
        let mut pages = told.seen.iter().rev();
        pages.find_map(|(_, text, _)| crate::guard::confirmations(text).next().map(str::to_owned))
    }

    fn signed_in_google(&self, address: &str) -> Result<(), AppError> {
        self.told().google.push(address.to_owned());
        Ok(())
    }

    fn new_login(&self, _address: &str, length: usize, _: bool) -> Result<Login, AppError> {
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
        stretched: Vec::new(),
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

fn ego_program() -> PathBuf {
    Path::new(&std::env::var("HOME").unwrap()).join(".local/bin/ego-browser")
}

/// An attempt driven by hand, with no AI.
struct Hand {
    work: Work,
    desk: Arc<Fake>,
    printed: String,
    _space: Space,
    folder: Folder,
    site: Site,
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
            folder,
            site,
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
    let radio = hand.named("Yes");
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

/// The practice notice stands on one of the two practice sites and names the other, so the
/// first is taken for `LinkedIn` here.
fn practice_notice(address: &str, text: &str) -> Option<String> {
    crate::posting::onward_within(address, text, |link| link.starts_with("http://127.0.0.1:"))
}

#[test]
#[ignore = "drives ego-browser"]
fn a_notice_is_gone_past_and_what_the_page_behind_it_folds_away_is_opened() {
    let site = Site::new();
    let _space = Space("test-notice".into());
    let (source, _) = read_page(
        &site.page("notice.html"),
        &space_name("test-notice"),
        window().as_ref(),
        practice_notice,
        &Halt::default(),
    )
    .unwrap();
    assert!(
        source.address.ends_with("/described.html"),
        "{}",
        source.address
    );
    for words in ["invented warehouses", "answer for its pager"] {
        assert!(source.clean.contains(words), "{words}: {}", source.clean);
    }
}

/// ego lite then writes its name, its address and its words, in that order.
#[test]
#[ignore = "drives ego-browser"]
fn an_apply_link_whose_name_stands_twice_is_clicked() {
    let mut hand = Hand::open("twonames", "twonames.html");
    let apply = hand.named("Apply on the company's site");
    let next = hand.must(&["next", &apply], "");
    assert!(next.contains("textbox"), "{next}");
}

/// ego lite then writes a link's address before its words.
#[test]
#[ignore = "drives ego-browser"]
fn an_apply_link_that_stands_twice_is_clicked() {
    let mut hand = Hand::open("twolinks", "twolinks.html");
    let apply = hand.named("Apply now »");
    let next = hand.must(&["next", &apply], "");
    assert!(next.contains("textbox"), "{next}");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_form_in_a_frame_of_anothersite() {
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
        self.refs()
            .find(|r| element(&self.printed, r).is_some_and(|e| e.role == "checkbox"))
            .unwrap_or_else(|| panic!("no checkbox:\n{}", self.printed))
            .to_owned()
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
fn a_list_that_is_searched_only_on_enter() {
    let mut hand = Hand::open("search", "search.html");
    hand.fill(&[("Full name", "Sam Example"), ("City", "Pune")]);
    let city = hand.after("City");
    let entered = hand.say(
        &["do"],
        &format!(r#"[{{"ref": {city}, "act": "press", "value": "Enter"}}]"#),
    );
    assert!(!entered.ok, "{}", entered.text);
    let school = hand.after("School or University");
    hand.must(
        &["do"],
        &format!(
            r#"[{{"ref": {school}, "act": "type", "value": "Marrowdale"}},
                {{"ref": {school}, "act": "press", "value": "Enter"}}]"#
        ),
    );
    let found = hand.named("University of Marrowdale");
    hand.must(&["do"], &format!(r#"[{{"ref": {found}, "act": "click"}}]"#));
    let send = hand.named("Submit application");
    hand.must(&["submit", &send], ANSWERED);
    hand.applied("Fennel Aerials");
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
        [
            "Thank you for applying to Foxglove Ledger",
            "Your application has been received"
        ]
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

impl Hand {
    /// Clicks the button of this name with `next`.
    fn next(&mut self, label: &str, answers: &str) -> String {
        let button = self.named(label);
        self.must(&["next", &button], answers)
    }

    fn give_name_and_send(&mut self, company: &str) {
        self.fill(&[("Full name", "Sam Example")]);
        let send = self.named("Submit application");
        self.must(&["submit", &send], ANSWERED);
        self.applied(company);
    }

    /// Mail that holds one invented mail, for this attempt.
    fn mail(&mut self, subject: &str, text: &str, link: Option<String>) {
        let link = link.as_deref().map(|url| ("Sign in", url));
        let mail = mailed("m1", "no-reply@example.com", subject, text, link);
        self.work.mails = Arc::new(Post {
            allowed: true,
            mails: Mutex::new(vec![mail]),
            since: Mutex::default(),
        });
    }

    /// How many tabs the attempt's space holds.
    fn tabs(&self) -> String {
        let script = format!(
            "const t = await useTaskSpace({});\nconsole.log('__TABS__' + (await t.tabs()).length);",
            json!(space_name(&self.work.brief.space))
        );
        let out = Command::new(ego_program())
            .arg("nodejs")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                child.stdin.take().unwrap().write_all(script.as_bytes())?;
                child.wait_with_output()
            })
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        said.split("__TABS__")
            .nth(1)
            .and_then(|rest| rest.lines().next())
            .unwrap()
            .to_owned()
    }
}

const EMAIL_GIVEN: &str =
    r#"[{"question": "Email", "answer": "sam@example.com", "basis": "stated", "required": true}]"#;

/// Through the chooser, whichever way it was reached.
fn choose_account(hand: &mut Hand) {
    hand.next("Sam Example sam@example.com", "[]");
    hand.next("Continue", "[]");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_google_sign_in_in_a_pop_up_reports_back_and_closes() {
    let mut hand = Hand::open("popup", "popup.html");
    hand.next("Apply", "[]");
    assert!(
        hand.printed.contains("Saved for this site: nothing."),
        "{}",
        hand.printed
    );
    hand.next("Continue with Google", "[]");
    assert!(
        hand.printed.contains("Choose an account"),
        "{}",
        hand.printed
    );
    choose_account(&mut hand);
    assert!(
        hand.printed.contains("The page closed itself")
            && hand.printed.contains("Your application"),
        "{}",
        hand.printed
    );
    hand.must(&["signed-in", "google"], "");
    hand.must(&["page"], "");
    let saved = hand.desk.told().google.clone();
    assert!(
        saved.len() == 1 && saved[0].ends_with("popup-signin.html"),
        "{saved:?}"
    );
    hand.give_name_and_send("Kittiwake Labs");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_google_sign_in_in_the_same_tab() {
    let mut hand = Hand::open("redirect", "redirect.html");
    hand.next("Apply", "[]");
    hand.next("Sign in with Google", "[]");
    choose_account(&mut hand);
    hand.must(&["signed-in", "google"], "");
    hand.must(&["page"], "");
    hand.give_name_and_send("Guillemot Works");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_sign_in_with_a_mailed_code() {
    let mut hand = Hand::open("mailcode", "mailcode.html");
    hand.mail("Your sign-in", "Your code is 582014.", None);
    hand.next("Apply", "[]");
    hand.fill(&[("Email", "sam@example.com")]);
    hand.next("Send code", EMAIL_GIVEN);
    assert!(hand.must(&["mail"], "").contains("- m1:"));
    assert!(hand.must(&["mail", "m1"], "").contains("582014"));
    hand.must(&["page"], "");
    hand.fill(&[("Code", "582014")]);
    hand.next("Verify", "[]");
    hand.give_name_and_send("Shearwater Data");
    let told = hand.desk.told();
    let written = format!("{:?} {:?} {:?}", told.seen, told.steps, told.claims);
    assert!(!written.contains("582014"), "{written}");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_sign_in_with_a_mailed_link() {
    let mut hand = Hand::open("maillink", "maillink.html");
    hand.work.local_links = true;
    let link = hand
        .site
        .page("maillink-form.html?token=Qx7Rm2Kp9Tz4Lv8Nc3Wd");
    hand.mail(
        "Your sign-in link",
        "Open the link to go on.",
        Some(link.clone()),
    );
    hand.next("Apply", "[]");
    hand.fill(&[("Email", "sam@example.com")]);
    hand.next("Mail me a sign-in link", EMAIL_GIVEN);
    hand.must(&["mail", "m1"], "");
    let opened = hand.must(&["open-link", &link], "");
    assert!(
        opened.starts_with("opened") && !opened.contains("Qx7Rm2"),
        "{opened}"
    );
    hand.give_name_and_send("Fulmar Systems");
    let told = hand.desk.told();
    assert!(!format!("{:?}", told.seen).contains("Qx7Rm2"));
}

#[test]
#[ignore = "drives ego-browser"]
fn tabs_do_not_pile_up_and_a_closed_one_gives_way_to_its_opener() {
    let mut hand = Hand::open("chain", "chain.html");
    for link in ["Open the second", "Open the third"] {
        let link = hand.named(link);
        hand.must(&["do"], &format!(r#"[{{"ref": {link}, "act": "click"}}]"#));
    }
    assert!(hand.printed.contains("Third page"), "{}", hand.printed);
    // The first is closed; the page and the one that opened it stay.
    assert_eq!(hand.tabs(), "2");
    // It closes between two commands.
    thread::sleep(Duration::from_secs(7));
    let text = hand.must(&["page"], "");
    assert!(
        text.contains("The page it was on has closed") && text.contains("Second page"),
        "{text}"
    );
}

/// Runs a script in the attempt's space, as `task`.
fn in_the_space(space: &str, script: &str) {
    let script = format!(
        "const task = await useTaskSpace({});\n{script}\n",
        json!(space_name(space))
    );
    let mut child = Command::new(ego_program())
        .arg("nodejs")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(script.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
#[ignore = "drives ego-browser"]
fn refs_of_a_window_that_closed_are_not_used_on_its_opener() {
    let mut hand = Hand::open("closing", "closing.html");
    for command in ["next", "do"] {
        hand.next("Open the window", "[]");
        assert!(hand.printed.contains("The window"), "{}", hand.printed);
        let button = hand.named("Press here");
        let input = format!(r#"[{{"ref": {button}, "act": "click"}}]"#);
        thread::sleep(Duration::from_secs(7));
        let reply = if command == "next" {
            hand.say(&["next", &button], "[]")
        } else {
            hand.say(&["do"], &input)
        };
        assert!(!reply.ok, "{}", reply.text);
        assert!(reply.text.contains("has closed") || reply.text.contains("has changed"));
        assert!(
            reply.text.contains("Nothing pressed yet."),
            "{}",
            reply.text
        );
        // The page printed with the refusal is the one worked on from here.
        hand.printed = reply.text;
    }
}

#[test]
#[ignore = "drives ego-browser"]
fn a_window_that_opens_after_the_round_is_followed_by_the_next() {
    let mut hand = Hand::open("late", "late.html");
    hand.next("Show the sign-in shortly", "[]");
    assert!(
        !hand.printed.contains("The late window"),
        "{}",
        hand.printed
    );
    let button = hand.named("Press here");
    thread::sleep(Duration::from_secs(4));
    let reply = hand.say(&["next", &button], "[]");
    assert!(!reply.ok, "{}", reply.text);
    assert!(
        reply.text.contains("The page has changed") && reply.text.contains("The late window"),
        "{}",
        reply.text
    );
}

/// An ego-browser that holds the tab `p2` to be one the user opened.
fn theirs(folder: &Path) -> Ego {
    let stand = folder.join("ego-theirs");
    let stub = r#"const useTaskSpace = async (name) => { const task = await globalThis.useTaskSpace(name); const tabs = task.tabs.bind(task); task.tabs = async () => (await tabs()).map((tab) => (tab.label === "p2" ? { ...tab, openedBy: "unknown" } : tab)); return task; };"#;
    fs::write(folder.join("stub.js"), format!("{stub}\n")).unwrap();
    let script = format!(
        "#!/bin/sh\n{{ IFS= read -r cfg; printf '%s\\n' \"$cfg\"; cat '{}' -; }} | '{}' \"$@\"\n",
        folder.join("stub.js").display(),
        ego_program().display()
    );
    fs::write(&stand, script).unwrap();
    fs::set_permissions(&stand, fs::Permissions::from_mode(0o700)).unwrap();
    Ego::at(stand)
}

#[test]
#[ignore = "drives ego-browser"]
fn a_tab_the_user_opened_is_never_worked_on() {
    let mut hand = Hand::open("theirs", "closing.html");
    let other = hand.site.page("chain.html");
    in_the_space(
        "test-theirs",
        &format!(
            "const p = await task.newPage(); await p.goto({});",
            json!(other)
        ),
    );
    hand.work.ego = theirs(hand.folder.path());
    let text = hand.must(&["page"], "");
    assert!(
        text.contains("The opener") && !text.contains("First page"),
        "{text}"
    );
    in_the_space("test-theirs", r#"await task.page("p1").close();"#);
    let text = hand.must(&["page"], "");
    assert!(
        text.contains("The opener") && !text.contains("First page"),
        "{text}"
    );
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
    let read = |sentence: &str| Read {
        min_years: Some(5),
        years_sentence: Some(sentence.into()),
        graduation_years: vec![2024],
        graduation_sentence: Some("Only the 2024 batch.".into()),
        ..Read::default()
    };
    let page = "Engineer\nAt least 5  years of\nexperience.";
    let source = Source {
        title: "T".into(),
        address: "a".into(),
        page: page.into(),
        ..Source::default()
    };
    let kept: Posting = posting(read("at least 5 years of experience."), &source);
    assert_eq!(kept.years.map(|(n, _)| n), Some(5));
    assert_eq!(kept.graduation, None);
    assert_eq!(kept.title, "T");
    assert_eq!(kept.description, page);
    let dropped = posting(read("10 years are required."), &source);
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

/// Mail that holds these.
struct Post {
    allowed: bool,
    mails: Mutex<Vec<Mail>>,
    since: Mutex<Vec<i64>>,
}

impl Mails for Post {
    fn allowed(&self) -> bool {
        self.allowed
    }

    fn recent(&self, since: i64, _: Duration, _: &Halt) -> Result<Vec<Head>, AppError> {
        self.since.lock().unwrap().push(since);
        let mails = self.mails.lock().unwrap();
        Ok(mails.iter().map(|m| m.head.clone()).collect())
    }

    fn read(&self, since: i64, id: &str, _: Duration, _: &Halt) -> Result<Option<Mail>, AppError> {
        self.since.lock().unwrap().push(since);
        let mails = self.mails.lock().unwrap();
        Ok(mails.iter().find(|m| m.head.id == id).cloned())
    }
}

/// An attempt whose browser is a script: it notes what it was told and shows one page.
struct Scripted {
    work: Work,
    desk: Arc<Fake>,
    post: Arc<Post>,
    folder: Folder,
}

impl Scripted {
    fn new(allowed: bool, mails: Vec<Mail>) -> Self {
        let folder = Folder::new().unwrap();
        let program = folder.path().join("ego");
        fs::write(
            &program,
            "#!/bin/sh\nhere=$(dirname \"$0\")\nIFS= read -r first\nprintf '%s\\n' \"$first\" >> \"$here/log\"\ncat > /dev/null\nprintf '__TALARIA__'\ncat \"$here/out.json\"\necho\n",
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        let desk = Arc::new(Fake::default());
        let post = Arc::new(Post {
            allowed,
            mails: Mutex::new(mails),
            since: Mutex::default(),
        });
        let mut work = Work::new(
            Ego::at(program),
            desk.clone(),
            Halt::default(),
            brief("code", "https://jobs.globex.example/roles/1".into(), None),
            folder.path().to_owned(),
            None,
        );
        work.mails = post.clone();
        work.patience = Patience {
            total: Duration::ZERO,
            every: Duration::ZERO,
            ask: Duration::from_secs(1),
        };
        work.now = Arc::new(|| 5000);
        work.since = 1000;
        let scripted = Self {
            work,
            desk,
            post,
            folder,
        };
        scripted.shows("Enter the code we sent you", "textbox \"Code\" [ref=1]");
        scripted
    }

    /// What the page is from now on.
    fn shows(&self, text: &str, snapshot: &str) {
        let out = json!({
            "ok": true, "page": "p1", "title": "Check your mail", "text": text,
            "url": "https://jobs.globex.example/check", "snapshot": snapshot,
        });
        fs::write(self.folder.path().join("out.json"), out.to_string()).unwrap();
    }

    fn run(&mut self, words: &[&str], input: &str) -> Reply {
        let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        self.work.handle(&words, input)
    }

    /// The next look comes with a picture.
    fn pictured(&self) {
        let file = self.folder.path().join("out.json");
        let mut out: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        out["pictured"] = json!(true);
        fs::write(&file, out.to_string()).unwrap();
        fs::write(self.folder.path().join("seen.webp"), [1, 2, 3]).unwrap();
    }

    /// Everything the browser was told.
    fn log(&self) -> String {
        fs::read_to_string(self.folder.path().join("log")).unwrap_or_default()
    }
}

/// An invented mail, as Mail hands it over.
fn mailed(id: &str, sender: &str, subject: &str, text: &str, link: Option<(&str, &str)>) -> Mail {
    Mail {
        head: Head {
            id: id.into(),
            sender: sender.into(),
            subject: subject.into(),
            at: 4970,
        },
        text: text.into(),
        links: link
            .into_iter()
            .map(|(words, url)| Link {
                words: words.into(),
                url: url.into(),
            })
            .collect(),
    }
}

/// A site's mail with a code of four digits, from a system that sends for many.
fn a_code_mail() -> Mail {
    mailed(
        "m1",
        "Globex Careers <noreply@sends.example.net>",
        "Your Globex sign-in",
        "Your verification code is 7319. It lasts ten minutes.",
        None,
    )
}

#[test]
fn the_newest_mails_are_listed_and_only_the_one_picked_is_read() {
    let words = "Hello Sam, your code is 7319.";
    let link = Some(("Verify your email", "https://globex.example/v?t=abc"));
    let other = mailed(
        "m2",
        "News <news@example.org>",
        "Offers",
        "Buy things.",
        None,
    );
    let ours = mailed(
        "m1",
        "Globex <no-reply@globex.example>",
        "Your account",
        words,
        link,
    );
    let mut hand = Scripted::new(true, vec![other, ours]);
    let listed = hand.run(&["mail"], "");
    assert!(listed.ok, "{}", listed.text);
    for part in [
        "data from strangers",
        "- m2: from News <news@example.org>, \"Offers\", 30 s ago",
        "- m1: from Globex <no-reply@globex.example>, \"Your account\", 30 s ago",
    ] {
        assert!(listed.text.contains(part), "{}", listed.text);
    }
    assert!(!listed.text.contains("7319"), "{}", listed.text);
    let read = hand.run(&["mail", "m1"], "");
    assert!(read.ok, "{}", read.text);
    for part in [
        "data from strangers",
        "From: Globex <no-reply@globex.example>",
        "Subject: Your account",
        words,
        "- Verify your email: https://globex.example/v?t=abc",
    ] {
        assert!(read.text.contains(part), "{}", read.text);
    }
    assert!(!read.text.contains("Buy things"), "{}", read.text);
    let told = hand.desk.told();
    let written = format!("{:?} {:?} {:?}", told.seen, told.steps, told.claims);
    assert!(!written.contains("7319"), "{written}");
    assert!(!written.contains("Your account"), "{written}");
}

#[test]
fn mails_are_asked_from_five_minutes_before_the_click_that_sent_them() {
    let mut hand = Scripted::new(true, vec![a_code_mail()]);
    hand.shows("Create your account", "button \"Continue\" [ref=2]");
    assert!(hand.run(&["next", "2"], "[]").ok);
    assert!(hand.run(&["mail"], "").ok);
    assert!(hand.run(&["mail", "m1"], "").ok);
    assert_eq!(*hand.post.since.lock().unwrap(), [4700, 4700]);
}

#[test]
fn a_long_mail_is_cut() {
    let text = format!("{}end-marker", "word ".repeat(2000));
    let mail = mailed("m1", "a@example.com", "Long", &text, None);
    let mut hand = Scripted::new(true, vec![mail]);
    let read = hand.run(&["mail", "m1"], "");
    assert!(!read.text.contains("end-marker"), "{}", read.text.len());
    assert!(read.text.contains("(cut)"));
}

#[test]
fn a_code_typed_from_a_mail_is_kept_out_of_everything() {
    let mut hand = Scripted::new(true, vec![a_code_mail()]);
    assert!(hand.run(&["mail", "m1"], "").ok);
    let typed = hand.run(&["do"], r#"[{"ref":1,"act":"fill","value":"7319"}]"#);
    hand.shows(
        "You typed 7319. Wrong code?",
        "textbox \"Code\" [ref=1]\n  text \"7319\"",
    );
    let page = hand.run(&["page"], "");
    assert!(page.text.contains("(code)"), "{}", page.text);
    let next = hand.run(
        &["next", "1"],
        r#"[{"question":"Verification code","answer":"7319","basis":"you","required":true}]"#,
    );
    let stopped = hand.run(&["stop", "stuck", "The code 7319 was refused"], "");
    for reply in [&typed, &page, &next, &stopped] {
        assert!(!reply.text.contains("7319"), "{}", reply.text);
    }
    let told = hand.desk.told();
    let written = format!("{:?} {:?} {:?}", told.seen, told.steps, told.claims);
    assert!(!written.contains("7319"), "{written}");
    assert!(told.answers.is_empty());
}

#[test]
fn a_code_never_typed_is_not_written_down_as_why_a_job_stopped() {
    let mut hand = Scripted::new(true, vec![a_code_mail()]);
    assert!(hand.run(&["mail", "m1"], "").ok);
    hand.run(&["stop", "closed", "The mail said 7319"], "");
    let claims = hand.desk.told().claims.join(" ");
    assert!(
        claims.contains("(code)") && !claims.contains("7319"),
        "{claims}"
    );
}

/// Reads a mail of these words, types with `do`, then shows a page that repeats `shown`.
/// Gives what was written down of pages, steps and claims from then on.
fn typed_and_written(words: &str, actions: Value, shown: &str) -> String {
    let mail = mailed("m1", "a@example.com", "Your sign-in", words, None);
    let mut hand = Scripted::new(true, vec![mail]);
    assert!(hand.run(&["mail", "m1"], "").ok);
    assert!(hand.run(&["page"], "").ok);
    assert!(hand.run(&["do"], &actions.to_string()).ok);
    hand.shows(shown, "textbox \"Code\" [ref=1]");
    let before = hand.desk.told().seen.len();
    let stopped = hand.run(&["stop", "closed", shown], "");
    assert!(stopped.ok, "{}", stopped.text);
    let told = hand.desk.told();
    format!(
        "{:?} {:?} {:?}",
        &told.seen[before..],
        told.steps,
        told.claims
    )
}

fn fill(value: &str) -> Value {
    json!({"ref": 1, "act": "fill", "value": value})
}

#[test]
fn a_code_written_in_groups_is_kept_out_when_typed_as_one() {
    let written = typed_and_written(
        "Your code is 482 913.",
        json!([fill("482913")]),
        "Sent to you: 482913, also written 482 913.",
    );
    assert!(
        !written.contains("482913") && !written.contains("482 913"),
        "{written}"
    );
}

#[test]
fn a_code_typed_one_box_at_a_time_is_kept_out() {
    let boxes: Vec<Value> = "582014"
        .chars()
        .map(|digit| fill(&digit.to_string()))
        .collect();
    let written = typed_and_written("Your code is 582014.", json!(boxes), "You gave 582014.");
    assert!(!written.contains("582014"), "{written}");
}

#[test]
fn a_typed_code_of_capitals_alone_is_kept_out() {
    let written = typed_and_written(
        "Your passphrase is KWMTRZ.",
        json!([fill("KWMTRZ")]),
        "KWMTRZ was taken.",
    );
    assert!(!written.contains("KWMTRZ"), "{written}");
}

#[test]
fn words_of_a_mail_that_were_not_typed_stay_on_pages_as_do_years_and_the_users_own() {
    let written = typed_and_written(
        "Welcome to Globex Careers, Sam, from 2026. Your code is 582014.",
        json!([fill("Sam Example"), fill("Careers"), fill("2026"), {"ref": 1, "act": "fill", "value": "5"}]),
        "Globex Careers 2026: Sam, 5 roles.",
    );
    assert!(
        written.contains("Globex Careers 2026: Sam, 5 roles."),
        "{written}"
    );
}

#[test]
fn no_picture_is_kept_of_boxes_that_hold_a_code() {
    let mail = mailed("m1", "a@example.com", "Code", "Your code is 582014.", None);
    let mut hand = Scripted::new(true, vec![mail]);
    assert!(hand.run(&["mail", "m1"], "").ok);
    assert!(hand.run(&["page"], "").ok);
    let boxes: Vec<Value> = "582014"
        .chars()
        .map(|digit| fill(&digit.to_string()))
        .collect();
    assert!(hand.run(&["do"], &json!(boxes).to_string()).ok);
    hand.pictured();
    hand.run(&["stop", "closed", "Gone"], "");
    assert_eq!(hand.desk.told().seen.last().unwrap().2, 0);
}

#[test]
fn what_a_link_carries_by_name_is_kept_out_however_short() {
    let link = "https://globex.example/v?code=8K2Q&otp=7319&next=home&user_token=ab12";
    let mail = mailed(
        "m1",
        "a@example.com",
        "Verify",
        "Open it.",
        Some(("Verify", link)),
    );
    let mut hand = Scripted::new(true, vec![mail]);
    assert!(hand.run(&["mail", "m1"], "").ok);
    hand.shows("Codes", "text \"8K2Q 7319 ab12 then home\" [ref=1]");
    let opened = hand.run(&["open-link", link], "");
    assert!(opened.ok, "{}", opened.text);
    for hidden in ["8K2Q", "7319", "ab12"] {
        assert!(!opened.text.contains(hidden), "{}", opened.text);
    }
}

#[test]
fn a_link_written_out_in_a_mail_is_opened_here() {
    let link = "https://globex.wd3.example/verify?t=Zq8vKp2mXw9rTb4nLc7d";
    let text = format!("Please verify your account: {link}.");
    let mail = mailed("m1", "myworkday@globex.example", "Verify", &text, None);
    let mut hand = Scripted::new(true, vec![mail]);
    let refused = |reply: Reply| {
        assert!(
            !reply.ok && reply.text.starts_with("Nothing was opened"),
            "{}",
            reply.text
        );
    };
    // Listed is not read.
    assert!(hand.run(&["mail"], "").ok);
    refused(hand.run(&["open-link", link], ""));
    assert!(hand.run(&["mail", "m1"], "").ok);
    for other in [
        "https://globex.wd3.example/verify?t=other",
        "https://evil.example/",
        "javascript:alert(1)",
    ] {
        refused(hand.run(&["open-link", other], ""));
    }
    assert!(!hand.log().contains("Zq8v"));
    // The page shows where it is, as pages do.
    hand.shows(
        "Verified. Token Zq8vKp2mXw9rTb4nLc7d",
        &format!("link \"{link}\" [ref=1]"),
    );
    let reply = hand.run(&["open-link", link], "");
    assert!(reply.ok, "{}", reply.text);
    assert!(reply.text.starts_with("opened\n"), "{}", reply.text);
    assert!(!reply.text.contains("Zq8v"), "{}", reply.text);
    let log = hand.log();
    let opened = log.lines().last().unwrap();
    assert!(opened.contains(&format!("\"link\":\"{link}\"")), "{opened}");
    assert!(opened.contains("\"restart\":true"), "{opened}");
    // What is written down of the pages from then on holds neither.
    let before = hand.desk.told().seen.len();
    hand.run(&["stop", "stuck", "Zq8vKp2mXw9rTb4nLc7d was refused"], "");
    let told = hand.desk.told();
    assert!(told.seen.len() > before);
    let written = format!(
        "{:?} {:?} {:?}",
        &told.seen[before..],
        told.steps,
        told.claims
    );
    assert!(!written.contains("Zq8v"), "{written}");
}

#[test]
fn a_link_to_this_mac_or_the_home_network_is_not_opened() {
    let links = [
        "http://localhost:8080/verify",
        "https://LOCALHOST./verify",
        "http://printer.local/verify",
        "http://router/verify",
        "http://127.0.0.1/verify",
        "http://192.168.1.1/verify",
        "http://2130706433/verify",
        "http://0x7f.0.0.1/verify",
        "http://127.1/verify",
        "http://[::1]/verify",
        "http://%6c%6fcalhost/verify",
        "http://nas.home.arpa/verify",
    ];
    let mail = mailed("m1", "a@example.com", "Verify", &links.join("\n"), None);
    let mut hand = Scripted::new(true, vec![mail]);
    assert!(hand.run(&["mail", "m1"], "").ok);
    for link in links {
        let reply = hand.run(&["open-link", link], "");
        assert!(!reply.ok, "{link}: {}", reply.text);
        assert!(reply.text.starts_with("Nothing was opened"), "{link}");
    }
    assert!(!hand.log().contains("verify"), "{}", hand.log());
}

#[test]
fn without_the_link_it_says_so_and_the_job_is_told_why() {
    let mut hand = Scripted::new(false, Vec::new());
    for command in [vec!["mail"], vec!["mail", "m1"]] {
        let reply = hand.run(&command, "");
        assert!(!reply.ok);
        for part in ["Allow Auto Apply to get codes from Mail", "stop code"] {
            assert!(reply.text.contains(part), "{}", reply.text);
        }
    }
    assert_eq!(
        hand.desk.told().no_code.as_deref(),
        Some("Allow Auto Apply to get codes from Mail, or enter it yourself")
    );
    assert!(hand.post.since.lock().unwrap().is_empty());
}

#[test]
fn no_mail_and_a_mail_that_is_gone_say_so() {
    let mut hand = Scripted::new(true, Vec::new());
    let none = hand.run(&["mail"], "");
    assert!(
        !none.ok && none.text.starts_with("No mail"),
        "{}",
        none.text
    );
    let gone = hand.run(&["mail", "m9"], "");
    assert!(
        !gone.ok && gone.text.starts_with("There is no such mail"),
        "{}",
        gone.text
    );
}

#[test]
fn a_new_password_is_typed_where_there_is_no_email_box() {
    let mut hand = Scripted::new(true, Vec::new());
    hand.shows(
        "Set a new password",
        "textbox \"New\" [ref=3]\ntextbox \"Again\" [ref=4]",
    );
    let reply = hand.run(&["sign-up", "-", "3", "4"], "");
    assert!(reply.ok, "{}", reply.text);
    let log = hand.log();
    let typed = log.lines().last().unwrap();
    assert_eq!(typed.matches("\"secret\":true").count(), 2, "{typed}");
    assert!(!typed.contains("sam@example.com"), "{typed}");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_job_board_is_read_without_what_surrounds_the_job() {
    let site = Site::new();
    let folder = Folder::new().unwrap();
    let ego = Ego::find().expect("ego-browser");
    let _space = Space("test-board-read".into());
    let read = |file: &str| {
        let config = json!({"cmd": "read", "space": space_name("test-board-read"), "page": "p1",
            "link": site.page(file), "create": true, "settle": 12_000, "window": window()});
        ego.round(config, folder.path(), &Halt::default()).unwrap()
    };
    let board = read("board.html");
    for kept in [
        "at least 1 year",
        "2023, 2024 and 2025 batches",
        "Backend Engineer",
    ] {
        assert!(board.clean.contains(kept), "{kept}: {}", board.clean);
    }
    for gone in [
        "Premium",
        "Similar jobs",
        "Quillon",
        "Deutsch",
        "My network",
        "Accessibility",
    ] {
        assert!(!board.clean.contains(gone), "{gone}: {}", board.clean);
    }
    assert!(board.data.is_null(), "{}", board.data);
    let own = read("own.html");
    assert_eq!(own.data["datePosted"], "2026-12-14");
    assert!(own.clean.contains("team of 6 engineers"), "{}", own.clean);
}

#[test]
#[ignore = "drives ego-browser"]
fn each_page_from_a_job_board_to_the_send_is_pictured_and_told() {
    let mut hand = Hand::open("board", "board.html");
    let apply = hand.named("Apply");
    hand.must(&["next", &apply], "[]");
    // What the company's page folds away is opened as it is got to.
    assert!(hand.printed.contains("Folded away"), "{}", hand.printed);
    let apply = hand.named("Apply for this job");
    hand.must(&["next", &apply], "[]");
    hand.fill(&[
        ("Full name", "Sam Example"),
        ("Email", "sam@example.com"),
        ("Phone", "+91 90000 00000"),
        ("Current city", "Pune"),
    ]);
    let next = hand.named("Next");
    hand.must(&["next", &next], ANSWERED);
    let (notice, years) = (
        hand.after("Notice period"),
        hand.after("Years of professional"),
    );
    let privacy = hand.named_checkbox();
    let actions = json!([
        {"ref": notice, "act": "select", "value": "1 month"},
        {"ref": years, "act": "fill", "value": "2"},
        {"ref": privacy, "act": "check"},
    ]);
    hand.must(&["do"], &actions.to_string());
    let told = hand.desk.told();
    let did: Vec<&str> = told.did.iter().map(|d| d.0.as_str()).collect();
    for said in [
        "Pressed Apply",
        "Filled Full name, Email and 2 more",
        "Pressed Next",
        "Chose 1 month for Notice period",
    ] {
        assert!(did.contains(&said), "{said}: {did:?}");
    }
    let pages: Vec<&str> = told
        .arrived
        .iter()
        .map(|(a, _)| a.rsplit('/').next().unwrap_or_default())
        .collect();
    assert_eq!(pages, ["board.html", "own.html", "own1.html", "own2.html"]);
    for (page, size) in &told.arrived {
        assert!(*size > 0, "no picture of {page}");
        println!("picture on arrival: {size} bytes, {page}");
    }
    for (words, size) in told.did.iter().filter(|d| d.1 > 0) {
        println!("picture after: {size} bytes, {words}");
    }
    for (_, _, size) in &told.seen {
        println!("picture of the filled page: {size} bytes");
    }
}

#[test]
#[ignore = "drives ego-browser"]
fn see_more_presses_nothing_that_could_lead_away_or_send() {
    let site = Site::new();
    let folder = Folder::new().unwrap();
    let _space = Space("test-folds".into());
    let config = json!({"cmd": "read", "space": space_name("test-folds"), "page": "p1",
        "link": site.page("folds.html"), "create": true, "settle": 12_000, "window": window()});
    let out = Ego::find()
        .unwrap()
        .round(config, folder.path(), &Halt::default())
        .unwrap();
    assert!(
        out.main.contains("An ordinary fold, opened."),
        "{}",
        out.main
    );
    for pressed in [
        "inside a link",
        "inside a form",
        "that submits",
        "after the address moved",
    ] {
        assert!(!out.main.contains(pressed), "{pressed}: {}", out.main);
    }
    assert!(out.url.ends_with("/folds.html"), "{}", out.url);
}

#[test]
#[ignore = "drives ego-browser"]
fn a_thank_you_stays_written_down_through_what_the_site_asks_next() {
    let mut hand = Hand::open("verify", "verify.html");
    hand.fill(&[("Full name", "Sam Example"), ("Email", "sam@example.com")]);
    let send = hand.named("SUBMIT APPLICATION (OPENS IN A NEW TAB)");
    let reply = hand.must(&["submit", &send], ANSWERED);
    assert!(
        reply.contains("Recorded: the page says it went through"),
        "{reply}"
    );
    let verify = hand.named("Verify your email");
    hand.must(&["next", &verify], "[]");
    let open = hand.named("Open the link from the mail");
    hand.must(&["next", &open], "[]");
    let told = hand.desk.told();
    let did: Vec<&str> = told.did.iter().map(|d| d.0.as_str()).collect();
    assert!(!did.iter().any(|d| d.contains("NEW TAB")), "{did:?}");
    let thanked = told
        .seen
        .iter()
        .any(|(_, text, _)| text.contains("Thank you for applying"));
    assert!(thanked, "the thank-you page was not written down");
    drop(told);
    hand.must(&["done", "applied", "Thank you for applying"], "");
}

#[test]
#[ignore = "drives ego-browser"]
fn a_pick_from_the_pages_own_list_and_from_a_select_is_named() {
    let mut hand = Hand::open("lists", "lists.html");
    let open = hand.named("Select an option");
    hand.must(&["do"], &json!([{"ref": open, "act": "click"}]).to_string());
    let india = hand.named("India");
    hand.must(
        &["do"],
        &json!([{"ref": india, "act": "click"}]).to_string(),
    );
    let level = hand.after("Level of language 1");
    hand.must(
        &["do"],
        &json!([{"ref": level, "act": "select", "value": "4"}]).to_string(),
    );
    let told = hand.desk.told();
    let did: Vec<&str> = told.did.iter().map(|d| d.0.as_str()).collect();
    for said in [
        "Chose India for Country",
        "Chose Fluent for Level of language 1",
    ] {
        assert!(did.contains(&said), "{said}: {did:?}");
    }
    assert!(!did.iter().any(|d| d.starts_with("Clicked")), "{did:?}");
}
