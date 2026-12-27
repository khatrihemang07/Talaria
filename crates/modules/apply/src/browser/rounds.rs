//! The commands against a stand-in for ego-browser that only prints what a test gives it: no
//! browser is opened.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use talaria_core::AppError;

use super::commands::Work;
use super::ego::Ego;
use crate::reach::{Brief, Claim, Desk, Gate, Halt, Login, Proposed, Ruling, Seen};

#[derive(Default)]
struct Noted(Mutex<(Vec<String>, Vec<Seen>)>, Mutex<Option<Login>>);

impl Noted {
    fn say(&self, what: impl Into<String>) {
        self.0.lock().unwrap().0.push(what.into());
    }

    fn said(&self) -> Vec<String> {
        self.0.lock().unwrap().0.clone()
    }
}

impl Desk for Noted {
    fn seen(&self, page: Seen) -> Result<u32, AppError> {
        self.0.lock().unwrap().1.push(page);
        Ok(1)
    }
    fn answer(&self, _: u32, _: Vec<Proposed>) -> Result<Vec<String>, AppError> {
        Ok(Vec::new())
    }
    fn click(&self, _: u32, label: &str, _: bool) -> Result<Gate, AppError> {
        self.say(format!("click {label}"));
        Ok(Gate::Go)
    }
    fn not_sent(&self, _: &str) -> Result<Gate, AppError> {
        Ok(Gate::Go)
    }
    fn unmade(&self) -> Result<(), AppError> {
        self.say("unmade");
        Ok(())
    }
    fn end(&self, _: Claim) -> Result<Ruling, AppError> {
        Ok(Ruling::Over)
    }
    fn looked(&self) {}
    fn step(&self, _: &str, _: bool) {}
    fn login(&self, _: &str) -> Option<Login> {
        self.say("login");
        self.1.lock().unwrap().clone()
    }
    fn signed_in_google(&self, address: &str) -> Result<(), AppError> {
        self.say(format!("google {address}"));
        Ok(())
    }
    fn new_login(&self, _: &str, _: usize) -> Result<Login, AppError> {
        self.say("new_login");
        Err(AppError::validation("none"))
    }
}

struct Stand {
    folder: tempfile::TempDir,
    desk: Arc<Noted>,
    work: Work,
}

fn page(url: &str, snapshot: &str) -> Value {
    json!({"ok": true, "page": "p1", "url": url, "title": "Form", "snapshot": snapshot,
        "text": "A form"})
}

impl Stand {
    /// Every look gives `look`; a press gives `press`.
    fn new(look: Value, press: Value) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        fs::write(at("look"), format!("__TALARIA__{look}\n")).unwrap();
        fs::write(at("press"), format!("__TALARIA__{press}\n")).unwrap();
        let script = format!(
            "#!/bin/sh\nif grep -q '\"cmd\":\"press\"'; then cat '{}'; else cat '{}'; fi\n",
            at("press").display(),
            at("look").display()
        );
        fs::write(at("ego"), script).unwrap();
        fs::set_permissions(at("ego"), fs::Permissions::from_mode(0o700)).unwrap();
        let desk = Arc::new(Noted::default());
        let brief = Brief {
            job: "j1".into(),
            space: "apply-j1".into(),
            link: url_of(&look),
            title: String::new(),
            company: String::new(),
            description: String::new(),
            profile: String::new(),
            resume: None,
            resume_text: String::new(),
            told: Vec::new(),
            before: Vec::new(),
            answered: Vec::new(),
            review: false,
            approved: false,
            attempt: 1,
        };
        let work = Work::new(
            Ego::at(at("ego")),
            desk.clone(),
            Halt::default(),
            brief,
            folder.path().to_owned(),
            None,
        );
        Self { folder, desk, work }
    }

    /// Every look gives this from now on.
    fn shows(&self, look: &Value) {
        let at = self.folder.path().join("look");
        fs::write(at, format!("__TALARIA__{look}\n")).unwrap();
    }

    fn say(&mut self, args: &[&str], input: &str) -> (bool, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        let reply = self.work.handle(&args, input);
        let _ = &self.folder;
        (reply.ok, reply.text)
    }
}

