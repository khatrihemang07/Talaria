//! The list of transactions with its search, one transaction and one payee.

use std::collections::{HashMap, HashSet};

use talaria_core::AppError;

use crate::book::{Book, Item, noted};
use crate::derive::Way;
use crate::ids::{Id, Key};
use crate::mask::mask;
use crate::run::Run;
use crate::store::Data;
use crate::text::{date_of, day_and_month, days, grouped, month_name, month_number};
use crate::types::{
    MoneyAccountKind, MoneyCardPaid, MoneyDay, MoneyDayBalance, MoneyDirection, MoneyList,
    MoneyListInput, MoneyPayee, MoneyPlan, MoneyPrinted, MoneyTransaction,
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
    let mut hay = vec![
        book.face(item).name,
        book.account_name(item.account),
        category.map(|c| c.name.clone()).unwrap_or_default(),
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
    if input.month.is_some() && (from.is_some() || to.is_some()) {
        return Err(AppError::validation("Choose a month or days, not both."));
    }
    if from.is_some() && to.is_some() && from > to {
        return Err(AppError::validation("The first day is after the last."));
    }
    Ok((from, to))
}

/// The balance printed right after a transaction, where its statement printed one.
fn after(book: &Book, data: &Data, item: &Item) -> Option<MoneyDayBalance> {
    let kind = book.account(item.account)?.kind;
    if kind == MoneyAccountKind::Card {
        return None;
    }
    let printings = &data.transactions.get(&item.id)?.printings;
    let balance = printings
        .iter()
        .filter(|p| p.live)
        .find_map(|p| p.balance)?;
    // A loan's is what is owed, printed with either sign.
    let owed = kind == MoneyAccountKind::Loan;
    Some(MoneyDayBalance {
        amount: if owed {
            balance.saturating_abs()
        } else {
            balance
        },
        owed,
        worked_out: false,
    })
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

pub(crate) fn list(run: &Run, input: MoneyListInput) -> Result<MoneyList, AppError> {
    let (from, to) = days_asked(&input)?;
    run.with(|inner| {
        let book = inner.book();
        let data = &inner.store.data;
        let month = input.month.as_deref().and_then(month_number);
        if input.month.is_some() && month.is_none() {
            return Err(AppError::validation("That is not a month."));
        }
        let account = input.account.as_deref().map(Id::account);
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
        let matching = book.items.iter().filter(|i| {
            // A transfer is one row, the side that paid; an account's own list has its side.
            (account.is_some() || !i.hidden())
                && month.is_none_or(|m| i.month == m)
                && from.as_ref().is_none_or(|f| i.date >= *f)
                && to.as_ref().is_none_or(|t| i.date <= *t)
                && input
                    .category
                    .as_ref()
                    .is_none_or(|c| i.line.category.as_ref() == Some(c))
                && account.is_none_or(|a| a == Some(i.account))
                && payee.is_none_or(|p| p.is_some() && i.line.payee.as_deref() == p)
                && input.direction.is_none_or(|d| match d {
                    MoneyDirection::Out => matches!(i.line.way, Way::Out | Way::Refund),
                    MoneyDirection::In => i.line.way == Way::In,
                })
                && (words.is_empty() || found(&book, data, i, &words))
        });
        // A day closes with a balance only where every row of the day is here: with the
        // account's, or of all accounts with Net balance.
        let whole = input.category.is_none()
            && input.direction.is_none()
            && input.payee.is_none()
            && words.is_empty();
        let closing = account.flatten().filter(|_| whole);
        let of_all = whole && account.is_none();
        let mut list = MoneyList {
            count: 0,
            out: 0,
            money_in: 0,
            days: Vec::new(),
            next: None,
        };
        let mut rows = 0;
        for item in matching {
            list.count += 1;
            let money_in = if item.line.way == Way::In {
                item.amount
            } else {
                0
            };
            list.out = list.out.saturating_add(item.net());
            list.money_in = list.money_in.saturating_add(money_in);
            if input
                .after
                .as_ref()
                .is_some_and(|after| item.date >= *after)
            {
                continue;
            }
            // Whole days only: a new one starts a page once this one is full.
            if list.days.last().is_none_or(|d| d.date != item.date) {
                if rows >= PAGE {
                    if list.next.is_none() {
                        list.next = list.days.last().map(|d| d.date.clone());
                    }
                    continue;
                }
                let day = empty_day(&book, &item.date, closing, of_all);
                list.days.push(day);
            }
            if let Some(day) = list.days.last_mut().filter(|d| d.date == item.date) {
                day.out = day.out.saturating_add(item.net());
                day.money_in = day.money_in.saturating_add(money_in);
                day.rows.push(book.row(item, &noted));
                rows += 1;
            }
        }
        Ok(list)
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

pub(crate) fn ordinal(day: u32) -> String {
    let end = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{end}")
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
        let transfer = matches!(item.line.way, Way::Transfer).then(|| {
            let name = book.face(item).name;
            item.line
                .other
                .and_then(|o| book.item(u64::try_from(o).ok()?))
                .map_or(name, |other| {
                    let to = if item.out { "To" } else { "From" };
                    format!(
                        "{to} {}, {}",
                        book.account_name(other.account),
                        day_and_month(&other.date)
                    )
                })
        });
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
            cards_paid: cards_paid(&book, item),
            after: after(&book, data, item),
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
