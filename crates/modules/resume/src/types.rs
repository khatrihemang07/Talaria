//! What crosses the API. `make bindings` turns this into `ui/src/modules/resume/types.ts`.
//! Moments are the engine's local time, `2026-12-26T09:42`. Months are `2026-12`, or `2026` where only the year is known. Ids are opaque.
//! Text of a line may hold `**bold**` and nothing else.

use serde::{Deserialize, Serialize};
use specta::{Type, Types};

/// Query names, inputs and results.
pub const QUERIES: &[(&str, &str, &str)] = &[
    ("overview", "null", "ResumeOverview"),
    ("entry", "ResumeIdInput", "ResumeEntry"),
    ("tellings", "ResumeTellingsInput", "ResumeTellings"),
    ("page", "ResumeIdInput", "ResumePage"),
    ("drawing", "ResumeIdInput", "ResumeDrawing"),
    ("file", "ResumeIdInput", "ResumeFile"),
    ("about", "null", "ResumeAbout"),
    ("skills", "null", "ResumeSkills"),
];

/// Action names and inputs.
pub const ACTS: &[(&str, &str)] = &[
    ("tell", "ResumeTellInput"),
    ("telling_undo", "ResumeIdInput"),
    ("telling_again", "ResumeIdInput"),
    ("entry_save", "ResumeEntryInput"),
    ("entry_remove", "ResumeIdInput"),
    ("entry_update", "ResumeIdInput"),
    ("highlight_save", "ResumeHighlightInput"),
    ("highlight_remove", "ResumeIdInput"),
    ("highlight_seen", "ResumeIdsInput"),
    ("suggestion_keep", "ResumeIdsInput"),
    ("suggestion_drop", "ResumeIdsInput"),
    ("question_skip", "ResumeIdInput"),
    ("estimate_accept", "ResumeEstimateInput"),
    ("estimate_drop", "ResumeIdInput"),
    ("about_save", "ResumeAbout"),
    ("skill_save", "ResumeSkillInput"),
    ("skill_remove", "ResumeSkillInput"),
    ("skill_strike", "ResumeStrikeInput"),
    ("kind_save", "ResumeKindInput"),
    ("kind_remove", "ResumeIdInput"),
    ("make", "ResumeIdInput"),
    ("tailor", "ResumeTailorInput"),
    ("make_again", "ResumeIdInput"),
    ("page_remove", "ResumeIdInput"),
    ("page_save", "ResumeIdInput"),
    ("line_save", "ResumeLineInput"),
    ("line_remove", "ResumeLineIdInput"),
    ("line_use", "ResumeSwapInput"),
    ("change_say", "ResumeSayInput"),
    ("change_keep", "ResumeIdInput"),
    ("change_drop", "ResumeIdInput"),
    ("gap_dismiss", "ResumeIdInput"),
];

