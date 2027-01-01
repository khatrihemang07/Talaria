//! The list of transactions with its search, one transaction and one payee.

use std::collections::{HashMap, HashSet};

use talaria_core::AppError;

use crate::book::{Book, Item, noted};
use crate::derive::Way;
use crate::ids::{Id, Key};
use crate::mask::mask;
use crate::monthly::ordinal;
use crate::run::Run;
use crate::store::Data;
use crate::text::{
    date_of, day_and_month, days, grouped, month_name, month_number, month_of, total,
};
use crate::types::{
    MoneyCardPaid, MoneyDay, MoneyDirection, MoneyList, MoneyListInput, MoneyListMonth, MoneyPayee,
    MoneyPlan, MoneyPrinted, MoneyTold, MoneyTransaction,
};
use crate::views::analysis::net;
use crate::views::balances::day_input;
use crate::views::overview::columns;

const PAGE: usize = 100;
const LATEST: usize = 30;

fn printed(item: &Item) -> impl Iterator<Item = String> + '_ {
    item.printed
        .iter()
        .map(|p| mask(&p.1, item.reference.as_deref()))
}

/// The amount as one might type it: `1499`, `1,499`, `₹1,499`, `1499.50`, `1,499.00`. All are
/// parts of these two.
fn amounts(paise: i64) -> String {
    let (whole, part) = (paise / 100, paise % 100);
    let comma = grouped(whole.unsigned_abs());
    format!("{whole}.{part:02} ₹{comma}.{part:02}")
}

/// What a row shows and what was printed, to search in.
fn hay(book: &Book, data: &Data, item: &Item) -> String {
    let category = item.line.category.as_deref().and_then(|c| book.category(c));
    let way = match item.line.way {
        Way::In => "money in",
        Way::Refund => "refund",
        Way::Transfer | Way::Aside => "transfer",
        _ => "",
    };
    // A subcategory is found by its category's name too.
    let above = category.and_then(|c| book.category(c.parent.as_deref()?));
    let mut hay = vec![
        book.face(item).name,
        book.account_name(item.account),
        category.map(|c| c.name.clone()).unwrap_or_default(),
        above.map(|c| c.name.clone()).unwrap_or_default(),
        data.choice(Key::Note(item.id))
            .unwrap_or_default()
            .to_string(),
        way.into(),
        amounts(item.amount),
    ];
    hay.extend(printed(item));
    let part = item.line.part;
    hay.extend(part.map(|p| format!("instalment {} of {} EMI", p.number, p.of)));
    hay.join(" ").to_lowercase()
}

/// Whether every word is somewhere in the row, or in the other side of its transfer, which is
/// one and the same movement.
fn found(book: &Book, data: &Data, item: &Item, words: &[String]) -> bool {
    let paid = item
        .line
        .other
        .and_then(|o| book.item(u64::try_from(o).ok()?));
    let all: Vec<String> = book
        .received(item.id)
        .chain(paid)
        .chain([item])
        .map(|side| hay(book, data, side))
        .collect();
    words
        .iter()
        .all(|w| all.iter().any(|h| h.contains(w.as_str())))
}

/// The first and last day asked for, as dates are written.
fn days_asked(input: &MoneyListInput) -> Result<(Option<String>, Option<String>), AppError> {
    let day = |text: &Option<String>| {
        text.as_deref()
            .map(|t| day_input(t).map(date_of))
            .transpose()
    };
    let (from, to) = (day(&input.from)?, day(&input.to)?);
    if from.is_some() && to.is_some() && from > to {
        return Err(AppError::validation("The first day is after the last."));
    }
    Ok((from, to))
}

/// Which side of the page is asked for.
enum Page {
    Newest,
    /// The days before this one.
    After(i64),
    /// The nearest days after this one.
    Before(i64),
}

fn page_asked(input: &MoneyListInput) -> Result<Page, AppError> {
    let day = |text: &Option<String>| text.as_deref().map(day_input).transpose();
    match (day(&input.after)?, day(&input.before)?) {
        (None, None) => Ok(Page::Newest),
        (Some(day), None) => Ok(Page::After(day)),
        (None, Some(day)) => Ok(Page::Before(day)),
        _ => Err(AppError::validation("Ask for one page at a time.")),
    }
}

