//! The seam between Mail and a mailbox: Gmail, or the invented one of the Sandbox.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use talaria_core::AppError;

use crate::statements::{Found, Wanted};
use crate::types::MailPerson;

/// Why a call to the mailbox did not work. No variant carries text from Google.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It could not be reached, or the answer was lost.
    Offline,
    /// It asks to be tried later: 5xx.
    Busy,
    /// More was asked in a minute than it allows.
    TooFast,
    /// The Gmail API is not turned on in the user's project: to be waited out.
    ApiOff,
    /// It said no.
    Refused(u16),
    /// The sign-in is no longer accepted.
    SignedOut,
}

impl Fault {
    /// Whether trying again later may work.
    pub fn passes(self) -> bool {
        matches!(
            self,
            Self::Offline | Self::Busy | Self::TooFast | Self::ApiOff
        )
    }

    /// For the user.
    pub fn reason(self) -> &'static str {
        match self {
            Self::Offline => "Google could not be reached.",
            Self::Busy => "Google is busy.",
            Self::TooFast => "Google asked Talaria to slow down.",
            Self::ApiOff => {
                "The Gmail API is off in your Google project. Turn it on there, wait a minute."
            }
            Self::Refused(_) => "Google did not accept the request.",
            Self::SignedOut => "Google no longer accepts the sign-in. Connect again.",
        }
    }
}

/// One mail, as held.
#[derive(Debug, Clone)]
pub(crate) struct Letter {
    pub id: String,
    pub thread: String,
    /// Milliseconds since 1970.
    pub at: i64,
    pub labels: Vec<String>,
    pub head: Head,
    pub body: Body,
}

/// Everything about a mail a list needs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Head {
    pub from: MailPerson,
    pub to: Vec<MailPerson>,
    pub cc: Vec<MailPerson>,
    pub reply_to: Vec<MailPerson>,
    pub subject: String,
    pub snippet: String,
    /// The `Message-ID` header.
    pub message_id: String,
    /// The `Message-ID` Talaria gave it, kept in a header of ours should Gmail replace it.
    #[serde(default)]
    pub ours: String,
    pub references: String,
    pub files: Vec<Part>,
    /// Sent to many: `List-Unsubscribe` or a bulk `Precedence`.
    #[serde(default)]
    pub bulk: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Body {
    pub text: String,
    pub html: Option<String>,
}

/// A part of a mail that is not its text.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Part {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: u32,
    /// What to ask Gmail for.
    pub attachment: Option<String>,
    /// The content, base64url, when the mail came with it.
    pub data: Option<String>,
    /// Its `Content-ID`.
    pub cid: Option<String>,
    /// Shown within the text, so not listed as a file.
    pub inline: bool,
}

impl Letter {
    /// The words the user sees: of the HTML when there is one, not of a text part that may say
    /// something else.
    pub fn said(&self) -> String {
        match &self.body.html {
            Some(source) => crate::html::text_of(source),
            None => self.body.text.clone(),
        }
    }

    pub fn has(&self, label: &str) -> bool {
        self.labels.iter().any(|l| l == label)
    }

    pub fn mine(&self, address: &str) -> bool {
        self.has("SENT") || self.head.from.address.eq_ignore_ascii_case(address)
    }
}

/// A mail as it arrived, read for another module and not held.
#[derive(Debug, Clone, Default)]
pub(crate) struct Arrived {
    pub id: String,
    /// When Gmail received it, in milliseconds since 1970.
    pub at: i64,
    /// The `From` header as shown: a name and an address.
    pub from: String,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
}

/// What changed since a point in the history.
pub(crate) struct History {
    pub threads: Vec<String>,
    pub now: String,
}

/// A sign-in under way. It returns the address, or why not; `None` when it was given up.
pub(crate) type SignIn = Box<dyn FnOnce(&AtomicBool) -> Result<String, Option<String>> + Send>;

