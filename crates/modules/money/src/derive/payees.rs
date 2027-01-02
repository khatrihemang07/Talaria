//! Which transactions were with the same payee, and the key each payee goes by.
//!
//! A payee is a set of atoms: names, UPI IDs, a brand, or what a nameless row is. Its key is its
//! best atom. Every other atom ever printed is listed as joined to a key, so a key that more
//! statements replace can still be followed.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Bound;

use sha2::{Digest, Sha256};

use super::printed::What;
use super::rows::{Name, Row, row_atom};
use super::{MoneyKind, text};

/// What kind of atom, best first: it decides the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Brand,
    Name,
    Upi,
    Cut,
    Row,
}

/// A cut UPI ID or name shorter than this says too little to be matched to a longer one.
const SHORTEST_CUT_ID: usize = 8;
const SHORTEST_CUT_NAME: usize = 5;

/// Atoms, and which belong together.
#[derive(Default)]
struct Atoms {
    of: HashMap<String, usize>,
    text: Vec<String>,
    rank: Vec<Rank>,
    parent: Vec<usize>,
}

impl Atoms {
    fn add(&mut self, text: String, rank: Rank) -> usize {
        if let Some(&at) = self.of.get(&text) {
            self.rank[at] = self.rank[at].min(rank);
            return at;
        }
        let at = self.text.len();
        self.of.insert(text.clone(), at);
        self.text.push(text);
        self.rank.push(rank);
        self.parent.push(at);
        at
    }

    fn name(&mut self, name: &Name) -> usize {
        let rank = if name.cut { Rank::Cut } else { Rank::Name };
        self.add(format!("name:{}", name.norm), rank)
    }