/// Where a page of whole days begins and ends among rows newest first, and the days that lead to
/// the pages either side of it.
fn page(rows: &[&Item], asked: &Page) -> (usize, usize, Option<String>, Option<String>) {
    let (mut start, mut end) = match *asked {
        Page::Newest => (0, 0),
        Page::After(day) => {
            let day = date_of(day);
            let at = rows.partition_point(|i| i.date >= day);
            (at, at)
        }
        Page::Before(day) => {
            let day = date_of(day);
            let at = rows.partition_point(|i| i.date > day);
            (at, at)
        }
    };
    if let Page::Before(_) = asked {
        while start > 0 && end - start < PAGE {
            let date = &rows[start - 1].date;
            while start > 0 && rows[start - 1].date == *date {
                start -= 1;
            }
        }
    } else {
        while end < rows.len() && end - start < PAGE {
            let date = &rows[end].date;
            while end < rows.len() && rows[end].date == *date {
                end += 1;
            }
        }
    }
    // A page with nothing on it still leads back to what there is.
    let beside = |step: i64| match *asked {
        Page::Newest => None,
        Page::After(day) | Page::Before(day) => Some(date_of(day + step)),
    };
    let there = |at: usize| rows.get(at).filter(|_| start < end).map(|i| i.date.clone());
    let next = (end < rows.len()).then(|| there(end.wrapping_sub(1)).or_else(|| beside(1)));
    let prev = (start > 0).then(|| there(start).or_else(|| beside(-1)));
    (start, end, next.flatten(), prev.flatten())
}

/// What each month of the rows comes to, newest first.
fn months(book: &Book, rows: &[&Item]) -> Vec<MoneyListMonth> {
    let mut all: Vec<MoneyListMonth> = Vec::new();
    for item in rows {
        let month = month_of(item.month);
        if all.last().is_none_or(|m| m.month != month) {
            all.push(MoneyListMonth {
                month,
                count: 0,
                spent: 0,
                money_in: 0,
            });
        }
        if let Some(sums) = all.last_mut() {
            sums.count += 1;
            if item
                .line
                .category
                .as_deref()
                .is_some_and(|c| book.counts(c))
            {
                sums.spent = sums.spent.saturating_add(item.net());
            }
            if item.line.way == Way::In {
                sums.money_in = sums.money_in.saturating_add(item.amount);
            }
        }
    }
    all
}

/// A day before its rows, with what it closes with: the balance of `account`, or Net balance
/// where `of_all` accounts are listed.
fn empty_day(book: &Book, date: &str, account: Option<u64>, of_all: bool) -> MoneyDay {
    let day = days(date);
    MoneyDay {
        date: date.into(),
        out: 0,
        money_in: 0,
        balance: account
            .zip(day)
            .and_then(|(id, day)| book.balances.of_day(id, day, &book.accounts)),
        net: day.filter(|_| of_all).and_then(|day| net(book, day)),
        rows: Vec::new(),
    }
}

/// Whether an account's or a group's list has this side of a movement. A transfer is one row,
/// the side that paid, unless only the other side is among those listed.
fn listed(book: &Book, item: &Item, accounts: Option<&[u64]>) -> bool {
    let Some(accounts) = accounts else {
        return !item.hidden();
    };
    let paid = item
        .line
        .other
        .filter(|_| item.hidden())
        .and_then(|o| book.item(u64::try_from(o).ok()?));
    accounts.contains(&item.account) && paid.is_none_or(|p| !accounts.contains(&p.account))
}

