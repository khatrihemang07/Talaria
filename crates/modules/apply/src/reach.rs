//! The seam between the rules and the world.
//!
//! [`Desk`] holds the rules for one attempt: what may be answered, clicked and sent, and what is
//! written down. [`Reach`] does the work, in a real browser with AI or in the Sandbox's invented
//! one. Both kinds go through the same desk, so neither can pass a rule the other keeps.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use talaria_core::AppError;

use crate::messages::{Heard, Meant};
use crate::reading::Reading;
use crate::types::{ApplyBasis, ApplyBusyWith, ApplyDoingKind, ApplyGave, ApplyStop};

/// Asks work to stop. Clones share one flag.
#[derive(Debug, Clone, Default)]
pub(crate) struct Halt(Arc<AtomicBool>);

impl Halt {
    pub fn halt(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn halted(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// A job as the work needs it. `space` names its place in the browser.
#[derive(Debug, Clone)]
pub(crate) struct Brief {
    pub job: String,
    pub space: String,
    pub link: String,
    pub title: String,
    pub company: String,
    pub description: String,
    /// The profile as lines of text: what may be answered from it.
    pub profile: String,
    /// The resume to send, and the text of it.
    pub resume: Option<std::path::PathBuf>,
    pub resume_text: String,
    /// Skills that resume lists which the user has not used.
    pub stretched: Vec<String>,
    /// What the user said about this job, oldest first.
    pub told: Vec<String>,
    /// What earlier attempts did and where they ended.
    pub before: Vec<String>,
    /// Answers already given on this job, to fill again.
    pub answered: Vec<(String, String)>,
    pub review: bool,
    /// The user has seen the filled form and wants it sent: change nothing and send.
    pub approved: bool,
    pub attempt: u32,
}

/// What a posting says, read before any form is touched.
#[derive(Debug, Clone, Default)]
// Each says something else about the page.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Posting {
    pub title: String,
    pub company: String,
    pub place: String,
    /// The country of the place, when the text or a well-known city says it.
    pub country: String,
    pub remote: bool,
    /// The least years of experience it asks for, with the sentence that says so.
    pub years: Option<(u32, String)>,
    /// The graduation years it takes, with the sentence that says so.
    pub graduation: Option<(Vec<u32>, String)>,
    pub closed: bool,
    /// The sentence that says it is closed.
    pub closed_quote: Option<String>,
    /// The company's own number for it.
    pub number: Option<String>,
    pub description: String,
    /// The whole page, when it held more than the description: what a sentence is quoted from.
    pub page: String,
    /// The address the link led to.
    pub address: String,
    /// The posting in its sections.
    pub reading: Option<Reading>,
    /// Whether it describes the job asked about; only for a company's own page.
    pub same_job: bool,
    /// Whether it says what the job does or requires, as a form, a title or a notice do not.
    pub describes: bool,
    /// What AI cost to read it, in dollars, where that was said.
    pub usd: Option<f64>,
}

impl Posting {
    /// What its sentences are quoted from.
    pub fn text(&self) -> &str {
        if self.page.is_empty() {
            &self.description
        } else {
            &self.page
        }
    }
}

/// A page as it was read.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    pub address: String,
    pub title: String,
    pub text: String,
    /// A picture of the whole page, as WebP.
    pub picture: Vec<u8>,
    /// How many boxes and lists it has to fill.
    pub fields: usize,
    /// The names of its buttons.
    pub buttons: Vec<String>,
    /// What is answered on it only signs in: it is no part of an application.
    pub sign_in: bool,
}

/// One answer the agent wants to give.
#[derive(Debug, Clone)]
pub(crate) struct Proposed {
    pub question: String,
    pub options: Vec<String>,
    pub many: bool,
    pub required: bool,
    /// None when the agent cannot answer truthfully.
    pub value: Option<String>,
    pub basis: ApplyBasis,
    pub reason: Option<String>,
    /// A box that was ticked because the page requires it.
    pub consent: bool,
}

/// One thing a session did, or one sentence of the agent's, as it happens.
#[derive(Debug, Clone)]
pub(crate) struct Doing {
    pub kind: ApplyDoingKind,
    /// Field labels, never values, such as "Filled First name, Email and 4 more".
    pub text: String,
    /// What was put in. Never a password or a code.
    pub given: Vec<ApplyGave>,
    /// The page as WebP afterwards; none when it was not looked at or shows a secret.
    pub picture: Option<Vec<u8>>,
}

/// A page the session has just got to, before anything is done on it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Arrival {
    pub address: String,
    pub title: String,
    /// What shows of it, as WebP; none when it was not looked at or shows a secret.
    pub picture: Vec<u8>,
    /// A click led here, so it is another page even under the same address and title.
    pub moved: bool,
}

/// Whether a click may happen. A refusal says what to do instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Gate {
    Go,
    Refused(String),
}

/// How an attempt ended, as the agent states it. The desk checks each claim.
#[derive(Debug, Clone)]
pub(crate) enum Claim {
    /// With the words on the page that say so.
    Applied(String),
    /// Nothing on the page says whether it went through.
    /// The words are for whoever reads the trace; the desk goes by the page.
    Unclear(#[allow(dead_code)] String),
    Stopped(ApplyStop, String),
}

/// What the desk makes of a claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ruling {
    /// It is written down; the session ends.
    Over,
    /// Not accepted: do this first.
    NotYet(String),
}

/// A sign-in to type. Never printed: `Debug` is left out on purpose.
#[derive(Clone)]
pub(crate) struct Login {
    pub username: String,
    /// None when the site is signed in to with Google.
    pub password: Option<String>,
}

