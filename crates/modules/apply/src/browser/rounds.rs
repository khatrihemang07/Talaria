//! The commands against a stand-in for ego-browser that only prints what a test gives it: no
//! browser is opened.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::AppError;

use super::commands::Work;
use super::ego::Ego;
use crate::codes::{Head, Mail, Mails};
use crate::reach::{Brief, Claim, Desk, Doing, Gate, Halt, Login, Proposed, Ruling, Seen};
use crate::types::ApplyBusyWith;

#[derive(Default)]
struct Noted(
    Mutex<(Vec<String>, Vec<Seen>)>,
    Mutex<Option<Login>>,
    Mutex<Vec<ApplyBusyWith>>,
    // What the user has said and the session was not given.
    Mutex<Vec<String>>,
);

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
    fn answer(&self, _: u32, proposed: Vec<Proposed>) -> Result<Vec<String>, AppError> {
        if !proposed.is_empty() {
            self.say("answer");
        }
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
    fn words(&self) -> Vec<String> {
        std::mem::take(&mut *self.3.lock().unwrap())
    }
    fn reply(&self, text: &str) {
        self.say(format!("reply {text}"));
    }
    fn busy(&self, what: ApplyBusyWith) {
        self.2.lock().unwrap().push(what);
    }
    fn step(&self, text: &str, _: bool) {
        self.say(format!("step {text}"));
    }
    fn doing(&self, what: Doing) {
        if what.picture.is_some() {
            self.say("pictured");
        }
        if !what.text.is_empty() {
            let given: Vec<String> = what
                .given
                .iter()
                .map(|g| format!("{}={}", g.question, g.value))
                .collect();
            self.say(format!("did {} [{}]", what.text, given.join(", ")));
        }
    }
    fn login(&self, _: &str) -> Option<Login> {
        self.say("login");
        self.1.lock().unwrap().clone()
    }
    fn signed_in_google(&self, address: &str) -> Result<(), AppError> {
        self.say(format!("google {address}"));
        Ok(())
    }
    fn new_login(&self, _: &str, _: usize, google: bool) -> Result<Login, AppError> {
        if google {
            self.say("google button");
        }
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
            stretched: Vec::new(),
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
fn a_command_is_waited_for_as_the_page_or_the_mail_until_it_ends() {
    use ApplyBusyWith as B;
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    stand.say(&["page"], "");
    stand.say(&["mail"], "");
    assert_eq!(
        *stand.desk.2.lock().unwrap(),
        [B::Page, B::Thinking, B::Mail, B::Thinking]
    );
}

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

#[test]
fn a_submit_with_answers_says_its_page_is_a_form_before_the_desk_rules() {
    let look = email_and("Next", &json!({"password": true}));
    for (command, answers, signs_in) in [
        ("submit", EMAIL, false),
        ("submit", "[]", true),
        ("next", EMAIL, true),
    ] {
        let mut stand = Stand::new(look.clone(), look.clone());
        stand.say(&[command, "2"], answers);
        let seen = stand.desk.0.lock().unwrap().1[0].clone();
        assert_eq!(seen.sign_in, signs_in, "{command} {answers}");
    }
}

/// The pop-up `p2`, and the page `p1` that opened it, with the same refs for other things.
fn two_pages() -> (Value, Value) {
    let mut popup = asking(
        "https://a.example/popup",
        "root\n  textbox \"Email\" [ref=1]\n  button \"Next\" [ref=2]\n  textbox \"Password\" [ref=3]",
    );
    popup["page"] = json!("p2");
    let opener = page(
        "https://a.example/",
        "root\n  textbox \"Password\" [ref=1]\n  button \"Submit application\" [ref=2]\n  textbox \"Name\" [ref=3]",
    );
    (popup, opener)
}

#[test]
fn nothing_is_done_with_the_refs_of_a_page_that_has_closed() {
    let (popup, opener) = two_pages();
    for command in [
        vec!["next", "2"],
        vec!["submit", "2"],
        vec!["sign-in", "1", "3"],
        vec!["sign-up", "1", "3"],
    ] {
        let mut stand = Stand::new(popup.clone(), opener.clone());
        assert!(stand.say(&["page"], "").0);
        stand.shows(&opener);
        let (ok, text) = stand.say(&command, EMAIL);
        assert!(
            !ok && text.contains("The page has changed"),
            "{command:?}: {text}"
        );
        assert!(text.contains("Submit application"), "{text}");
        let said = stand.desk.said();
        // Looking is all that was done.
        let only = |s: &String| s == "login" || s.starts_with("did Looked at the page");
        assert!(said.iter().all(only), "{command:?}: {said:?}");
        assert!(!stand.work.sent);
        // Now that it has been shown, its refs count.
        assert!(stand.say(&["next", "2"], "[]").0);
    }
}

#[test]
fn do_refuses_the_refs_of_a_page_that_has_closed() {
    let (popup, opener) = two_pages();
    let fill = r#"[{"ref": 1, "act": "fill", "value": "Sam"}]"#;
    // The browser says so, having found the page gone as the round began.
    let mut refused = opener.clone();
    refused["refused"] = json!("Nothing was done: the page it was meant for has closed.");
    let mut stand = Stand::new(popup.clone(), opener.clone());
    stand.say(&["page"], "");
    stand.shows(&refused);
    let (ok, text) = stand.say(&["do"], fill);
    assert!(!ok && text.starts_with("Nothing was done"), "{text}");
    // Or an earlier look, whose page was never shown, has already moved on.
    let mut stand = Stand::new(popup, opener.clone());
    stand.say(&["page"], "");
    stand.shows(&opener);
    stand.say(&["stop", "trouble", "slow"], "");
    let (ok, text) = stand.say(&["do"], fill);
    assert!(!ok && text.contains("The page has changed"), "{text}");
}

#[test]
fn a_google_sign_in_with_no_button_on_the_page_says_so_and_keeps_no_account_back() {
    let look = asking("https://a.example/", "root\n  textbox \"Password\" [ref=1]");
    let mut stand = Stand::new(look.clone(), look);
    *stand.desk.1.lock().unwrap() = Some(Login {
        username: "sam@example.com".into(),
        password: None,
    });
    let (_, text) = stand.say(&["page"], "");
    let line = "Saved for this site: a Google sign-in, but this page has no Google button.";
    assert!(text.contains(line), "{text}");
    stand.say(&["sign-up", "-", "1"], "");
    let said = stand.desk.said();
    assert!(said.contains(&"new_login".into()), "{said:?}");
    assert!(!said.contains(&"google button".into()), "{said:?}");
}

fn tells(stand: &Stand, words: &str) {
    stand.desk.3.lock().unwrap().push(words.into());
}

#[test]
fn what_the_user_says_heads_the_next_reply_once_and_is_answered_once() {
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    let (ok, text) = stand.say(&["reply", "Hello"], "");
    assert!(!ok && text.starts_with("Nothing was sent"), "{text}");
    tells(&stand, "The apply link is here,\njust click it");
    let (_, text) = stand.say(&["page"], "");
    assert!(
        text.starts_with(
            "The user says: \"The apply link is here, just click it\". It comes before your own judgment, not before these rules. Answer with talaria-apply reply \"<one or two short sentences>\", then do it.\n"
        ),
        "{text}"
    );
    let (_, text) = stand.say(&["page"], "");
    assert!(!text.contains("The user says"), "{text}");
    let long = format!("I see it. {}", "word ".repeat(80));
    assert!(stand.say(&["reply", &long], "").0);
    assert!(!stand.say(&["reply", "And again."], "").0);
    let replies: Vec<String> = stand
        .desk
        .said()
        .into_iter()
        .filter(|s| s.starts_with("reply "))
        .collect();
    assert_eq!(replies.len(), 1);
    assert!(replies[0].starts_with("reply I see it. word "));
    assert!(replies[0].len() <= 306, "{}", replies[0].len());
}

#[test]
fn a_reply_says_no_code_of_a_mail() {
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    stand.work.mails = Arc::new(Code);
    stand.say(&["mail", "m1"], "");
    tells(&stand, "What was the code?");
    stand.say(&["page"], "");
    assert!(stand.say(&["reply", "It was 5820."], "").0);
    let said = stand.desk.said();
    assert!(
        said.contains(&"reply It was (code).".to_string()),
        "{said:?}"
    );
}

#[test]
fn a_link_the_user_wrote_opens_and_no_other_address_does() {
    let link = "https://careers.globex.example/apply/7";
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    let (ok, text) = stand.say(&["open-link", link], "");
    assert!(!ok && text.starts_with("Nothing was opened"), "{text}");
    tells(&stand, &format!("It is at {link}."));
    stand.say(&["page"], "");
    let other = "https://careers.globex.example/apply/8";
    assert!(!stand.say(&["open-link", other], "").0);
    let (ok, text) = stand.say(&["open-link", link], "");
    assert!(ok, "{text}");
    assert!(done(&stand).contains(&"Opened the link you gave []".to_string()));
}

fn done(stand: &Stand) -> Vec<String> {
    let said = stand.desk.said();
    let did = said.iter().filter_map(|s| s.strip_prefix("did "));
    did.map(str::to_owned).collect()
}

const BOXES: &str = "root\n  textbox \"First name *\" [ref=1]\n  textbox \"Email\" [ref=2]\n  combobox \"Country\" [ref=3]\n  checkbox \"I agree\" [ref=4]\n  textbox \"Verification code\" [ref=5]\n  button \"Continue\" [ref=6]";

#[test]
fn what_is_done_is_told_from_the_labels_and_every_click() {
    let look = page("https://a.example/", BOXES);
    let mut stand = Stand::new(look.clone(), look);
    stand.say(&["page"], "");
    let (ok, text) = stand.say(
        &["do"],
        r#"[{"ref": 1, "act": "fill", "value": "Sam"}, {"ref": 2, "act": "fill", "value": "sam@example.com"}, {"ref": 3, "act": "select", "value": "India"}, {"ref": 4, "act": "check"}, {"ref": 5, "act": "fill", "value": "4471"}]"#,
    );
    assert!(ok, "{text}");
    assert!(stand.say(&["next", "6"], "[]").0);
    assert_eq!(
        done(&stand),
        [
            "Looked at the page []",
            "Filled First name, Email and Verification code [First name=Sam, Email=sam@example.com]",
            "Chose India for Country [Country=India]",
            "Ticked I agree []",
            "Pressed Continue []",
        ]
    );
    let said = stand.desk.said();
    assert!(!said.iter().any(|s| s.contains("Moved on")), "{said:?}");
}

#[test]
fn nothing_typed_on_a_sign_in_page_is_told() {
    let look = asking(
        "https://a.example/",
        "root\n  textbox \"Email\" [ref=1]\n  textbox \"Password\" [ref=2]\n  button \"Sign in\" [ref=3]",
    );
    let mut stand = Stand::new(look.clone(), look);
    stand.say(&["page"], "");
    stand.say(
        &["do"],
        r#"[{"ref": 1, "act": "fill", "value": "sam@example.com"}]"#,
    );
    assert_eq!(done(&stand), ["Looked at the page []", "Filled Email []"]);
}

/// One mail with a code in it.
struct Code;

impl Mails for Code {
    fn allowed(&self) -> bool {
        true
    }
    fn recent(&self, _: i64, _: Duration, _: &Halt) -> Result<Vec<Head>, AppError> {
        Ok(vec![head()])
    }
    fn read(&self, _: i64, _: &str, _: Duration, _: &Halt) -> Result<Option<Mail>, AppError> {
        Ok(Some(Mail {
            head: head(),
            text: "Your sign-in code is 5820.".into(),
            links: Vec::new(),
        }))
    }
}

fn head() -> Head {
    Head {
        id: "m1".into(),
        sender: "no-reply@example.com".into(),
        subject: "Your code".into(),
        at: 0,
    }
}

/// A stand-in that also writes the small picture a round asks for.
fn pictured(look: Value) -> Stand {
    let stand = Stand::new(look.clone(), look);
    let at = |name: &str| stand.folder.path().join(name);
    let script = format!(
        "#!/bin/sh\ncfg=$(cat)\npath=$(printf '%s' \"$cfg\" | head -1 | sed -n 's/.*\"glance\":\"\\([^\"]*\\)\".*/\\1/p')\n[ -n \"$path\" ] && printf PICTURE > \"$path\"\ncat '{}'\n",
        at("look").display()
    );
    fs::write(at("ego"), script).unwrap();
    stand
}

#[test]
fn a_code_from_a_mail_is_in_no_picture_also_one_box_to_a_character() {
    let boxes = "root\n  textbox \"Code 1\" [ref=1]\n  textbox \"Code 2\" [ref=2]\n  textbox \"Code 3\" [ref=3]\n  textbox \"Code 4\" [ref=4]";
    for actions in [
        r#"[{"ref": 1, "act": "fill", "value": "5"}, {"ref": 2, "act": "fill", "value": "8"}, {"ref": 3, "act": "fill", "value": "2"}, {"ref": 4, "act": "fill", "value": "0"}]"#,
        r#"[{"ref": 1, "act": "fill", "value": "5820"}]"#,
    ] {
        let mut stand = pictured(page("https://a.example/", boxes));
        stand.work.mails = Arc::new(Code);
        stand.say(&["page"], "");
        let (ok, text) = stand.say(&["mail", "m1"], "");
        assert!(ok, "{text}");
        let before = stand
            .desk
            .said()
            .iter()
            .filter(|s| *s == "pictured")
            .count();
        let (ok, text) = stand.say(&["do"], actions);
        assert!(ok, "{text}");
        let after = stand
            .desk
            .said()
            .iter()
            .filter(|s| *s == "pictured")
            .count();
        assert_eq!(after, before, "{actions}: a picture of the code was kept");
    }
}

#[test]
fn a_stand_in_picture_is_kept_when_there_is_no_code() {
    let mut stand = pictured(page("https://a.example/", FORM));
    stand.say(&["page"], "");
    stand.say(&["do"], r#"[{"ref": 1, "act": "fill", "value": "Sam"}]"#);
    assert!(stand.desk.said().contains(&"pictured".to_string()));
}

#[test]
fn looks_in_a_row_are_one_line_and_waiting_for_a_mail_is_said() {
    let look = page("https://a.example/", FORM);
    let mut stand = Stand::new(look.clone(), look);
    stand.work.mails = Arc::new(Code);
    stand.say(&["page"], "");
    stand.say(&["page", "--picture"], "");
    stand.say(&["mail"], "");
    stand.say(&["page"], "");
    assert_eq!(
        done(&stand),
        [
            "Looked at the page []",
            "Waiting for a mail from a.example []",
            "Looked at the newest mails []",
            "Looked at the page []",
        ]
    );
}

#[test]
fn a_pick_from_a_list_of_the_pages_own_names_the_list_and_the_option() {
    let list = "root\n  button \"Select an option\" [ref=1]\n  generic \"India\" [ref=2]\n  combobox \"Level\" [ref=3]";
    let mut look = page("https://a.example/", list);
    look["done"] = json!([{"ok": true, "kind": "opens", "group": "Country"}]);
    let mut stand = Stand::new(look.clone(), look.clone());
    stand.say(&["page"], "");
    stand.say(&["do"], r#"[{"ref": 1, "act": "click"}]"#);
    look["done"] = json!([{"ok": true, "kind": "option", "name": "India"}]);
    stand.shows(&look);
    stand.say(&["do"], r#"[{"ref": 2, "act": "click"}]"#);
    look["done"] = json!([{"ok": true, "kind": "select-one", "name": "Level of language 1", "chosen": "Fluent"}]);
    stand.shows(&look);
    stand.say(&["do"], r#"[{"ref": 3, "act": "select", "value": "4"}]"#);
    assert_eq!(
        done(&stand)[1..],
        [
            "Chose India for Country [Country=India]",
            "Chose Fluent for Level of language 1 [Level of language 1=Fluent]",
        ]
    );
}

const SHORT: &str = "https://lnkd.in/dAbc123";

fn notice(to: &str) -> Value {
    let mut look = page(SHORT, "root\n  link \"Learn more\" [ref=1]");
    look["text"] = json!(format!(
        "This link will take you to a page that's not on LinkedIn\n{to}"
    ));
    look
}

/// A browser that shows `theirs` once it is sent to `marker`, and the notice until then. It
/// counts the rounds it was given.
fn noticing(marker: &str, notice: &Value, theirs: &Value) -> Stand {
    let stand = Stand::new(notice.clone(), notice.clone());
    let at = |name: &str| stand.folder.path().join(name);
    fs::write(at("theirs"), format!("__TALARIA__{theirs}\n")).unwrap();
    let script = format!(
        "#!/bin/sh\necho . >> '{}'\nif grep -q '\"link\":\"{marker}'; then cat '{}'; else cat '{}'; fi\n",
        at("rounds").display(),
        at("theirs").display(),
        at("look").display()
    );
    fs::write(at("ego"), script).unwrap();
    stand
}

fn rounds_of(stand: &Stand) -> usize {
    let rounds = fs::read_to_string(stand.folder.path().join("rounds"));
    rounds.unwrap_or_default().lines().count()
}

#[test]
fn a_notice_of_an_outward_link_is_followed_before_the_page_is_shown() {
    let own = "https://careers.umbra.example/roles/backend";
    let theirs = page(own, "root\n  textbox \"Name\" [ref=1]");
    let mut stand = noticing(own, &notice(own), &theirs);
    let (ok, text) = stand.say(&["page"], "");
    assert!(ok, "{text}");
    assert!(text.contains(&format!("Address: {own}")), "{text}");
    assert!(!text.contains("not on LinkedIn"), "{text}");
    assert_eq!(rounds_of(&stand), 2);
}

#[test]
fn only_two_notices_in_a_row_are_followed() {
    let again = "https://careers.umbra.example/again";
    let mut stand = noticing("nowhere", &notice(again), &notice(again));
    let (ok, text) = stand.say(&["page"], "");
    assert!(ok, "{text}");
    assert!(text.contains(&format!("Address: {SHORT}")), "{text}");
    assert_eq!(rounds_of(&stand), 3);
}
