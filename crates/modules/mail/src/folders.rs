//! Folders and their sections: two levels, whose ids never change.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::record;

/// A folder, or a section when it has a parent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Folder {
    pub id: String,
    /// Empty for a folder.
    pub parent: String,
    pub name: String,
    /// The sentence that says what belongs in it.
    pub about: String,
    pub icon: String,
    /// `mail`, `bill`, `payment`, `thing`, `code` or `offer`.
    pub form: String,
    pub folded: bool,
    pub hidden: bool,
    pub position: i64,
    /// Where its mail went when it was merged: it is gone from view.
    pub merged: Option<String>,
}

pub(crate) const FORMS: [&str; 6] = ["mail", "bill", "payment", "thing", "code", "offer"];

/// Id, name, icon and sentence of a folder, then id, name, form, folded and sentence of each
/// section.
type Start = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str, &'static str, bool, &'static str)],
);

const START: [Start; 7] = [
    (
        "jobs",
        "Jobs",
        "briefcase",
        "Looking for work and applying for it",
        &[
            (
                "to-do",
                "To do",
                "mail",
                false,
                "A test, a form, a reply or a time a company waits for from me",
            ),
            (
                "applications",
                "Applications",
                "thing",
                false,
                "How my applications stand",
            ),
            (
                "alerts",
                "Alerts",
                "offer",
                true,
                "Lists of jobs that might suit me",
            ),
            (
                "promotions",
                "Promotions",
                "offer",
                true,
                "Courses and services sold to people looking for work",
            ),
            (
                "junk",
                "Junk",
                "offer",
                true,
                "Job mail that is fake or worth nothing",
            ),
        ],
    ),
    (
        "banking",
        "Banking",
        "bank",
        "Banks, cards, bills, payments and investments",
        &[
            (
                "to-pay",
                "To pay",
                "bill",
                false,
                "Bills and payments that are still to be made",
            ),
            (
                "payments",
                "Payments",
                "payment",
                false,
                "Money that was paid or received",
            ),
            (
                "statements",
                "Statements",
                "mail",
                false,
                "Statements and bills already paid",
            ),
            (
                "investments",
                "Investments",
                "mail",
                false,
                "Investments and what they are worth",
            ),
            (
                "offers",
                "Offers",
                "offer",
                true,
                "Loans, cards and other offers",
            ),
        ],
    ),
    (
        "shopping",
        "Shopping",
        "bag",
        "Orders, deliveries and returns",
        &[
            (
                "arriving",
                "Arriving",
                "thing",
                false,
                "Orders on their way",
            ),
            (
                "delivered",
                "Delivered",
                "thing",
                false,
                "Orders that arrived",
            ),
            ("returns", "Returns", "mail", false, "Returns and refunds"),
            (
                "offers",
                "Offers",
                "offer",
                true,
                "Sales and coupons of shops",
            ),
        ],
    ),
    (
        "travel",
        "Travel and tickets",
        "plane",
        "Trips, stays, events and their tickets",
        &[
            (
                "coming",
                "Coming up",
                "mail",
                false,
                "Trips and events still to come",
            ),
            (
                "past",
                "Past",
                "mail",
                false,
                "Trips and events that are over",
            ),
            (
                "offers",
                "Offers",
                "offer",
                true,
                "Fares and stays on offer",
            ),
        ],
    ),
    (
        "accounts",
        "Accounts",
        "key",
        "Sign-ins, codes and notices of my accounts",
        &[
            (
                "signins",
                "Unusual sign-ins",
                "mail",
                false,
                "Sign-ins and changes that may not have been me",
            ),
            (
                "codes",
                "Codes",
                "code",
                false,
                "One-time codes and password resets",
            ),
            (
                "notices",
                "Notices",
                "mail",
                false,
                "Notices about accounts and services I use",
            ),
            (
                "terms",
                "Terms",
                "offer",
                true,
                "Changes to terms and policies",
            ),
        ],
    ),
    (
        "people",
        "People",
        "people",
        "Mail a person wrote to me",
        &[],
    ),
    (
        "reading",
        "Reading",
        "book",
        "Newsletters and things to read",
        &[],
    ),
];

