//! The overview of one month with its twelve columns, and Home's figure and waiting items.

use talaria_core::{
    AppError, Bar, BarSegment, Figure, HomeContribution, ItemRef, Timed, WaitingItem,
};

use crate::book::{Book, noted};
use crate::derive::Way;
use crate::from_mail::{FROM, OFFER};
use crate::ids::Id;
use crate::model::State;
use crate::run::{Inner, Run};
use crate::text::{date_of, days, month_days, month_name, month_number, month_of, rupees, total};
use crate::types::{
    MoneyAccountName, MoneyColour, MoneyColumn, MoneyFailed, MoneyMonth, MoneyMonthState,
    MoneyMonthlySeen, MoneyNetTile, MoneyOverview, MoneyOverviewInput, MoneyPart, MoneyReading, MoneyShare,
    MoneyStack, MoneyStopKind,
};
use crate::views::more::{stop_rows, who_names};

/// Less than this from usual is as usual.
const AS_USUAL: i64 = 10_000;

fn month_input(input: Option<&str>) -> Result<Option<i32>, AppError> {
    input
        .map(|m| {
            (m.len() == 7)
                .then(|| month_number(m))
                .flatten()
                .ok_or_else(|| AppError::validation("That is not a month."))
        })
        .transpose()
}

pub(crate) fn columns(book: &Book, until: i32, of: impl Fn(i32) -> i64) -> Vec<MoneyColumn> {
    (until - 11..=until)
        .map(|m| MoneyColumn {
            month: month_of(m),
            amount: of(m),
            state: book.state(m),
        })
        .collect()
}

fn latest(book: &Book) -> Option<i32> {
    book.open_months()
        .last()
        .copied()
        .or_else(|| book.months.keys().next_back().copied())
}

fn change(book: &Book, month: i32) -> Option<i64> {
    book.usual(month).map(|usual| book.spent(month) - usual)
}

/// One sentence on what changed.
fn sentence(book: &Book, month: i32) -> String {
    if book.state(month) != MoneyMonthState::Open {
        return "So far. Not compared until the month is in.".into();
    }
    let Some(months) = book.usual_months(month) else {
        return "A usual month shows after three months.".into();
    };
    let difference = book.spent(month) - Book::average(&months, |m| book.spent(m));
    if difference.abs() < AS_USUAL {
        return "About the same as usual.".into();
    }
    let way = difference.signum();
    let mostly = book
        .categories
        .iter()
        .filter(|c| c.counts)
        .map(|c| {
            let usual = Book::average(&months, |m| book.of_category(m, &c.id).0);
            (way * (book.of_category(month, &c.id).0 - usual), &c.name)
        })
        .filter(|c| c.0 > 0)
        .max_by_key(|c| c.0);
    let how = if way > 0 { "more" } else { "less" };
    let start = format!("{} {how} than usual", rupees(difference.abs()));
    match mostly {
        Some((_, name)) => format!("{start}, mostly {name}."),
        None => format!("{start}."),
    }
}

fn shares(book: &Book, month: i32, until: i32) -> (Vec<MoneyShare>, Vec<MoneyShare>) {
    let usual = book.usual_months(month);
    let share = |id: &str, beside: bool| {
        let (amount, payments) = book.of_category(month, id);
        MoneyShare {
            category: id.into(),
            amount,
            payments,
            change: usual
                .as_ref()
                .map(|months| amount - Book::average(months, |m| book.of_category(m, id).0)),
            columns: if beside {
                columns(book, until, |m| book.of_category(m, id).0)
            } else {
                Vec::new()
            },
        }
    };
    let mut counted: Vec<MoneyShare> = book
        .categories
        .iter()
        .filter(|c| c.counts)
        .map(|c| share(&c.id, false))
        .filter(|s| s.amount != 0 || s.payments > 0)
        .collect();
    counted.sort_by_key(|s| std::cmp::Reverse(s.amount));
    let beside = book
        .categories
        .iter()
        .filter(|c| !c.counts)
        .map(|c| share(&c.id, true))
        .filter(|s| s.payments > 0 || s.columns.iter().any(|c| c.amount != 0))
        .collect();
    (counted, beside)
}

/// Net balance at the end of the month shown, and of the twelve of the chart.
fn net(book: &Book, month: i32, until: i32) -> Option<MoneyNetTile> {
    let at = |m: i32| book.balances.on(month_days(m).1, &book.accounts);
    let shown = at(month);
    Some(MoneyNetTile {
        day: date_of(month_days(month).1),
        amount: shown.net()?,
        incomplete: shown.incomplete(),
        columns: (until - 11..=until)
            .map(|m| {
                let on = at(m);
                let state = match on.net() {
                    None => MoneyMonthState::None,
                    Some(_) if on.incomplete() => MoneyMonthState::Partly,
                    Some(_) => MoneyMonthState::Open,
                };
                MoneyColumn {
                    month: month_of(m),
                    amount: on.net().unwrap_or_default(),
                    state,
                }
            })
            .collect(),
    })
}

