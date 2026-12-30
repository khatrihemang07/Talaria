//! The Sandbox: invented jobs in every state, and a browser with nothing behind it that drives the
//! same desk as the real one. Every name here is made up.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rusqlite::Connection;
use talaria_core::AppError;

use crate::codes::{self, Mails, Outcome, Patience};
use crate::desk::{SAID, WRITTEN};
use crate::drawing;
use crate::heard;
use crate::invented_reading;
use crate::live;
use crate::logins::{Saved, Signup, write_private};
use crate::messages::{Heard, Intent, Meant};
use crate::posting;
use crate::profile::{Fact, Profile, Resume};
use crate::reach::{
    Arrival, Brief, Claim, Desk, Doing, Gate, Halt, Posting, Proposed, Reach, Ruling, Seen,
};
use crate::reading;
use crate::resumes::Made;
use crate::run::Run;
use crate::store::{self, Answer, Asked, Ended, Event, Job, Page, Sum};
use crate::types::{
    ApplyAsks, ApplyBasis, ApplyBusyWith, ApplyConflict, ApplyCostOn, ApplyDoingKind, ApplyGave,
    ApplyHeard, ApplyLimits, ApplyMissing, ApplyState, ApplyStop,
};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// What a sent application's last page says.
const SENT: &str = "Thank you for applying. Your application has been received.";

/// The text of an invented resume: what follows the header line.
pub(crate) fn read_pdf(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|_| "That PDF could not be read.".to_string())?;
    let text = String::from_utf8_lossy(&data);
    Ok(text.split_once('\n').map_or("", |(_, rest)| rest).into())
}

/// Starts the invented data over.
pub(crate) fn erase(dir: &Path) -> Result<(), AppError> {
    let failed = |e| AppError::io("The invented jobs could not be cleared.", e);
    for name in [
        "apply.db",
        "apply.db-wal",
        "apply.db-shm",
        "logins.json",
        "import.json",
    ] {
        match fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        }
    }
    for folder in ["resumes", crate::resumes::FOLDER] {
        match fs::remove_dir_all(dir.join(folder)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        }
    }
    Ok(())
}

/// Why an invented job had no way to apply.
const NO_WAY: &str = "Apply leads to another site that does not hold this job";

