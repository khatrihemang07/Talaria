//! What crosses the API of folders and records. Moments are the engine's local time.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::record::{Application, MailSaid, Need};
use crate::types::Mailbox;

/// The one large fact of an item.
#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct MailBig {
    pub over: String,
    pub big: String,
    pub under: String,
    /// `ok`, `wait`, `bad` or `none`.
    pub tone: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct MailStep {
    pub name: String,
    pub at: String,
    pub done: bool,
}

/// One row: a conversation, or the conversations of a thing.
// Independent facts about it.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct MailItem {
    pub id: String,
    pub thing: Option<String>,
    pub who: String,
    /// Of the sender, for the icon.
    pub domain: String,
    pub headline: String,
    pub detail: String,
    pub at: String,
    pub unread: bool,
    pub starred: bool,
    pub files: bool,
    /// How many mails are held.
    pub count: u32,
    /// What it still asks of the user.
    pub need: Option<Need>,
    pub amount: Option<String>,
    pub big: Option<MailBig>,
    pub steps: Option<Vec<MailStep>>,
    pub state: String,
    /// Only while it is good.
    pub code: Option<String>,
    /// The section it lies in; none is unsure.
    pub place: Option<String>,
    pub done: bool,
    pub dropped: bool,
    pub unsent: bool,
    pub ignored: bool,
    /// Of a thing: what its mails say of it, label and value.
    pub facts: Vec<(String, String)>,
    /// Of a payment: `out` or `in`; none when it cannot be told.
    pub direction: Option<String>,
    /// A person wrote it, not a company or a list.
    pub person: bool,
}

