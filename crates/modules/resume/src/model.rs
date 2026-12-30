//! What `resume.db` keeps. Moments are seconds since 1970.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::types::{
    ResumeEntryKind, ResumeEstimate, ResumeMark, ResumePageState, ResumeStretched,
    ResumeTellingState, ResumeWant,
};

/// A row of the database.
pub(crate) trait Record: Serialize + DeserializeOwned {
    /// Which sort of thing it is. Permanent: undo rows keep it.
    const KIND: &'static str;
    fn id(&self) -> &str;
}

macro_rules! record {
    ($type:ty, $kind:literal) => {
        impl Record for $type {
            const KIND: &'static str = $kind;
            fn id(&self) -> &str {
                &self.id
            }
        }
    };
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub id: String,
    pub kind: ResumeEntryKind,
    pub name: String,
    pub role: String,
    pub place: String,
    /// `2025-08`.
    pub start: Option<String>,
    pub end: Option<String>,
    pub current: bool,
    pub link: String,
    pub repo: Option<String>,
    pub repo_read: Option<i64>,
    /// A repository reading made it: it goes again if nothing of it is kept.
    #[serde(default)]
    pub found: bool,
}
record!(Entry, "entry");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Highlight {
    pub id: String,
    pub entry: String,
    pub title: String,
    pub before: String,
    pub did: String,
    pub with: Vec<String>,
    pub result: String,
    pub details: Vec<String>,
    pub reads_as: String,
    pub question: Option<String>,
    pub estimate: Option<ResumeEstimate>,
    pub mark: ResumeMark,
    /// For an outdated one: what it should say.
    pub suggestion: Option<String>,
    /// Its question was skipped or answered: none is asked again.
    pub asked: bool,
}
record!(Highlight, "highlight");

impl Highlight {
    /// Everything it says that a page may rest on. An estimate counts once accepted.
    pub fn facts(&self) -> String {
        let mut parts = vec![
            self.title.as_str(),
            self.before.as_str(),
            self.did.as_str(),
            self.result.as_str(),
        ];
        parts.extend(self.with.iter().map(String::as_str));
        parts.extend(self.details.iter().map(String::as_str));
        if let Some(estimate) = self.estimate.as_ref().filter(|e| e.accepted) {
            parts.push(&estimate.text);
        }
        parts.join("\n")
    }

    /// Whether a page may be written from it.
    pub fn usable(&self) -> bool {
        self.mark != ResumeMark::Suggested
    }
}

/// One thing changed, as it was and as it became, so that it can be taken back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Delta {
    pub kind: String,
    pub id: String,
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Telling {
    pub id: String,
    pub at: i64,
    pub text: String,
    pub entry: Option<String>,
    pub highlight: Option<String>,
    pub gap: Option<String>,
    /// The repository read with it, as a folder.
    pub repo: Option<String>,
    /// The file that came with it, by name. It is kept in `given/`.
    pub file: Option<String>,
    pub state: ResumeTellingState,
    pub answer: String,
    pub entries: Vec<String>,
    /// Counts the tries, so that an answer to an older one is dropped.
    pub attempt: u32,
    pub changes: Vec<Delta>,
}
record!(Telling, "telling");

/// A kind of role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Kind {
    pub id: String,
    pub name: String,
    pub about: String,
}
record!(Kind, "kind");

/// A skill the user named. Its id is the name as names are compared.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Skill {
    pub id: String,
    pub name: String,
}
record!(Skill, "skill");

/// A stretched skill the user wants on no page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Strike {
    pub id: String,
    pub name: String,
    pub from: String,
    pub why: String,
}
record!(Strike, "strike");

/// A gap dismissed or answered: it never returns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Dismissed {
    pub id: String,
}
record!(Dismissed, "dismissed");

/// The wording the user gave a line. Its id is the first highlight's that the line rests on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Preferred {
    pub id: String,
    pub text: String,
    /// All that the line rests on, where that is more than one.
    #[serde(default)]
    pub highlights: Vec<String>,
}
record!(Preferred, "preferred");

impl Preferred {
    /// The highlights the line rests on.
    pub fn rests_on(&self) -> &[String] {
        if self.highlights.is_empty() {
            std::slice::from_ref(&self.id)
        } else {
            &self.highlights
        }
    }