/// The browser and AI of the Sandbox.
#[derive(Clone)]
pub(crate) struct Invented {
    pub step: Duration,
    /// Where codes come from, and the time, as one start has them.
    pub mails: Arc<dyn Mails>,
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl Default for Invented {
    fn default() -> Self {
        Self {
            step: Duration::from_millis(1500),
            mails: Arc::new(codes::NoMails),
            now: Arc::new(codes::clock),
        }
    }
}

fn title_case(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut letters = w.chars();
            letters
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + letters.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Invented {
    /// Waits for the mail of the job's own site, and reads it as a session would.
    fn site_mail(
        &self,
        link: &str,
        since: i64,
        patience: Patience,
        halt: &Halt,
    ) -> Outcome<codes::Mail> {
        let mails = self.mails.as_ref();
        match codes::recent(mails, since, patience, halt) {
            Outcome::Given(list) => {
                // The site's own among them, as a session picks it.
                let site = codes::host(link).and_then(talaria_core::registered_domain);
                let theirs = list
                    .iter()
                    .find(|mail| site.as_ref().is_some_and(|s| mail.sender.contains(s)));
                theirs.map_or(Outcome::Nothing, |mail| {
                    codes::read(mails, since, &mail.id, patience, halt)
                })
            }
            Outcome::Missing(why) => Outcome::Missing(why),
            Outcome::Nothing => Outcome::Nothing,
        }
    }

    /// Makes the last click, as a session does: after what the user said, and waiting while a
    /// message of theirs is read.
    fn last_click(&self, desk: &dyn Desk, page: u32, halt: &Halt) -> Result<Gate, AppError> {
        loop {
            hear(desk);
            let gate = desk.click(page, "Submit application", true)?;
            let again = matches!(&gate, Gate::Refused(why) if why == WRITTEN || why == SAID);
            if !again || !self.wait(halt, 1) {
                return Ok(gate);
            }
        }
    }

    /// Waits, unless told to stop. `false` when told.
    fn wait(&self, halt: &Halt, times: u32) -> bool {
        for _ in 0..times {
            if halt.halted() {
                return false;
            }
            thread::sleep(self.step);
        }
        !halt.halted()
    }

    /// Gets to a page, does nothing on it yet, and writes it down as it stands filled.
    fn page(
        brief: &Brief,
        desk: &dyn Desk,
        title: &str,
        text: &str,
        filled: u32,
    ) -> Result<u32, AppError> {
        let kind = u32::try_from(title.len()).unwrap_or_default();
        Self::arrive(brief, desk, title, kind)?;
        desk.seen(Seen {
            address: brief.link.clone(),
            title: title.into(),
            text: text.into(),
            picture: drawing::page(kind, filled, false),
            ..Seen::default()
        })
    }

    fn arrive(brief: &Brief, desk: &dyn Desk, title: &str, kind: u32) -> Result<(), AppError> {
        desk.arrived(Arrival {
            address: brief.link.clone(),
            title: title.into(),
            picture: drawing::page(kind, 0, false),
            moved: true,
        })
        .map(drop)
    }

    /// Gets the site's code from Mail and enters it. `false` when the attempt ends here.
    fn by_code(
        &self,
        brief: &Brief,
        desk: &dyn Desk,
        asked: i64,
        halt: &Halt,
    ) -> Result<bool, AppError> {
        let text = "Enter the code we sent you";
        let page = Self::page(brief, desk, "Waiting for a code", text, 0)?;
        let patience = Patience {
            total: self.step * 2,
            every: self.step / 2,
            ..Patience::default()
        };
        desk.busy(ApplyBusyWith::Mail);
        let found = self.site_mail(&brief.link, asked, patience, halt);
        desk.busy(ApplyBusyWith::Thinking);
        if halt.halted() {
            return Ok(false);
        }
        match found {
            Outcome::Given(_) => {
                did(
                    desk,
                    ApplyDoingKind::Mail,
                    "Got a code from Mail",
                    &[],
                    None,
                );
                desk.click(page, "Verify", false)?;
                Ok(true)
            }
            other => {
                if let Outcome::Missing(line) = other {
                    desk.no_code(Some(&line));
                }
                desk.end(Claim::Stopped(ApplyStop::Code, String::new()))?;
                Ok(false)
            }
        }
    }

    /// The slow job, played out over about 45 seconds with a picture after each thing it does.
    // A script: one thing after another, read from the top.
    #[allow(clippy::too_many_lines)]
    fn play(&self, brief: &Brief, desk: &dyn Desk, halt: &Halt) -> Result<(), AppError> {
        use ApplyDoingKind as K;
        let shot = |kind, filled| Some(drawing::page(kind, filled, false));
        let says = |words| did(desk, K::Words, words, &[], None);
        let form = |title: &str, kind| {
            Self::arrive(brief, desk, title, kind)?;
            desk.seen(Seen {
                address: brief.link.clone(),
                title: title.into(),
                text: title.into(),
                ..Seen::default()
            })
        };
        // As a session does: a command of the browser's runs, then it thinks. What the user
        // says meanwhile reaches it with the command's reply.
        let on_page = |times| {
            desk.busy(ApplyBusyWith::Page);
            let goes_on = self.wait(halt, times);
            desk.busy(ApplyBusyWith::Thinking);
            hear(desk);
            goes_on
        };
        says("I'll open the posting and find the way to apply.");
        let posting = form("Reading the posting", 0)?;
        if !on_page(2) {
            return Ok(());
        }
        did(desk, K::Read, "Read the posting", &[], shot(0, 1));
        desk.spending(Some(0.04));
        if !self.wait(halt, 2) {
            return Ok(());
        }
        desk.click(posting, "Apply now", false)?;
        did(desk, K::Clicked, "Pressed Apply now", &[], None);
        let details = form("Your details", 1)?;
        says("The form starts with your details.");
        for (filled, text, given) in [
            (1, "Filled Full name", [("Full name", "Sam Rivers")]),
            (2, "Filled Email", [("Email", "sam@example.com")]),
            (3, "Filled Phone", [("Phone", "+91 90000 00000")]),
        ] {
            if !on_page(2) {
                return Ok(());
            }
            did(desk, K::Filled, text, &given, shot(1, filled));
        }
        desk.spending(Some(0.09));
        if !on_page(3) {
            return Ok(());
        }
        did(desk, K::Uploaded, "Uploaded your resume", &[], shot(1, 4));
        desk.answer(
            details,
            vec![
                ask("Full name", Some("Sam Rivers"), ApplyBasis::Stated, None),
                ask("Email", Some("sam@example.com"), ApplyBasis::Stated, None),
            ],
        )?;
        desk.click(details, "Next", false)?;
        did(desk, K::Clicked, "Pressed Continue", &[], None);
        let more = form("A few questions", 2)?;
        says("A few questions about your work follow.");
        desk.spending(Some(0.14));
        // Long enough for the view to say what it waits for.
        if !self.wait(halt, 5) {
            return Ok(());
        }
        let notice = [("Notice period", "30 days")];
        did(desk, K::Filled, "Filled Notice period", &notice, shot(2, 2));
        desk.answer(
            more,
            vec![ask(
                "Notice period",
                Some("30 days"),
                ApplyBasis::Stated,
                None,
            )],
        )?;
        if !on_page(3) {
            return Ok(());
        }
        let country = [("Country", "India")];
        did(desk, K::Filled, "Chose India", &country, shot(2, 4));
        if !self.wait(halt, 3) {
            return Ok(());
        }
        says("Everything required is filled, so I am sending it.");
        if !self.wait(halt, 3) {
            return Ok(());
        }
        desk.spending(Some(0.21));
        if self.last_click(desk, more, halt)? != Gate::Go {
            return held_back(desk);
        }
        let pressed = Some(drawing::page(2, 4, true));
        did(desk, K::Sent, "Pressed Submit application", &[], pressed);
        if !self.wait(halt, 2) {
            return Ok(());
        }
        Self::page(brief, desk, "Sent", SENT, 0)?;
        desk.end(Claim::Applied(SENT.into()))?;
        Ok(())
    }
}

/// Takes what the user has said, and answers it as a session would.
fn hear(desk: &dyn Desk) {
    let words = desk.words();
    if words.is_empty() {
        return;
    }
    let said = words.join(" ").to_lowercase();
    if ["apply link", "click", "http"]
        .iter()
        .any(|w| said.contains(w))
    {
        let text = "Clicked the apply link you pointed to";
        did(desk, ApplyDoingKind::Clicked, text, &[], None);
        desk.reply("I see it. I will click it before anything else.");
    } else {
        desk.reply("Got it. I will take that into account before the next step.");
    }
}

/// Stops where the last click was refused: to be looked at first, or for what is open.
fn held_back(desk: &dyn Desk) -> Result<(), AppError> {
    let review = desk.end(Claim::Stopped(ApplyStop::Review, String::new()))?;
    if review != Ruling::Over {
        desk.end(Claim::Stopped(ApplyStop::Questions, String::new()))?;
    }
    Ok(())
}

/// What the invented AI makes of a message: the words the prototype shows, and a few near ones.
fn meant(message: &str) -> Meant {
    let said = message.to_lowercase().replace('’', "'");
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    let asks = said.trim_end().ends_with('?');
    let intent = if has(&[
        "again",
        "redo",
        "second time",
        "reapply",
        "resubmit",
        "once more",
    ]) {
        Intent::ApplyAgain
    } else if has(&[
        "mark it sent",
        "mark it as sent",
        "mark as sent",
        "already sent",
        "i sent",
        "went through",
    ]) {
        Intent::MarkSent
    } else if has(&[
        "not applying",
        "not interested",
        "skip this",
        "don't apply",
        "do not apply",
    ]) {
        Intent::NotApplying
    } else if has(&["before you submit", "before you send", "ask me", "show me"]) {
        Intent::ReviewFirst
    } else if has(&["general resume"]) {
        Intent::GeneralResume
    } else if asks || has(&["what went", "why "]) {
        Intent::Question
    } else if has(&["stop"]) {
        Intent::Stop
    } else if has(&["send it", "submit it"]) {
        Intent::Send
    } else if has(&[
        "apply", "click", "http", "try", "go on", "go ahead", "continue", "notice", "salary",
        "resume",
    ]) {
        Intent::GoOn
    } else {
        Intent::Unclear
    };
    Meant {
        intent,
        quote: message.into(),
        reply: if intent == Intent::Unclear {
            "I am not sure what you want done. Should I try this job again?".into()
        } else {
            String::new()
        },
    }
}

/// Tells the desk one thing that was done or said.
fn did(
    desk: &dyn Desk,
    kind: ApplyDoingKind,
    text: &str,
    given: &[(&str, &str)],
    picture: Option<Vec<u8>>,
) {
    desk.doing(Doing {
        kind,
        text: text.into(),
        given: gave(given),
        picture,
    });
}

fn gave(given: &[(&str, &str)]) -> Vec<ApplyGave> {
    given
        .iter()
        .map(|(question, value)| ApplyGave {
            question: (*question).into(),
            value: (*value).into(),
        })
        .collect()
}

fn ask(question: &str, value: Option<&str>, basis: ApplyBasis, reason: Option<&str>) -> Proposed {
    Proposed {
        question: question.into(),
        options: Vec::new(),
        many: false,
        required: true,
        value: value.map(Into::into),
        basis,
        reason: reason.map(Into::into),
        consent: false,
    }
}

impl Reach for Invented {
    fn missing(&self) -> Vec<ApplyMissing> {
        Vec::new()
    }

    fn read(&self, brief: &Brief, desk: &dyn Desk, halt: &Halt) -> Result<Posting, AppError> {
        if !self.wait(halt, 1) {
            return Ok(Posting::default());
        }
        let link = brief.link.to_lowercase();
        let company = title_case(&posting::company_of(&brief.link).unwrap_or("example".into()));
        let last = posting::address(&brief.link);
        let last = last.rsplit('/').next().unwrap_or_default();
        let title = title_case(last);
        let title = if title.chars().any(char::is_alphabetic) && title.len() < 60 {
            title
        } else {
            "Software Engineer".into()
        };
        let years = link
            .contains("senior")
            .then(|| (8, "We ask for at least 8 years of experience.".to_string()));
        let description = format!(
            "{company} is hiring a {title} in Pune. You will work with Go and PostgreSQL. {}",
            years.as_ref().map_or("Freshers welcome.", |(_, s)| s)
        );
        let rule = years.as_ref().map_or("", |(_, s)| s);
        let site = posting::site(&brief.link);
        let reading = invented_reading::of(&company, &title, &site, title.len(), rule);
        did(desk, ApplyDoingKind::Read, "Read the posting", &[], None);
        Ok(Posting {
            title,
            company,
            place: "Pune, India".into(),
            years,
            closed: link.contains("closed"),
            page: format!("{description}\n{}", reading.original),
            description: reading.original.clone(),
            reading: Some(reading),
            describes: true,
            ..Posting::default()
        })
    }

    fn attempt(&self, brief: &Brief, desk: Arc<dyn Desk>, halt: &Halt) -> Result<(), AppError> {
        use ApplyDoingKind as K;
        let link = brief.link.to_lowercase();
        let desk = desk.as_ref();
        if link.contains("slow") {
            return self.play(brief, desk, halt);
        }
        let first = Self::page(brief, desk, "Reading the posting", &brief.description, 0)?;
        if !self.wait(halt, 1) {
            return Ok(());
        }
        desk.click(first, "Apply now", false)?;
        did(desk, K::Clicked, "Pressed Apply now", &[], None);
        desk.spending(Some(0.06));
        if link.contains("noway") {
            desk.looked();
            desk.end(Claim::Stopped(ApplyStop::NoWay, NO_WAY.into()))?;
            return Ok(());
        }
        let words = "The form starts with your details.";
        did(desk, K::Words, words, &[], None);
        let form = Self::page(brief, desk, "Filling your details", "Your details", 2)?;
        let details = [("Full name", "Sam Rivers"), ("Email", "sam@example.com")];
        did(
            desk,
            K::Filled,
            "Filled Full name and Email",
            &details,
            None,
        );
        did(desk, K::Uploaded, "Uploaded your resume", &[], None);
        desk.answer(
            form,
            vec![
                ask("Full name", Some("Sam Rivers"), ApplyBasis::Stated, None),
                ask("Email", Some("sam@example.com"), ApplyBasis::Stated, None),
            ],
        )?;
        if !self.wait(halt, 1) {
            return Ok(());
        }
        if link.contains("captcha") {
            desk.looked();
            desk.end(Claim::Stopped(ApplyStop::Captcha, String::new()))?;
            return Ok(());
        }
        let asked = (self.now)();
        desk.click(form, "Next", false)?;
        did(desk, K::Clicked, "Pressed Continue", &[], None);
        if link.contains("code") && !self.by_code(brief, desk, asked, halt)? {
            return Ok(());
        }
        let more = Self::page(brief, desk, "Answering questions", "A few questions", 3)?;
        let mut proposed = vec![
            ask("Notice period", Some("30 days"), ApplyBasis::Stated, None),
            ask(
                "Where did you hear about us?",
                Some("Company careers page"),
                ApplyBasis::Default,
                Some("The link is the company's own page"),
            ),
        ];
        if link.contains("question") {
            let question = "Can you overlap four hours with US Eastern time?";
            let known = brief.answered.iter().find(|(q, _)| q == question);
            proposed.push(ask(
                question,
                known.map(|(_, a)| a.as_str()),
                ApplyBasis::You,
                None,
            ));
        }
        did(
            desk,
            K::Filled,
            "Filled Notice period",
            &[("Notice period", "30 days")],
            None,
        );
        desk.answer(more, proposed)?;
        if !self.wait(halt, 1) {
            return Ok(());
        }
        match self.last_click(desk, more, halt)? {
            Gate::Go => {
                if !self.wait(halt, 1) {
                    return Ok(());
                }
                Self::page(brief, desk, "Sent", SENT, 0)?;
                desk.end(Claim::Applied(SENT.into()))?;
            }
            Gate::Refused(_) => return held_back(desk),
        }
        Ok(())
    }

    fn understand(&self, heard: &Heard, halt: &Halt) -> Result<Meant, AppError> {
        self.wait(halt, 1);
        Ok(meant(&heard.message))
    }

    fn explain(&self, heard: &Heard, halt: &Halt) -> Result<String, AppError> {
        self.wait(halt, 1);
        let line = |start: &str| heard.prompt.lines().find_map(|l| l.strip_prefix(start));
        let asked = heard.message.to_lowercase();
        Ok(match line("Resume: ") {
            Some(resume) if asked.contains("send") || asked.contains("sent") => {
                format!("I used your resume “{resume}”. The answers are under Attempts.")
            }
            _ => format!(
                "Here is where it stands: {}.",
                line("Its line now: ")
                    .unwrap_or("nothing more is noted")
                    .trim_end_matches('.')
            ),
        })
    }

    fn show(&self, _space: &str) -> Result<(), AppError> {
        Ok(())
    }

    fn close(&self, _space: &str) {}
}

fn profile() -> Profile {
    let mut profile = Profile {
        gaps: vec!["Marital status".into(), "Driving licence".into()],
        conflicts: vec![ApplyConflict {
            name: "Experience".into(),
            values: vec!["1.5".into(), "2".into()],
        }],
        limits: ApplyLimits {
            max_years: Some(3),
            places: vec!["India".into()],
            remote: true,
            graduation_year: Some(2025),
        },
        ..Profile::default()
    };
    for (group, name, value) in [
        ("About you", "Full name", "Sam Rivers"),
        ("About you", "Email", "sam@example.com"),
        ("About you", "Phone", "+91 90000 00000"),
        ("About you", "Current city", "Pune"),
        (
            "About you",
            "LinkedIn",
            "https://linkedin.example/in/sam-rivers",
        ),
        (
            "Work",
            "Experience",
            "1.5 years, full-time work only. Whole numbers only: 1",
        ),
        ("Work", "Notice period", "30 days"),
        ("Work", "Current employer", "Lanternfish"),
        ("Pay", "Current pay", "8 LPA"),
        ("Pay", "Expected pay", "12 LPA"),
        (
            "Permits",
            "Work authorisation",
            "Authorised to work in India; no sponsorship needed",
        ),
        (
            "Education",
            "Degree",
            "B.Tech, Computer Science, Riverbend Institute, 2025",
        ),
    ] {
        profile.save(Fact {
            id: String::new(),
            name: name.into(),
            value: value.into(),
            group: group.into(),
            company: None,
            wordings: Vec::new(),
        });
    }
    // The conflict is still open although the fact was saved.
    profile.conflicts = vec![ApplyConflict {
        name: "Experience".into(),
        values: vec!["1.5".into(), "2".into()],
    }];
    for (name, about, usual, text) in [
        (
            "Product engineering",
            "Product, frontend and full stack roles",
            true,
            "Sam Rivers. Built web interfaces at Lanternfish with TypeScript and React.",
        ),
        (
            "Backend",
            "Backend and platform roles",
            false,
            "Sam Rivers. Built services at Lanternfish in Go and Postgres.",
        ),
    ] {
        let id = profile.id('r');
        profile.resumes.push(Resume {
            id,
            name: name.into(),
            about: about.into(),
            usual,
            text: text.into(),
        });
    }
    profile
}

/// What one invented job holds.
struct Sample {
    company: &'static str,
    title: &'static str,
    state: ApplyState,
    stop: Option<ApplyStop>,
    /// How long ago it last changed.
    ago: i64,
}

const fn sample(
    company: &'static str,
    title: &'static str,
    state: ApplyState,
    stop: Option<ApplyStop>,
    ago: i64,
) -> Sample {
    Sample {
        company,
        title,
        state,
        stop,
        ago,
    }
}

fn samples() -> Vec<Sample> {
    use ApplyState::{Applied, Queued, Stopped};
    use ApplyStop as S;
    let stopped = |company, title, stop, ago| sample(company, title, Stopped, Some(stop), ago);
    vec![
        stopped("Pinecrest", "Data Engineer", S::CompanyLimit, 9 * DAY),
        sample("Maplewood", "UI Engineer", Applied, None, 10 * DAY),
        stopped("Cobalt Yard", "Web Developer", S::Closed, 5 * DAY),
        stopped("Orchard Nine", "Staff Engineer", S::NotEligible, 4 * DAY),
        sample("Pinecrest", "UI Engineer", Applied, None, 3 * DAY),
        stopped("Maplewood", "UI Engineer II", S::AlreadyApplied, 3 * DAY),
        stopped("Vantage Loop", "Frontend Engineer", S::NotApplying, 2 * DAY),
        stopped("Harborline", "Platform Engineer", S::Trouble, 30 * HOUR),
        stopped("Quillon", "Backend Engineer", S::Stuck, 28 * HOUR),
        stopped("Brightwater", "Software Engineer", S::Unclear, 26 * HOUR),
        sample("Fieldnote", "Frontend Engineer", Applied, None, DAY),
        stopped("Tessera", "Product Engineer", S::Code, 6 * HOUR),
        stopped("Umbra Labs", "Full Stack Developer", S::Captcha, 5 * HOUR),
        stopped("Northwind", "Product Engineer", S::Review, 3 * HOUR),
        stopped(
            "Kettle and Kin",
            "Frontend Developer",
            S::Questions,
            2 * HOUR,
        ),
        stopped("Lumen Harbor", "Software Engineer", S::Questions, 90 * 60),
        stopped("Northbeam", "Frontend Engineer", S::Pick, 50 * 60),
        stopped("Northbeam", "Backend Engineer", S::Pick, 50 * 60),
        stopped("Northbeam", "Platform Engineer", S::Pick, 50 * 60),
        stopped("Northbeam", "Data Engineer", S::Pick, 50 * 60),
        sample(
            "Juniper Post",
            "Slow Platform Engineer",
            Queued,
            None,
            4 * 60,
        ),
        sample("Saltmarsh", "Software Engineer", Queued, None, 3 * 60),
        sample("Copperline", "Product Engineer", Queued, None, 2 * 60),
    ]
    .into_iter()
    .chain(older())
    .collect()
}

/// The weeks before, and what waits to be started.
fn older() -> Vec<Sample> {
    use ApplyState::{Applied, Ready, Stopped};
    use ApplyStop as S;
    let mut more = vec![
        // The two whose postings were not read yet.
        sample(
            "",
            "linkedin.example/jobs/view/4412908",
            Ready,
            None,
            40 * 60,
        ),
        sample(
            "",
            "boards.example.com/fourthcoffee/roles/7310",
            Ready,
            None,
            30 * 60,
        ),
        sample("Kitewell", "Frontend Engineer", Ready, None, 4 * HOUR),
    ];
    for (company, title, days) in [
        ("Bluefern", "Web Engineer", 1),
        ("Ostrander", "Software Engineer", 1),
        ("Marlow Bay", "Full Stack Engineer", 2),
        ("Sundial", "Frontend Engineer", 2),
        ("Maplewood", "Platform Engineer", 4),
        ("Pellucid", "Backend Engineer", 6),
        ("Ferry Street", "Software Engineer", 6),
        ("Alderpine", "Product Engineer", 7),
        ("Maplewood", "Data Engineer", 7),
        ("Tidewater", "UI Engineer", 8),
        ("Greyhollow", "Web Developer", 8),
        ("Sparrowgate", "Software Engineer", 9),
        ("Bluefern", "Backend Engineer", 11),
        ("Ninebark", "Frontend Developer", 12),
        ("Wrenfield", "Software Engineer", 13),
        ("Maplewood", "Mobile Engineer", 13),
        ("Ashgrove", "Full Stack Developer", 14),
        ("Foxglove", "Product Engineer", 15),
        ("Holloway Labs", "Software Engineer", 15),
        ("Birchline", "Backend Engineer", 16),
        ("Cinderpath", "Platform Engineer", 18),
        ("Dovetail Works", "Frontend Engineer", 19),
        ("Elmstead", "Software Engineer", 19),
        ("Quarrybank", "Web Engineer", 20),
        ("Ravenmoor", "Data Engineer", 20),
        ("Sablecove", "UI Engineer", 20),
    ] {
        let ago = days * DAY + i64::try_from(title.len()).unwrap_or_default() * 600;
        more.push(sample(company, title, Applied, None, ago));
    }
    for (company, title, stop, days) in [
        ("Thornbury", "Software Engineer", S::Closed, 2),
        ("Umberfield", "Senior Engineer", S::NotEligible, 6),
        ("Vellum", "Web Developer", S::NotApplying, 9),
        ("Wexmoor", "Backend Engineer", S::NoWay, 11),
        ("Yarrow", "Staff Engineer", S::NotEligible, 12),
        ("Zephyr Row", "Product Engineer", S::NotApplying, 14),
        ("Amberlin", "Frontend Engineer", S::Closed, 17),
        ("Brackenfold", "Software Engineer", S::NotApplying, 18),
    ] {
        more.push(sample(
            company,
            title,
            Stopped,
            Some(stop),
            days * DAY + HOUR,
        ));
    }
    more
}

/// The questions two jobs share.
const SHARED: &str = "Are you willing to work from the office three days a week?";

/// The job that took two goes: the first had a question, the second sent it.
const TWICE: &str = "Bluefern";

/// Writes one attempt's events, each at its moment.
struct Writer<'a> {
    db: &'a Connection,
    job: &'a Job,
    /// The number of the last page, over every attempt.
    page: u32,
}

impl Writer<'_> {
    fn add(&self, at: i64, event: &Event) -> rusqlite::Result<()> {
        store::add(self.db, self.job.id, at, event).map(drop)
    }