const SOCIAL: Start = (
    "social",
    "Social",
    "chat",
    "Social networks, forums and communities",
    &[],
);

/// Makes the starting folders of an address, once: a removed one does not come back.
pub(crate) fn start(db: &Connection, address: &str) -> rusqlite::Result<()> {
    if record::flag(db, address, "folders")?.is_some() {
        return Ok(());
    }
    for (position, (id, name, icon, about, sections)) in
        (0..).zip(START.into_iter().chain([SOCIAL]))
    {
        put(
            db,
            address,
            &Folder {
                id: id.into(),
                parent: String::new(),
                name: name.into(),
                about: about.into(),
                icon: icon.into(),
                form: "mail".into(),
                folded: false,
                hidden: false,
                position,
                merged: None,
            },
        )?;
        for (position, (section, name, form, folded, about)) in (0..).zip(sections) {
            put(
                db,
                address,
                &Folder {
                    id: format!("{id}/{section}"),
                    parent: id.into(),
                    name: (*name).into(),
                    about: (*about).into(),
                    icon: String::new(),
                    form: (*form).into(),
                    folded: *folded,
                    hidden: false,
                    position,
                    merged: None,
                },
            )?;
        }
    }
    record::set_flag(db, address, "folders", Some("made"))
}

fn folder(r: &Row) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: r.get(0)?,
        parent: r.get(1)?,
        name: r.get(2)?,
        about: r.get(3)?,
        icon: r.get(4)?,
        form: r.get(5)?,
        folded: r.get(6)?,
        hidden: r.get(7)?,
        position: r.get(8)?,
        merged: r.get(9)?,
    })
}

const COLUMNS: &str = "id, parent, name, about, icon, form, folded, hidden, position, merged";

/// Every folder and section, merged ones too, in their order.
pub(crate) fn all(db: &Connection, address: &str) -> rusqlite::Result<Vec<Folder>> {
    let sql = format!("SELECT {COLUMNS} FROM folder WHERE address = ?1 ORDER BY position, rowid");
    let mut statement = db.prepare(&sql)?;
    let found = statement.query_map([address], folder)?;
    found.collect()
}

pub(crate) fn one(db: &Connection, address: &str, id: &str) -> rusqlite::Result<Option<Folder>> {
    let sql = format!("SELECT {COLUMNS} FROM folder WHERE address = ?1 AND id = ?2");
    db.query_row(&sql, [address, id], folder).optional()
}

pub(crate) fn put(db: &Connection, address: &str, f: &Folder) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT OR REPLACE INTO folder (address, {COLUMNS}) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
    );
    db.execute(
        &sql,
        params![
            address, f.id, f.parent, f.name, f.about, f.icon, f.form, f.folded, f.hidden,
            f.position, f.merged
        ],
    )?;
    Ok(())
}

pub(crate) fn remove(db: &Connection, address: &str, id: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM folder WHERE address = ?1 AND id = ?2",
        [address, id],
    )?;
    Ok(())
}

/// Whether a folder has sections, so that mail cannot lie in it directly.
pub(crate) fn has_sections(folders: &[Folder], id: &str) -> bool {
    folders.iter().any(|f| f.parent == id && f.merged.is_none())
}

/// The place a name stands for now: a section, or a folder without sections. A merged one leads to
/// where its mail went. `None` is unsure.
pub(crate) fn place<'a>(folders: &'a [Folder], id: &str) -> Option<&'a str> {
    let mut id = id;
    // A chain of merges cannot be longer than there are folders.
    for _ in 0..=folders.len() {
        let found = folders.iter().find(|f| f.id == id)?;
        match &found.merged {
            Some(next) => id = next,
            None => return (!has_sections(folders, &found.id)).then_some(&found.id),
        }
    }
    None
}
