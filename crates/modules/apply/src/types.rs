//! What crosses the API. `make bindings` turns this into `ui/src/modules/apply/types.ts`.
//! Moments are the engine's local time, `2026-12-26T09:42`. Ids are opaque.

use serde::{Deserialize, Serialize};
use specta::{Type, Types};

/// Query names, inputs and results.
pub const QUERIES: &[(&str, &str, &str)] = &[
    ("list", "ApplyListInput", "ApplyList"),
    ("choices", "ApplyChoicesInput", "ApplyChoices"),
    ("check", "ApplyCheckInput", "ApplyChecked"),
    ("job", "ApplyIdInput", "ApplyJob"),
    ("live", "null", "ApplyLive"),
    ("costs", "ApplyCostsInput", "ApplyCosts"),
    ("live_picture", "null", "ApplyLivePicture"),
    ("resume_drawing", "ApplyIdInput", "ApplyResumeDrawing"),
    ("questions", "null", "ApplyQuestions"),
    ("picture", "ApplyPictureInput", "ApplyPicture"),
    ("profile", "null", "ApplyProfile"),
];

/// Action names and inputs.
pub const ACTS: &[(&str, &str)] = &[
    ("add", "ApplyAddInput"),
    ("start", "ApplyStartInput"),
    ("reorder", "ApplyReorderInput"),
    ("change", "ApplyChangeInput"),
    ("stop", "ApplyIdInput"),
    ("company_save", "ApplyCompanyInput"),
    ("answer", "ApplyAnswerInput"),
    ("tell", "ApplyTellInput"),
    ("try_again", "ApplyIdInput"),
    ("apply_anyway", "ApplyIdInput"),
    ("send", "ApplyIdInput"),
    ("mark_applied", "ApplyIdInput"),
    ("not_applying", "ApplyIdInput"),
    ("mail_yes", "ApplyIdInput"),
    ("mail_other", "ApplyMailOtherInput"),
    ("mail_done", "ApplyIdInput"),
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
        .register::<ApplyChoicesInput>()
        .register::<ApplyChoices>()
        .register::<ApplyCheckInput>()
        .register::<ApplyChecked>()
        .register::<ApplyLive>()
        .register::<ApplyBusy>()
        .register::<ApplyBusyWith>()
        .register::<ApplyLivePicture>()
        .register::<ApplyResumeDrawing>()
        .register::<ApplyStartInput>()
        .register::<ApplyReorderInput>()
        .register::<ApplyChangeInput>()
        .register::<ApplyCompanyInput>()
        .register::<ApplyIdInput>()
        .register::<ApplyJob>()
        .register::<ApplyCostsInput>()
        .register::<ApplyCosts>()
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
        .register::<ApplyMail>()
        .register::<ApplyProbable>()
        .register::<ApplyMailOtherInput>()
}

/// What a job's mails say of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyHeard {
    /// They have the application.
    Received,
    /// They ask for something, such as a test or a form.
    Asks,
    Interview,
    Offer,
    Rejected,
}

/// What is kept of one mail about a job. Never the mail itself.
#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyMail {
    pub id: String,
    /// Mail's conversation, which opens it there.
    pub thread: String,
    /// Mail's id of the mail.
    pub mail: String,
    pub sender: String,
    pub subject: String,
    pub at: String,
    /// The one sentence of the mail that shows where the application stands.
    pub sentence: String,
    /// What it says of the job; none for a mail that says nothing of these.
    pub kind: Option<ApplyHeard>,
    /// What it asks for, in a few words.
    pub asks: Option<String>,
    /// The day, or day and time, it is asked by.
    pub by: Option<String>,
}

/// A mail that may be about this job: nothing changes before the user says so.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyProbable {
    pub mail: ApplyMail,
    pub why: String,
    /// The other jobs it could be.
    pub others: Vec<ApplyRow>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyMailOtherInput {
    /// The mail's id here.
    pub id: String,
    /// The job it is about; none when it is about none of them.
    pub job: Option<String>,
}

/// Where a job stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyState {
    /// Added or stopped by the user: it waits to be started.
    Ready,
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
    /// The posting gives no way to apply that holds this job.
    NoWay,
}

