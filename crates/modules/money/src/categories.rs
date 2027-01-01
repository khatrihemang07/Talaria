//! The categories there are at first, and what the ten of one level become beside them.

use std::collections::{BTreeMap, HashSet};

use crate::model::Category;
use crate::types::{MoneyColour as C, MoneyIcon as I};

/// A category and its subcategories, which take its colour.
type Top = (
    &'static str,
    &'static str,
    C,
    I,
    &'static [(&'static str, &'static str, I)],
);

const FIRST: &[Top] = &[
    (
        "food",
        "Food",
        C::Gold,
        I::Fork,
        &[
            ("groceries", "Groceries", I::Basket),
            ("eating_out", "Eating out", I::Fork),
            ("delivery", "Delivery", I::Bag),
        ],
    ),
    (
        "home",
        "Home",
        C::Blue,
        I::House,
        &[
            ("rent", "Rent", I::House),
            ("domestic_help", "Domestic help", I::People),
            ("electricity", "Electricity", I::Tools),
            ("gas", "Gas", I::Tools),
            ("water", "Water", I::Tools),
        ],
    ),
    (
        "bills",
        "Bills",
        C::Cyan,
        I::Book,
        &[
            ("mobile", "Mobile", I::Phone),
            ("internet", "Internet", I::Phone),
            ("subscriptions", "Subscriptions", I::Ticket),
        ],
    ),
    (
        "transport",
        "Transport",
        C::Teal,
        I::Train,
        &[
            ("fuel", "Fuel", I::Train),
            ("cabs", "Cabs", I::Train),
            ("tolls", "Tolls", I::Train),
        ],
    ),
    (
        "trips",
        "Travel",
        C::Brown,
        I::Ticket,
        &[
            ("trains", "Trains", I::Train),
            ("bus", "Bus", I::Train),
            ("flights", "Flights", I::Ticket),
            ("hotels", "Hotels", I::House),
        ],
    ),
    ("shopping", "Shopping", C::Pink, I::Bag, &[]),
    (
        "health",
        "Health",
        C::Green,
        I::Pill,
        &[
            ("pharmacy", "Pharmacy", I::Pill),
            ("doctor", "Doctor", I::Heart),
        ],
    ),
    (
        "leisure",
        "Leisure",
        C::Lime,
        I::Ticket,
        &[
            ("sports", "Sports", I::Ticket),
            ("gym", "Gym", I::Heart),
            ("movies", "Movies", I::Ticket),
            ("events", "Events", I::Gift),
        ],
    ),
    ("insurance", "Insurance", C::Slate, I::Book, &[]),
    ("loans", "Loans", C::Red, I::Bank, &[]),
    (
        "investments",
        "Investments",
        C::Indigo,
        I::Rising,
        &[
            ("mutual_funds", "Mutual funds", I::Rising),
            ("stocks", "Stocks", I::Rising),
        ],
    ),
    ("family", "Family", C::Orange, I::Heart, &[]),
    (
        "people",
        "People",
        C::Violet,
        I::People,
        &[("friends", "Friends", I::People)],
    ),
    (
        "other",
        "Other",
        C::Grey,
        I::Dots,
        &[
            ("cash", "Cash", I::Bank),
            ("charges", "Charges", I::Bank),
            ("taxes", "Taxes", I::Book),
        ],
    ),
];

/// The categories there are at first, each followed by its subcategories.
pub(crate) fn first() -> Vec<Category> {
    let mut all: Vec<Category> = Vec::new();
    let mut add = |id: String, name: &str, colour, icon, parent: Option<&str>| {
        let order = u32::try_from(all.len()).unwrap_or(u32::MAX);
        all.push(Category {
            id,
            name: name.into(),
            colour,
            icon,
            counts: true,
            order,
            parent: parent.map(Into::into),
        });
    };
    for &(id, name, colour, icon, subs) in FIRST {
        add(id.into(), name, colour, icon, None);
        for &(sub, name, icon) in subs {
            add(format!("{id}.{sub}"), name, colour, icon, Some(id));
        }
    }
    all
}

// ---------- the ten of before ----------

/// The ten there were, as shipped, and what each became.
const OLD: [(&str, &str, C, I, &str); 10] = [
    ("family", "Family", C::Orange, I::Heart, "family"),
    ("home", "Home and bills", C::Blue, I::House, "home"),
    (
        "groceries",
        "Groceries",
        C::Green,
        I::Basket,
        "food.groceries",
    ),
    (
        "eating_out",
        "Eating out",
        C::Gold,
        I::Fork,
        "food.eating_out",
    ),
    (
        "travel",
        "Travel and transport",
        C::Teal,
        I::Train,
        "transport",
    ),
    ("shopping", "Shopping", C::Pink, I::Bag, "shopping"),
    (
        "friends",
        "Friends and others",
        C::Violet,
        I::People,
        "people.friends",
    ),
    ("loans", "Loans", C::Red, I::Bank, "loans"),
    (
        "investments",
        "Investments",
        C::Indigo,
        I::Rising,
        "investments",
    ),
    ("other", "Other", C::Grey, I::Dots, "other"),
];

