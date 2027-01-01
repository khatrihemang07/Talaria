//! The actions about payees, categories, notes, accounts and passwords.

use talaria_core::{AppError, Change, ItemRef};

use crate::book::{Book, UNSORTED, groups, handle};
use crate::count;
use crate::derive::Way;
use crate::ids::{Id, Key};
use crate::mask::mask;
use crate::model::Category;
use crate::passwords::{self, Password};
use crate::run::{Run, try_again};
use crate::text::clean;
use crate::types::{
    MoneyCategoriseInput, MoneyCategoryInput, MoneyCategoryRemoveInput, MoneyNoteInput,
    MoneyPasswordSaveInput, MoneyPlaceInput, MoneyRenameInput,
};
use crate::undo::Changes;

const SAME_NAME: &str = "That is already its name.";

fn gone() -> AppError {
    AppError::not_found("That transaction is not here any more.")
}

fn chosen<'a>(book: &'a Book, category: &str) -> Result<&'a str, AppError> {
    book.category(category)
        .filter(|c| c.id != UNSORTED)
        .map(|c| c.name.as_str())
        .ok_or_else(|| AppError::validation("Choose a category."))
}

/// Runs a change of choices and gives it its token.
fn change(
    run: &Run,
    work: impl FnOnce(&Book, &mut Changes) -> Result<Change, AppError>,
) -> Result<Change, AppError> {
    run.with(|inner| {
        let book = inner.book();
        let (change, words) = inner.store.atomic(|store| {
            let mut changes = Changes::new(store);
            let mut change = work(&book, &mut changes)?;
            let words = changes.words.take();
            change.undo = changes.token()?;
            Ok((change, words))
        })?;
        if let Some(words) = words {
            passwords::keep(&run.dir, &words)?;
        }
        Ok(change)
    })
}

/// The id the interface opens a payee by; a payment goes by its own.
fn payee_item(key: &str) -> String {
    format!("payee:{}", handle(key))
}

fn said(message: &str, title: &str, detail: String, item: Option<String>) -> Change {
    Change {
        message: message.into(),
        undo: None,
        title: title.into(),
        detail,
        item: item.map(|id| ItemRef::new("money", &id)),
    }
}

pub(crate) fn categorise(run: &Run, input: MoneyCategoriseInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let category = chosen(book, &input.category)?.to_string();
        if input.ids.is_empty() || input.ids.len() > 1000 {
            return Err(AppError::validation("Choose what to change."));
        }
        let mut items = Vec::new();
        for id in &input.ids {
            let item = Id::transaction(id)
                .and_then(|n| book.item(n))
                .ok_or_else(gone)?;
            if !matches!(item.line.way, Way::Out | Way::Refund) {
                return Err(AppError::validation(
                    "Money in and transfers have no category.",
                ));
            }
            items.push(item);
        }
        let mut payees: Vec<&str> = items
            .iter()
            .filter_map(|i| i.line.payee.as_deref())
            .collect();
        payees.sort_unstable();
        payees.dedup();
        if input.payee {
            for &key in &payees {
                changes.choice(Key::Payee(key), Some(&input.category))?;
            }
            // What was chosen for one of them alone gives way.
            for item in &book.items {
                if item.line.only_this
                    && item
                        .line
                        .payee
                        .as_deref()
                        .is_some_and(|k| payees.contains(&k))
                {
                    changes.choice(Key::Transaction(item.id), None)?;
                }
            }
        } else {
            for item in &items {
                changes.choice(Key::Transaction(item.id), Some(&input.category))?;
            }
        }
        let who = match (payees.as_slice(), items.len()) {
            ([one], _) => book.payee_face(one).name,
            (_, n) => format!("{n} payments"),
        };
        let item = (items.len() == 1).then(|| Id::Transaction(items[0].id).to_string());
        Ok(said(
            &format!("Filed under {category}."),
            "Category changed",
            format!("{who}, {category}"),
            item,
        ))
    })
}

pub(crate) fn place(run: &Run, input: MoneyPlaceInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let category = chosen(book, &input.category)?.to_string();
        let key = book
            .key_of(&input.id)
            .ok_or_else(|| AppError::not_found("That payee is not here any more."))?;
        changes.choice(Key::Payee(key), Some(&input.category))?;
        let name = book.payee_face(key).name;
        Ok(said(
            &format!("{name} is in {category}."),
            "Payee sorted",
            format!("{name}, {category}"),
            Some(payee_item(key)),
        ))
    })
}

