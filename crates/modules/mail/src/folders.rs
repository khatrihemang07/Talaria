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
                "something to do for a job: a test, a form, an interview to confirm, a recruiter's personal question",
            ),
            (
                "applications",
                "Applications",
                "thing",
                false,
                "news on an application this person made",
            ),
            (
                "alerts",
                "Alerts",
                "offer",
                true,
                "openings, matches and recommendations sent to many",
            ),
            (
                "promotions",
                "Promotions",
                "offer",
                true,
                "paid plans, courses, profile tips and offers of job sites",
            ),
            (
                "junk",
                "Junk",
                "offer",
                true,
                "pretends to be about an application or work, but sells something or is a fraud",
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
                "a bill, a card due, an EMI due, a payment that failed",
            ),
            (
                "payments",
                "Payments",
                "payment",
                false,
                "a card or account was charged or credited, a receipt for a payment",
            ),
            (
                "statements",
                "Statements",
                "mail",
                false,
                "statements, summaries and documents of an account or card, a bill that was paid",
            ),
            (
                "investments",
                "Investments",
                "mail",
                false,
                "funds, shares, demat, pension: what was bought, holdings, notices",
            ),
            (
                "offers",
                "Offers",
                "offer",
                true,
                "loans, cards, limits and tips a bank or money service promotes",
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
                "an order placed, packed, shipped or out for delivery",
            ),
            (
                "delivered",
                "Delivered",
                "thing",
                false,
                "an order that was delivered or collected",
            ),
            (
                "returns",
                "Returns",
                "mail",
                false,
                "returns, refunds and cancelled orders",
            ),
            (
                "offers",
                "Offers",
                "offer",
                true,
                "sales, coupons, new products, points",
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
                "tickets, bookings and check-in for something still to come",
            ),
            (
                "past",
                "Past",
                "mail",
                false,
                "trips, rides, films and events that are over, with their invoices",
            ),
            (
                "offers",
                "Offers",
                "offer",
                true,
                "fares, deals and events to buy",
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
                "a new sign-in, a new device, access given to an app, a security warning about this person's account",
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
                "news about an account or service this person uses that is not money: storage, settings, changes, exports, confirmations of registration",
            ),
            (
                "terms",
                "Terms",
                "offer",
                true,
                "terms, privacy policies, legal notices",
            ),
        ],
    ),
    (
        "people",
        "People",
        "people",
        "a person writing personally",
        &[],
    ),
    (
        "reading",
        "Reading",
        "book",
        "newsletters, essays, digests and product news to read",
        &[],
    ),
];

const SOCIAL: Start = (
    "social",
    "Social",
    "chat",
    "social networks: invitations, followers, views, posts",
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

/// Whether a place is marked as the one that holds codes. Its safeguards go by the mark.
pub(crate) fn holds_codes(folders: &[Folder], id: &str) -> bool {
    folders.iter().any(|f| f.id == id && f.form == "code")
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
