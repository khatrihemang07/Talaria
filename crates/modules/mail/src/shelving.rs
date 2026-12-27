//! What the user does with folders, companies and how mail is sorted.

use rusqlite::{Connection, params};
use talaria_core::{AppError, Change};

use crate::folders::{self, FORMS, Folder};
use crate::items::{
    MailCompanyInput, MailFolderHideInput, MailFolderMergeInput, MailFolderOrderInput,
    MailFolderRemoveInput, MailFolderSaveInput, MailKeepInput,
};
use crate::run::Run;
use crate::tidy::{self, address};
use crate::undo::{self, Step};
use crate::{actions, read, record};

const NAME: usize = 40;
const ABOUT: usize = 200;
const MOST: usize = 100;
const CODES_STAY: &str = "The codes section stays where it is. It can be renamed and hidden.";

/// Why a change to folders was refused, or that the database failed.
enum No {
    Refused(&'static str),
    Failed(rusqlite::Error),
}

impl From<rusqlite::Error> for No {
    fn from(e: rusqlite::Error) -> Self {
        Self::Failed(e)
    }
}

struct Done {
    title: &'static str,
    message: String,
    detail: String,
}

/// Runs one change in one transaction. A refusal leaves nothing behind.
fn change(
    run: &Run,
    work: impl FnOnce(&Connection, &str, &mut Vec<Step>) -> Result<Done, No>,
) -> Result<Change, AppError> {
    let address = address(run)?;
    let random = actions::random()?;
    let outcome = run.db(|db| {
        let all = db.unchecked_transaction()?;
        folders::start(&all, &address)?;
        let mut steps = Vec::new();
        let done = match work(&all, &address, &mut steps) {
            Ok(done) => done,
            Err(No::Refused(why)) => return Ok(Err(why)),
            Err(No::Failed(e)) => return Err(e),
        };
        let token = undo::keep(&all, &done.detail, None, steps, &random)?;
        all.commit()?;
        Ok(Ok(Change {
            undo: token,
            ..actions::change(&done.message, done.title, done.detail)
        }))
    })?;
    outcome.map_err(AppError::validation)
}

fn done(title: &'static str, detail: &str) -> Done {
    Done {
        title,
        message: format!("{title}."),
        detail: detail.into(),
    }
}

/// A folder that is in view.
fn live(all: &[Folder], id: &str) -> Result<Folder, No> {
    all.iter()
        .find(|f| f.id == id && f.merged.is_none())
        .cloned()
        .ok_or(No::Refused("There is no such folder."))
}

/// Writes a folder, keeping how it was.
fn write(
    db: &Connection,
    address: &str,
    folder: &Folder,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    steps.push(Step::Folder {
        id: folder.id.clone(),
        before: folders::one(db, address, &folder.id)?,
    });
    folders::put(db, address, folder)
}

/// Everything recorded in `from`, and every correction naming it, goes to `into`.
fn carry(
    db: &Connection,
    address: &str,
    from: &str,
    into: &str,
    steps: &mut Vec<Step>,
) -> rusqlite::Result<()> {
    for r in record::all(db, address)? {
        if r.section.as_deref() == Some(from) {
            tidy::put(db, address, &r.thread, into, &r.how, steps)?;
        }
    }
    let mut statement =
        db.prepare("SELECT sender, shape FROM correction WHERE address = ?1 AND section = ?2")?;
    let sorts = statement
        .query_map([address, from], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (sender, shape) in sorts {
        record::set_correction(db, address, &sender, &shape, Some(into))?;
        steps.push(Step::Correction {
            sender,
            shape,
            section: Some(from.into()),
        });
    }
    Ok(())
}

fn slug(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        "folder".into()
    } else {
        slug
    }
}

#[allow(clippy::too_many_lines)] // One refusal after another.
pub(crate) fn save(run: &Run, input: MailFolderSaveInput) -> Result<Change, AppError> {
    let name = input.name.trim().to_string();
    let about = input.about.trim().to_string();
    let ids = input.ids.clone().filter(|ids| !ids.is_empty());
    // Refused before anything is written.
    let choice = ids.map(|ids| tidy::choose(run, &ids)).transpose()?;
    change(run, |db, address, steps| {
        if name.is_empty() || name.chars().count() > NAME {
            return Err(No::Refused("Give it a name of at most 40 characters."));
        }
        if about.chars().count() > ABOUT {
            return Err(No::Refused(
                "Say what belongs in it in at most 200 characters.",
            ));
        }
        if input.form.as_deref().is_some_and(|f| !FORMS.contains(&f)) {
            return Err(No::Refused("There is no such form."));
        }
        let all = folders::all(db, address)?;
        let parent = match &input.id {
            Some(id) => live(&all, id)?.parent,
            None => input.parent.clone().unwrap_or_default(),
        };
        let taken = all.iter().any(|f| {
            f.merged.is_none()
                && f.parent == parent
                && Some(&f.id) != input.id.as_ref()
                && f.name.to_lowercase() == name.to_lowercase()
        });
        if taken {
            return Err(No::Refused("Another one there has that name."));
        }
        // The mark of the codes section can neither be given nor taken.
        let marked = input
            .id
            .as_ref()
            .is_some_and(|id| folders::holds_codes(&all, id));
        if input
            .form
            .as_deref()
            .is_some_and(|f| (f == "code") != marked)
        {
            return Err(No::Refused(CODES_STAY));
        }
        let (folder, title) = if let Some(id) = &input.id {
            let mut folder = live(&all, id)?;
            folder.name.clone_from(&name);
            folder.about.clone_from(&about);
            if let Some(form) = &input.form {
                folder.form.clone_from(form);
            }
            if let Some(icon) = &input.icon {
                folder.icon = icon.chars().take(NAME).collect();
            }
            (folder, "Folder changed")
        } else {
            if all.iter().filter(|f| f.merged.is_none()).count() >= MOST {
                return Err(No::Refused("There are as many folders as there can be."));
            }
            if !parent.is_empty() && !live(&all, &parent)?.parent.is_empty() {
                return Err(No::Refused("A section cannot hold sections."));
            }
            let base = if parent.is_empty() {
                slug(&name)
            } else {
                format!("{parent}/{}", slug(&name))
            };
            let mut id = base.clone();
            let mut n = 1;
            while all.iter().any(|f| f.id == id) {
                n += 1;
                id = format!("{base}-{n}");
            }
            let last = all
                .iter()
                .filter(|f| f.parent == parent)
                .map(|f| f.position);
            let folder = Folder {
                position: last.max().map_or(0, |p| p + 1),
                id,
                parent: parent.clone(),
                name: name.clone(),
                about: about.clone(),
                icon: input
                    .icon
                    .clone()
                    .unwrap_or_default()
                    .chars()
                    .take(NAME)
                    .collect(),
                form: input.form.clone().unwrap_or_else(|| "mail".into()),
                folded: false,
                hidden: false,
                merged: None,
            };
            (folder, "Folder added")
        };
        let first = !folder.parent.is_empty() && !folders::has_sections(&all, &folder.parent);
        write(db, address, &folder, steps)?;
        // What lay in the folder itself goes into its first section.
        if first {
            carry(db, address, &folder.parent, &folder.id, steps)?;
        }
        if let Some(choice) = &choice {
            if folders::has_sections(&all, &folder.id) {
                return Err(No::Refused("Choose one of its sections."));
            }
            for chosen in &choice.chosen {
                tidy::put(db, address, &chosen.thread, &folder.id, "user", steps)?;
            }
        }
        Ok(done(title, &folder.name))
    })
}

pub(crate) fn merge(run: &Run, input: MailFolderMergeInput) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        let all = folders::all(db, address)?;
        let mut from = live(&all, &input.from)?;
        let into = live(&all, &input.into)?;
        if from.id == into.id || into.parent == from.id {
            return Err(No::Refused("A folder cannot be merged into itself."));
        }
        let sections: Vec<Folder> = all
            .iter()
            .filter(|f| f.parent == from.id && f.merged.is_none())
            .cloned()
            .collect();
        if [&from, &into]
            .into_iter()
            .chain(&sections)
            .any(|f| f.form == "code")
        {
            return Err(No::Refused(CODES_STAY));
        }
        if folders::has_sections(&all, &into.id) {
            if sections.is_empty() {
                return Err(No::Refused("Choose one of its sections."));
            }
            // Its sections become sections of the other, under the ids they have.
            let last = all
                .iter()
                .filter(|f| f.parent == into.id)
                .map(|f| f.position);
            let mut position = last.max().unwrap_or(0);
            for mut section in sections {
                position += 1;
                section.parent.clone_from(&into.id);
                section.position = position;
                write(db, address, &section, steps)?;
            }
        } else {
            for mut section in sections {
                carry(db, address, &section.id, &into.id, steps)?;
                section.merged = Some(into.id.clone());
                write(db, address, &section, steps)?;
            }
        }
        carry(db, address, &from.id, &into.id, steps)?;
        let detail = format!("{} into {}", from.name, into.name);
        from.merged = Some(into.id);
        write(db, address, &from, steps)?;
        Ok(done("Folders merged", &detail))
    })
}