    fn did(
        &self,
        at: i64,
        kind: ApplyDoingKind,
        text: &str,
        given: &[(&str, &str)],
    ) -> rusqlite::Result<()> {
        self.add(
            at,
            &Event::Doing {
                kind,
                text: text.into(),
                given: gave(given),
            },
        )
    }

    fn says(&self, at: i64, words: &str) -> rusqlite::Result<()> {
        self.did(at, ApplyDoingKind::Words, words, &[])
    }

    fn page(&mut self, at: i64, title: &str, text: &str) -> rusqlite::Result<()> {
        self.page += 1;
        let kind = u32::try_from(title.len()).unwrap_or_default();
        store::save_picture(
            self.db,
            self.job.id,
            self.page,
            &drawing::page(kind, 0, false),
        )?;
        self.add(
            at,
            &Event::Page(Page {
                number: self.page,
                title: title.into(),
                address: self.job.link.clone(),
                text: text.into(),
                picture: true,
                fields: 0,
                buttons: Vec::new(),
                sign_in: false,
            }),
        )
    }

    /// A new attempt, up to the posting read.
    fn reading(&mut self, from: i64) -> rusqlite::Result<()> {
        self.add(from, &Event::Attempt)?;
        let board = format!("Opening the posting on {}", posting::site(&self.job.link));
        self.did(from + 1, ApplyDoingKind::Read, &board, &[])?;
        self.page(from + 4, "Reading the posting", "The posting.")?;
        self.did(from + 9, ApplyDoingKind::Read, "Read the posting", &[])
    }