pub(crate) trait Service: Send + Sync {
    /// The signed-in address.
    fn address(&self) -> Option<String>;
    /// Checks what was typed and starts signing in. `known` is the address already held.
    fn sign_in(self: Arc<Self>, client: &str, known: Option<String>) -> Result<SignIn, AppError>;
    /// Forgets the sign-in here. Nothing is revoked at Google.
    fn sign_out(&self);
    /// Where the history stands.
    fn now(&self) -> Result<String, Fault>;
    /// How long loading should wait before it asks for another conversation.
    fn room(&self) -> Duration {
        Duration::ZERO
    }
    /// A page of the conversations of the last 30 days, and the next page.
    fn list(&self, page: Option<&str>) -> Result<(Vec<String>, Option<String>), Fault>;
    /// Whether a mail was sent to many, by its headers alone; `None` when there is none.
    fn bulk(&self, id: &str) -> Result<Option<bool>, Fault>;
    /// A whole conversation, without drafts, spam and trash; `None` when there is none.
    fn thread(&self, id: &str) -> Result<Option<Vec<Letter>>, Fault>;
    /// `None` when the history that far back is gone.
    fn history(&self, since: &str) -> Result<Option<History>, Fault>;
    fn label_thread(&self, id: &str, add: &[&str], remove: &[&str]) -> Result<(), Fault>;
    /// Adds and takes labels on at most 1,000 mails at once.
    fn label_mails(&self, mails: &[String], add: &[&str], remove: &[&str]) -> Result<(), Fault>;
    /// Moves a conversation to the trash.
    fn trash(&self, thread: &str) -> Result<(), Fault>;
    /// Takes a conversation out of the trash.
    fn untrash(&self, thread: &str) -> Result<(), Fault>;
    /// The newest mails received from `since` on, in milliseconds, in the inbox or in spam, or
    /// archived: at most `most`, with who and what about but not their words. Nothing is marked
    /// or changed.
    fn recent(&self, since: i64, most: usize) -> Result<Vec<Arrived>, Fault>;
    /// One such mail, whole. `None` when there is none of this id, or it was never received: a
    /// draft, a sent mail or what is in the trash.
    fn arrived(&self, id: &str) -> Result<Option<Arrived>, Fault>;
    /// The name its mails are from, as read when signing in; empty when there is none.
    fn name(&self) -> String;
    /// Keeps a mail as a draft, giving the draft's id and its conversation's.
    fn draft_create(&self, raw: &[u8], thread: Option<&str>) -> Result<(String, String), Fault>;
    /// The draft of a mail of ours, by its `Message-ID`, and its conversation.
    fn draft_find(
        &self,
        message_id: &str,
        thread: Option<&str>,
    ) -> Result<Option<(String, String)>, Fault>;
    /// Sends a draft, which deletes it: the mail's id and conversation. `None` when there is no
    /// such draft.
    fn draft_send(&self, draft: &str) -> Result<Option<(String, String)>, Fault>;
    fn draft_delete(&self, draft: &str) -> Result<(), Fault>;
    /// Our mail among the sent ones, by its `Message-ID`: in `thread`, or among the newest when
    /// that is not known. Its id and conversation.
    fn find_sent(
        &self,
        message_id: &str,
        thread: Option<&str>,
    ) -> Result<Option<(String, String)>, Fault>;
    /// The content of a part.
    fn part(&self, message: &str, part: &Part) -> Result<Vec<u8>, Fault>;
    /// The content of a web image of a local mailbox, which never goes to the web.
    fn image(&self, url: &str) -> Option<Vec<u8>> {
        let _ = url;
        None
    }
    /// Whether nothing of it goes over a network, so it may be read at once.
    fn local(&self) -> bool {
        false
    }
    /// Starts the invented mailbox over.
    fn reset(&self) {}
    /// How long until `units` of Gmail's may be spent by what can wait.
    fn room_for(&self, units: u32) -> Duration {
        let _ = units;
        Duration::ZERO
    }
    /// A page of the ids of the mails a search for statements finds in the whole mailbox, newest
    /// first, and the next page.
    fn statement_ids(
        &self,
        wanted: &Wanted,
        page: Option<&str>,
    ) -> Result<(Vec<String>, Option<String>), Fault>;
    /// One mail by its headers, or whole; `None` when there is none of this id.
    fn statement_mail(&self, id: &str, whole: bool) -> Result<Option<Found>, Fault>;
    /// The content of a part of such a mail that did not come with it.
    fn statement_file(&self, mail: &str, part: &Part) -> Result<Vec<u8>, Fault> {
        self.part(mail, part)
    }
}
