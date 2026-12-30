//! The real [`Reach`]: job pages in the user's own browser through ego-browser, and one AI session
//! with full access for each attempt.

mod commands;
mod ego;
mod read;
#[cfg(test)]
mod rounds;
mod serve;
mod snapshot;
#[cfg(test)]
mod tests;
mod voice;
#[cfg(test)]
mod whole;
mod words;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use talaria_core::{
    AiAccess, AiAnswer, AiBounds, AiListener, AiRequest, AiTrigger, AppError, ErrorCode,
    ModuleContext,
};

use self::commands::{Work, space_name};
use self::ego::{Ego, Onward};
use self::read::{Source, plain};
use self::serve::{Folder, Server};
use crate::messages::{self, Heard, Meant};
use crate::reach::{Arrival, Brief, Claim, Desk, Doing, Gate, Halt, Posting, Reach, Ruling};
use crate::session;
use crate::types::{ApplyBusyWith, ApplyDoingKind, ApplyMissing};

/// How long one application may take.
const SESSION: Duration = Duration::from_mins(30);
/// More of a posting than any has.
const POSTING: usize = 30_000;

/// The reach of a real browser. `program` is the one that answers to `talaria-apply`.
pub(crate) fn reach(program: PathBuf, ctx: ModuleContext) -> Arc<dyn Reach> {
    Arc::new(Browser {
        program,
        ctx,
        #[cfg(not(test))]
        window: None,
        // The tests keep their windows on the built-in display.
        #[cfg(test)]
        window: tests::window(),
    })
}

struct Browser {
    program: PathBuf,
    ctx: ModuleContext,
    /// Where the browser window goes. Only tests set it.
    window: Option<Value>,
}

fn ego() -> Result<Ego, AppError> {
    Ego::find().ok_or_else(|| {
        AppError::new(
            ErrorCode::Prerequisite,
            "ego-browser is not installed. Install ego lite, then try again.",
        )
    })
}

fn folder() -> Result<Folder, AppError> {
    Folder::new().map_err(|e| AppError::io("The folder for this job could not be made.", e))
}

fn stopped() -> AppError {
    AppError::new(ErrorCode::Ai, "The request was stopped.")
}