    fn answer(
        &self,
        at: i64,
        question: &str,
        value: &str,
        basis: ApplyBasis,
    ) -> rusqlite::Result<()> {
        let reason = match basis {
            ApplyBasis::Stated | ApplyBasis::You => None,
            ApplyBasis::WorkedOut => Some("From \"Experience\" in your profile"),
            ApplyBasis::Supported => Some("Your resume says so"),
            ApplyBasis::Default => Some("A sensible default"),
        };
        self.add(
            at,
            &Event::Answer(Answer {
                page: self.page,
                question: question.into(),
                value: value.into(),
                basis,
                reason: reason.map(Into::into),
                consent: false,
            }),
        )
    }

    /// The form's first page, filled.
    fn filling(&mut self, from: i64) -> rusqlite::Result<()> {
        self.did(from + 11, ApplyDoingKind::Clicked, "Pressed Apply now", &[])?;
        self.page(from + 14, "Filling your details", "Your details")?;
        self.says(from + 17, "The form starts with your details.")?;
        self.did(
            from + 22,
            ApplyDoingKind::Filled,
            "Filled Full name, Notice period and 2 more",
            &[("Full name", "Sam Rivers"), ("Notice period", "30 days")],
        )?;
        self.answer(from + 22, "Full name", "Sam Rivers", ApplyBasis::Stated)?;
        self.answer(from + 23, "Notice period", "30 days", ApplyBasis::Stated)?;
        self.answer(from + 24, "Years of experience", "1", ApplyBasis::WorkedOut)?;
        self.answer(
            from + 25,
            "Which frontend framework do you know best?",
            "React",
            ApplyBasis::Supported,
        )?;
        self.answer(
            from + 26,
            "Where did you hear about us?",
            "Company careers page",
            ApplyBasis::Default,
        )?;
        self.add(
            from + 27,
            &Event::Answer(Answer {
                page: self.page,
                question: "I agree to the privacy notice".into(),
                value: "Ticked".into(),
                basis: ApplyBasis::Default,
                reason: Some("The form requires it".into()),
                consent: true,
            }),
        )?;
        self.did(
            from + 30,
            ApplyDoingKind::Uploaded,
            "Uploaded your resume",
            &[],
        )?;
        self.says(
            from + 31,
            "Uploaded the resume, the rest of the form is filled.",
        )?;
        let after = drawing::page(1, 4, false);
        store::save_picture_after(self.db, self.job.id, self.page, &after)
    }