pub(crate) fn list(run: &Run, input: MoneyListInput) -> Result<MoneyList, AppError> {
    let (from, to) = days_asked(&input)?;
    let asked = page_asked(&input)?;
    run.with(|inner| {
        let book = inner.book();
        let data = &inner.store.data;
        let accounts = input
            .account
            .as_deref()
            .map(|id| book.accounts_of(id).unwrap_or_default());
        let payee = input.payee.as_deref().map(|p| book.key_of(p));
        let words: Vec<String> = input
            .search
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .take(10)
            .map(str::to_lowercase)
            .collect();
        let noted = noted(data);
        let matching: Vec<&Item> = book
            .items
            .iter()
            .filter(|i| {
                listed(&book, i, accounts.as_deref())
                    && from.as_ref().is_none_or(|f| i.date >= *f)
                    && to.as_ref().is_none_or(|t| i.date <= *t)
                    && input.category.as_ref().is_none_or(|c| {
                        i.line.category.as_ref().is_some_and(|id| book.is_in(id, c))
                    })
                    && payee.is_none_or(|p| p.is_some() && i.line.payee.as_deref() == p)
                    && input.direction.is_none_or(|d| match d {
                        MoneyDirection::Out => matches!(i.line.way, Way::Out | Way::Refund),
                        MoneyDirection::In => i.line.way == Way::In,
                    })
                    && (words.is_empty() || found(&book, data, i, &words))
            })
            .collect();
        // A day closes with a balance only where every row of the day is here: with the
        // account's, or of all accounts with Net balance.
        let whole = input.category.is_none()
            && input.direction.is_none()
            && input.payee.is_none()
            && words.is_empty();
        // A group has no one balance.
        let closing = input
            .account
            .as_deref()
            .and_then(Id::account)
            .filter(|_| whole);
        let of_all = whole && input.account.is_none();
        let (start, end, next, prev) = page(&matching, &asked);
        let money_in = |i: &Item| {
            if i.line.way == Way::In { i.amount } else { 0 }
        };
        let mut all: Vec<MoneyDay> = Vec::new();
        for item in &matching[start..end] {
            if all.last().is_none_or(|d| d.date != item.date) {
                all.push(empty_day(&book, &item.date, closing, of_all));
            }
            if let Some(day) = all.last_mut() {
                day.out = day.out.saturating_add(item.net());
                day.money_in = day.money_in.saturating_add(money_in(item));
                day.rows.push(book.row(item, &noted));
            }
        }
        Ok(MoneyList {
            count: u32::try_from(matching.len()).unwrap_or(u32::MAX),
            out: total(matching.iter().map(|i| i.net())),
            money_in: total(matching.iter().map(|i| money_in(i))),
            days: all,
            next,
            prev,
            months: months(&book, &matching),
        })
    })
}

/// What a payee costs a month and since when.
fn monthly(book: &Book, key: &str) -> Option<String> {
    let seen = book.monthly.get(key)?;
    let since = month_name(*seen.amounts.keys().next()?);
    Some(format!(
        "{} every month, around the {}, since {since}",
        crate::text::rupees(seen.latest()),
        ordinal(seen.day)
    ))
}

/// `incoming` is whether the money in of one transaction is being looked at; None for the payee
/// alone, where the months show what was received only if nothing was ever paid.
fn payee_of(
    book: &Book,
    key: &str,
    until: i32,
    noted: &HashSet<u64>,
    incoming: Option<bool>,
) -> Option<MoneyPayee> {
    let payee = book.payees.get(key)?;
    let mine: Vec<&Item> = book
        .items
        .iter()
        .filter(|i| i.line.payee.as_deref() == Some(key))
        .collect();
    let mut by_month = HashMap::<i32, i64>::new();
    let mut in_by_month = HashMap::<i32, i64>::new();
    let mut paid = 0_i64;
    let mut received = 0_i64;
    for item in &mine {
        let in_month = by_month.entry(item.month).or_default();
        *in_month = in_month.saturating_add(item.net());
        match item.line.way {
            Way::Out => paid = paid.saturating_add(item.amount),
            // What moves a purchase to instalments undoes it: they are what is paid.
            Way::Refund if item.line.moved.is_some() => paid = paid.saturating_sub(item.amount),
            Way::In | Way::Refund => {
                received = received.saturating_add(item.amount);
                let came = in_by_month.entry(item.month).or_default();
                *came = came.saturating_add(item.amount);
            }
            _ => {}
        }
    }
    let payments = mine.iter().filter(|i| i.line.way == Way::Out).count();
    if incoming.unwrap_or(payments == 0) {
        by_month = in_by_month;
    }
    Some(MoneyPayee {
        face: book.payee_face(key),
        was: (payee.name != payee.read).then(|| mask(&payee.read, None)),
        category: Some(payee.category.clone()),
        placed: payee.placed,
        guessed: payee.guessed,
        paid,
        received,
        payments: u32::try_from(payments).unwrap_or(u32::MAX),
        entries: u32::try_from(mine.len()).unwrap_or(u32::MAX),
        monthly: monthly(book, key),
        columns: columns(book, until, |m| {
            by_month.get(&m).copied().unwrap_or_default()
        }),
        latest: mine
            .iter()
            .take(LATEST)
            .map(|i| book.row(i, noted))
            .collect(),
    })
}