fn url_of(page: &Value) -> String {
    page["url"].as_str().unwrap().into()
}

const FORM: &str = "root\n  textbox \"Name\" [ref=1]\n  option \"Submit application\" [ref=2]\n  generic \"Done\" [ref=3]\n  generic \"Choose a city\" [ref=4]\n  button \"Send my details\" [ref=5]";

#[test]
fn do_clicks_nothing_whose_label_sends_or_moves_on() {
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    stand.say(&["page"], "");
    for reference in [2, 3, 5] {
        let (ok, text) = stand.say(
            &["do"],
            &format!(r#"[{{"ref": {reference}, "act": "click"}}]"#),
        );
        assert!(
            !ok && text.starts_with("Nothing was done"),
            "{reference}: {text}"
        );
    }
    let (ok, text) = stand.say(&["do"], r#"[{"ref": 4, "act": "click"}]"#);
    assert!(ok, "{text}");
}

#[test]
fn a_disabled_button_was_not_clicked_and_the_desk_hears_it() {
    let look = page("https://a.example/", FORM);
    let mut refused = look.clone();
    refused["refused"] = json!("That button is disabled.");
    let mut stand = Stand::new(look, refused);
    let (ok, _) = stand.say(&["submit", "5"], "[]");
    assert!(!ok);
    assert_eq!(stand.desk.said(), ["click Send my details", "unmade"]);
    assert!(!stand.work.sent);
}

#[test]
fn a_page_is_written_down_with_what_it_has_to_fill_and_press() {
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    stand.say(&["next", "5"], "[]");
    let seen = stand.desk.0.lock().unwrap().1[0].clone();
    assert_eq!(seen.fields, 1);
    assert_eq!(seen.buttons, ["Send my details"]);
}

#[test]
fn a_password_is_typed_on_no_open_line() {
    let look = page("http://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    for command in [["sign-in", "1", "4"], ["sign-up", "1", "4"]] {
        let (ok, text) = stand.say(&command, "");
        assert!(!ok && text.contains("https"), "{text}");
    }
    assert!(stand.desk.said().is_empty());
}

const EMAIL: &str =
    r#"[{"question": "Email", "answer": "sam@example.com", "basis": "stated", "required": true}]"#;

/// A page with an email box and one button, and what else it says of itself.
fn email_and(button: &str, more: &Value) -> Value {
    let snapshot = format!("root\n  textbox \"Email\" [ref=1]\n  button \"{button}\" [ref=2]");
    let mut look = page("https://a.example/", &snapshot);
    for (key, value) in more.as_object().unwrap() {
        look[key] = value.clone();
    }
    look
}

#[test]
fn what_is_answered_to_sign_in_does_not_make_the_next_apply_a_last_click() {
    for (more, signs_in) in [
        (json!({"password": true}), true),
        (json!({}), false),
        (json!({"password": true, "file": true}), false),
    ] {
        let first = email_and("Next", &more);
        let posting = email_and("Apply", &json!({}));
        let mut stand = Stand::new(first, posting.clone());
        let (ok, text) = stand.say(&["next", "2"], EMAIL);
        assert!(ok, "{text}");
        assert_eq!(
            stand.desk.0.lock().unwrap().1[0].sign_in,
            signs_in,
            "{more}"
        );
        let look = format!("__TALARIA__{posting}\n");
        fs::write(stand.folder.path().join("look"), look).unwrap();
        let (ok, text) = stand.say(&["next", "2"], "[]");
        assert!(ok, "{text}");
        assert_eq!(stand.work.sent, !signs_in, "{more}");
    }
}

#[test]
fn an_apply_button_beside_a_password_still_sends() {
    let look = email_and("Apply", &json!({"password": true}));
    let mut stand = Stand::new(look.clone(), look);
    let (ok, text) = stand.say(&["next", "2"], EMAIL);
    assert!(ok, "{text}");
    assert!(stand.work.sent);
}

#[test]
fn a_google_button_makes_a_sign_in_page_and_apply_with_google_does_not() {
    for (name, role, sign_in) in [
        ("Continue with Google", "button", true),
        ("Sign in with Google", "link", true),
        ("Apply with Google", "button", false),
    ] {
        let look = page(
            "https://a.example/",
            &format!("root\n  textbox \"Email\" [ref=1]\n  {role} \"{name}\" [ref=2]"),
        );
        let mut stand = Stand::new(look.clone(), look);
        stand.say(&["next", "2"], "[]");
        assert_eq!(stand.desk.0.lock().unwrap().1[0].sign_in, sign_in, "{name}");
    }
}

/// A page that asks who is there.
fn asking(url: &str, snapshot: &str) -> Value {
    let mut look = page(url, snapshot);
    look["password"] = json!(true);
    look
}

const SIGN_IN: &str =
    "root\n  textbox \"Password\" [ref=1]\n  button \"Continue with Google\" [ref=2]";

#[test]
fn a_sign_in_page_says_what_is_saved_for_the_site_and_no_password() {
    let google = Login {
        username: "sam@example.com".into(),
        password: None,
    };
    let password = Login {
        username: "sam@example.com".into(),
        password: Some("Invented-pw@9x".into()),
    };
    for (saved, line) in [
        (None, "Saved for this site: nothing."),
        (
            Some(google),
            "Saved for this site: a Google sign-in. Click its Google button with next.",
        ),
        (
            Some(password),
            "Saved for this site: a password. Use sign-in.",
        ),
    ] {
        let look = asking("https://a.example/", SIGN_IN);
        let mut stand = Stand::new(look.clone(), look);
        *stand.desk.1.lock().unwrap() = saved;
        let (_, text) = stand.say(&["page"], "");
        assert!(text.contains(line), "{text}");
        assert!(!text.contains("Invented-pw"), "{text}");
    }
    let form = page("https://a.example/", FORM);
    let mut stand = Stand::new(form.clone(), form);
    let (_, text) = stand.say(&["page"], "");
    assert!(!text.contains("Saved for this site"), "{text}");
}

#[test]
fn google_is_saved_for_the_site_whose_button_was_clicked_once_it_is_passed() {
    let sign_in = asking("https://a.example/signin", SIGN_IN);
    let mut stand = Stand::new(sign_in.clone(), sign_in.clone());
    let (ok, text) = stand.say(&["signed-in", "google"], "");
    assert!(!ok && text.contains("No Google button"), "{text}");
    assert!(stand.say(&["next", "2"], "[]").0);
    let chooser = page(
        "https://accounts.google.com/v3",
        "root\n  link \"Sam\" [ref=3]",
    );
    for (look, why) in [
        (&chooser, "still on Google"),
        (&sign_in, "still a sign-in page"),
    ] {
        stand.shows(look);
        let (ok, text) = stand.say(&["signed-in", "google"], "");
        assert!(!ok && text.contains(why), "{text}");
    }
    stand.shows(&page("https://b.example/form", FORM));
    let (ok, text) = stand.say(&["signed-in", "google"], "");
    assert!(ok, "{text}");
    let said = stand.desk.said();
    let saved: Vec<&String> = said.iter().filter(|s| s.starts_with("google")).collect();
    assert_eq!(saved, ["google https://a.example/signin"]);
}

#[test]
fn no_password_is_typed_on_googles_pages() {
    let look = asking("https://accounts.google.com/v3", SIGN_IN);
    let mut stand = Stand::new(look.clone(), look);
    for command in [["sign-in", "-", "1"], ["sign-up", "-", "1"]] {
        let (ok, text) = stand.say(&command, "");
        assert!(!ok && text.contains("Google's pages"), "{text}");
    }
    assert!(stand.desk.said().is_empty());
}