    fn asked(&self, at: i64, question: &str, options: &[&str]) -> rusqlite::Result<()> {
        self.add(
            at,
            &Event::Asked(Asked {
                page: self.page,
                question: question.into(),
                options: options.iter().map(|o| (*o).into()).collect(),
                many: false,
                suggested: None,
            }),
        )
    }

    fn sending(&mut self, from: i64) -> rusqlite::Result<()> {
        self.add(from, &Event::Click("Submit application".into()))?;
        self.page(from + 6, "Sent", SENT)
    }

    /// An attempt that ended before this one did.
    fn ended(
        &self,
        at: i64,
        state: ApplyState,
        stop: Option<ApplyStop>,
        line: &str,
        seconds: u32,
    ) -> rusqlite::Result<()> {
        self.add(
            at,
            &Event::Ended(Ended {
                state,
                stop,
                line: line.into(),
                by_user: false,
                seconds,
            }),
        )
    }
}

/// How long the invented attempt at a job took.
fn took(job: &Job) -> i64 {
    90 + job.id * 17 % 110
}

/// What happened to a job that was tried: its attempts, the last ending at `at`.
fn history(db: &Connection, job: &Job, at: i64) -> rusqlite::Result<()> {
    use ApplyStop as S;
    let mut w = Writer { db, job, page: 0 };
    let seconds = took(job);
    let from = at - seconds;
    let again = from - 20 * 60;
    // The goes before the last one.
    match job.stop {
        Some(S::Stuck) => {
            w.reading(again)?;
            w.filling(again)?;
            let line = "Stuck at Filling your details: the Next button does nothing";
            w.ended(again + 140, ApplyState::Queued, None, line, 140)?;
        }
        Some(S::Trouble) => {
            w.reading(again)?;
            let line = "The posting's page stayed blank";
            w.ended(again + 70, ApplyState::Queued, None, line, 70)?;
        }
        None if job.company == TWICE && job.state == ApplyState::Applied => {
            w.reading(again)?;
            w.filling(again)?;
            w.asked(again + 40, SHARED, &["Yes", "No"])?;
            let line = format!("“{SHARED}”");
            w.ended(
                again + 60,
                ApplyState::Stopped,
                Some(S::Questions),
                &line,
                60,
            )?;
            w.answer(again + 600, SHARED, "Yes", ApplyBasis::You)?;
            let message = Event::Message {
                you: true,
                text: "Send it with the Product engineering resume.".into(),
                asks: None,
                acts: 0,
            };
            w.add(again + 610, &message)?;
        }
        _ => {}
    }
    w.reading(from)?;
    let dollars = 0.08 + f64::from(u8::try_from(job.id % 9).unwrap_or_default()) * 0.03;
    let over = job.state == ApplyState::Stopped && !job.waits() || job.stop == Some(S::Trouble);
    // What reading it took, and the rest on the form where there was one to fill.
    let read = if over { dollars } else { 0.03 };
    let cost = |on, usd| Event::Cost { on, usd };
    w.add(from + 10, &cost(ApplyCostOn::Reading, read))?;
    if !over {
        w.add(from + 16, &cost(ApplyCostOn::Filling, dollars - read))?;
    }
    if job.made.is_some() {
        let steps = [
            "Making the resume",
            "Writing the resume",
            "21 lines written",
            "Rewriting it",
        ];
        for (after, step) in (11..).zip(steps) {
            w.did(from + after, ApplyDoingKind::Read, step, &[])?;
        }
        w.add(from + 15, &cost(ApplyCostOn::Resume, 0.14))?;
    }
    if !over {
        w.filling(from)?;
    }
    match job.stop {
        Some(S::Questions) => {
            w.asked(from + 34, SHARED, &["Yes", "No"])?;
            if job.company == "Kettle and Kin" {
                w.asked(from + 35, "Why are you a fit for this role?", &[])?;
                let before = "Have you worked at Kettle and Kin before?";
                w.asked(from + 36, before, &["Yes", "No"])?;
            }
        }
        Some(S::Stuck) => {
            w.did(
                from + 40,
                ApplyDoingKind::Trouble,
                "The Next button does nothing",
                &[],
            )?;
            let tried = "Tried the keyboard instead, with the same result";
            w.did(from + 55, ApplyDoingKind::Trouble, tried, &[])?;
        }
        Some(S::Unclear) => {
            w.add(from + 40, &Event::Click("Submit application".into()))?;
            let blank = "The page went blank after the last click";
            w.did(from + 52, ApplyDoingKind::Trouble, blank, &[])?;
        }
        _ => {}
    }
    if job.state == ApplyState::Applied {
        w.sending(from + 40)?;
    }
    // The job as it stands says how the last one ended.
    live::end(db, job, None, at, job.again)
}

