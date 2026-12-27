//! What crosses the API. `make bindings` turns this into `ui/src/modules/apply/types.ts`.
//! Moments are the engine's local time, `2026-12-26T09:42`. Ids are opaque.

use serde::{Deserialize, Serialize};
use specta::{Type, Types};

/// Query names, inputs and results.
pub const QUERIES: &[(&str, &str, &str)] = &[
    ("list", "ApplyListInput", "ApplyList"),
    ("job", "ApplyIdInput", "ApplyJob"),
    ("questions", "null", "ApplyQuestions"),
    ("picture", "ApplyPictureInput", "ApplyPicture"),
    ("profile", "null", "ApplyProfile"),
];

/// Action names and inputs.
pub const ACTS: &[(&str, &str)] = &[
    ("add", "ApplyAddInput"),
    ("answer", "ApplyAnswerInput"),
    ("tell", "ApplyTellInput"),
    ("try_again", "ApplyIdInput"),
    ("apply_anyway", "ApplyIdInput"),
    ("send", "ApplyIdInput"),
    ("mark_applied", "ApplyIdInput"),
    ("not_applying", "ApplyIdInput"),
    ("remove", "ApplyIdInput"),
    ("open_browser", "ApplyIdInput"),
    ("resume_open", "ApplyIdInput"),
    ("pick", "ApplyPickInput"),
    ("pause", "null"),
    ("resume", "null"),
    ("fact_save", "ApplyFactInput"),
    ("fact_remove", "ApplyIdInput"),
    ("limits_save", "ApplyLimits"),
    ("resume_add", "ApplyResumeAddInput"),
    ("resume_save", "ApplyResumeInput"),
    ("resume_remove", "ApplyIdInput"),
    ("login_remove", "ApplyIdInput"),
    ("import", "ApplyImportInput"),
    ("import_accept", "null"),
    ("import_drop", "null"),
];

/// Registers every type.
pub fn types(types: Types) -> Types {
    types
        .register::<ApplyListInput>()
        .register::<ApplyList>()
        .register::<ApplyIdInput>()
        .register::<ApplyJob>()
        .register::<ApplyQuestions>()
        .register::<ApplyPictureInput>()
        .register::<ApplyPicture>()
        .register::<ApplyProfile>()
        .register::<ApplyWaiting>()
        .register::<ApplyAddInput>()
        .register::<ApplyAnswerInput>()
        .register::<ApplyTellInput>()
        .register::<ApplyPickInput>()
        .register::<ApplyFactInput>()
        .register::<ApplyLimits>()
        .register::<ApplyResumeAddInput>()
        .register::<ApplyResumeInput>()
        .register::<ApplyImportInput>()
}

/// Where a job stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyState {
    Queued,
    Running,
    Applied,
    Stopped,
}

/// Why a job stopped. The first group waits for the user, the second is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyStop {
    /// Questions only the user can answer.
    Questions,
    /// Filled, and the user wanted to see it before it is sent.
    Review,
    /// A captcha, or another check that it is the user, such as Google asking for a phone.
    Captcha,
    /// A code or link sent by mail.
    Code,
    /// The final click was made and nothing confirms it.
    Unclear,
    /// Every way on was tried.
    Stuck,
    /// More than three jobs at one company: the user picks.
    Pick,
    /// Something outside the job, such as AI or the browser missing.
    Trouble,
    /// The posting is closed.
    Closed,
    /// One of the user's limits, or a strict rule of the posting.
    NotEligible,
    /// The company takes no more applications for now.
    CompanyLimit,
    /// The company says the user has already applied.
    AlreadyApplied,
    /// The user does not want it.
    NotApplying,
}

/// Which jobs a list holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyFilter {
    #[default]
    All,
    /// Stopped, and waiting for the user.
    NeedsYou,
    Queued,
    Applied,
    /// Stopped and over.
    Over,
}