fn month(inner: &mut Inner, month: i32, until: i32) -> MoneyMonth {
    let book = inner.book();
    let noted = noted(&inner.store.data);
    let mut largest: Vec<_> = book
        .items
        .iter()
        .filter(|i| i.month == month)
        .filter(|i| i.line.way == Way::Out)
        .filter(|i| i.line.category.as_deref().is_some_and(|c| book.counts(c)))
        .collect();
    largest.sort_by_key(|i| std::cmp::Reverse(i.amount));
    let mut monthly: Vec<MoneyMonthlySeen> = book
        .monthly
        .iter()
        .map(|(key, seen)| {
            let paid = seen.amounts.get(&month);
            MoneyMonthlySeen {
                face: book.payee_face(key),
                category: book.payees.get(key).map(|p| p.category.clone()),
                amount: paid.copied().unwrap_or_else(|| seen.latest()),
                seen: paid.is_some(),
            }
        })
        .collect();
    monthly.sort_by(|a, b| (b.seen, b.amount, &a.face.name).cmp(&(a.seen, a.amount, &b.face.name)));
    let monthly_of = count(monthly.len());
    let monthly_seen = count(monthly.iter().filter(|m| m.seen).count());
    monthly.truncate(5);
    let (categories, beside) = shares(&book, month, until);
    let sums = book.months.get(&month);
    MoneyMonth {
        month: month_of(month),
        state: book.state(month),
        cover: book.cover(month),
        spent: book.spent(month),
        change: change(&book, month),
        sentence: sentence(&book, month),
        categories,
        beside,
        money_in: sums.map_or(0, |s| s.money_in),
        money_in_columns: columns(&book, until, |m| {
            book.months.get(&m).map_or(0, |s| s.money_in)
        }),
        net: net(&book, month, until),
        transactions: sums.map_or(0, |s| s.transactions),
        largest: largest
            .iter()
            .take(5)
            .map(|i| book.row(i, &noted))
            .collect(),
        monthly,
        monthly_seen,
        monthly_of,
    }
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

pub(crate) fn overview(run: &Run, input: MoneyOverviewInput) -> Result<MoneyOverview, AppError> {
    let asked = month_input(input.month.as_deref())?;
    let until = month_input(input.until.as_deref())?;
    let now = month_number(&run.now()).unwrap_or_default();
    let from_mail = run.ctx.offers().allowed(FROM, OFFER);
    run.with(|inner| {
        let book = inner.book();
        let until = until.unwrap_or(now);
        let empty = book.items.is_empty();
        let shown = asked.or_else(|| latest(&book)).filter(|_| !empty);
        let range = book.range();
        let last = range.map_or(now, |r| r.1.max(now));
        let earlier = range
            .filter(|r| r.0 < until - 11)
            .map(|_| month_of(until - 12));
        let later = (until < last).then(|| month_of((until + 12).min(last)));
        let stacks = (until - 11..=until)
            .map(|m| MoneyStack {
                month: month_of(m),
                state: book.state(m),
                spent: book.spent(m),
                parts: book
                    .categories
                    .iter()
                    .filter(|c| c.counts)
                    .map(|c| MoneyPart {
                        category: c.id.clone(),
                        amount: book.of_category(m, &c.id).0,
                    })
                    .filter(|p| p.amount > 0)
                    .collect(),
                usual: book.usual(m),
            })
            .collect();
        Ok(MoneyOverview {
            reader: inner.reader.clone(),
            from_mail,
            new_senders: if from_mail {
                let senders = inner.store.data.senders.values();
                count(senders.filter(|s| s.to_decide()).count())
            } else {
                0
            },
            empty,
            reading: reading(inner),
            stops: stop_rows(inner),
            categories: book.categories.clone(),
            accounts: book
                .accounts
                .iter()
                .map(|a| MoneyAccountName {
                    id: Id::Account(a.id).to_string(),
                    name: a.name.clone(),
                    kind: a.kind,
                })
                .collect(),
            month: shown.map(|m| month(inner, m, until)),
            columns: stacks,
            earlier,
            later,
            months: book.months.keys().rev().map(|m| month_of(*m)).collect(),
            who: {
                let names = who_names(&book);
                crate::types::MoneyWhoStrip {
                    count: count(names.len()),
                    total: total(names.iter().map(|n| n.total)),
                    faces: names.into_iter().take(4).map(|n| n.face).collect(),
                }
            },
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
    let (shares, _) = shares(book, month, month);
    let shares: Vec<_> = shares.into_iter().filter(|s| s.amount > 0).collect();
    let segment = |label: &str, amount: i64, colour: MoneyColour| BarSegment {
        label: label.into(),
        value: size(amount),
        display: rupees(amount),
        colour: colour_name(colour),
    };
    let mut segments: Vec<BarSegment> = shares
        .iter()
        .take(3)
        .filter_map(|s| {
            let c = book.category(&s.category)?;
            Some(segment(&c.name, s.amount, c.colour))
        })
        .collect();
    let rest = total(shares.iter().skip(3).map(|s| s.amount));
    if rest > 0 {
        segments.push(segment("Everything else", rest, MoneyColour::Grey));
    }
    let total = segments.iter().map(|s| s.value).sum();
    (!segments.is_empty()).then_some(Bar { segments, total })
}

fn figure(book: &Book) -> Option<Figure> {
    let month = latest(book)?;
    let detail = if book.state(month) == MoneyMonthState::Open {
        match change(book, month) {
            None => "A usual month shows after three months".into(),
            Some(d) if d.abs() < AS_USUAL => "About the same as usual".into(),
            Some(d) => format!(
                "{} {} than usual",
                rupees(d.abs()),
                if d > 0 { "more" } else { "less" }
            ),
        }
    } else {
        "So far".to_string()
    };
    Some(Figure {
        value: rupees(book.spent(month)),
        unit: format!("spent in {}", month_name(month)),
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
            figures: figure(&book).into_iter().collect(),
            ..HomeContribution::default()
        })
    })
}