fn sign_ins(run: &Run) -> Result<(), AppError> {
    run.vault(|vault| {
        vault.sheet.sign_up = Some(Signup {
            email: "sam@example.com".into(),
            password: "Invented@sample-1".into(),
        });
        for (site, company, google) in [
            ("jobs.fieldnote.example", "Fieldnote", false),
            ("careers.northwind.example", "Northwind", false),
            ("jobs.tessera.example", "Tessera", true),
        ] {
            vault.add(Saved {
                id: String::new(),
                site: site.into(),
                company: Some(company.into()),
                username: "sam@example.com".into(),
                password: (!google).then(|| "Invented@sample-1".into()),
                google,
            });
        }
        Ok(())
    })
}

/// What a stop says beyond its kind.
fn sample_why(stop: Option<ApplyStop>) -> &'static str {
    use ApplyStop as S;
    match stop {
        Some(S::Captcha) => "A check at “Filling your details”: pick every picture with a bus",
        Some(S::Stuck) => "Stuck at Filling your details: the Next button does nothing",
        Some(S::Trouble) => "The posting's page stayed blank",
        Some(S::Closed) => "“This position is closed”",
        Some(S::NoWay) => NO_WAY,
        Some(S::AlreadyApplied) => "“You have already applied to this job”",
        _ => "",
    }
}