pub(crate) fn rename_payee(run: &Run, input: MoneyRenameInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let key = book
            .key_of(&input.id)
            .ok_or_else(|| AppError::not_found("That payee is not here any more."))?;
        let name = clean(&input.name, 60);
        let now = book
            .payees
            .get(key)
            .map(|p| p.name.as_str())
            .unwrap_or_default();
        let given = |k: &str| changes.store.data.choice(Key::Name(k)).is_some();
        let renamed = given(key) || book.joined.iter().any(|j| j.1 == key && given(j.0));
        if name.is_empty() && !renamed {
            return Err(AppError::validation("It has no name of yours to take off."));
        }
        if !name.is_empty() && (name == now || name == mask(now, None)) {
            return Err(AppError::validation(SAME_NAME));
        }
        changes.choice(Key::Name(key), (!name.is_empty()).then_some(name.as_str()))?;
        // Taken off, a name given under a key this payee has taken over must go as well.
        if name.is_empty() {
            for (old, _) in book.joined.iter().filter(|j| j.1 == key) {
                changes.choice(Key::Name(old), None)?;
            }
        }
        let now = if name.is_empty() {
            book.payees
                .get(key)
                .map(|p| p.read.clone())
                .unwrap_or_default()
        } else {
            name
        };
        Ok(said(
            "Renamed.",
            "Payee renamed",
            mask(&now, None),
            Some(payee_item(key)),
        ))
    })
}

pub(crate) fn note(run: &Run, input: MoneyNoteInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let item = Id::transaction(&input.id)
            .and_then(|n| book.item(n))
            .ok_or_else(gone)?;
        let text = input.text.trim();
        if text.chars().count() > 500 {
            return Err(AppError::validation(
                "A note can be 500 characters at most.",
            ));
        }
        let before = changes.store.data.choice(Key::Note(item.id));
        if text == before.unwrap_or_default() {
            return Err(AppError::validation("The note is as it was."));
        }
        changes.choice(Key::Note(item.id), (!text.is_empty()).then_some(text))?;
        let title = if text.is_empty() {
            "Note removed"
        } else {
            "Note saved"
        };
        Ok(said(
            &format!("{title}."),
            title,
            book.face(item).name,
            Some(input.id.clone()),
        ))
    })
}

pub(crate) fn not_transfer(run: &Run, id: &str) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let item = Id::transaction(id)
            .and_then(|n| book.item(n))
            .ok_or_else(gone)?;
        if item.line.way != Way::Transfer {
            return Err(AppError::validation("That is not a transfer."));
        }
        let detail = book.face(item).name;
        changes.choice(Key::Apart(item.id), Some("1"))?;
        if let Some(other) = item.line.other {
            changes.choice(
                Key::Apart(u64::try_from(other).map_err(|_| gone())?),
                Some("1"),
            )?;
        }
        Ok(said(
            "It counts now.",
            "Marked as not a transfer",
            detail,
            Some(id.into()),
        ))
    })
}

pub(crate) fn category_save(run: &Run, input: MoneyCategoryInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let name = clean(&input.name, 30);
        let id = input.id.as_str();
        if name.is_empty() {
            return Err(AppError::validation("Give the category a name."));
        }
        if id == UNSORTED
            || id.is_empty()
            || id.len() > 40
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            return Err(AppError::validation("That category cannot be changed."));
        }
        if let Some(parent) = input.parent.as_deref() {
            let above = book
                .category(parent)
                .filter(|c| c.id != UNSORTED)
                .ok_or_else(|| AppError::validation("That category is not here any more."))?;
            let has_subs = book
                .categories
                .iter()
                .any(|c| c.parent.as_deref() == Some(id));
            if parent == id || above.parent.is_some() || has_subs {
                return Err(AppError::validation("Categories have two levels only."));
            }
        }
        let old = changes.store.data.categories.get(id).cloned();
        if input.new == old.is_some() {
            return Err(AppError::validation(if input.new {
                "That category is already here."
            } else {
                "That category is not here any more."
            }));
        }
        if book
            .categories
            .iter()
            .any(|c| c.id != id && c.name.eq_ignore_ascii_case(&name))
        {
            return Err(AppError::validation("There is a category of that name."));
        }
        // A removed one must not come back through an old choice.
        if input.new && changes.store.data.choice(Key::Moved(id)).is_some() {
            return Err(AppError::validation("That category cannot be added again."));
        }
        // What was of its colour stays of its colour.
        let recoloured: Vec<Category> = old
            .as_ref()
            .filter(|old| old.colour != input.colour)
            .map(|old| {
                let all = changes.store.data.categories.values();
                all.filter(|c| c.parent.as_deref() == Some(id) && c.colour == old.colour)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let order = old.map_or_else(
            || {
                let all = changes.store.data.categories.values();
                all.map(|c| c.order + 1).max().unwrap_or_default()
            },
            |c| c.order,
        );
        for mut sub in recoloured {
            sub.colour = input.colour;
            changes.category(&sub.id.clone(), Some(sub))?;
        }
        changes.category(
            id,
            Some(Category {
                id: id.into(),
                name: name.clone(),
                colour: input.colour,
                icon: input.icon,
                counts: input.counts,
                order,
                parent: input.parent.clone(),
            }),
        )?;
        let title = if input.new {
            "Category added"
        } else {
            "Category changed"
        };
        Ok(said(&format!("{title}."), title, name, None))
    })
}