pub(crate) fn order(run: &Run, input: MailFolderOrderInput) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        let all = folders::all(db, address)?;
        let mut folder = live(&all, &input.id)?;
        if folder.form == "code" {
            return Err(No::Refused(CODES_STAY));
        }
        let parent = input.parent.clone().unwrap_or_default();
        if !parent.is_empty() {
            let holds = live(&all, &parent)?;
            if !holds.parent.is_empty() || parent == folder.id {
                return Err(No::Refused("A section cannot hold sections."));
            }
            if folders::has_sections(&all, &folder.id) {
                return Err(No::Refused(
                    "A folder with sections cannot become a section.",
                ));
            }
        }
        let first = !parent.is_empty() && !folders::has_sections(&all, &parent);
        folder.parent.clone_from(&parent);
        let mut siblings: Vec<Folder> = all
            .iter()
            .filter(|f| f.parent == parent && f.merged.is_none() && f.id != folder.id)
            .cloned()
            .collect();
        let at = match &input.before {
            Some(before) => siblings
                .iter()
                .position(|f| &f.id == before)
                .ok_or(No::Refused("There is no such folder."))?,
            None => siblings.len(),
        };
        let name = folder.name.clone();
        let id = folder.id.clone();
        siblings.insert(at, folder);
        for (position, mut sibling) in (0..).zip(siblings) {
            if sibling.position != position || sibling.id == id {
                sibling.position = position;
                write(db, address, &sibling, steps)?;
            }
        }
        if first {
            carry(db, address, &parent, &id, steps)?;
        }
        Ok(done("Folder moved", &name))
    })
}

