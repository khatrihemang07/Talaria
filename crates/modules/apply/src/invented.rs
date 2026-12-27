//! The Sandbox: invented jobs in every state, and a browser with nothing behind it that drives the
//! same desk as the real one. Every name here is made up.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::Connection;
use talaria_core::AppError;

use crate::codes::{self, Mails, Outcome, Patience};
use crate::logins::{Saved, Signup, write_private};
use crate::posting;
use crate::profile::{Fact, Profile, Resume};
use crate::reach::{Brief, Claim, Desk, Gate, Halt, Posting, Proposed, Reach, Seen};
use crate::resumes::Made;
use crate::run::Run;
use crate::store::{self, Answer, Asked, Event, Job, Page};
use crate::types::{ApplyBasis, ApplyConflict, ApplyLimits, ApplyMissing, ApplyState, ApplyStop};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// A one-pixel WebP, standing for a picture of a page.
const PICTURE: &str = "UklGRiQAAABXRUJQVlA4IBgAAAAwAQCdASoBAAEAAwA0JaQAA3AA/vuUAAA=";

fn picture() -> Vec<u8> {
    STANDARD.decode(PICTURE).unwrap_or_default()
}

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

    fn page(brief: &Brief, desk: &dyn Desk, title: &str, text: &str) -> Result<u32, AppError> {
        desk.step(title, false);
        desk.seen(Seen {
            address: brief.link.clone(),
            title: title.into(),
            text: text.into(),
            picture: picture(),
            ..Seen::default()
        })
    }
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

    fn read(&self, brief: &Brief, halt: &Halt) -> Result<Posting, AppError> {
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
        Ok(Posting {
            title,
            company,
            place: "Pune, India".into(),
            years,
            closed: link.contains("closed"),
            description,
            ..Posting::default()
        })
    }

    fn attempt(&self, brief: &Brief, desk: Arc<dyn Desk>, halt: &Halt) -> Result<(), AppError> {
        let link = brief.link.to_lowercase();
        // The slow one takes about a minute.
        let times = if link.contains("slow") { 10 } else { 1 };
        let desk = desk.as_ref();
        Self::page(brief, desk, "Reading the posting", &brief.description)?;
        if !self.wait(halt, times) {
            return Ok(());
        }
        desk.click(1, "Apply now", false)?;
        let form = Self::page(brief, desk, "Filling your details", "Your details")?;
        desk.answer(
            form,
            vec![
                ask("Full name", Some("Sam Rivers"), ApplyBasis::Stated, None),
                ask("Email", Some("sam@example.com"), ApplyBasis::Stated, None),
            ],
        )?;
        if !self.wait(halt, times) {
            return Ok(());
        }
        if link.contains("captcha") {
            desk.looked();
            desk.end(Claim::Stopped(ApplyStop::Captcha, String::new()))?;
            return Ok(());
        }
        let asked = (self.now)();
        desk.click(form, "Next", false)?;
        if link.contains("code") {
            let page = Self::page(
                brief,
                desk,
                "Waiting for a code",
                "Enter the code we sent you",
            )?;
            let patience = Patience {
                total: self.step * 2,
                every: self.step / 2,
                ..Patience::default()
            };
            let found = self.site_mail(&brief.link, asked, patience, halt);
            if halt.halted() {
                return Ok(());
            }
            match found {
                Outcome::Given(_) => {
                    desk.step("Got a code from Mail.", false);
                    desk.click(page, "Verify", false)?;
                }
                other => {
                    if let Outcome::Missing(line) = other {
                        desk.no_code(Some(&line));
                    }
                    desk.end(Claim::Stopped(ApplyStop::Code, String::new()))?;
                    return Ok(());
                }
            }
        }
        let more = Self::page(brief, desk, "Answering questions", "A few questions")?;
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
        desk.answer(more, proposed)?;
        if !self.wait(halt, times) {
            return Ok(());
        }
        match desk.click(more, "Submit application", true)? {
            Gate::Go => {
                if !self.wait(halt, times) {
                    return Ok(());
                }
                let words = "Thank you for applying. Your application has been received.";
                Self::page(brief, desk, "Sent", words)?;
                desk.end(Claim::Applied(words.into()))?;
            }
            Gate::Refused(_) => {
                let kind = if brief.review && !brief.approved {
                    ApplyStop::Review
                } else {
                    ApplyStop::Questions
                };
                desk.end(Claim::Stopped(kind, String::new()))?;
            }
        }
        Ok(())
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
}

/// The questions two jobs share.
const SHARED: &str = "Are you willing to work from the office three days a week?";

