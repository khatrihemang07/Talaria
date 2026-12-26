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
struct Noted(Mutex<(Vec<String>, Vec<Seen>)>);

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
        None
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