pub(crate) fn hide(run: &Run, input: MailFolderHideInput) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        let mut folder = live(&folders::all(db, address)?, &input.id)?;
        folder.hidden = input.on;
        write(db, address, &folder, steps)?;
        let title = if input.on {
            "Folder hidden"
        } else {
            "Folder shown"
        };
        Ok(done(title, &folder.name))
    })
}

pub(crate) fn remove(run: &Run, input: MailFolderRemoveInput) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        let all = folders::all(db, address)?;
        let folder = all
            .iter()
            .find(|f| f.id == input.id)
            .cloned()
            .ok_or(No::Refused("There is no such folder."))?;
        if folder.form == "code" {
            return Err(No::Refused(CODES_STAY));
        }
        if folder.merged.is_none() {
            let used = record::all(db, address)?
                .iter()
                .any(|r| !r.trashed && r.section.as_deref() == Some(folder.id.as_str()));
            if used || folders::has_sections(&all, &folder.id) {
                return Err(No::Refused("Move what is in it first, or merge it."));
            }
        }
        steps.push(Step::Folder {
            id: folder.id.clone(),
            before: Some(folder.clone()),
        });
        folders::remove(db, address, &folder.id)?;
        Ok(done("Folder removed", &folder.name))
    })
}

fn ignored(
    db: &Connection,
    address: &str,
    company: &str,
) -> rusqlite::Result<Option<(i64, String)>> {
    let mut statement =
        db.prepare("SELECT since, why FROM ignored WHERE address = ?1 AND company = ?2")?;
    let mut rows = statement.query_map([address, company], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.next().transpose()
}

pub(crate) fn ignore(run: &Run, input: MailCompanyInput, on: bool) -> Result<Change, AppError> {
    let now = run.now();
    let company = input.company.trim().to_string();
    change(run, |db, address, steps| {
        if company.is_empty() {
            return Err(No::Refused("Name a company."));
        }
        let key = company.to_lowercase();
        let before = ignored(db, address, &key)?;
        if before.is_some() != on {
            if on {
                db.execute(
                    "INSERT INTO ignored VALUES (?1, ?2, ?3, '')",
                    params![address, key, now],
                )?;
            } else {
                db.execute(
                    "DELETE FROM ignored WHERE address = ?1 AND company = ?2",
                    [address, &key],
                )?;
            }
            steps.push(Step::Ignored {
                company: key,
                before,
            });
        }
        let title = if on {
            "Company ignored"
        } else {
            "Company no longer ignored"
        };
        Ok(done(title, &company))
    })
}

pub(crate) fn keep_from_ai(run: &Run, input: MailKeepInput) -> Result<Change, AppError> {
    let of = input.address.trim().to_lowercase();
    change(run, |db, address, steps| {
        if of.is_empty() {
            return Err(No::Refused("Name a sender."));
        }
        let before = record::quiet(db, address, &of)?;
        if before != input.on {
            undo::quiet(db, address, &of, input.on)?;
            if !input.on {
                read::unread_of(db, address, &of)?;
            }
            steps.push(Step::Quiet {
                address: of.clone(),
                on: before,
            });
        }
        let title = if input.on {
            "Sender kept from AI"
        } else {
            "Sender may go to AI"
        };
        Ok(done(title, &of))
    })
}

pub(crate) fn sorting_on(run: &Run) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        if !record::sorting(db, address)? {
            steps.push(Step::Flag {
                key: "sorting".into(),
                before: record::flag(db, address, "sorting")?,
            });
            record::set_flag(db, address, "sorting", Some("on"))?;
        }
        Ok(done("Sorting turned on", ""))
    })
}