pub(crate) fn payee(run: &Run, id: &str) -> Result<MoneyPayee, AppError> {
    let until = month_number(&run.now()).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let noted = noted(&inner.store.data);
        book.key_of(id)
            .and_then(|key| payee_of(&book, key, until, &noted, None))
            .ok_or_else(|| AppError::not_found("That payee is not here any more."))
    })
}

/// What each card received of a payment, largest first.
fn cards_paid(book: &Book, item: &Item) -> Vec<MoneyCardPaid> {
    let mut sides = book.cards_paid(item);
    sides.sort_by_key(|side| (std::cmp::Reverse(side.amount), side.id));
    sides
        .into_iter()
        .map(|side| MoneyCardPaid {
            id: Id::Transaction(side.id).to_string(),
            card: book.account_name(side.account),
            date: side.date.clone(),
            amount: side.amount,
        })
        .collect()
}

/// What tells of a transaction.
fn told(book: &Book, data: &Data, item: &Item) -> MoneyTold {
    let printings = data.transactions.get(&item.id).map(|t| &t.printings);
    if printings.is_some_and(|p| p.iter().any(|p| p.live && !p.app)) {
        return MoneyTold::Statement;
    }
    let covered = days(&item.date).is_some_and(|day| {
        let spans = book.account(item.account).map(|a| a.covered.as_slice());
        spans.is_some_and(|s| s.iter().any(|s| s.0 <= day && s.1 >= day))
    });
    if covered {
        MoneyTold::AppAlone
    } else {
        MoneyTold::AppSoFar
    }
}

pub(crate) fn transaction(run: &Run, id: &str) -> Result<MoneyTransaction, AppError> {
    let until = month_number(&run.now()).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let data = &inner.store.data;
        let item = Id::transaction(id)
            .and_then(|n| book.item(n))
            .ok_or_else(|| AppError::not_found("That transaction is not here any more."))?;
        let noted = noted(data);
        let account = book
            .account(item.account)
            .map_or_else(String::new, |a| match &a.ending {
                Some(ending) => format!("{}, ending {ending}", a.name),
                None => a.name.clone(),
            });
        let other = item
            .line
            .other
            .and_then(|o| book.item(u64::try_from(o).ok()?));
        let transfer = matches!(item.line.way, Way::Transfer).then(|| {
            let name = book.face(item).name;
            other.map_or(name, |other| {
                let to = if item.out { "To" } else { "From" };
                format!(
                    "{to} {}, {}",
                    book.account_name(other.account),
                    day_and_month(&other.date)
                )
            })
        });
        let paid_cards = cards_paid(&book, item);
        let printed = item
            .printed
            .iter()
            .map(|(statement, text)| MoneyPrinted {
                from: data
                    .statements
                    .get(statement)
                    .map_or_else(String::new, |s| mask(&s.file, None)),
                text: mask(text, item.reference.as_deref()),
            })
            .collect();
        Ok(MoneyTransaction {
            row: book.row(item, &noted),
            account,
            account_name: book.account_name(item.account),
            time: item.time.clone(),
            note: data.choice(Key::Note(item.id)).unwrap_or_default().into(),
            printed,
            plan: book.plan(item).map(|(purchase, instalments)| MoneyPlan {
                purchase: purchase.map(|i| book.row(i, &noted)),
                instalments: instalments.iter().map(|i| book.row(i, &noted)).collect(),
            }),
            transfer_after: other
                .filter(|_| transfer.is_some() && paid_cards.is_empty())
                .and_then(|other| other.balance.clone()),
            cards_paid: paid_cards,
            after: item.balance.clone(),
            after_with: book
                .balances
                .shared_after(item.id)
                .iter()
                .map(|&card| book.account_name(card))
                .collect(),
            told: told(&book, data, item),
            net: days(&item.date).and_then(|day| net(&book, day)),
            transfer,
            can_unlink: item.line.way == Way::Transfer,
            only_this: item.line.only_this,
            payee: item.line.payee.as_deref().and_then(|key| {
                let incoming = item.line.way == Way::In;
                payee_of(&book, key, until, &noted, Some(incoming))
            }),
        })
    })
}
