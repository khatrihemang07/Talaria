//! What crosses the API. `make bindings` turns this into `ui/src/modules/mail/types.ts`.
//! Moments are the engine's local time, `2026-12-26T09:42`. Ids are opaque.

use serde::{Deserialize, Serialize};
use specta::{Type, Types};

use crate::items::{
    MailCompanyInput, MailDropInput, MailFlagInput, MailFolderHideInput, MailFolderInput,
    MailFolderMergeInput, MailFolderOrderInput, MailFolderPreviewInput, MailFolderRemoveInput,
    MailFolderSaveInput, MailFolderView, MailIdsInput, MailInbox, MailItem, MailKeepInput,
    MailMoveInput, MailOverview, MailPreview, MailRecord, MailSayInput, MailSearch,
    MailSearchInput, MailSorting, MailTakeInput, MailThing,
};

/// Query names, inputs and results.
pub const QUERIES: &[(&str, &str, &str)] = &[
    ("overview", "null", "MailOverview"),
    ("inbox", "null", "MailInbox"),
    ("folder", "MailFolderInput", "MailFolderView"),
    ("list", "MailListInput", "MailList"),
    ("search", "MailSearchInput", "MailSearch"),
    ("sorting", "null", "MailSorting"),
    ("folder_preview", "MailFolderPreviewInput", "MailPreview"),
    ("conversation", "MailIdInput", "MailConversation"),
    ("file_part", "MailFilePartInput", "MailFilePart"),
];

/// Action names and inputs.
pub const ACTS: &[(&str, &str)] = &[
    ("opened", "MailIdInput"),
    ("done", "MailIdsInput"),
    ("drop", "MailDropInput"),
    ("reopen", "MailIdsInput"),
    ("archive", "MailTakeInput"),
    ("to_inbox", "MailTakeInput"),
    ("trash", "MailIdsInput"),
    ("restore", "MailIdsInput"),
    ("star", "MailFlagInput"),
    ("unread", "MailFlagInput"),
    ("say", "MailSayInput"),
    ("ignore", "MailCompanyInput"),
    ("unignore", "MailCompanyInput"),
    ("move", "MailMoveInput"),
    ("folder_save", "MailFolderSaveInput"),
    ("folder_merge", "MailFolderMergeInput"),
    ("folder_order", "MailFolderOrderInput"),
    ("folder_hide", "MailFolderHideInput"),
    ("folder_remove", "MailFolderRemoveInput"),
    ("sorting_on", "null"),
    ("sorting_off", "null"),
    ("sorting_start", "null"),
    ("sorting_again", "null"),
    ("keep_from_ai", "MailKeepInput"),
    ("read_again", "MailIdInput"),
    ("reply", "MailReplyInput"),
    ("send", "MailSendInput"),
    ("send_again", "MailIdInput"),
    ("discard_unsent", "MailIdInput"),
    ("write_reply", "MailWriteReplyInput"),
    ("stop_writing", "MailIdInput"),
    ("file_get", "MailFileInput"),
    ("file_save", "MailFileInput"),
    ("check_now", "null"),
    ("connect", "MailConnectInput"),
    ("connect_cancel", "null"),
    ("disconnect", "null"),
];

/// Registers every type.
pub fn types(types: Types) -> Types {
    types
        .register::<MailOverview>()
        .register::<MailInbox>()
        .register::<MailFolderInput>()
        .register::<MailFolderView>()
        .register::<MailSearchInput>()
        .register::<MailSearch>()
        .register::<MailSorting>()
        .register::<MailFolderPreviewInput>()
        .register::<MailPreview>()
        .register::<MailTakeInput>()
        .register::<MailIdsInput>()
        .register::<MailDropInput>()
        .register::<MailFlagInput>()
        .register::<MailSayInput>()
        .register::<MailCompanyInput>()
        .register::<MailMoveInput>()
        .register::<MailFolderSaveInput>()
        .register::<MailFolderMergeInput>()
        .register::<MailFolderOrderInput>()
        .register::<MailFolderHideInput>()
        .register::<MailFolderRemoveInput>()
        .register::<MailKeepInput>()
        .register::<MailListInput>()
        .register::<MailList>()
        .register::<MailIdInput>()
        .register::<MailConversation>()
        .register::<MailFilePartInput>()
        .register::<MailFilePart>()
        .register::<MailReplyInput>()
        .register::<MailSendInput>()
        .register::<MailWriteReplyInput>()
        .register::<MailFileInput>()
        .register::<MailConnectInput>()
}

/// Which conversations a list holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MailFilter {
    #[default]
    Inbox,
    Unread,
    All,
}

/// Which conversations a list of items holds, by time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MailPlace {
    All,
    Unread,
    Starred,
    Sent,
    /// In the inbox, placed nowhere, and still to be read by AI.
    Waiting,
    /// The same while AI does not read.
    Unsorted,
    /// In the inbox, read, and placed nowhere.
    Unsure,
}

impl MailPlace {
    pub fn word(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Unread => "unread",
            Self::Starred => "starred",
            Self::Sent => "sent",
            Self::Waiting => "waiting",
            Self::Unsorted => "unsorted",
            Self::Unsure => "unsure",
        }
    }
}