/// The drawing of an invented resume's page.
const SHEET: &str = concat!(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 210 297" width="210" height="297" "#,
    r#"font-family="sans-serif" font-size="6"><rect width="210" height="297" fill="white"/>"#,
    r#"<text x="18" y="24" font-size="14" font-weight="700">Sam Rivers</text>"#,
    r#"<text x="18" y="34">sam@example.com · Pune</text>"#,
    r#"<text x="18" y="54" font-size="8" font-weight="700">Experience</text>"#,
    r#"<text x="18" y="66">Software Engineer, Lanternfish</text>"#,
    r#"<text x="18" y="78">• Built web interfaces with TypeScript and React.</text>"#,
    r#"<text x="18" y="88">• Cut the time the first page takes to load by half.</text>"#,
    r#"<text x="18" y="108" font-size="8" font-weight="700">Projects</text>"#,
    r#"<text x="18" y="120">• Tidepool: a shared reading list for a study group.</text>"#,
    r#"<text x="18" y="140" font-size="8" font-weight="700">Skills</text>"#,
    r#"<text x="18" y="152">TypeScript, React, Go, PostgreSQL</text></svg>"#,
);

/// Gives the job a tailored resume, as if Resume had handed it over.
fn tailored(db: &Connection, folder: &Path, job: &mut Job) -> rusqlite::Result<()> {
    let text = "Sam Rivers. Built web interfaces at Lanternfish with TypeScript and React.";
    let made = Made {
        file: format!("{}.pdf", job.ask_key()),
        name: format!("{} at {}", job.title, job.company),
        text: text.into(),
        ..Made::default()
    };
    write_private(
        &folder.join(&made.file),
        format!("%PDF-1.4\n{text}").as_bytes(),
    )
    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    write_private(
        &folder.join(&made.file).with_extension("svg"),
        SHEET.as_bytes(),
    )
    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    job.tailor = true;
    job.sent_with = Some(made.name.clone());
    job.sent_resume = Some("made".into());
    job.made = Some(made);
    store::save(db, job)
}

/// A sample as it is kept, before what happened to it.
fn sample_job(sample: &Sample, now: i64, stopped: i64) -> Job {
    let at = now - sample.ago;
    let applied = sample.state == ApplyState::Applied;
    let stop = sample.stop;
    // One without a company is a link whose posting was not read yet.
    let unread = sample.company.is_empty();
    let again = sample.company == "Kitewell";
    let slug = |t: &str| t.to_lowercase().replace(' ', "-");
    let link = if unread {
        format!("https://www.{}", sample.title)
    } else {
        let (company, title) = (slug(sample.company), slug(sample.title));
        format!("https://jobs.{company}.example/roles/{title}")
    };
    let tried = applied || again || stop.is_some_and(|s| s != ApplyStop::Pick);
    Job {
        mark: crate::store::mark(),
        id: 0,
        address: posting::address(&link),
        link,
        number: None,
        title: if unread { "" } else { sample.title }.into(),
        company: sample.company.into(),
        place: if unread { "" } else { "Pune, India" }.into(),
        state: sample.state,
        stop,
        added: at - HOUR,
        at,
        applied: applied.then_some(at),
        review: stop == Some(ApplyStop::Review) || sample.title.ends_with("7310"),
        approved: false,
        anyway: false,
        picked: false,
        removed: false,
        resume: None,
        sent_with: None,
        sent_resume: None,
        tailor: false,
        made: None,
        unmade: None,
        undescribed: false,
        rule: (stop == Some(ApplyStop::NotEligible))
            .then(|| "You have at least 8 years of experience.".into()),
        confirmation: applied.then(|| {
            if sample.company == "Fieldnote" {
                "Your application has been received. Reference FN-48213".into()
            } else {
                "Your application has been received.".into()
            }
        }),
        read: !unread,
        fresh: stop == Some(ApplyStop::Stuck),
        attempt: match stop {
            Some(ApplyStop::Stuck | ApplyStop::Trouble) => 2,
            None if sample.company == TWICE && applied => 2,
            _ => u32::from(tried),
        },
        faults: 0,
        page_open: false,
        stopped,
        by_user: false,
        why: sample_why(stop).into(),
        told: Vec::new(),
        before: Vec::new(),
        order: 0,
        again,
        company_set: false,
        reached: Vec::new(),
        same_as: None,
        rule_ours: false,
        limit: None,
        twice: false,
        pay: None,
        experience: None,
        fit: None,
        sum: Sum::default(),
        replies: heard::Standing::default(),
        settled_by: None,
    }
}

/// An invented mail about an invented job.
pub(crate) struct Reply {
    pub subject: &'static str,
    pub sentence: &'static str,
    pub kind: ApplyHeard,
    pub asks: Option<&'static str>,
    pub by: Option<String>,
    /// For a suggestion: the other jobs it could be, and why it is this one.
    pub others: Vec<i64>,
    pub why: &'static str,
}

