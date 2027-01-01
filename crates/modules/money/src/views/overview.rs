//! What every place of the module needs, and Home's figure and waiting items.

use std::collections::HashMap;

use talaria_core::{
    AppError, Bar, BarSegment, Figure, HomeContribution, ItemRef, Timed, WaitingItem,
};

use crate::book::groups::Group;
use crate::book::{Book, UNSORTED};
use crate::derive::Way;
use crate::from_mail::{FROM, OFFER};
use crate::ids::Id;
use crate::model::State;
use crate::run::{Inner, Run};
use crate::text::{days, month_name, month_number, month_of, rupees, total};
use crate::types::{
    MoneyAccountName, MoneyColour, MoneyColumn, MoneyFailed, MoneyKind, MoneyOverview,
    MoneyReading, MoneyStopKind, MoneyUsed, MoneyWhoStrip,
};
use crate::views::analysis::pace;
use crate::views::balances::account_name;
use crate::views::more::{stop_rows, who_names};

/// Less than this from usual is as usual.
const AS_USUAL: i64 = 10_000;

pub(crate) fn columns(book: &Book, until: i32, of: impl Fn(i32) -> i64) -> Vec<MoneyColumn> {
    (until - 11..=until)
        .map(|m| MoneyColumn {
            month: month_of(m),
            amount: of(m),
            state: book.state(m),
        })
        .collect()
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn reading(inner: &Inner) -> MoneyReading {
    let data = &inner.store.data;
    let now = inner.reading.and_then(|id| data.statements.get(&id));
    let failed = data
        .statements
        .values()
        .filter_map(|s| {
            let reason = match inner.stuck.get(&s.id) {
                Some(reason) if s.state == State::Waiting => reason,
                _ if s.state == State::Failed => &s.reason,
                _ => return None,
            };
            Some(MoneyFailed {
                id: Id::Statement(s.id).to_string(),
                file: crate::mask::mask(&s.file, None),
                reason: reason.clone(),
            })
        })
        .collect();
    MoneyReading {
        now: now.map(|s| crate::mask::mask(&s.file, None)),
        waiting: count(
            inner
                .waiting()
                .filter(|s| Some(s.id) != inner.reading)
                .count(),
        ),
        done: inner.done,
        failed,
    }
}

/// So many of the most used are said.
const USED: usize = 8;

/// The categories payments are in most, of placed people and of placed shops.
fn used(book: &Book) -> MoneyUsed {
    let mut counts: [HashMap<&str, u32>; 3] = Default::default();
    for item in book.items.iter().filter(|i| i.line.way == Way::Out) {
        let placed = item.line.payee.as_ref().and_then(|k| book.payees.get(k));
        let Some(payee) = placed.filter(|p| p.placed) else {
            continue;
        };
        let kind = match payee.kind {
            MoneyKind::Person => 1,
            MoneyKind::Shop => 2,
            MoneyKind::Bank => continue,
        };
        if let Some(category) = item.line.category.as_deref().filter(|c| *c != UNSORTED) {
            for at in [0, kind] {
                *counts[at].entry(category).or_default() += 1;
            }
        }
    }
    let [all, people, shops] = counts.map(|counts| {
        let mut all: Vec<(&str, u32)> = counts.into_iter().collect();
        all.sort_by(|a, b| (b.1, a.0).cmp(&(a.1, b.0)));
        all.into_iter().take(USED).map(|c| c.0.into()).collect()
    });
    MoneyUsed { all, people, shops }
}

/// Banks, then cards, then loans, each by name.
fn accounts(book: &Book) -> Vec<MoneyAccountName> {
    let mut all: Vec<MoneyAccountName> = book
        .accounts
        .iter()
        .map(|a| account_name(book, a.id))
        .collect();
    all.sort_by(|a, b| (a.kind as u8, &a.name).cmp(&(b.kind as u8, &b.name)));
    all
}

pub(crate) fn overview(run: &Run) -> Result<MoneyOverview, AppError> {
    let from_mail = run.ctx.offers().allowed(FROM, OFFER);
    let guessing = crate::guess::status(run);
    run.with(|inner| {
        let book = inner.book();
        let names = who_names(&book);
        Ok(MoneyOverview {
            reader: inner.reader.clone(),
            from_mail,
            new_senders: if from_mail {
                let senders = inner.store.data.senders.values();
                count(senders.filter(|s| s.to_decide()).count())
            } else {
                0
            },
            empty: book.items.is_empty(),
            reading: reading(inner),
            stops: stop_rows(inner),
            categories: book.categories.clone(),
            accounts: accounts(&book),
            groups: book.groups.iter().map(Group::said).collect(),
            used: used(&book),
            who: MoneyWhoStrip {
                count: count(names.len()),
                guessed: count(names.iter().filter(|n| n.guess.is_some()).count()),
                total: total(names.iter().map(|n| n.total)),
                faces: names.into_iter().take(4).map(|n| n.face).collect(),
            },
            guessing,
        })
    })
}

fn colour_name(colour: MoneyColour) -> Option<String> {
    serde_json::to_value(colour)
        .ok()
        .and_then(|v| v.as_str().map(Into::into))
}

/// Paise as the rupees a bar is drawn from.
#[allow(clippy::cast_precision_loss)] // Household sums are far inside f64's exact range.
fn size(paise: i64) -> f64 {
    paise.max(0) as f64 / 100.0
}

/// The month's three largest categories and the rest.
fn bar(book: &Book, month: i32) -> Option<Bar> {
    let mut shares: Vec<_> = book
        .categories
        .iter()
        .filter(|c| c.counts && c.parent.is_none())
        .map(|c| (c, book.of_category(month, &c.id).0))
        .filter(|s| s.1 > 0)
        .collect();
    shares.sort_by_key(|s| std::cmp::Reverse(s.1));
    let segment = |label: &str, amount: i64, colour: MoneyColour| BarSegment {
        label: label.into(),
        value: size(amount),
        display: rupees(amount),
        colour: colour_name(colour),
    };
    let mut segments: Vec<BarSegment> = shares
        .iter()
        .take(3)
        .map(|(c, amount)| segment(&c.name, *amount, c.colour))
        .collect();
    let rest = total(shares.iter().skip(3).map(|s| s.1));
    if rest > 0 {
        segments.push(segment("Everything else", rest, MoneyColour::Grey));
    }
    let total = segments.iter().map(|s| s.value).sum();
    (!segments.is_empty()).then_some(Bar { segments, total })
}

/// This month so far, or while nothing is dated in it, the latest month with something.
fn figure(book: &Book, today: i64) -> Option<Figure> {
    let now = month_number(&crate::text::date_of(today))?;
    let so_far = book.months.contains_key(&now);
    let month = if so_far {
        now
    } else {
        *book.months.keys().next_back()?
    };
    let detail = match pace(book, month, today).change {
        None if book.open_months().len() < 3 => "A usual month shows after three months".into(),
        None => format!("Compared once bank statements reach {}", month_name(month)),
        Some(d) if d.abs() < AS_USUAL => "About the same as usual".into(),
        Some(d) => format!(
            "{} {} than usual",
            rupees(d.abs()),
            if d > 0 { "more" } else { "less" }
        ),
    };
    let tail = if so_far { " so far" } else { "" };
    Some(Figure {
        value: rupees(book.spent(month)),
        unit: format!("spent in {}{tail}", month_name(month)),
        detail: Some(detail),
        bar: bar(book, month),
        link: None,
    })
}

pub(crate) fn home(run: &Run) -> Result<HomeContribution, AppError> {
    let today = days(run.now().get(..10).unwrap_or_default()).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let waiting = stop_rows(inner)
            .into_iter()
            .filter_map(|row| {
                let id = Id::statement(&row.id)?;
                let since = &inner.store.data.statements.get(&id)?.since;
                let ago = since.get(..10).and_then(days).map_or(0, |d| today - d);
                Some(Timed {
                    at: since.clone(),
                    value: WaitingItem {
                        // The interface opens a statement that waits by this beginning.
                        item: ItemRef::new("money", &format!("stop:{}", row.id)),
                        title: row.title,
                        subtitle: row.detail,
                        since: if ago > 0 {
                            format!("{ago} d")
                        } else {
                            "today".into()
                        },
                        action: match row.kind {
                            MoneyStopKind::Password => "Enter password",
                            MoneyStopKind::Account => "Look",
                            MoneyStopKind::Figures => "See figures",
                        }
                        .into(),
                        quick_act: None,
                    },
                })
            })
            .collect();
        Ok(HomeContribution {
            waiting,
            figures: figure(&book, today).into_iter().collect(),
            ..HomeContribution::default()
        })
    })
}
