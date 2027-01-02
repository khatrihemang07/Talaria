//! What `money.db` holds. Only what the statements printed and what the user chose.

use serde::{Deserialize, Serialize};
use talaria_core::Asker;

use crate::from_mail::File;
use crate::reader::Answer;
use crate::types::{MoneyAccountKind, MoneyBack, MoneyColour, MoneyIcon, MoneySenderState};

/// A thing kept as one row of JSON.
pub(crate) trait Record: Serialize + serde::de::DeserializeOwned + Clone {
    const KIND: &'static str;
    fn key(&self) -> String;
}

macro_rules! record {
    ($type:ty, $kind:literal, $key:ident) => {
        impl Record for $type {
            const KIND: &'static str = $kind;
            fn key(&self) -> String {
                self.$key.to_string()
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    /// Waits to be read, or is being read.
    Waiting,
    Password,
    Account,
    Figures,
    /// It is no statement that can be read. Listed until dismissed.
    Failed,
    Counted,
    /// Left out, or a failure dismissed.
    LeftOut,
    /// Counted once and taken out again.
    Removed,
}

impl State {
    pub fn stop(self) -> bool {
        matches!(self, Self::Password | Self::Account | Self::Figures)
    }
}

/// How a statement stood before something the user did with it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Before {
    pub state: State,
    pub forced: bool,
    pub wrong: bool,
    pub reason: String,
}

/// A file the user added.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Statement {
    pub id: u64,
    pub file: String,
    /// What it is kept as, in the module's `files` folder.
    pub kept: String,
    pub hash: String,
    /// When it was added, `2026-12-26T10:20`.
    pub added: String,
    pub state: State,
    /// Since when it waits for the user.
    pub since: String,
    /// What the reader answered, once it was read.
    pub answer: Option<Answer>,
    /// For each section of the answer, its account, once known.
    #[serde(default)]
    pub accounts: Vec<Option<u64>>,
    /// The user said to count it though its figures do not add up.
    pub forced: bool,
    /// The password typed did not open it.
    pub wrong: bool,
    /// It waited for a password and is being read with one now.
    #[serde(default)]
    pub trying: bool,
    /// Who last asked for something to be done with it, for the entries that follow.
    #[serde(default)]
    pub asker: Option<Asker>,
    pub reason: String,
    /// The user's changes to it that can still be taken back, oldest first.
    #[serde(default)]
    pub acts: Vec<i64>,
}
record!(Statement, "statement", id);

impl Statement {
    pub fn before(&self) -> Before {
        Before {
            state: self.state,
            forced: self.forced,
            wrong: self.wrong,
            reason: self.reason.clone(),
        }
    }

    pub fn restore(&mut self, before: &Before) {
        self.state = before.state;
        self.forced = before.forced;
        self.wrong = before.wrong;
        self.trying = false;
        self.reason.clone_from(&before.reason);
    }

    pub fn payments(&self) -> bool {
        self.answer
            .as_ref()
            .is_some_and(|a| a.kind == Some(crate::reader::Kind::PaymentHistory))
    }

    /// The first and last day it covers.
    pub fn period(&self) -> (Option<String>, Option<String>) {
        let sections = self.answer.iter().flat_map(|a| &a.statements);
        let mut from: Option<&str> = None;
        let mut to: Option<&str> = None;
        for section in sections {
            let (start, end) = covered(section);
            from = [from, start].into_iter().flatten().min();
            to = [to, end].into_iter().flatten().max();
        }
        (from.map(Into::into), to.map(Into::into))
    }
}

/// The days a section covers: its period, else its rows'.
pub(crate) fn covered(section: &crate::reader::Section) -> (Option<&str>, Option<&str>) {
    let dates = || section.transactions.iter().map(|t| t.date.as_str());
    (
        section.period.start.as_deref().or_else(|| dates().min()),
        section.period.end.as_deref().or_else(|| dates().max()),
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Account {
    pub id: u64,
    pub issuer: String,
    pub kind: MoneyAccountKind,
    /// The name it was accepted under.
    pub name: String,
    /// The visible last digits of each way its number was printed.
    pub digits: Vec<String>,
    /// Accepted by the user. Accepting taken back, it stays, unseen, for the transactions it had.
    pub live: bool,
}
record!(Account, "account", id);

/// One way a transaction was printed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Printing {
    pub statement: u64,
    /// Its place in the file: section and row. A file counted again revives its printings.
    pub place: (usize, usize),
    /// Off while its statement is taken out. The transaction keeps its id, and so the user's
    /// choices about it.
    pub live: bool,
    /// From a payment app's export, not a statement.
    #[serde(default)]
    pub app: bool,
    pub date: String,
    pub time: Option<String>,
    pub text: String,
    pub balance: Option<i64>,
    pub reference: Option<String>,
    pub source_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Transaction {
    pub id: u64,
    pub account: u64,
    pub out: bool,
    pub amount: i64,
    pub printings: Vec<Printing>,
}
record!(Transaction, "transaction", id);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Category {
    pub id: String,
    pub name: String,
    pub colour: MoneyColour,
    pub icon: MoneyIcon,
    pub counts: bool,
    pub order: u32,
    /// None on a top category. `counts` of a subcategory is not looked at.
    #[serde(default)]
    pub parent: Option<String>,
}
record!(Category, "category", id);

/// Something the user said, under a key such as `payee:<key>` or `note:<id>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Choice {
    pub key: String,
    pub value: String,
}
record!(Choice, "choice", key);

/// What AI said of a shop, asked once. Kept apart from the user's choices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Guess {
    /// The payee's key.
    pub payee: String,
    /// None where it was not sure, or the user took the guess back.
    pub category: Option<String>,
    /// What it said with medium confidence: offered, never applied.
    #[serde(default)]
    pub suggested: Option<String>,
}
record!(Guess, "guess", payee);

/// An address Mail found that looks like it sends statements, and what the user said of it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Sender {
    /// Whole and lower case: what is asked for.
    pub address: String,
    pub name: String,
    pub mails: u32,
    pub without_file: u32,
    pub from: Option<String>,
    pub to: Option<String>,
    pub subject: String,
    pub state: MoneySenderState,
    pub back: MoneyBack,
    /// When it was last turned on, in seconds.
    pub on_at: i64,
    /// Files fetched in all, and those not yet said in Activity.
    pub fetched: u32,
    pub brought: u32,
    /// Found by a later look for new senders, not by the search for all of them.
    #[serde(default)]
    pub arrived: bool,
    /// The day of the newest mail whose statement file was fetched.
    #[serde(default)]
    pub latest: Option<String>,
}
record!(Sender, "sender", address);