pub(crate) fn category_remove(
    run: &Run,
    input: MoneyCategoryRemoveInput,
) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let name = chosen(book, &input.id)?.to_string();
        if book.category(&input.to).is_none() || book.is_in(&input.to, &input.id) {
            return Err(AppError::validation("Say where its payments go."));
        }
        // Its subcategories first, so that undo brings it back before them.
        let subs = book
            .categories
            .iter()
            .filter(|c| c.parent.as_deref() == Some(input.id.as_str()));
        for id in subs.map(|c| c.id.as_str()).chain([input.id.as_str()]) {
            changes.category(id, None)?;
            changes.choice(Key::Moved(id), Some(&input.to))?;
        }
        Ok(said("Category removed.", "Category removed", name, None))
    })
}

pub(crate) fn rename_account(run: &Run, input: MoneyRenameInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let account = Id::account(&input.id)
            .and_then(|n| book.account(n))
            .ok_or_else(|| AppError::not_found("That account is not here any more."))?;
        let name = clean(&input.name, 40);
        if name.is_empty() {
            return Err(AppError::validation("Give the account a name."));
        }
        if count::name_taken(changes.store, &name, Some(account.id)) {
            return Err(AppError::validation(count::TAKEN));
        }
        if name == account.name {
            return Err(AppError::validation(SAME_NAME));
        }
        changes.choice(Key::Account(account.id), Some(&name))?;
        Ok(said("Renamed.", "Account renamed", mask(&name, None), None))
    })
}

/// An empty name brings back the one the group made itself.
pub(crate) fn rename_group(run: &Run, input: MoneyRenameInput) -> Result<Change, AppError> {
    change(run, |book, changes| {
        let group = book
            .groups
            .iter()
            .find(|g| g.id == input.id)
            .ok_or_else(|| AppError::not_found("That group is not here any more."))?;
        let name = clean(&input.name, 40);
        let key = Key::Group(&group.id);
        if name.is_empty() && changes.store.data.choice(key).is_none() {
            return Err(AppError::validation("It has no name of yours to take off."));
        }
        if name == group.name {
            return Err(AppError::validation(SAME_NAME));
        }
        changes.choice(key, (!name.is_empty()).then_some(name.as_str()))?;
        let all = groups::find(&changes.store.data, book.accounts.iter().map(|a| a.id));
        let now = all
            .into_iter()
            .find(|g| g.id == group.id)
            .map(|g| g.name)
            .unwrap_or_default();
        // Said here, after the change, so that a name brought back is checked too.
        if count::account_named(changes.store, &now, None)
            || count::group_named(changes.store, &now, Some(&group.id))
        {
            return Err(AppError::validation(count::TAKEN));
        }
        Ok(said("Renamed.", "Group renamed", mask(&now, None), None))
    })
}

pub(crate) fn password_save(run: &Run, input: MoneyPasswordSaveInput) -> Result<Change, AppError> {
    let name = clean(&input.name, 60);
    if name.is_empty() || input.password.is_empty() || input.password.len() > 200 {
        return Err(AppError::validation("Give a name and the password."));
    }
    change(run, |_, changes| {
        let mut all = passwords::load(&run.dir)?;
        if all.iter().any(|p| !p.removed && p.secret == input.password) {
            return Err(AppError::validation("That password is already saved."));
        }
        let id = changes.store.next()?;
        changes.password(id, true)?;
        all.push(Password {
            id,
            name: name.clone(),
            secret: input.password.clone(),
            removed: false,
            opened: None,
        });
        changes.words = Some(all);
        // It is tried at once on every file waiting for one.
        try_again(changes.store)?;
        Ok(said(
            "Password saved.",
            "Password saved",
            mask(&name, None),
            None,
        ))
    })
}

pub(crate) fn password_remove(run: &Run, id: &str) -> Result<Change, AppError> {
    change(run, |_, changes| {
        let mut all = passwords::load(&run.dir)?;
        let found = Id::password(id)
            .and_then(|n| all.iter_mut().find(|p| p.id == n && !p.removed))
            .ok_or_else(|| AppError::not_found("That password is not here any more."))?;
        found.removed = true;
        let name = mask(&found.name, None);
        changes.password(found.id, false)?;
        changes.words = Some(all);
        Ok(said("Password removed.", "Password removed", name, None))
    })
}