    pub fn covers(&self, highlight: &str) -> bool {
        self.rests_on().iter().any(|h| h == highlight)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Page {
    pub id: String,
    /// The kind of role, for a general one.
    pub kind: Option<String>,
    /// The job another module asked for it.
    pub job: Option<String>,
    pub name: String,
    pub company: String,
    pub posting: Option<String>,
    pub state: ResumePageState,
    pub note: String,
    /// When it was made; when it was asked for, until then.
    pub made: i64,
    pub taken: bool,
    pub attempt: u32,
    pub content: Option<Content>,
    pub change: Option<Proposal>,
    /// The token of the Activity entry to reword once it is made.
    #[serde(default)]
    pub undo: Option<String>,
}
record!(Page, "page");

impl Page {
    /// A page asked for and not made yet.
    pub fn new(id: String, name: String, now: i64) -> Self {
        Self {
            id,
            kind: None,
            job: None,
            name,
            company: String::new(),
            posting: None,
            state: ResumePageState::Making,
            note: String::new(),
            made: now,
            taken: false,
            attempt: 0,
            content: None,
            change: None,
            undo: None,
        }
    }
}

/// The ids of the two lines that are no highlight's.
pub(crate) const HEADLINE: &str = "headline";
pub(crate) const SUMMARY: &str = "summary";

/// What was made. It holds all it takes to draw the page again: a page is a record.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Content {
    pub name: String,
    /// Text and address of each.
    pub contacts: Vec<(String, Option<String>)>,
    pub sections: Vec<Part>,
    /// The headline has the id `headline` and stands in no section's block on the sheet.
    pub lines: Vec<Written>,
    /// The lines on the page, and which wording of each.
    pub shown: Vec<(String, usize)>,
    pub wants: Vec<ResumeWant>,
    pub stretched: Vec<ResumeStretched>,
    /// Stretched skills struck since it was made: no longer on it, and still listed beside it so
    /// that they can be allowed again.
    #[serde(default)]
    pub struck: Vec<ResumeStretched>,
    pub remarks: Vec<String>,
    pub gaps: Vec<Gap>,
    /// A mark of the highlights and entries it was written from.
    pub print: String,
    /// The headline where the written one may not stand: their own title, or latest role.
    #[serde(default)]
    pub fallback: String,
    /// The wanted names of tools and the like, which no change may bring in unshown.
    #[serde(default)]
    pub named: Vec<String>,
    /// While it is made: the line or row said to show each want, by the want's place.
    #[serde(skip)]
    pub shown_by: Vec<Option<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Part {
    pub title: String,
    pub blocks: Vec<Group>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Group {
    pub head: Option<Heading>,
    /// The entry it is for, when it is one.
    pub entry: Option<String>,
    /// A job's: its best line stays.
    pub must: bool,
    /// The job they are in.
    #[serde(default)]
    pub current: bool,
    /// A degree's or an award's: it stays without a line.
    #[serde(default)]
    pub stays: bool,
    /// Ids of the lines that may stand in it, in order.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Heading {
    pub name: String,
    pub about: String,
    pub right: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
// Separate things that are each so or not.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Written {
    pub id: String,
    /// The entry it stands under, by name.
    pub under: String,
    pub entry: Option<String>,
    /// The first highlight it was written from, and the titles of all of them.
    pub highlight: Option<String>,
    pub title: Option<String>,
    /// All the highlights it rests on. Lines stored before have only `highlight`.
    #[serde(default)]
    pub highlights: Vec<String>,
    /// Longest first.
    pub wordings: Vec<String>,
    /// Its place in the order of the page's lines: 0 is kept longest.
    pub rank: u32,
    /// The user wrote or chose it.
    pub pinned: bool,
    /// Fitting must keep it: the headline, the summary and the rows of skills.
    pub kept: bool,
    /// Taken out: only offered to be put back.
    pub out: bool,
    /// The user took it out, so it is not offered as one that did not fit.
    #[serde(default)]
    pub removed: bool,
    pub bullet: bool,
}

impl Written {
    /// The highlights it rests on, the first one first.
    pub fn rests_on(&self) -> &[String] {
        if self.highlights.is_empty() {
            self.highlight.as_slice()
        } else {
            &self.highlights
        }
    }

    /// The line of what was used at an entry, under its head.
    pub fn is_tools(&self) -> bool {
        self.highlight.is_none()
            && self
                .entry
                .as_deref()
                .is_some_and(|e| tools_id(e) == self.id)
    }
}

/// The id of an entry's line of what was used there.
pub(crate) fn tools_id(entry: &str) -> String {
    format!("t{entry}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Gap {
    pub name: String,
    pub question: String,
}

/// A change asked for in words.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Proposal {
    pub asked: String,
    pub working: bool,
    pub failed: Option<String>,
    pub edits: Vec<Edit>,
    /// What was asked for and could not come in.
    #[serde(default)]
    pub note: Option<String>,
    /// Stretched skills the change brings.
    #[serde(default)]
    pub stretched: Vec<ResumeStretched>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Edit {
    /// The line changed, or absent for a new one.
    pub line: Option<String>,
    /// The highlight of a new one.
    pub highlight: Option<String>,
    /// Absent to take the line out.
    pub text: Option<String>,
    /// Where a new one goes, should its entry not be on the page.
    #[serde(default)]
    pub added: Option<Added>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Added {
    /// The heading of the section.
    pub section: String,
    /// The entry's group, with no line in it yet.
    pub group: Group,
    pub under: String,
    pub title: String,
    /// The entry's line of what was used.
    #[serde(default)]
    pub tools: Option<String>,
}

/// About the user. There is one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct About {
    pub id: String,
    pub name: String,
    pub title: String,
    pub place: String,
    pub email: String,
    pub phone: String,
    pub links: Vec<String>,
}
record!(About, "about");

/// Whether it reads as `2025-08`, or as `2025` where only the year is known.
pub(crate) fn is_date(value: &str) -> bool {
    let (year, month) = value.split_once('-').unwrap_or((value, "01"));
    let digits =
        |text: &str, count| text.len() == count && text.bytes().all(|b| b.is_ascii_digit());
    digits(year, 4) && digits(month, 2) && matches!(month.parse::<u8>(), Ok(1..=12))
}