/// The inbox is the plain list again. All that was sorted stays where it is.
pub(crate) fn sorting_off(run: &Run) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        if record::sorting(db, address)? {
            steps.push(Step::Flag {
                key: "sorting".into(),
                before: record::flag(db, address, "sorting")?,
            });
            record::set_flag(db, address, "sorting", Some("off"))?;
        }
        Ok(done("Sorting turned off", ""))
    })
}

/// Lets AI start reading: nothing is sent to it before.
pub(crate) fn sorting_start(run: &Run) -> Result<Change, AppError> {
    change(run, |db, address, steps| {
        if record::flag(db, address, read::STARTED)?.is_none() {
            steps.push(Step::Flag {
                key: read::STARTED.into(),
                before: None,
            });
            record::set_flag(db, address, read::STARTED, Some("yes"))?;
        }
        Ok(done("Started reading mail", ""))
    })
}

/// Has everything the user did not place read once more; `only` for one conversation.
pub(crate) fn read_again(run: &Run, only: Option<&str>) -> Result<Change, AppError> {
    let choice = only
        .map(|id| tidy::choose(run, &[id.to_string()]))
        .transpose()?;
    change(run, |db, address, steps| {
        for mut r in record::all(db, address)? {
            let wanted = match &choice {
                Some(choice) => choice.chosen.iter().any(|c| c.thread == r.thread),
                None => r.how != "user",
            };
            if wanted && !r.mail.is_empty() {
                steps.push(Step::Read {
                    thread: r.thread.clone(),
                    mail: std::mem::take(&mut r.mail),
                    version: r.version,
                });
                r.version = 0;
                record::put(db, address, &r)?;
                // Asked for by the user: it may be sent again.
                record::set_flag(db, address, &format!("sent:{}", r.thread), None)?;
            }
        }
        let detail = choice.as_ref().map_or("", |c| c.about.as_str());
        Ok(done(
            if choice.is_some() {
                "Reading again"
            } else {
                "Sorting again"
            },
            detail,
        ))
    })
}