/// Where the user's own go in the order: after those shipped.
const AFTER: u32 = 1000;

/// The one of the ten a new one was part of.
fn part_of(id: &str) -> Option<&'static str> {
    let top = id.split('.').next().unwrap_or(id);
    match id {
        "food.groceries" => Some("groceries"),
        "food.eating_out" | "food.delivery" => Some("eating_out"),
        "people.friends" => Some("friends"),
        _ => match top {
            "home" | "bills" => Some("home"),
            "transport" | "trips" => Some("travel"),
            _ => OLD.iter().map(|o| o.0).find(|old| *old == top),
        },
    }
}

/// How the ten become the new list.
#[derive(Default)]
pub(crate) struct Rearranged {
    /// All there are afterwards.
    pub categories: BTreeMap<String, Category>,
    /// Ids that are no more, or never came, and where what was theirs is now.
    pub moved: Vec<(String, String)>,
    /// Of the ten, those that go by another id now.
    pub renamed: BTreeMap<String, String>,
}

/// `category` as it is held from now on, where `renamed` says which of the ten go by another id.
/// What the user had not touched of one of the ten is as the new list has it.
pub(crate) fn carried(category: &Category, renamed: &BTreeMap<String, String>) -> Category {
    let mut all = first();
    let Some(&(id, name, colour, icon, became)) = OLD.iter().find(|o| o.0 == category.id) else {
        let mut own = category.clone();
        own.order = own.order.saturating_add(AFTER);
        return own;
    };
    // One of the ten that was removed comes back as it was, not as what it would have become.
    let to = if became == id || renamed.contains_key(id) {
        became
    } else {
        id
    };
    let Some(mut new) = all
        .iter()
        .position(|c| c.id == to)
        .map(|at| all.swap_remove(at))
    else {
        let mut kept = category.clone();
        kept.order = kept.order.saturating_add(AFTER);
        return kept;
    };
    if category.name != name {
        new.name.clone_from(&category.name);
    }
    if category.colour != colour {
        new.colour = category.colour;
    }
    if category.icon != icon {
        new.icon = category.icon;
    }
    new.counts = category.counts;
    new
}

/// The new list, made of what is held. `removed` says whether an id was removed by the user.
pub(crate) fn rearranged<'a>(
    held: impl Iterator<Item = &'a Category> + Clone,
    removed: impl Fn(&str) -> bool,
) -> Rearranged {
    let mut all = Rearranged::default();
    let here: HashSet<&str> = held.clone().map(|c| c.id.as_str()).collect();
    // Those of the new list that are not to be added.
    let mut done: HashSet<String> = HashSet::new();
    for category in held.clone() {
        let became = OLD
            .iter()
            .find(|o| o.0 == category.id)
            .map_or(category.id.as_str(), |o| o.4);
        // A subcategory cannot be switched off by itself: such a one stays a category.
        if became.contains('.') && !category.counts {
            let mut kept = category.clone();
            kept.order = kept.order.saturating_add(AFTER);
            all.categories.insert(kept.id.clone(), kept);
            all.moved.push((became.into(), category.id.clone()));
            done.insert(became.into());
            continue;
        }
        if became != category.id {
            all.renamed.insert(category.id.clone(), became.into());
            all.moved.push((category.id.clone(), became.into()));
        }
    }
    for category in held.clone() {
        if !all.categories.contains_key(&category.id) {
            let new = carried(category, &all.renamed);
            all.categories.insert(new.id.clone(), new);
        }
    }
    // Where a category of the new list is one of the user's under the same name, theirs it is.
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    for mut new in first() {
        if done.contains(&new.id) || all.categories.contains_key(&new.id) {
            continue;
        }
        let origin = part_of(&new.id);
        if let Some(origin) = origin.filter(|o| !here.contains(o) && removed(o)) {
            if origin != new.id {
                all.moved.push((new.id.clone(), origin.into()));
            }
            continue;
        }
        // Delivery was eating out, which is switched off and so stays as it was.
        let off = origin.and_then(|o| held.clone().find(|c| c.id == o && !c.counts));
        if let Some(off) = off
            && new.id == "food.delivery"
        {
            all.moved.push((new.id.clone(), off.id.clone()));
            continue;
        }
        // Only a top one can stand for a top one, as it takes the subcategories.
        let same = all.categories.values().find(|c| {
            c.name.eq_ignore_ascii_case(&new.name) && (new.parent.is_some() || c.parent.is_none())
        });
        if let Some(same) = same {
            taken.insert(new.id.clone(), same.id.clone());
            all.moved.push((new.id.clone(), same.id.clone()));
            continue;
        }
        if let Some(theirs) = new.parent.as_ref().and_then(|p| taken.get(p)) {
            new.parent = Some(theirs.clone());
        }
        new.counts = off.is_none();
        all.categories.insert(new.id.clone(), new);
    }
    all
}
