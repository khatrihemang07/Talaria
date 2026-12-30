//! The page: how it is drawn, and how lines are chosen so that it is full. It knows nothing of
//! highlights, AI or storage, and touches neither disk nor network.
//!
//! Text may hold `**bold**`; every other character is shown as it is, except that runs of white
//! space and control characters become one space. The bundled fonts cover Latin and Devanagari;
//! emoji and other scripts show as empty boxes.
//!
//! The page is typeset by Typst from one built-in template (ADR 0012). The user's words reach it
//! as data, never as markup.

mod data;
mod fit;
mod page;
mod world;

pub use fit::{Fitted, fit, fit_in_look};
pub(crate) use fit::{PROJECTS, placed};
pub(crate) use page::rows;
pub use page::{Drawn, draw};

/// What stands on the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    /// The user's name.
    pub name: String,
    /// Under the name.
    pub headline: String,
    /// Such as an address, a phone number and links, in order.
    pub contacts: Vec<Contact>,
    /// In the order shown. An empty one is not drawn.
    pub sections: Vec<Section>,
}

/// One way to reach the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contact {
    /// As shown, such as `github.com/sam`.
    pub text: String,
    /// Where it leads, such as `mailto:sam@example.com`.
    pub url: Option<String>,
}

/// A headed part of the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Section {
    /// Its heading.
    pub title: String,
    /// What it holds.
    pub blocks: Vec<Block>,
}

/// One entry, or a group of plain lines such as the skills.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    /// Its first row; absent for plain lines.
    pub head: Option<Head>,
    /// The head stays even when none of its lines has room, as a degree does.
    pub stays: bool,
    /// It is a project: the two best ranked keep a line, and one shows three at most.
    pub project: bool,
    /// It is a job: its best line stays.
    pub job: bool,
    /// A line under the head, such as what was used there: on the page while the block has a
    /// line, and gone with the last one.
    pub tools: Option<Line>,
    /// Its lines.
    pub lines: Vec<Line>,
}

/// An entry's first row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Head {
    /// Shown bold, such as the employer.
    pub name: String,
    /// After it, such as the role and place.
    pub about: String,
    /// At the right edge, such as the dates.
    pub right: String,
    /// Where the name leads.
    pub url: Option<String>,
}

/// One line, which may take more than one row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    /// To find it again in [`Drawn::lines`].
    pub id: String,
    /// Its text.
    pub text: String,
    /// With a bullet in front.
    pub bullet: bool,
}

/// A line that may be used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    /// Of the line: each choice has its own.
    pub id: String,
    /// The section and block it belongs to, by their places in the sheet.
    pub place: (usize, usize),
    /// Wordings that say the same, longest first. At least one.
    pub wordings: Vec<String>,
    /// Its place in the order of the page's lines: 0 is kept longest.
    pub rank: u32,
    /// It must be on the page, whatever its rank.
    pub pinned: bool,
    /// With a bullet in front.
    pub bullet: bool,
}

/// Where a line lies on the page, in points from the top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The line's id.
    pub id: String,
    /// The page, from 0.
    pub page: usize,
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
    /// How many rows it takes.
    pub rows: usize,
    /// How much of the width its last row uses, from 0 to 1.
    pub last_row: f64,
}

/// Why a page could not be drawn. For the log and an error's `details`, not for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperError(pub String);