/// The five stages of the strip. A running job is queued; a job the user stopped is ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyStage {
    Ready,
    Queued,
    NeedsYou,
    Applied,
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyGroupBy {
    #[default]
    Stage,
    Date,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyColumn {
    Job,
    State,
    Line,
    Added,
    Updated,
    Applied,
    Place,
    Pay,
    Experience,
    Fit,
    Attempts,
    Site,
    Time,
    Cost,
}

#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplySort {
    pub by: ApplyColumn,
    pub down: bool,
}

/// `values` for columns with choices, `from` and `to` for dates (inclusive), `text` for the line.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyColumnFilter {
    pub column: ApplyColumn,
    #[specta(optional)]
    #[serde(default)]
    pub values: Vec<String>,
    #[specta(optional)]
    #[serde(default)]
    pub from: Option<String>,
    #[specta(optional)]
    #[serde(default)]
    pub to: Option<String>,
    #[specta(optional)]
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyListInput {
    #[specta(optional)]
    #[serde(default)]
    pub stage: Option<ApplyStage>,
    /// Only jobs updated that day (on Applied: applied that day).
    #[specta(optional)]
    #[serde(default)]
    pub day: Option<String>,
    /// Words in the title, company, place, site or number.
    #[specta(optional)]
    #[serde(default)]
    pub search: Option<String>,
    #[specta(optional)]
    #[serde(default)]
    pub group: ApplyGroupBy,
    /// Absent: each stage's own order.
    #[specta(optional)]
    #[serde(default)]
    pub sort: Option<ApplySort>,
    #[specta(optional)]
    #[serde(default)]
    pub filters: Vec<ApplyColumnFilter>,
    /// Groups the user folded: counted, their rows left out.
    #[specta(optional)]
    #[serde(default)]
    pub folded: Vec<String>,
    /// Any day of the week to count; absent: this week. Weeks start on Monday.
    #[specta(optional)]
    #[serde(default)]
    pub week: Option<String>,
    /// `next` of the page before.
    #[specta(optional)]
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyList {
    /// The engine's local date, `2026-12-26`: what the interface calls today.
    pub today: String,
    /// Counts over everything, not filtered.
    pub stages: ApplyStages,
    pub week: ApplyWeek,
    /// The running job, for the small button and the bar.
    pub now: Option<ApplyNow>,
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
    /// Rows that pass the filters, those of folded groups too.
    pub matched: u32,
    /// In the order shown; one with an empty id when not grouped.
    pub groups: Vec<ApplyGroup>,
    /// 50 to a page, in group order.
    pub rows: Vec<ApplyRow>,
    pub next: Option<String>,
}

#[derive(Debug, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyStages {
    /// Ready jobs the user has not stopped: what Start all starts.
    pub startable: u32,
    pub ready: u32,
    pub queued: u32,
    pub needs_you: u32,
    pub applied: u32,
    pub over: u32,
}

/// Seven days from Monday. A day's count is what choosing it shows with the same stage.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyWeek {
    pub days: Vec<ApplyDay>,
    pub earlier: bool,
    pub later: bool,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyDay {
    pub date: String,
    pub count: u32,
}