fn history(db: &Connection, job: &Job, at: i64) -> rusqlite::Result<()> {
    let add = |event: Event| store::add(db, job.id, at, &event).map(drop);
    add(Event::Attempt)?;
    let step = |text: &str, trouble: bool| {
        add(Event::Step {
            text: text.into(),
            trouble,
        })
    };
    for (number, title, text) in [
        (1, "Reading the posting", "The posting."),
        (2, "Filling your details", "Your details"),
    ] {
        store::save_picture(db, job.id, number, &picture())?;
        step(title, false)?;
        add(Event::Page(Page {
            number,
            title: title.into(),
            address: job.link.clone(),
            text: text.into(),
            picture: true,
            fields: 0,
            buttons: Vec::new(),
            sign_in: false,
        }))?;
    }
    for (question, value, basis, reason) in [
        ("Full name", "Sam Rivers", ApplyBasis::Stated, None),
        (
            "Years of experience",
            "1",
            ApplyBasis::WorkedOut,
            Some("From \"Experience\" in your profile"),
        ),
        (
            "Which frontend framework do you know best?",
            "React",
            ApplyBasis::Supported,
            Some("Your resume says so"),
        ),
        (
            "Where did you hear about us?",
            "Company careers page",
            ApplyBasis::Default,
            Some("A sensible default"),
        ),
    ] {
        add(Event::Answer(Answer {
            page: 2,
            question: question.into(),
            value: value.into(),
            basis,
            reason: reason.map(Into::into),
            consent: false,
        }))?;
    }
    add(Event::Answer(Answer {
        page: 2,
        question: "I agree to the privacy notice".into(),
        value: "Ticked".into(),
        basis: ApplyBasis::Default,
        reason: Some("The form requires it".into()),
        consent: true,
    }))?;
    let asked = |question: &str, options: &[&str]| {
        add(Event::Asked(Asked {
            page: 2,
            question: question.into(),
            options: options.iter().map(|o| (*o).into()).collect(),
            many: false,
            suggested: None,
        }))
    };
    match job.stop {
        Some(ApplyStop::Questions) => {
            asked(SHARED, &["Yes", "No"])?;
            if job.company == "Kettle and Kin" {
                asked("Why are you a fit for this role?", &[])?;
                asked("Have you worked at Kettle and Kin before?", &["Yes", "No"])?;
            }
        }
        Some(ApplyStop::Stuck) => {
            step("The Next button does nothing", true)?;
            step("Tried the keyboard instead, with the same result", true)?;
        }
        Some(ApplyStop::Unclear) => {
            add(Event::Click("Submit application".into()))?;
            step("The page went blank after the last click", true)?;
        }
        _ => {}
    }
    if job.state == ApplyState::Applied {
        add(Event::Click("Submit application".into()))?;
    }
    Ok(())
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
    job.tailor = true;
    job.sent_with = Some(made.name.clone());
    job.sent_resume = Some("made".into());
    job.made = Some(made);
    store::save(db, job)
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
            let at = now - sample.ago;
            let slug = |t: &str| t.to_lowercase().replace(' ', "-");
            let link = format!(
                "https://jobs.{}.example/roles/{}",
                slug(sample.company),
                slug(sample.title)
            );
            let applied = sample.state == ApplyState::Applied;
            let queued = sample.state == ApplyState::Queued;
            let stop = sample.stop;
            stops += i64::from(stop.is_some());
            let mut job = Job {
                mark: crate::store::mark(),
                id: 0,
                address: posting::address(&link),
                link,
                number: None,
                title: sample.title.into(),
                company: sample.company.into(),
                place: "Pune, India".into(),
                state: sample.state,
                stop,
                added: at - HOUR,
                at,
                applied: applied.then_some(at),
                review: stop == Some(ApplyStop::Review),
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
                rule: (stop == Some(ApplyStop::NotEligible))
                    .then(|| "You have at least 8 years of experience.".into()),
                confirmation: applied.then(|| "Your application has been received.".into()),
                read: true,
                fresh: stop == Some(ApplyStop::Stuck),
                attempt: u32::from(!queued),
                faults: 0,
                page_open: false,
                stopped: stops,
                why: String::new(),
                told: Vec::new(),
                before: Vec::new(),
            };
            store::insert(db, &mut job)?;
            let rule = job.rule.clone().unwrap_or_default();
            let description = format!(
                "{} is hiring a {} in Pune. {rule}",
                sample.company, sample.title
            );
            store::set_description(db, job.id, &description)?;
            // The one up for review goes with a resume Resume made for it.
            if stop == Some(ApplyStop::Review) {
                tailored(db, &made, &mut job)?;
            }
            let filled = applied
                || job.waits() && !matches!(stop, Some(ApplyStop::Pick | ApplyStop::Trouble));
            if filled {
                history(db, &job, at)?;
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
    })
}