#[derive(Debug, Default, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailListInput {
    /// Gives `rows`.
    #[specta(optional)]
    #[serde(default)]
    pub filter: MailFilter,
    /// Gives `items` instead.
    #[specta(optional)]
    #[serde(default)]
    pub place: Option<MailPlace>,
    /// `next` of the page before.
    #[specta(optional)]
    #[serde(default)]
    pub before: Option<String>,
}

/// How the mailbox stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum MailboxState {
    /// No Google account yet. `reason` says why the last try to connect one did not work.
    Disconnected {
        reason: Option<String>,
    },
    /// Waiting for the user to finish in the browser on the engine.
    Connecting,
    /// The first load: nothing is complete yet. `reason` says why it is not getting on.
    Loading {
        have: u32,
        reason: Option<String>,
    },
    Ready,
    /// The last check failed; what is shown is from `checked_at`.
    Behind {
        reason: String,
    },
    /// Google no longer accepts the sign-in.
    SignedOut {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mailbox {
    pub address: Option<String>,
    pub status: MailboxState,
    pub checked_at: Option<String>,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailList {
    pub mailbox: Mailbox,
    /// Unread conversations in the inbox, whatever the filter.
    pub unread: u32,
    /// Newest first, 50 to a page.
    pub rows: Vec<MailRow>,
    /// Only for a `place`.
    #[specta(optional)]
    pub items: Vec<MailItem>,
    pub next: Option<String>,
}

// Independent facts about one conversation.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailRow {
    pub id: String,
    /// Names of who takes part, without the user unless nobody else does.
    pub who: String,
    pub subject: String,
    pub snippet: String,
    pub at: String,
    pub unread: bool,
    pub in_inbox: bool,
    /// How many mails it holds.
    pub count: u32,
    pub files: bool,
    /// A mail of the user's in it could not be sent.
    pub unsent: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) struct MailPerson {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailConversation {
    pub id: String,
    pub subject: String,
    pub unread: bool,
    pub in_inbox: bool,
    /// Oldest first.
    pub messages: Vec<MailMessage>,
    /// Who a reply goes to.
    pub reply_to: Vec<MailPerson>,
    /// Who a reply to all goes to; the same as `reply_to` when nobody else takes part.
    pub reply_all: Vec<MailPerson>,
    pub writing: MailWriting,
    /// The last reply AI wrote.
    pub written: Option<MailWritten>,
    /// The mailbox's page for it in Gmail.
    pub gmail_url: String,
    /// What is recorded of it, once sorting is on.
    #[specta(optional)]
    pub record: Option<MailRecord>,
    #[specta(optional)]
    pub thing: Option<MailThing>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MailMessage {
    pub id: String,
    pub from: MailPerson,
    pub to: Vec<MailPerson>,
    pub cc: Vec<MailPerson>,
    pub at: String,
    /// The user wrote it.
    pub mine: bool,
    pub snippet: String,
    /// Plain text, always there: made from the HTML when the mail has none.
    pub text: String,
    /// A whole document for a frame without scripts. It loads nothing from outside.
    pub html: Option<String>,
    pub images: MailImages,
    pub files: Vec<MailFile>,
    pub delivery: MailDelivery,
}

/// Images that live on the web. The engine fetches them; the document then holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MailImages {
    /// It has none.
    None,
    Loading,
    Loaded,
    /// Some could not be fetched.
    Partly,
}

/// Where a mail of the user's stands. Received mail is `sent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum MailDelivery {
    Sent,
    /// It can still be undone.
    Waiting,
    /// It is being tried now.
    Sending,
    /// It goes by itself once what `reason` says is over.
    Queued {
        reason: String,
    },
    /// Taken back: not sent and not going to be, until `send_again` or `discard_unsent`.
    Held,
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct MailFile {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: u32,
    pub state: MailFileState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum MailFileState {
    /// Only in Gmail.
    Remote,
    Fetching,
    /// The engine holds it: `file_part` can read it.
    Here,
    /// Saved on the engine, in `Documents/Talaria`, under this name.
    Saved {
        name: String,
    },
    Failed {
        reason: String,
    },
}

/// Where a reply written by AI stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum MailWriting {
    /// Mail has no AI to ask.
    Off,
    Ready,
    Busy,
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Type)]
pub(crate) struct MailWritten {
    /// Grows with each reply asked for, so that a new one can be told from the last.
    pub number: u32,
    pub tone: MailTone,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MailTone {
    Brief,
    Neutral,
    Warm,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailIdInput {
    /// A conversation's id; for `send_again` and `discard_unsent`, the mail's.
    pub id: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailReplyInput {
    pub id: String,
    pub text: String,
    /// Reply to everyone in the conversation.
    pub all: bool,
    /// The addresses the user was shown. The reply is refused if it would go to others.
    pub to: Vec<String>,
    /// The number of the AI reply this text began as.
    pub written: Option<u32>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailSendInput {
    /// One or more addresses, separated by commas.
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailWriteReplyInput {
    pub id: String,
    pub tone: MailTone,
    /// What the reply should say, in the user's words. May be empty.
    pub instruction: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFileInput {
    /// The mail's id.
    pub message: String,
    pub file: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailFilePartInput {
    pub message: String,
    pub file: String,
    pub offset: u32,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct MailFilePart {
    /// Up to 4 MB, as base64.
    pub data: String,
    /// Where the next part begins; none after the last.
    pub next: Option<u32>,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MailConnectInput {
    /// The text of the client file downloaded from Google.
    pub client: String,
}