/// `id` is a stage (`needs_you`) or a date (`2026-12-26`).
#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyGroup {
    pub id: String,
    pub count: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyNow {
    pub id: String,
    pub title: String,
    pub company: String,
    pub site: String,
    pub seconds: u32,
    pub line: String,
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
// Separate things that are each so or not of a row.
#[allow(clippy::struct_excessive_bools)]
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
    pub stage: ApplyStage,
    /// The id of the group it stands in; empty outside the list.
    pub group: String,
    /// The specific thing about this job: the question itself, the quoted words, where it got
    /// stuck, its place in line.
    pub line: String,
    /// The posting's own number or code; empty when there is none with a digit in it.
    pub number: String,
    /// The end of the link's path: tells rows apart before their posting is read.
    pub tail: String,
    pub added: String,
    /// When it last changed.
    pub at: String,
    pub applied: Option<String>,
    /// Ready because the user stopped it: never part of starting all.
    pub again: bool,
    pub review: bool,
    pub tailor: bool,
    pub resume: Option<String>,
    pub pay: Option<String>,
    pub experience: Option<String>,
    pub fit: Option<ApplyFit>,
    pub attempts: u32,
    pub seconds: Option<u32>,
    pub usd: Option<f64>,
    /// What its mails say of it; only on an applied job.
    pub heard: Option<ApplyHeard>,
    /// 30 days without a mail, while replies are followed.
    pub quiet: bool,
    /// A mail that may be about it waits for the user's word.
    pub probable: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
pub(crate) struct ApplyFit {
    pub met: u32,
    pub of: u32,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyChoicesInput {
    pub column: ApplyColumn,
    /// This column's own filter is ignored.
    pub list: ApplyListInput,
}

/// Most common first. The state column's values are a stop, or a state.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyChoices {
    pub choices: Vec<ApplyChoice>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyChoice {
    pub value: String,
    pub count: u32,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyCheckInput {
    pub text: String,
}

/// One for each link pasted, and one for each line that holds none.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyChecked {
    pub lines: Vec<ApplyLine>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyLine {
    pub text: String,
    pub kind: ApplyLineKind,
    pub job: Option<ApplyRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyLineKind {
    New,
    Here,
    Twice,
    NotALink,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyStartInput {
    /// Empty: every ready one the user has not stopped.
    pub ids: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyReorderInput {
    pub id: String,
    /// Where it goes among the jobs of its stage, Ready and queued ones only: first of all, or
    /// before or after another, one of the three. None of them: to the end.
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
    #[serde(default)]
    pub first: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyChangeInput {
    pub id: String,
    pub review: bool,
    pub tailor: bool,
    pub resume: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyCompanyInput {
    pub id: String,
    /// Never overwritten by a later reading.
    pub company: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyLive {
    /// Null when nothing runs.
    pub job: Option<ApplyRow>,
    /// Since the attempt began.
    pub seconds: u32,
    /// The agent's latest sentence, in its own words.
    pub words: Option<String>,
    /// This attempt's, oldest first.
    pub doing: Vec<ApplyDoing>,
    pub page: Option<ApplyPlace>,
    /// Goes up with each new picture; 0 for none yet.
    pub picture: u32,
    /// The last click was made: stopping now says it may have been sent.
    pub clicked: bool,
    pub queued: u32,
    pub paused: bool,
    /// How the last job ended, for whoever was watching.
    pub ended: Option<ApplyRow>,
    /// This attempt's cost so far, in dollars: what is recorded and the session's running
    /// estimate. None when nothing is known.
    pub usd: Option<f64>,
    /// What is waited for now; none while nothing runs.
    pub busy: Option<ApplyBusy>,
    /// There is a picture of the resume made for the job: `resume_drawing`.
    pub resume_drawing: bool,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyResumeDrawing {
    /// The finished page as SVG. Shown as a picture, never as markup.
    pub svg: String,
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
pub(crate) struct ApplyBusy {
    pub what: ApplyBusyWith,
    /// Since the last thing shown: a doing, words or a new page.
    pub seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyBusyWith {
    /// The session decides what to do.
    #[default]
    Thinking,
    /// A command of the browser's runs.
    Page,
    /// The command that reads mail waits for one.
    Mail,
    /// AI reads the posting.
    Reading,
    /// Resume makes a resume.
    Resume,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyPlace {
    /// Which page of this attempt, from 1. Pictures and [`ApplyPage`] number pages over every
    /// attempt of the job instead.
    pub number: u32,
    pub title: String,
    pub site: String,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyLivePicture {
    pub picture: u32,
    /// `image/webp`, as base64.
    pub data: Option<String>,
}

/// One thing that happened: an action, or the agent's own words.
#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyDoing {
    pub at: String,
    /// Since the attempt began.
    pub seconds: u32,
    pub text: String,
    pub kind: ApplyDoingKind,
    /// What was put in. Never a password or a code.
    pub given: Vec<ApplyGave>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyDoingKind {
    Words,
    Read,
    Filled,
    Uploaded,
    Clicked,
    Sent,
    SignedIn,
    Mail,
    Trouble,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ApplyGave {
    pub question: String,
    pub value: String,
}

// Separate things that are or are not so about one job.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyJob {
    pub row: ApplyRow,
    /// What AI cost for it, by what it was for. Adds up to the row's `usd`.
    pub costs: Vec<ApplyCost>,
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
    /// There is a picture of the resume Resume made: `resume_drawing`.
    pub resume_drawing: bool,
    /// The sentence of the posting that ruled it out.
    pub rule: Option<String>,
    /// What the page said when it was sent.
    pub confirmation: Option<String>,
    /// The number the site gave the application.
    pub reference: Option<String>,
    /// The sites the pages were on, in order.
    pub route: Vec<ApplyHop>,
    pub timeline: Vec<ApplyMoment>,
    pub posting: Option<ApplyPosting>,
    /// Only those a page says.
    pub facts: Vec<ApplyNoted>,
    pub watch: Vec<ApplyNoted>,
    pub fit: Vec<ApplyNeed>,
    /// What the form was told that matters when they call: pay, notice, start date, place.
    pub told: Vec<ApplyGave>,
    /// Other jobs at this company.
    pub others: u32,
    pub open: Vec<ApplyQuestion>,
    /// Other jobs at the same company, when the user is to pick.
    pub rivals: Vec<ApplyRow>,
    /// Stopped because another job here is the same posting: applying anyway may be a second
    /// application.
    pub same: bool,
    /// The half-filled page is still open in the engine's browser.
    pub page_open: bool,
    /// Newest first.
    pub attempts: Vec<ApplyAttempt>,
    pub messages: Vec<ApplyMessage>,
    /// A message waits to be read, or is being read.
    pub reading: bool,
    /// The mails placed on it, newest first.
    pub mails: Vec<ApplyMail>,
    pub probable: Option<ApplyProbable>,
    /// The mail whose request waits until the user says it is done.
    pub asking: Option<ApplyMail>,
    /// Replies in Mail are followed.
    pub follows: bool,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyHop {
    pub site: String,
    pub address: String,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyMoment {
    pub at: String,
    pub text: String,
}

#[derive(Debug, Default, Serialize, Type)]
pub(crate) struct ApplyPosting {
    /// Whose version leads.
    pub site: String,
    pub summary: String,
    pub duties: Vec<String>,
    pub must: Vec<String>,
    pub nice: Vec<String>,
    pub skills: Vec<String>,
    /// About the company.
    pub company: String,
    /// Where another site's version differs.
    pub differences: Vec<String>,
    pub original: String,
}

/// `name` is a fixed key the interface words: pay, experience, place, office, kind, posted,
/// closes, contact, applicants, process; to watch: bond, shifts, travel, fee, unpaid, other.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ApplyNoted {
    pub name: String,
    pub value: String,
    pub quote: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ApplyNeed {
    pub need: String,
    pub how: ApplyNeedMet,
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyNeedMet {
    Met,
    Partly,
    Missing,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyAttempt {
    pub number: u32,
    pub at: String,
    pub seconds: u32,
    pub usd: Option<f64>,
    /// How it ended; running while it goes on.
    pub state: ApplyState,
    pub stop: Option<ApplyStop>,
    pub line: String,
    /// The user stopped it.
    pub by_user: bool,
    pub pages: Vec<ApplyPage>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyMessage {
    pub at: String,
    pub you: bool,
    pub text: String,
    /// What this question of the agent's asks leave for, only while it can still be answered.
    pub asks: Option<ApplyAsks>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyAsks {
    /// A second application.
    ApplyAgain,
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
    /// A box that was ticked, in the page's words.
    pub consent: bool,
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

#[derive(Debug, Serialize, Type)]
pub(crate) struct ApplyPage {
    pub number: u32,
    pub title: String,
    pub site: String,
    pub at: String,
    /// Which pictures there are.
    pub before: bool,
    pub after: bool,
    pub doing: Vec<ApplyDoing>,
    pub answers: Vec<ApplyAnswer>,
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
    pub after: bool,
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
    /// False: they wait in Ready.
    pub start: bool,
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

/// What AI money went on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyCostOn {
    /// Reading the posting.
    Reading,
    /// The resume made for it.
    Resume,
    /// Filling the form.
    Filling,
    /// Reading what the user wrote to it.
    Messages,
    /// Spent before Talaria wrote down what on.
    Unsplit,
}

/// What one application spent on one thing.
#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ApplyCost {
    pub on: ApplyCostOn,
    pub usd: f64,
    /// How much of it went on second and later attempts.
    pub again: f64,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ApplyCostsPeriod {
    Month,
    All,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyCostsInput {
    /// This month by the engine's clock, or all time.
    pub period: ApplyCostsPeriod,
}

/// What applications cost in AI, resumes made for them included. One belongs to the month it was
/// sent, or else last changed, with all it ever cost.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApplyCosts {
    /// How many were sent and have a known cost, and what those came to.
    pub sent: u32,
    pub sent_usd: f64,
    /// The same of those that were not sent.
    pub unsent: u32,
    pub unsent_usd: f64,
}