#[derive(Debug, Default, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyListInput {
    #[specta(optional)]
    #[serde(default)]
    pub filter: ApplyFilter,
    /// `next` of the page before.
    #[specta(optional)]
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyList {
    pub needs_you: u32,
    pub queued: u32,
    pub running: u32,
    pub applied: u32,
    pub applied_this_week: u32,
    /// Distinct open questions over all jobs.
    pub questions: u32,
    pub paused: bool,
    /// Why nothing runs, when it is not the user who paused it.
    pub held: Option<String>,
    /// What must be done before the first job: a profile, a resume.
    pub missing: Vec<ApplyMissing>,
    /// The link to Resume is on and it could give a resume, tailored or not.
    pub tailoring: bool,
    /// Running first, then what needs the user, queued, the rest newest first. 50 to a page.
    pub rows: Vec<ApplyRow>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyMissing {
    Profile,
    Resume,
    /// An import waits to be checked.
    Import,
    Browser,
    Ai,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyRow {
    pub id: String,
    /// Empty until the posting was read.
    pub title: String,
    pub company: String,
    pub place: String,
    /// The host of the link.
    pub site: String,
    pub state: ApplyState,
    pub stop: Option<ApplyStop>,
    pub waits: bool,
    /// One short line: what it is doing, or why it stopped.
    pub line: String,
    pub at: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyJob {
    pub row: ApplyRow,
    pub link: String,
    pub added_at: String,
    pub applied_at: Option<String>,
    /// Wait for the user before sending.
    pub review: bool,
    pub resume: Option<String>,
    /// Why that one, when another was wanted.
    pub resume_why: Option<String>,
    /// There is a file to open.
    pub resume_file: bool,
    /// The sentence of the posting that ruled it out.
    pub rule: Option<String>,
    /// What the page said when it was sent.
    pub confirmation: Option<String>,
    pub description: String,
    pub answers: Vec<ApplyAnswer>,
    pub open: Vec<ApplyQuestion>,
    /// Boxes that were ticked, in the page's words.
    pub consents: Vec<String>,
    pub pages: Vec<ApplyPage>,
    /// What was tried, newest last.
    pub steps: Vec<ApplyStep>,
    /// Other jobs at the same company, when the user is to pick.
    pub rivals: Vec<ApplyRow>,
    /// The half-filled page is still open in the engine's browser.
    pub page_open: bool,
}

/// What an answer rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyBasis {
    /// The profile says it.
    Stated,
    /// It follows from what the profile says.
    WorkedOut,
    /// The resume or projects support it.
    Supported,
    /// A sensible default.
    Default,
    /// The user answered it.
    You,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyAnswer {
    pub id: String,
    pub question: String,
    pub value: String,
    pub basis: ApplyBasis,
    /// Why, for an answer that was not simply stated.
    pub reason: Option<String>,
    pub page: u32,
}

/// Where an answer is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyScope {
    Profile,
    Company,
    Job,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyQuestion {
    pub id: String,
    pub question: String,
    /// Empty when any text will do.
    pub options: Vec<String>,
    /// Several options may be chosen; they are then written one per line, in `suggested` and in
    /// the answer.
    pub many: bool,
    pub suggested: Option<String>,
    /// Where the answer goes unless the user says otherwise.
    pub scope: ApplyScope,
    /// What the profile says now, when an answer would replace it.
    pub now: Option<String>,
    /// The jobs that wait for it.
    pub jobs: Vec<ApplyRow>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyQuestions {
    pub questions: Vec<ApplyQuestion>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyPage {
    pub number: u32,
    pub title: String,
    pub site: String,
    pub at: String,
    pub picture: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyStep {
    pub at: String,
    pub text: String,
    pub trouble: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyIdInput {
    pub id: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyPictureInput {
    pub id: String,
    pub page: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyPicture {
    /// `image/webp`, as base64.
    pub data: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyAddInput {
    /// Links, with anything between them.
    pub links: String,
    pub review: bool,
    /// Have Resume tailor one to the posting.
    pub tailor: bool,
    /// A resume's id; when absent, Resume's if the link is on, else the best one.
    pub resume: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyAnswerInput {
    pub answers: Vec<ApplyGiven>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyGiven {
    /// The question's id.
    pub id: String,
    pub value: String,
    pub scope: ApplyScope,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyTellInput {
    pub id: String,
    /// What the user wants done differently.
    pub text: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyPickInput {
    pub company: String,
    /// The jobs to go on with; the others at that company are over.
    pub keep: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyFact {
    pub id: String,
    /// What it is, such as "Notice period".
    pub name: String,
    pub value: String,
    /// The heading it stands under.
    pub group: String,
    /// The only company it is for.
    pub company: Option<String>,
    /// How forms have worded it.
    pub wordings: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyFactInput {
    /// Absent for a new one.
    pub id: Option<String>,
    pub name: String,
    pub value: String,
    pub group: String,
    pub company: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ApplyLimits {
    /// A posting asking for at least more than this is not for the user.
    pub max_years: Option<u32>,
    /// Countries and cities the user can work in. Empty for anywhere.
    pub places: Vec<String>,
    pub remote: bool,
    pub graduation_year: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyResume {
    pub id: String,
    pub name: String,
    /// Which jobs it is for.
    pub about: String,
    pub usual: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyResumeAddInput {
    pub name: String,
    pub about: String,
    /// The PDF, as base64.
    pub data: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyResumeInput {
    pub id: String,
    pub name: String,
    pub about: String,
    pub usual: bool,
}

/// A saved sign-in. Its password never crosses the API.
#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyLogin {
    pub id: String,
    pub site: String,
    pub company: Option<String>,
    pub username: String,
    /// Signs in with Google.
    pub google: bool,
}

/// Two things that cannot both be true.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ApplyConflict {
    pub name: String,
    pub values: Vec<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyProfile {
    pub facts: Vec<ApplyFact>,
    /// What real forms ask for and the profile does not say.
    pub gaps: Vec<String>,
    pub conflicts: Vec<ApplyConflict>,
    /// An import that waits for the user's word; nothing uses it before.
    pub waiting: Option<ApplyWaiting>,
    pub limits: ApplyLimits,
    pub resumes: Vec<ApplyResume>,
    pub logins: Vec<ApplyLogin>,
    /// New accounts can be made: there is an address and a default password.
    pub sign_up: bool,
}

/// What an import would bring, as far as it may be shown: never a password.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyWaiting {
    pub facts: Vec<ApplyFact>,
    pub gaps: Vec<String>,
    pub conflicts: Vec<ApplyConflict>,
    pub limits: ApplyLimits,
    /// How many sign-ins it holds.
    pub logins: u32,
    /// It holds an address and password for new accounts.
    pub sign_up: bool,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyImportInput {
    /// The text of an import file; its shape is in `docs/modules/apply.md`.
    pub text: String,
}
