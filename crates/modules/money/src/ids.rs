//! The ids that cross the API, and the keys the user's choices are kept under. The one place
//! either is written or read.

use std::fmt;

/// What an id names. Written as a letter and the thing's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Id {
    Statement(u64),
    Transaction(u64),
    Account(u64),
    Password(u64),
    /// The place of a new account among those of one stop.
    NewAccount(u64),
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (letter, n) = match self {
            Self::Statement(n) => ('s', n),
            Self::Transaction(n) => ('t', n),
            Self::Account(n) => ('a', n),
            Self::Password(n) => ('w', n),
            Self::NewAccount(n) => ('n', n),
        };
        write!(f, "{letter}{n}")
    }
}

impl Id {
    fn read(text: &str, letter: char) -> Option<u64> {
        text.strip_prefix(letter)?.parse().ok()
    }

    pub fn statement(text: &str) -> Option<u64> {
        Self::read(text, 's')
    }

    pub fn transaction(text: &str) -> Option<u64> {
        Self::read(text, 't')
    }

    pub fn account(text: &str) -> Option<u64> {
        Self::read(text, 'a')
    }

    pub fn password(text: &str) -> Option<u64> {
        Self::read(text, 'w')
    }
}

/// Something the user said, under a key of its own.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Key<'a> {
    /// A category for one transaction alone.
    Transaction(u64),
    /// A payee's category.
    Payee(&'a str),
    /// A payee's name.
    Name(&'a str),
    Note(u64),
    /// A transaction said to be no transfer.
    Apart(u64),
    /// Where a removed category's payees went.
    Moved(&'a str),
    /// An account's name.
    Account(u64),
    /// A group's name, by its id.
    Group(&'a str),
}

impl fmt::Display for Key<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(n) => write!(f, "tx:{n}"),
            Self::Payee(key) => write!(f, "payee:{key}"),
            Self::Name(key) => write!(f, "name:{key}"),
            Self::Note(n) => write!(f, "note:{n}"),
            Self::Apart(n) => write!(f, "apart:{n}"),
            Self::Moved(category) => write!(f, "moved:{category}"),
            Self::Account(n) => write!(f, "account:{n}"),
            Self::Group(id) => write!(f, "group:{id}"),
        }
    }
}

impl<'a> Key<'a> {
    pub fn read(text: &'a str) -> Option<Self> {
        let (kind, rest) = text.split_once(':')?;
        let number = || rest.parse().ok();
        Some(match kind {
            "tx" => Self::Transaction(number()?),
            "payee" => Self::Payee(rest),
            "name" => Self::Name(rest),
            "note" => Self::Note(number()?),
            "apart" => Self::Apart(number()?),
            "moved" => Self::Moved(rest),
            "account" => Self::Account(number()?),
            "group" => Self::Group(rest),
            _ => return None,
        })
    }
}