/// The rules and the record of one attempt.
pub(crate) trait Desk: Send + Sync {
    /// Keeps the picture of a page as it was got to. Refused when the job turns out to be one
    /// that is not to be filled: the session then ends with what the refusal says.
    fn arrived(&self, page: Arrival) -> Result<Gate, AppError> {
        let _ = page;
        Ok(Gate::Go)
    }
    /// Whether the employer's own version of the posting is to be read from the page at this
    /// address; yes once for a job.
    fn wants_version(&self, address: &str) -> bool {
        let _ = address;
        false
    }
    /// Keeps what the employer's page says. It may come after the attempt has ended.
    fn version(&self, posting: Posting) {
        let _ = posting;
    }
    /// The reading of the employer's version was let go, as when the user stops the job: it may
    /// be asked for again.
    fn no_version(&self) {}
    /// It was read and could not be understood, or AI failed: it is not asked for again.
    fn version_failed(&self) {}
    /// Writes down a page before anything is done on it, and returns its number.
    fn seen(&self, page: Seen) -> Result<u32, AppError>;
    /// Writes down answers. Returns what is wrong with each one refused, or left for the user.
    fn answer(&self, page: u32, proposed: Vec<Proposed>) -> Result<Vec<String>, AppError>;
    /// Whether the button named `label` may be clicked. `last` when it sends the application.
    /// When the answer to a last click is [`Gate::Go`], it is already written down as made.
    fn click(&self, page: u32, label: &str, last: bool) -> Result<Gate, AppError>;
    /// Takes a last click of this session as not having sent anything, if the page it led to shows
    /// so in these words: an error, or a further step. Then another one may be made.
    fn not_sent(&self, words: &str) -> Result<Gate, AppError>;
    /// The last click this session was allowed was not made: the button was disabled or gone.
    fn unmade(&self) -> Result<(), AppError>;
    /// The sentence that shows the application went through, once a page since the last click
    /// has one.
    fn confirmed(&self) -> Option<String> {
        None
    }
    /// Ends the attempt, if the claim holds.
    fn end(&self, claim: Claim) -> Result<Ruling, AppError>;
    /// The agent looked at a picture of the page.
    fn looked(&self);
    /// Something worth reading later. Never a password, a code or page text.
    fn step(&self, text: &str, trouble: bool);
    /// What the session does or says, for whoever watches and for the record, with every saved
    /// password left out. One without words only brings a picture.
    fn doing(&self, what: Doing) {
        let _ = what;
    }
    /// What the user has said about the job and the session was not yet given. It is given
    /// once.
    fn words(&self) -> Vec<String> {
        Vec::new()
    }
    /// Adds the session's answer to the user's words to the job's messages.
    fn reply(&self, text: &str) {
        let _ = text;
    }
    /// What AI has cost for this attempt so far, in dollars: an estimate while the session runs
    /// and, where it is said, the bill at its end. Each takes the place of the one before; the
    /// last is written down once the attempt's work has returned. `None` when it cannot be told.
    fn spending(&self, usd: Option<f64>) {
        let _ = usd;
    }
    /// Writes down the attempt's cost, once, when its session is over: the last figure told.
    fn settle(&self) {}
    /// What is waited for from now on, until something new is shown.
    fn busy(&self, what: ApplyBusyWith) {
        let _ = what;
    }
    /// The saved sign-in for the page's address, if there is one.
    fn login(&self, address: &str) -> Option<Login>;
    /// Why Mail could not be asked for a code, as the line of a job that stops for one; `None`
    /// once it could.
    fn no_code(&self, line: Option<&str>) {
        let _ = line;
    }
    /// Keeps that the site is signed in to with Google, ahead of any password saved for it.
    fn signed_in_google(&self, address: &str) -> Result<(), AppError>;
    /// The sign-in for a new account on that site, at least `length` long, saved before it is used.
    /// `google` when the page has a Google button: a site signed in to that way then gets none.
    fn new_login(&self, address: &str, length: usize, google: bool) -> Result<Login, AppError>;
}

/// Does the work. Never called with a lock held.
pub(crate) trait Reach: Send + Sync {
    /// What is missing before anything can run: the browser, AI.
    fn missing(&self) -> Vec<crate::types::ApplyMissing>;
    /// Opens the posting and reads it, telling the desk what it does.
    fn read(&self, brief: &Brief, desk: &dyn Desk, halt: &Halt) -> Result<Posting, AppError>;
    /// Reads a job's stored text into sections, without opening a page. None when that cannot be
    /// done here.
    fn clean(&self, brief: &Brief, halt: &Halt) -> Result<Option<Posting>, AppError> {
        let _ = (brief, halt);
        Ok(None)
    }
    /// Makes one attempt and returns when its session is over. How it went is on the desk.
    fn attempt(&self, brief: &Brief, desk: Arc<dyn Desk>, halt: &Halt) -> Result<(), AppError>;
    /// Says what a message means, by a request without tools.
    fn understand(&self, heard: &Heard, halt: &Halt) -> Result<Meant, AppError>;
    /// Answers a question about a job from its record, by a request without tools.
    fn explain(&self, heard: &Heard, halt: &Halt) -> Result<String, AppError>;
    /// Shows the job's page to the user.
    fn show(&self, space: &str) -> Result<(), AppError>;
    /// Closes the job's page.
    fn close(&self, space: &str);
    /// Opens a file for the user to read, on the engine.
    fn open_file(&self, file: &std::path::Path) -> Result<(), AppError> {
        let _ = file;
        Ok(())
    }
}