/// Asks AI and waits, stopping the request if the work is halted.
fn ask(ctx: &ModuleContext, request: AiRequest, halt: &Halt) -> Result<AiAnswer, AppError> {
    let (done, answered) = mpsc::channel();
    let stop = ctx.ai().ask(request, move |result| {
        let _ = done.send(result);
    })?;
    loop {
        match answered.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return result,
            Err(RecvTimeoutError::Disconnected) => return Err(stopped()),
            Err(RecvTimeoutError::Timeout) if halt.halted() => stop.stop(),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn not_understood() -> AppError {
    AppError::new(ErrorCode::Ai, "AI's answer could not be understood")
}

/// Asks AI without tools about a message of the user's.
fn ask_of_message(
    ctx: &ModuleContext,
    heard: &Heard,
    (instructions, schema): (&str, Value),
    halt: &Halt,
) -> Result<Value, AppError> {
    let prompt = heard.prompt.clone();
    let mut request = AiRequest::new(AiAccess::Answer, "message", instructions, prompt);
    request.job = Some(heard.job.clone());
    request.attempt = heard.attempt;
    request.trigger = AiTrigger::User;
    request.schema = Some(schema);
    request.time_limit = Duration::from_mins(2);
    ask(ctx, request, halt)?.value.ok_or_else(not_understood)
}

/// Asks AI without tools what a page says. `about` names the job it should be and the version
/// read before, both for a company's own page only.
fn ask_about(
    ctx: &ModuleContext,
    brief: &Brief,
    source: &Source,
    (job, first): (&str, &str),
    halt: &Halt,
) -> Result<Posting, AppError> {
    let prompt = read::prompt(source, &brief.profile, &brief.resume_text, job, first);
    let mut request = AiRequest::new(AiAccess::Answer, "read", read::INSTRUCTIONS, prompt);
    request.job = Some(brief.job.clone());
    request.attempt = brief.attempt;
    request.trigger = AiTrigger::Module;
    request.schema = Some(read::schema());
    request.time_limit = Duration::from_mins(3);
    let answer = ask(ctx, request, halt)?;
    let usd = answer.usage.as_ref().and_then(|u| u.usd);
    let read = answer
        .value
        .and_then(|value| serde_json::from_value(value).ok())
        // It is this posting that it could not make out.
        .ok_or_else(|| {
            AppError::validation("AI's reading of the posting could not be understood.")
        })?;
    let mut posting = read::posting(read, source);
    if let Some(reading) = &mut posting.reading {
        reading.cap(&brief.stretched);
    }
    posting.usd = usd;
    Ok(posting)
}

/// Reads the employer's page on a thread of its own, so that filling does not wait for it. It
/// stops with the attempt when the user stops or removes the job.
fn beside(
    ctx: &ModuleContext,
    brief: &Brief,
    desk: &Arc<dyn Desk>,
    halt: &Halt,
) -> Arc<dyn Fn(Source) + Send + Sync> {
    let (ctx, brief, desk, halt) = (ctx.clone(), brief.clone(), desk.clone(), halt.clone());
    Arc::new(move |source| {
        let (ctx, brief, desk, halt) = (ctx.clone(), brief.clone(), desk.clone(), halt.clone());
        thread::spawn(move || {
            let job = format!("{} at {}", brief.title, brief.company);
            let first = &brief.description;
            // Without it the first version stands: nothing to tell anyone.
            match ask_about(&ctx, &brief, &source, (&job, first), &halt) {
                // Stopped by the user: nothing was learnt, and it may be asked for again.
                _ if halt.halted() => desk.no_version(),
                Ok(posting) => desk.version(posting),
                Err(_) => desk.version_failed(),
            }
        });
    })
}

/// The resume under a name a recruiter can file: "Sam Example Resume.pdf".
fn resume_name(brief: &Brief, file: &Path) -> String {
    let name: String = brief
        .profile
        .lines()
        .filter_map(|line| line.trim_start_matches(['-', ' ']).split_once(':'))
        .find(|(key, _)| matches!(plain(key).as_str(), "name" | "full name"))
        .map(|(_, value)| {
            value
                .chars()
                .filter(|c| c.is_alphanumeric() || " -.'".contains(*c))
                .take(60)
                .collect::<String>()
                .trim()
                .trim_start_matches('.')
                .to_owned()
        })
        .unwrap_or_default();
    let extension = file.extension().and_then(|e| e.to_str()).unwrap_or("pdf");
    if name.is_empty() {
        format!("Resume.{extension}")
    } else {
        format!("{name} Resume.{extension}")
    }
}

/// Opens the posting at `link` and gives its page as it stands, with what shows of it. A notice
/// of an outward link in front of it is gone past, as `onward` reads it.
fn read_page(
    link: &str,
    space: &str,
    window: Option<&Value>,
    onward: Onward,
    halt: &Halt,
) -> Result<(Source, Vec<u8>), AppError> {
    let ego = ego()?;
    let folder = folder()?;
    let glance = folder.path().join("glance.webp");
    let config = json!({
        "cmd": "read",
        "space": space,
        "page": "p1",
        "link": link,
        "create": true,
        "settle": 12_000,
        "window": window,
        "glance": glance,
    });
    let out = ego.round_onward(&config, folder.path(), halt, onward)?;
    let framed = snapshot::frame_words(&out.snapshot);
    let with_frames = |mut text: String| {
        if !framed.is_empty() {
            text.push('\n');
            text.push_str(&framed);
        }
        if let Some((end, _)) = text.char_indices().nth(POSTING) {
            text.truncate(end);
        }
        text
    };
    let page = with_frames(out.main);
    // A blank or half-drawn page has next to nothing.
    if page.split_whitespace().count() < 6 {
        // Without a network every page is blank.
        let offline = out.notes.iter().any(|note| {
            [
                "ERR_INTERNET_DISCONNECTED",
                "ERR_NETWORK_CHANGED",
                "ERR_PROXY",
            ]
            .iter()
            .any(|e| note.contains(e))
        });
        return Err(if offline {
            AppError::new(ErrorCode::Io, "The Mac is not on the network.")
        } else {
            AppError::not_found(
                "The posting's page stayed blank. Open the link to see whether it works.",
            )
        });
    }
    let source = Source {
        title: out.title,
        address: out.url,
        clean: with_frames(out.clean),
        page,
        data: out.data,
    };
    Ok((source, std::fs::read(glance).unwrap_or_default()))
}

/// What a session may use and may not touch: the module's own folder, with the sign-ins in it,
/// and what would ruin the Mac. These stop mistakes, not a determined attacker.
fn bounds(data: &Path) -> AiBounds {
    let data = data.display();
    let mut blocked = vec![
        format!("Read(/{data}/**)"),
        "Read(**/logins.json)".into(),
        format!("Bash(*{data}*)"),
    ];
    for part in [
        // Also as a shell would write the path, with its spaces escaped.
        "modules/apply",
        "logins.json",
        "sudo ",
        "rm -rf",
        "rm -fr",
        // The page is driven through `talaria-apply`, which keeps the rules.
        "ego-browser",
    ] {
        blocked.push(format!("Bash(*{part}*)"));
    }
    AiBounds {
        tools: vec!["Bash".into(), "Read".into()],
        blocked,
    }
}

impl Browser {
    /// Writes down how a session that made no accepted claim ended. Before a last click there is
    /// nothing to claim: the queue gives the job its one fresh attempt. After one, the job is
    /// applied if the last page written down says so, and unclear if not.
    fn close_claim(
        desk: &dyn Desk,
        sent: bool,
        confirmations: Vec<String>,
        failed: Option<&AppError>,
    ) -> Result<(), AppError> {
        if let Some(error) = failed {
            desk.step(&error.message, true);
        }
        if !sent {
            return Ok(());
        }
        // The desk takes only a sentence that is new since the last click.
        for words in confirmations {
            if desk.end(Claim::Applied(words))? == Ruling::Over {
                return Ok(());
            }
        }
        desk.end(Claim::Unclear(
            "The session ended after the last click, before saying whether it went through.".into(),
        ))
        .map(drop)
    }
}

impl Reach for Browser {
    fn open_file(&self, file: &Path) -> Result<(), AppError> {
        let failed = |e| AppError::io("The resume could not be opened.", e);
        let done = std::process::Command::new("/usr/bin/open")
            .arg(file)
            .status()
            .map_err(failed)?;
        if done.success() {
            Ok(())
        } else {
            Err(failed(std::io::Error::other(done.to_string())))
        }
    }

    fn missing(&self) -> Vec<ApplyMissing> {
        let mut missing = Vec::new();
        if Ego::find().is_none() {
            missing.push(ApplyMissing::Browser);
        }
        if self.ctx.ai().ready().is_err() {
            missing.push(ApplyMissing::Ai);
        }
        missing
    }

    fn read(&self, brief: &Brief, desk: &dyn Desk, halt: &Halt) -> Result<Posting, AppError> {
        let tell = |text: &str| {
            desk.doing(Doing {
                kind: ApplyDoingKind::Read,
                text: text.into(),
                given: Vec::new(),
                picture: None,
            });
        };
        tell(&format!(
            "Opening the posting on {}",
            crate::posting::site(&brief.link)
        ));
        desk.busy(ApplyBusyWith::Page);
        let (source, picture) = read_page(
            &brief.link,
            &space_name(&brief.space),
            self.window.as_ref(),
            crate::posting::onward,
            halt,
        )?;
        let got = desk.arrived(Arrival {
            address: source.address.clone(),
            title: source.title.clone(),
            picture,
            moved: false,
        })?;
        // A link that led straight to a job already sent: nothing is asked about it.
        if let Gate::Refused(why) = got {
            return Err(AppError::validation(why));
        }
        desk.busy(ApplyBusyWith::Reading);
        tell("Reading what it asks for");
        let posting = ask_about(&self.ctx, brief, &source, ("", ""), halt)?;
        tell("Read the posting");
        Ok(posting)
    }

    fn clean(&self, brief: &Brief, halt: &Halt) -> Result<Option<Posting>, AppError> {
        let source = Source {
            title: brief.title.clone(),
            address: brief.link.clone(),
            page: brief.description.clone(),
            ..Source::default()
        };
        ask_about(&self.ctx, brief, &source, ("", ""), halt).map(Some)
    }

    fn attempt(&self, brief: &Brief, desk: Arc<dyn Desk>, halt: &Halt) -> Result<(), AppError> {
        let ego = ego()?;
        let folder = folder()?;
        let (resume, name) = match &brief.resume {
            Some(file) => {
                let name = resume_name(brief, file);
                let copy = folder.path().join(&name);
                fs::copy(file, &copy)
                    .map_err(|e| AppError::io("The resume could not be read.", e))?;
                (Some(copy), Some(name))
            }
            None => (None, None),
        };
        let prompt = session::prompt(brief, name.as_deref());
        let mut work = Work::new(
            ego,
            desk.clone(),
            halt.clone(),
            brief.clone(),
            folder.path().to_owned(),
            resume,
        );
        work.window.clone_from(&self.window);
        work.mails = Arc::new(self.ctx.clone());
        work.reader = Some(beside(&self.ctx, brief, &desk, halt));
        let (voice, told) = (work.voice.clone(), desk.clone());
        let server = Server::start(work, &self.program)
            .map_err(|e| AppError::io("The session could not be prepared.", e))?;

        let mut request = AiRequest::new(AiAccess::Full, "apply", session::INSTRUCTIONS, prompt);
        request.job = Some(brief.job.clone());
        request.attempt = brief.attempt;
        request.trigger = AiTrigger::Module;
        request.folder = Some(folder.path().to_owned());
        request.time_limit = SESSION;
        request.bounds = Some(bounds(self.ctx.data_dir()));
        let counted = desk.clone();
        let listener = AiListener::new(move |words| {
            if let Some(sentence) = voice.sentence(words) {
                told.doing(Doing {
                    kind: ApplyDoingKind::Words,
                    text: sentence,
                    given: Vec::new(),
                    picture: None,
                });
            }
        });
        // A session that is stopped or fails gives no answer, only what was heard of it.
        request.listener = Some(listener.with_usage(move |usage| counted.spending(usage.usd)));
        let answered = ask(&self.ctx, request, halt);
        let work = server.finish();
        if let Ok(answer) = &answered
            && let Some(usd) = answer.usage.as_ref().and_then(|u| u.usd)
        {
            desk.spending(Some(usd));
        }

        // What becomes of a halted job is the queue's to say.
        if halt.halted() {
            return Err(stopped());
        }
        let (over, sent, used, confirmations, down) =
            work.map_or((false, false, true, Vec::new(), None), |w| {
                let confirmations = w.confirmations();
                (w.over, w.sent, w.used, confirmations, w.down)
            });
        // The browser was lost on the way: the queue waits for it.
        if let Some(down) = down
            && !sent
        {
            return Err(down);
        }
        if over {
            return Ok(());
        }
        match answered {
            // It never began: nothing to write down about the job.
            Err(error) if !used => Err(error),
            // AI was lost on the way. A session that ran out of time is the job's own trouble.
            Err(error) if !sent => Err(if error.message.contains("took too long") {
                AppError::not_found(error.message)
            } else {
                error
            }),
            answered => {
                Self::close_claim(desk.as_ref(), sent, confirmations, answered.err().as_ref())
            }
        }
    }

    fn understand(&self, heard: &Heard, halt: &Halt) -> Result<Meant, AppError> {
        let asked = (messages::INSTRUCTIONS, messages::schema());
        let value = ask_of_message(&self.ctx, heard, asked, halt)?;
        serde_json::from_value(value).map_err(|_| not_understood())
    }

    fn explain(&self, heard: &Heard, halt: &Halt) -> Result<String, AppError> {
        let asked = (messages::EXPLAIN, messages::explain_schema());
        let value = ask_of_message(&self.ctx, heard, asked, halt)?;
        value["reply"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(not_understood)
    }

    fn show(&self, space: &str) -> Result<(), AppError> {
        let folder = folder()?;
        // No page is named: the newest is the one worked on.
        let config = json!({"cmd": "show", "space": space_name(space), "create": false});
        match ego()?.round(config, folder.path(), &Halt::default()) {
            Ok(_) => {}
            // It is the user's already: bringing the browser forward is all that is left.
            Err(error) if error.code == ErrorCode::Validation => {}
            Err(error) => return Err(error),
        }
        Command::new("/usr/bin/open")
            .args(["-b", "com.citrolabs.ego.lite"])
            .status()
            .map_err(|e| AppError::io("The browser could not be brought forward.", e))?;
        Ok(())
    }

    fn close(&self, space: &str) {
        let (Ok(folder), Ok(ego)) = (folder(), ego()) else {
            return;
        };
        let config = json!({"cmd": "close", "space": space_name(space), "create": false});
        // A page that is gone, or with the user, is left as it is.
        let _ = ego.round(config, folder.path(), &Halt::default());
    }
}