/// Whether AI reads mail now, and if not, why.
#[derive(Debug, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum MailReading {
    On,
    /// The setting is off.
    Off,
    NoConnection {
        reason: String,
    },
    /// Mail held before it was kept whether each was sent to many waits for its headers.
    WaitingForGmail,
    /// The last request failed; it is tried again.
    Failing {
        reason: String,
    },
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailSorted {
    /// AI has not been let start reading.
    pub not_started: bool,
    /// The user had it on and turned it off.
    pub turned_off: bool,
    /// The user turned it on.
    pub on: bool,
    /// Conversations not read in their newest state.
    pub left: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailSender {
    pub who: String,
    pub domain: String,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailSection {
    pub id: String,
    pub name: String,
    pub about: String,
    pub form: String,
    pub folded: bool,
    pub hidden: bool,
    pub count: u32,
    /// Unread ones.
    pub fresh: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailFolder {
    pub id: String,
    pub name: String,
    pub about: String,
    pub icon: String,
    pub form: String,
    pub folded: bool,
    pub hidden: bool,
    pub count: u32,
    pub fresh: u32,
    /// The headline of its newest.
    pub line: String,
    /// Who wrote this week, at most 6.
    pub senders: Vec<MailSender>,
    pub sections: Vec<MailSection>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailOverview {
    pub mailbox: Mailbox,
    pub sorting: MailSorted,
    pub needs: u32,
    pub folders: Vec<MailFolder>,
    pub reading: MailReading,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailInbox {
    /// Conversations in the inbox, placed nowhere, that AI is still to read; 0 while it does not.
    pub waiting: u32,
    /// The newest 20 of them.
    pub unread_yet: Vec<MailItem>,
    /// The same while AI does not read.
    pub unsorted: u32,
    pub unsorted_yet: Vec<MailItem>,
    /// Hidden folders and sections that hold mail.
    pub hidden: u32,
    /// What was not sent first, then soonest first.
    pub needs: Vec<MailItem>,
    /// What nobody could place, newest first. Before sorting is on: the whole inbox.
    pub unsure: Vec<MailItem>,
    /// How many of `unsure` are not listed.
    pub more: u32,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderInput {
    pub id: String,
    /// A section whose archived ones are given instead of what is still there.
    #[specta(optional)]
    #[serde(default)]
    pub archived: Option<String>,
    /// Gives only this section, further down when `before` is given.
    #[specta(optional)]
    #[serde(default)]
    pub section: Option<String>,
    /// `next` of the page before.
    #[specta(optional)]
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailSectionItems {
    pub id: String,
    pub name: String,
    pub about: String,
    pub form: String,
    pub folded: bool,
    pub items: Vec<MailItem>,
    pub more: u32,
    /// Where the next page begins, when there is more.
    pub next: Option<String>,
    /// How many of it are archived and left out of `items`.
    pub archived: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailFolderView {
    pub id: String,
    pub name: String,
    pub about: String,
    pub sections: Vec<MailSectionItems>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailSearchInput {
    pub text: String,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailSearch {
    pub items: Vec<MailItem>,
    pub more: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailSortingFolder {
    pub id: String,
    pub name: String,
    pub count: u32,
    /// Up to 5 of them.
    pub items: Vec<MailItem>,
}

/// What sorting has used of AI.
#[derive(Debug, Serialize, Type)]
pub(crate) struct MailAiUse {
    pub requests: u32,
    pub usd: Option<f64>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailSorting {
    /// AI has not been let start reading.
    pub not_started: bool,
    /// The user had it on and turned it off.
    pub turned_off: bool,
    pub on: bool,
    pub left: u32,
    pub folders: Vec<MailSortingFolder>,
    /// What was read and nobody could place, the newest 5.
    pub unsure: Vec<MailItem>,
    pub unsure_count: u32,
    /// Senders never sent to AI.
    pub kept: Vec<String>,
    pub ai: MailAiUse,
    pub reading: MailReading,
    /// Mails whose headers have been looked at, of `total` that had to be; both 0 when none.
    pub checked: u32,
    pub total: u32,
    /// By the pace of the requests so far; none until two are done.
    pub minutes_left: Option<u32>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderPreviewInput {
    /// A folder that is there, with a new sentence.
    #[specta(optional)]
    #[serde(default)]
    pub id: Option<String>,
    #[specta(optional)]
    #[serde(default)]
    pub name: String,
    #[specta(optional)]
    #[serde(default)]
    pub about: String,
    #[specta(optional)]
    #[serde(default)]
    pub section: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailPreview {
    pub ready: bool,
    pub items: Vec<MailItem>,
    /// It could not be told: there is no AI to ask.
    pub no_ai: bool,
}

// Independent facts about it.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailRecord {
    pub headline: String,
    pub detail: String,
    pub summary: String,
    /// Label and value.
    pub facts: Vec<(String, String)>,
    pub who: String,
    pub sender: String,
    pub need: Option<Need>,
    pub state: String,
    pub place: Option<String>,
    /// `rule`, `ai`, `user`, or empty.
    pub how: String,
    pub done: bool,
    pub dropped: bool,
    pub reason: String,
    pub ignored: bool,
    pub said: Vec<MailSaid>,
    pub asking: MailAsking,
    /// The company the user is offered to ignore.
    pub offer_ignore: Option<String>,
    pub kept_from_ai: bool,
    /// AI gave up on its newest mail.
    pub unreadable: bool,
    pub application: Option<Application>,
    /// What one would likely ask about it; none for a sender kept from AI.
    pub questions: Vec<String>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailThing {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub who: String,
    pub state: String,
    pub steps: Vec<MailStep>,
    /// Its conversations, oldest first.
    pub conversations: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailIconInput {
    /// Of a sender.
    pub domain: String,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailIcon {
    /// As a `data:` URL; none when there is none.
    pub picture: Option<String>,
}

/// Where the question last asked about a conversation stands.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "state", rename_all = "lowercase")]
pub(crate) enum MailAsking {
    Idle,
    Busy,
    Failed { reason: String },
}

/// Conversations or things; `id` for one, as before, or `ids` for several.
#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailTakeInput {
    #[specta(optional)]
    #[serde(default)]
    pub id: Option<String>,
    #[specta(optional)]
    #[serde(default)]
    pub ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailIdsInput {
    /// Conversations or things, at most 200.
    pub ids: Vec<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailDropInput {
    pub ids: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFlagInput {
    pub ids: Vec<String>,
    pub on: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailSayInput {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailCompanyInput {
    pub company: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailMoveInput {
    pub ids: Vec<String>,
    pub section: String,
    /// These and no others: no correction.
    pub only: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderSaveInput {
    /// The folder to change; none makes one.
    #[specta(optional)]
    #[serde(default)]
    pub id: Option<String>,
    /// Of a new section.
    #[specta(optional)]
    #[serde(default)]
    pub parent: Option<String>,
    pub name: String,
    pub about: String,
    #[specta(optional)]
    #[serde(default)]
    pub form: Option<String>,
    #[specta(optional)]
    #[serde(default)]
    pub icon: Option<String>,
    /// Conversations to move into it.
    #[specta(optional)]
    #[serde(default)]
    pub ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderMergeInput {
    pub from: String,
    pub into: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderOrderInput {
    pub id: String,
    /// None: a folder of its own.
    pub parent: Option<String>,
    /// The one it comes before; none: last.
    pub before: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderHideInput {
    pub id: String,
    pub on: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFolderRemoveInput {
    pub id: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailKeepInput {
    pub address: String,
    pub on: bool,
}