    fn root(&mut self, mut at: usize) -> usize {
        while self.parent[at] != at {
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.parent[a.max(b)] = a.min(b);
    }
}

/// A payee as the statements tell it, before the user's choices.
pub(super) struct Group {
    pub read: String,
    /// `read` is a name, not only what kind of row it was.
    pub named: bool,
    /// The name that may leave the Mac, where one is beyond doubt a shop's.
    pub proven: Option<String>,
    pub kind: MoneyKind,
    /// The category a brand, or a bank for its own charges, gives.
    pub known: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct Grouped {
    /// The key of each row, in the rows' order.
    pub keys: Vec<String>,
    pub groups: HashMap<String, Group>,
    /// Atoms that are no key, to the key their rows have now. Best atoms first.
    pub joined: Vec<(String, String)>,
}

/// The longest known ID that `id` is a cut of, when all that begin with it are cuts of one.
fn fuller<'a>(id: &'a str, known: &BTreeSet<&'a str>) -> &'a str {
    if id.len() < SHORTEST_CUT_ID {
        return id;
    }
    let mut longest = id;
    for &other in known.range::<str, _>((Bound::Excluded(id), Bound::Unbounded)) {
        if !other.starts_with(id) {
            break;
        }
        if !other.starts_with(longest) {
            return id;
        }
        longest = other;
    }
    longest
}

/// Whether every name is the longest one, or a cut of it.
fn agree(names: &[&str]) -> bool {
    let longest = names.iter().max_by_key(|n| n.len()).copied().unwrap_or("");
    names.iter().all(|name| longest.starts_with(name))
}

/// Each row's atom, after joining names that share a row or a UPI ID.
fn anchor(rows: &[Row<'_>], atoms: &mut Atoms) -> (Vec<usize>, Vec<Vec<usize>>) {
    let known: BTreeSet<&str> = rows
        .iter()
        .flat_map(|r| &r.ids)
        .map(String::as_str)
        .collect();
    let ids: Vec<Option<&str>> = rows
        .iter()
        .map(|row| {
            let ids = row.ids.iter().map(|id| fuller(id, &known));
            ids.max_by_key(|id| id.len())
        })
        .collect();
    // PhonePe calls a shop what it shows, the bank what it is registered as: each must agree
    // among its own, not with the other.
    let mut under: BTreeMap<(&str, bool), Vec<&str>> = BTreeMap::new();
    for (row, id) in rows.iter().zip(&ids) {
        if let (None, Some(id)) = (row.brand, id) {
            for full in [false, true] {
                let names = row.names.iter().filter(|n| n.full == full && !n.guess);
                let best = names.max_by_key(|name| (!name.cut, name.rank()));
                under
                    .entry((id, full))
                    .or_default()
                    .extend(best.map(|n| n.norm.as_str()));
            }
        }
    }
    let disputed: HashSet<&str> = under
        .into_iter()
        .filter(|(_, names)| !agree(names))
        .map(|((id, _), _)| id)
        .collect();

    let mut anchors = Vec::with_capacity(rows.len());
    let mut seen = Vec::with_capacity(rows.len());
    for (row, id) in rows.iter().zip(&ids) {
        let names: Vec<usize> = row.names.iter().map(|n| atoms.name(n)).collect();
        let mut all = names.clone();
        for printed in &row.ids {
            all.push(atoms.add(format!("upi:{printed}"), Rank::Upi));
        }
        let upi = id.map(|id| atoms.add(format!("upi:{id}"), Rank::Upi));
        all.extend(upi);
        let agreed = upi.filter(|_| id.is_some_and(|id| !disputed.contains(id)));
        let anchor = if let Some(brand) = row.brand {
            atoms.add(brand.key.clone(), Rank::Brand)
        } else if let Some(best) = row.best().filter(|best| !best.guess) {
            let anchor = atoms.name(best);
            if best.cut {
                agreed.unwrap_or(anchor)
            } else {
                for (name, &at) in row.names.iter().zip(&names) {
                    if !name.cut {
                        atoms.union(anchor, at);
                    }
                }
                if let Some(upi) = agreed {
                    atoms.union(anchor, upi);
                }
                anchor
            }
        } else if let Some(upi) = upi {
            upi
        } else if let Some(guess) = row.best() {
            atoms.name(guess)
        } else {
            atoms.add(row_atom(&row.label()), Rank::Row)
        };
        anchors.push(anchor);
        seen.push(all);
    }
    (anchors, seen)
}

/// Joins rows known only by a cut name to the longer names it can mean, when those are one
/// payee already or are all beginnings of one another.
fn mend_cuts(rows: &[Row<'_>], atoms: &mut Atoms, anchors: &[usize]) {
    // Every name a row may be meant by: its whole ones, or the cut one it goes by.
    let mut named: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut settled = HashSet::new();
    for (row, &anchor) in rows.iter().zip(anchors) {
        if row.brand.is_some() {
            continue;
        }
        for name in row.names.iter().filter(|n| !n.cut && !n.guess) {
            named.entry(&name.norm).or_default().push(anchor);
            settled.insert(atoms.root(anchor));
        }
        if let Some(cut) = row.best().filter(|best| best.cut) {
            named.entry(&cut.norm).or_default().push(anchor);
        }
    }
    let mut joins = Vec::new();
    for (row, &anchor) in rows.iter().zip(anchors) {
        let group = atoms.root(anchor);
        let Some(cut) = row.best().filter(|best| best.cut && row.brand.is_none()) else {
            continue;
        };
        if settled.contains(&group) || cut.norm.chars().count() < SHORTEST_CUT_NAME {
            continue;
        }
        let longer: Vec<(&str, &Vec<usize>)> = named
            .range::<str, _>((Bound::Excluded(cut.norm.as_str()), Bound::Unbounded))
            .take_while(|(name, _)| name.starts_with(&cut.norm))
            .map(|(name, at)| (*name, at))
            .collect();
        let meant: Vec<usize> = longer
            .iter()
            .flat_map(|(_, at)| at.iter().copied())
            .collect();
        let roots: HashSet<usize> = meant.iter().map(|&at| atoms.root(at)).collect();
        // Sorted, so all are beginnings of one another when each begins the next.
        let one_name = longer
            .windows(2)
            .all(|pair| pair[1].0.starts_with(pair[0].0));
        if one_name || roots.len() == 1 {
            joins.extend(meant.into_iter().map(|at| (anchor, at)));
        }
    }
    for (cut, longer) in joins {
        atoms.union(cut, longer);
    }
}

pub(super) fn group(rows: &[Row<'_>]) -> Grouped {
    let mut atoms = Atoms::default();
    let (anchors, mut seen) = anchor(rows, &mut atoms);
    mend_cuts(rows, &mut atoms, &anchors);

    // The key of each set: its best atom, the longest of those, then the first by spelling.
    let mut best: HashMap<usize, usize> = HashMap::new();
    let better = |atoms: &Atoms, at: usize| {
        let text = &atoms.text[at];
        (
            atoms.rank[at],
            std::cmp::Reverse(text.chars().count()),
            text.clone(),
        )
    };
    for at in 0..atoms.text.len() {
        let root = atoms.root(at);
        let held = best.entry(root).or_insert(at);
        if better(&atoms, at) < better(&atoms, *held) {
            *held = at;
        }
    }
    let roots: Vec<usize> = anchors.iter().map(|&at| atoms.root(at)).collect();
    let keys: Vec<String> = roots
        .iter()
        .map(|root| atoms.text[best[root]].clone())
        .collect();

    let mut members: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, key) in keys.iter().enumerate() {
        members.entry(key).or_default().push(i);
    }
    let groups: HashMap<String, Group> = members
        .into_iter()
        .map(|(key, of)| (key.to_owned(), describe(rows, &of)))
        .collect();

    // A label follows a payee only when every row that had it is now that payee.
    // What a row went by before it was read better follows it even when rows part ways: a
    // choice made under it is not to be lost.
    let mut former = HashSet::new();
    for (row, all) in rows.iter().zip(&mut seen) {
        all.push(atoms.add(row_atom(&row.label()), Rank::Row));
        for old in &row.former {
            let rank = match old.split(':').next() {
                Some("name") => Rank::Name,
                Some("upi") => Rank::Upi,
                _ => Rank::Row,
            };
            let at = atoms.add(old.clone(), rank);
            former.insert(at);
            all.push(at);
        }
    }
    let former: HashSet<&str> = former.iter().map(|&at| atoms.text[at].as_str()).collect();
    let mut votes: BTreeMap<(Rank, &str), BTreeMap<&str, usize>> = BTreeMap::new();
    for (all, key) in seen.iter().zip(&keys) {
        for &at in all {
            let text = atoms.text[at].as_str();
            if !groups.contains_key(text) {
                *votes
                    .entry((atoms.rank[at], text))
                    .or_default()
                    .entry(key)
                    .or_default() += 1;
            }
        }
    }
    let joined: Vec<(String, String)> = votes
        .into_iter()
        .filter(|((rank, atom), to)| *rank != Rank::Row || to.len() == 1 || former.contains(atom))
        .filter_map(|((_, atom), to)| {
            let most = to
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))?;
            Some((atom.to_owned(), most.0.to_owned()))
        })
        .collect();

    // Atoms hold names and UPI IDs, so none leaves here.
    Grouped {
        keys: keys.iter().map(|key| opaque(key)).collect(),
        groups: groups
            .into_iter()
            .map(|(key, g)| (opaque(&key), g))
            .collect(),
        joined: joined
            .into_iter()
            .map(|(old, key)| (opaque(&old), opaque(&key)))
            .collect(),
    }
}

/// The key as it is given out: the same for the same atom, and telling nothing of it.
fn opaque(atom: &str) -> String {
    let digest = Sha256::digest(atom.as_bytes());
    digest
        .iter()
        .take(8)
        .fold(String::from("p"), |key, byte| key + &format!("{byte:02x}"))
}

/// What the rows of one payee say about it.
fn describe(rows: &[Row<'_>], of: &[usize]) -> Group {
    let brand = of.iter().find_map(|&i| rows[i].brand);
    let names: Vec<&Name> = of.iter().flat_map(|&i| &rows[i].names).collect();
    let ids: Vec<&str> = of
        .iter()
        .flat_map(|&i| &rows[i].ids)
        .map(String::as_str)
        .collect();
    if let Some(brand) = brand {
        return Group {
            read: brand.name.clone(),
            named: true,
            proven: None,
            kind: if brand.bank() {
                MoneyKind::Bank
            } else {
                MoneyKind::Shop
            },
            known: Some(&brand.category),
        };
    }
    let best = names
        .iter()
        .max_by_key(|name| name.rank())
        .map(|name| name.shown.clone());
    let first = of.first().map(|&i| &rows[i]);
    let raw: Vec<&str> = names.iter().map(|name| name.raw.as_str()).collect();
    let nameless = names.is_empty() && ids.is_empty();
    let mut ranked = names.clone();
    ranked.sort_by_key(|name| std::cmp::Reverse(name.rank()));
    let sells = ranked.iter().find_map(|name| text::category_of(&name.raw));
    let shop = sells.is_some() || of.iter().any(|&i| rows[i].shop);
    let kind = if shop || (!nameless && text::is_business(&raw, &ids)) {
        MoneyKind::Shop
    } else if nameless {
        MoneyKind::Bank
    } else {
        MoneyKind::Person
    };
    let charged =
        |i: &usize| matches!(rows[*i].what, What::Charge | What::Interest) && rows[*i].held.out;
    Group {
        named: !names.is_empty(),
        proven: names
            .iter()
            .filter(|name| name.proven)
            .max_by_key(|name| name.rank())
            .map(|name| name.shown.clone()),
        read: best.or_else(|| first.map(Row::label)).unwrap_or_default(),
        kind,
        known: if nameless && of.iter().any(charged) {
            Some("other.charges")
        } else if nameless && of.iter().any(|&i| rows[i].what == What::Reversal) {
            Some("other")
        } else {
            sells
        },
    }
}