/// What some of the invented applications heard back.
fn replies(run: &Run, db: &Connection, now: i64) -> rusqlite::Result<()> {
    let by = |days: i64| run.local(now + days * DAY).get(..10).map(String::from);
    let jobs = store::jobs(db)?;
    let others = |company: &str, id: i64| -> Vec<i64> {
        jobs.iter()
            .filter(|j| j.id != id && j.company == company && j.state == ApplyState::Applied)
            .map(|j| j.id)
            .collect()
    };
    for job in jobs.iter().filter(|j| j.state == ApplyState::Applied) {
        let reply = |subject, sentence, kind| Reply {
            subject,
            sentence,
            kind,
            asks: None,
            by: None,
            others: Vec::new(),
            why: "",
        };
        let mail = match (job.company.as_str(), job.title.as_str()) {
            ("Marlow Bay", _) => reply(
                "We have your application",
                "Your application is with our team.",
                ApplyHeard::Received,
            ),
            ("Ostrander", _) => Reply {
                asks: Some("Take the coding test"),
                by: by(3),
                ..reply(
                    "A next step for your application",
                    "Please complete the coding test this week.",
                    ApplyHeard::Asks,
                )
            },
            ("Sundial", _) => reply(
                "Your interview",
                "We would like to talk with you on Tuesday at 15:00.",
                ApplyHeard::Interview,
            ),
            ("Pellucid", _) => reply(
                "Your application",
                "We will not be moving forward with your application.",
                ApplyHeard::Rejected,
            ),
            ("Holloway Labs", _) => Reply {
                asks: Some("Answer their offer"),
                by: by(5),
                ..reply(
                    "Our offer",
                    "We are glad to offer you the role.",
                    ApplyHeard::Offer,
                )
            },
            ("Maplewood", "Data Engineer") => Reply {
                others: others("Maplewood", job.id),
                why: "The mail names no job. Of your applications at Maplewood, only this one has \
                      had no answer.",
                ..reply(
                    "About your application",
                    "We have decided not to take your application further.",
                    ApplyHeard::Rejected,
                )
            },
            _ => continue,
        };
        let sent = job.applied.unwrap_or(job.at);
        heard::invent(db, job, &mail, sent + 10 * 60)?;
    }
    Ok(())
}

/// Keeps what an invented posting says. A few were found on a job board, and the company's own
/// page says more.
fn posting_of(db: &Connection, job: &mut Job, sample: &Sample) -> rusqlite::Result<()> {
    let rule = job.rule.clone().unwrap_or_default();
    let site = posting::site(&job.link);
    let seed = usize::try_from(job.id).unwrap_or_default();
    let own = matches!(
        sample.company,
        "Northwind" | "Kettle and Kin" | "Fieldnote" | "Juniper Post" | "Bluefern"
    );
    let reading = if own {
        invented_reading::theirs(sample.company, sample.title, &site, seed)
    } else {
        invented_reading::of(sample.company, sample.title, &site, seed, &rule)
    };
    reading.mark(job);
    store::set_description(db, job.id, &reading.original)?;
    let kept = reading::Kept {
        reading: Some(reading),
        company_asked: true,
        tries: 0,
        cleaned: false,
    };
    reading::keep(db, job.id, &kept)?;
    store::save(db, job)
}

/// The talk two of the invented jobs hold: one answered, one that waits for a yes.
fn talk(db: &Connection, job: &Job, at: i64) -> rusqlite::Result<()> {
    let talk = match job.company.as_str() {
        "Quillon" => [
            "What went wrong?",
            "The Next button on the second page does nothing, so nothing was sent. If you have \
             the apply link, tell me.",
        ],
        "Brightwater" => [
            "Can you redo this one?",
            "It may have gone through already. Should I apply a second time?",
        ],
        _ => return Ok(()),
    };
    let asks = (job.company == "Brightwater").then_some(ApplyAsks::ApplyAgain);
    for (n, (text, asks)) in talk.iter().zip([None, asks]).enumerate() {
        let message = Event::Message {
            you: n == 0,
            text: (*text).into(),
            asks,
            acts: store::acts(db, job.id)?,
        };
        let later = i64::try_from(n).unwrap_or_default() * 20;
        store::add(db, job.id, at + 60 + later, &message)?;
    }
    Ok(())
}

/// Fills an empty database with the sample day.
pub(crate) fn fill(run: &Run) -> Result<(), AppError> {
    let now = run.now();
    let empty = run.db(|db| Ok(store::meta(db, "profile")?.is_none()))?;
    if !empty {
        return Ok(());
    }
    let profile = profile();
    let resumes = run.ctx.data_dir().join("resumes");
    let failed = |e| AppError::io("The invented jobs could not be made.", e);
    fs::create_dir_all(&resumes).map_err(failed)?;
    for resume in &profile.resumes {
        let file = format!("%PDF-1.4\n{}", resume.text);
        write_private(&run.resume_file(&resume.id), file.as_bytes()).map_err(failed)?;
    }
    let made = crate::resumes::folder(&run.ctx);
    fs::create_dir_all(&made).map_err(failed)?;
    sign_ins(run)?;
    run.with(|db, _| {
        store::save_profile(db, &profile)?;
        let mut stops = 0;
        for sample in samples() {
            stops += i64::from(sample.stop.is_some());
            let mut job = sample_job(&sample, now, stops);
            let (stop, unread, at) = (sample.stop, sample.company.is_empty(), job.at);
            if stop == Some(ApplyStop::Code) {
                let time = run.local(at - 30);
                let time = time.get(11..16).unwrap_or_default();
                job.why = format!("Code sent to s…@example.com at {time}");
            }
            store::insert(db, &mut job)?;
            // One that waits for its turn has not been read.
            if !unread && job.state != ApplyState::Queued {
                posting_of(db, &mut job, &sample)?;
            }
            // The one up for review goes with a resume Resume made for it.
            if stop == Some(ApplyStop::Review) {
                tailored(db, &made, &mut job)?;
            }
            if job.attempt > 0 {
                history(db, &job, at)?;
                talk(db, &job, at)?;
            }
        }
        // The latest five stopped pages are still open.
        let mut waiting = store::jobs(db)?;
        waiting.retain(Job::waits);
        waiting.sort_by_key(|j| std::cmp::Reverse(j.stopped));
        let mut open = 0;
        for mut job in waiting {
            if open < 5 && !store::record(db, job.id, &job.company)?.pages.is_empty() {
                job.page_open = true;
                open += 1;
                store::save(db, &job)?;
            }
        }
        store::set_meta(db, "stops", Some(&stops.to_string()))
    })?;
    // Once each job says when it was sent.
    run.with(|db, _| replies(run, db, now))
}