/// Registers every type.
pub fn types(types: Types) -> Types {
    types
        .register::<ResumeOverview>()
        .register::<ResumeIdInput>()
        .register::<ResumeIdsInput>()
        .register::<ResumeEntry>()
        .register::<ResumeTellingsInput>()
        .register::<ResumeTellings>()
        .register::<ResumePage>()
        .register::<ResumeDrawing>()
        .register::<ResumeFile>()
        .register::<ResumeAbout>()
        .register::<ResumeSkills>()
        .register::<ResumeTellInput>()
        .register::<ResumeEntryInput>()
        .register::<ResumeHighlightInput>()
        .register::<ResumeEstimateInput>()
        .register::<ResumeSkillInput>()
        .register::<ResumeStrikeInput>()
        .register::<ResumeKindInput>()
        .register::<ResumeTailorInput>()
        .register::<ResumeLineInput>()
        .register::<ResumeLineIdInput>()
        .register::<ResumeSwapInput>()
        .register::<ResumeSayInput>()
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeIdInput {
    pub id: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeIdsInput {
    pub ids: Vec<String>,
}

/// What the module's screen shows.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumeOverview {
    /// Newest work first, in the order a resume has them.
    pub entries: Vec<ResumeEntryRow>,
    /// One for each kind of role, made or not.
    pub general: Vec<ResumeKind>,
    /// Newest first, at most 100.
    pub tailored: Vec<ResumePageRow>,
    pub tailored_this_week: u32,
    /// At most three gaps.
    pub adding: Vec<ResumeGap>,
    /// What keeps a page from being made: said in words, such as "Add your name first."
    pub missing: Option<String>,
    /// Highlights a repository suggested and nobody decided on.
    pub suggested: u32,
    /// A telling is being worked on.
    pub telling: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResumeEntryKind {
    Job,
    Research,
    Project,
    Education,
    Position,
    Achievement,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumeEntryRow {
    pub id: String,
    pub kind: ResumeEntryKind,
    /// The employer, school or project.
    pub name: String,
    pub role: String,
    /// Such as "Aug 2025 to now".
    pub dates: String,
    pub highlights: u32,
    /// Highlights with an open question, an estimate to accept or a suggestion to decide on.
    pub open: u32,
    /// Some of it was added or changed and not looked at yet.
    pub fresh: bool,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumeEntry {
    pub id: String,
    pub kind: ResumeEntryKind,
    pub name: String,
    /// Role, degree or what the project is.
    pub role: String,
    pub place: String,
    /// `2025-08`, or absent when not known.
    pub start: Option<String>,
    /// Absent when not known, or when it goes on: see `current`.
    pub end: Option<String>,
    pub current: bool,
    pub dates: String,
    pub link: String,
    /// The folder of its repository on the Mac.
    pub repo: Option<String>,
    /// When the repository was last read.
    pub repo_read: Option<String>,
    /// The repository is being read.
    pub reading: bool,
    /// Why the last reading failed.
    pub trouble: Option<String>,
    pub highlights: Vec<ResumeHighlight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResumeMark {
    /// Looked at.
    None,
    New,
    Changed,
    /// From a repository, and not in use until kept.
    Suggested,
    /// The repository says this is no longer true. Kept: it is changed as suggested. Dropped: it stays.
    Outdated,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumeHighlight {
    pub id: String,
    pub entry: String,
    /// A few words that name it.
    pub title: String,
    /// How it was before. Any of the four may be empty.
    pub before: String,
    /// What the user did.
    pub did: String,
    /// Tools and techniques.
    pub with: Vec<String>,
    pub result: String,
    /// Anything else worth knowing: scale, the user's part, why it was done so.
    pub details: Vec<String>,
    /// A sample of how it could read on a resume.
    pub reads_as: String,
    /// One question whose answer would sell it better.
    pub question: Option<String>,
    pub estimate: Option<ResumeEstimate>,
    pub mark: ResumeMark,
    /// For `outdated`: what the repository says it should be, in one line.
    pub suggestion: Option<String>,
    /// Has a result, and enough to write a strong line from.
    pub strong: bool,
}

/// A number worked out for the user.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ResumeEstimate {
    /// Such as "about 10 hours of typing saved a day".
    pub text: String,
    /// Such as "200 invoices a day, 3 minutes each".
    pub working: String,
    /// The user's yes. Before it, no page uses it.
    pub accepted: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeTellingsInput {
    /// Only what was told about this entry.
    pub entry: Option<String>,
    /// `next` of the page before.
    pub before: Option<String>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeTellings {
    /// Newest last.
    pub tellings: Vec<ResumeTelling>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResumeTellingState {
    Working,
    Done,
    Failed,
    Undone,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeTelling {
    pub id: String,
    pub at: String,
    /// As the user said it.
    pub text: String,
    /// The repository or file that came with it, by name.
    pub with: Option<String>,
    pub state: ResumeTellingState,
    /// What came of it, such as "Added 2 highlights to Maplewood.", or why it failed.
    pub answer: String,
    /// It can be taken back.
    pub undoable: bool,
    pub entries: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeTellInput {
    pub text: String,
    /// The entry it was told on, when the user opened one.
    pub entry: Option<String>,
    /// The highlight whose question it answers.
    pub highlight: Option<String>,
    /// The gap it answers.
    pub gap: Option<String>,
    /// A repository's folder on the Mac, such as `~/Code/orchard`.
    pub repo: Option<String>,
    pub file: Option<ResumeGivenFile>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeGivenFile {
    /// Ends in `.pdf`, `.txt` or `.md`.
    pub name: String,
    /// As base64.
    pub data: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeEntryInput {
    /// Absent for a new one.
    pub id: Option<String>,
    pub kind: ResumeEntryKind,
    pub name: String,
    pub role: String,
    pub place: String,
    pub start: Option<String>,
    pub end: Option<String>,
    pub current: bool,
    pub link: String,
    pub repo: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeHighlightInput {
    /// Absent for a new one.
    pub id: Option<String>,
    pub entry: String,
    pub title: String,
    pub before: String,
    pub did: String,
    pub with: Vec<String>,
    pub result: String,
    pub details: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeEstimateInput {
    /// The highlight's id.
    pub id: String,
    /// As suggested, or as the user changed it.
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeAbout {
    pub name: String,
    /// What the user calls themselves, such as "Software Engineer".
    pub title: String,
    pub place: String,
    pub email: String,
    pub phone: String,
    /// Web addresses, in the order shown.
    pub links: Vec<String>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeSkills {
    pub skills: Vec<ResumeSkill>,
    pub stretched: Vec<ResumeStretched>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeSkill {
    pub name: String,
    /// How many highlights show it.
    pub highlights: u32,
    /// The user named it, so it can be removed.
    pub told: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ResumeStretched {
    pub name: String,
    /// The skill it is close to.
    pub from: String,
    pub why: String,
    /// The user does not want it on any page.
    pub struck: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeSkillInput {
    pub name: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeStrikeInput {
    pub name: String,
    pub struck: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeKindInput {
    /// Absent for a new one.
    pub id: Option<String>,
    pub name: String,
    /// What such jobs want, in the user's words. May be empty.
    pub about: String,
}

/// A kind of role and its general resume.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeKind {
    pub id: String,
    pub name: String,
    pub about: String,
    pub page: Option<ResumePageRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResumePageState {
    Making,
    Ready,
    /// It could not be made, and there is none from before.
    Failed,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumePageRow {
    pub id: String,
    /// The kind of role, or the job's title.
    pub name: String,
    /// Empty for a general one.
    pub company: String,
    pub state: ResumePageState,
    /// While it is made: "Reading the posting". When the last try failed: why.
    pub note: String,
    /// When it was made.
    pub at: String,
    /// Highlights changed since.
    pub stale: bool,
    /// Auto Apply took it.
    pub taken: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeTailorInput {
    /// Read from the posting when empty.
    pub company: String,
    pub title: String,
    pub posting: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumePage {
    #[serde(flatten)]
    pub row: ResumePageRow,
    pub sections: Vec<ResumePageSection>,
    /// Lines written that did not fit, best first.
    pub spare: Vec<ResumeLine>,
    /// Most wanted first.
    pub wants: Vec<ResumeWant>,
    pub stretched: Vec<ResumeStretched>,
    /// What a recruiter would still miss, from the last reading.
    pub remarks: Vec<String>,
    /// The posting it was made for.
    pub posting: Option<String>,
    pub change: Option<ResumeChange>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ResumePageSection {
    pub title: String,
    pub lines: Vec<ResumeLine>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResumeLine {
    pub id: String,
    pub text: String,
    /// The entry it stands under, by name.
    pub under: String,
    /// The highlight it was written from: its entry's id and its title.
    pub entry: Option<String>,
    pub highlight: Option<String>,
    /// Can be changed and taken out. Names and dates are changed on the entry.
    pub editable: bool,
    /// The user wrote or chose it, so fitting leaves it in.
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResumeMet {
    /// Lines or skills show it.
    Shown,
    Stretched,
    Gap,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub(crate) struct ResumeWant {
    pub text: String,
    /// Asked for, not only nice to have.
    pub must: bool,
    pub met: ResumeMet,
}

/// A change the user asked for in words and has not decided on.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeChange {
    pub asked: String,
    /// It is being written.
    pub working: bool,
    /// Why it could not be written.
    pub failed: Option<String>,
    /// What was asked for and was left out, in one line.
    pub note: Option<String>,
    /// Empty `now` for a line taken out, empty `was` for a new one.
    pub lines: Vec<ResumeChanged>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeChanged {
    pub was: String,
    pub now: String,
}

/// The page as it looks. With a change to decide on, the page as it would be.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeDrawing {
    /// Safe to show as an image: outlines only.
    pub svg: String,
    /// In points.
    pub width: f64,
    pub height: f64,
    /// Where each line lies.
    pub boxes: Vec<ResumeBox>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct ResumeBox {
    pub line: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeFile {
    /// Such as `Sam Carter - Maplewood.pdf`.
    pub name: String,
    /// The PDF, as base64.
    pub data: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeLineInput {
    /// The page's id.
    pub id: String,
    pub line: String,
    pub text: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeLineIdInput {
    /// The page's id.
    pub id: String,
    pub line: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeSwapInput {
    /// The page's id.
    pub id: String,
    /// The spare line to put in.
    pub line: String,
    /// The line it takes the place of; fitting decides when absent.
    pub instead: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResumeSayInput {
    /// The page's id.
    pub id: String,
    pub text: String,
}

/// Something several postings wanted and no highlight shows.
#[derive(Debug, Serialize, Type)]
pub(crate) struct ResumeGap {
    pub id: String,
    /// Such as "Automated tests".
    pub name: String,
    pub question: String,
    /// Of the last `of` tailored pages, how many wanted it.
    pub jobs: u32,
    pub of: u32,
}