impl Sender {
    /// Its mails that have a file.
    pub fn with_file(&self) -> u32 {
        self.mails.saturating_sub(self.without_file)
    }

    /// Waits for the user's word. One that never sends a file has nothing to be fetched.
    pub fn to_decide(&self) -> bool {
        self.state == MoneySenderState::New && self.with_file() > 0
    }

    /// What Activity calls it: its name, or else the address with long numbers hidden.
    pub fn called(&self) -> String {
        if self.name.is_empty() {
            crate::mask::mask(&self.address, None)
        } else {
            self.name.clone()
        }
    }
}

/// A mail with files still to fetch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Wanted {
    pub id: String,
    pub sender: String,
    pub at: i64,
    pub files: Vec<File>,
}
record!(Wanted, "wanted", id);

/// A mail that is done with.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Looked {
    pub id: String,
    pub sender: String,
}
record!(Looked, "looked", id);

/// A file arriving in parts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Upload {
    pub id: String,
    pub done: bool,
    /// Why the file was refused, said again to a part sent again.
    #[serde(default)]
    pub refused: Option<String>,
}
record!(Upload, "upload", id);

/// What Activity is still to be told of a change made by itself, kept with that change until
/// Activity has it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Pending {
    pub n: i64,
    pub detail: String,
    pub token: String,
    #[serde(default)]
    pub asker: Option<Asker>,
    /// Not a statement counted, but the entry of a password that did not open its file.
    #[serde(default)]
    pub wrong: bool,
}
record!(Pending, "pending", n);
