//! What repeats, who nobody placed, what stopped, and what the settings page shows.

use std::collections::{HashMap, HashSet};

use talaria_core::AppError;

use crate::book::{Book, UNSORTED};
use crate::count;
use crate::derive::Way;
use crate::ids::Id;
use crate::mask::mask;
use crate::model::{State, Statement};
use crate::passwords;
use crate::reader::{Direction, Section};
use crate::run::{Inner, Run};
use crate::statements::unknown;
use crate::text::{
    date_of, day_and_month, month_name, month_number, month_of, period, total as sum,
};
use crate::types::{
    MoneyAccount, MoneyCategoryUse, MoneyCheck, MoneyDot, MoneyHoldings, MoneyKind,
    MoneyMonthState, MoneyMonthly, MoneyMonthlyGroup, MoneyMonthlyRow, MoneyNewAccount,
    MoneySavedPassword, MoneyStatement, MoneyStop, MoneyStopKind, MoneyStopLine, MoneyStopRow,
    MoneyWho, MoneyWhoName, MoneyWhoPayment,
};
use crate::views::list::ordinal;

/// ₹1,000: what a name must have been paid to be worth asking about.
const WORTH_ASKING: i64 = 100_000;

fn count_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// People and shops nobody placed, largest first.
pub(crate) fn who_names(book: &Book) -> Vec<MoneyWhoName> {
    let mut months = book.open_months();
    if months.is_empty() {
        months = book.months.keys().copied().collect();
    }
    months.drain(..months.len().saturating_sub(6));
    let months: HashSet<i32> = months.into_iter().collect();
    let mut by_payee: HashMap<&str, Vec<_>> = HashMap::new();
    for item in &book.items {
        if let Some(key) = &item.line.payee
            && (item.line.way == Way::Out || item.line.moved.is_some())
            && months.contains(&item.month)
            && book
                .payees
                .get(key)
                .is_some_and(|p| !p.placed && p.kind != MoneyKind::Bank)
        {
            by_payee.entry(key).or_default().push(item);
        }
    }
    let mut names: Vec<MoneyWhoName> = by_payee
        .into_iter()
        .filter_map(|(key, mut items)| {
            // A purchase moved to instalments is not paid beside them.
            let total = sum(items.iter().map(|i| i.net()));
            items.retain(|i| i.line.way == Way::Out);
            (total >= WORTH_ASKING).then(|| MoneyWhoName {
                face: book.payee_face(key),
                total,
                payments: count_of(items.len()),
                since: month_of(items.last().map_or(0, |i| i.month)),
                latest: items
                    .iter()
                    .take(3)
                    .map(|i| MoneyWhoPayment {
                        date: i.date.clone(),
                        account: book.account_name(i.account),
                        amount: i.amount,
                        message: i.line.message.as_deref().map(|m| mask(m, None)),
                    })
                    .collect(),
            })
        })
        .collect();
    names.sort_by(|a, b| (b.total, &a.face.name).cmp(&(a.total, &b.face.name)));
    names.truncate(10);
    names
}

pub(crate) fn who(run: &Run) -> Result<MoneyWho, AppError> {
    run.with(|inner| {
        Ok(MoneyWho {
            names: who_names(&inner.book()),
        })
    })
}

const GROUPS: [&str; 4] = ["Loans and investments", "Home and bills", "People", "Other"];

fn note_on(amounts: &std::collections::BTreeMap<i32, i64>) -> Option<String> {
    let all: Vec<(i32, i64)> = amounts.iter().map(|a| (*a.0, *a.1)).collect();
    let latest = all.last()?.1;
    // A step: one amount, and another since.
    if let Some(at) = all.iter().rposition(|a| a.1 != latest) {
        let before = all[at].1;
        let stepped = all[..=at].iter().all(|a| a.1 == before) && at >= 1;
        if stepped {
            let how = if latest > before { "more" } else { "less" };
            let by = crate::text::rupees((latest - before).abs());
            let month = month_name(all[at + 1].0);
            return Some(format!("{by} {how} since {}", &month[..3]));
        }
        let low = all.iter().map(|a| a.1).min()?;
        let high = all.iter().map(|a| a.1).max()?;
        if (high - low) * 20 > high {
            return Some("Amount varies".into());
        }
    }
    None
}

pub(crate) fn monthly(run: &Run) -> Result<MoneyMonthly, AppError> {
    let now = month_number(&run.now()).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let month = book.open_months().last().copied();
        let until = month.map_or(now, |m| {
            book.months.keys().next_back().map_or(m, |l| (*l).max(m))
        });
        let mut groups: [Vec<MoneyMonthlyRow>; 4] = Default::default();
        let mut seen_now = 0;
        for (key, seen) in &book.monthly {
            let Some(payee) = book.payees.get(key) else {
                continue;
            };
            let first = *seen.amounts.keys().next().unwrap_or(&until);
            let paid: HashSet<i32> = book
                .items
                .iter()
                .filter(|i| i.line.way == Way::Out && i.line.payee.as_ref() == Some(key))
                .map(|i| i.month)
                .collect();
            seen_now += u32::from(month.is_some_and(|m| paid.contains(&m)));
            let dots = (until - 11..=until)
                .map(|m| {
                    if paid.contains(&m) {
                        MoneyDot::Seen
                    } else if m < first {
                        MoneyDot::Before
                    } else if book.state(m) == MoneyMonthState::Open {
                        MoneyDot::Missed
                    } else {
                        MoneyDot::Unknown
                    }
                })
                .collect();
            let group = match payee.category.as_str() {
                "loans" | "investments" => 0,
                "home" => 1,
                _ if payee.kind == MoneyKind::Person => 2,
                _ => 3,
            };
            groups[group].push(MoneyMonthlyRow {
                face: book.payee_face(key),
                category: Some(payee.category.clone()),
                amount: seen.latest(),
                day: format!("Around the {}", ordinal(seen.day)),
                note: note_on(&seen.amounts),
                dots,
            });
        }
        let groups: Vec<MoneyMonthlyGroup> = GROUPS
            .into_iter()
            .zip(groups)
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(name, mut rows)| {
                rows.sort_by(|a, b| (b.amount, &a.face.name).cmp(&(a.amount, &b.face.name)));
                MoneyMonthlyGroup {
                    name: name.into(),
                    total: sum(rows.iter().map(|r| r.amount)),
                    rows,
                }
            })
            .collect();
        Ok(MoneyMonthly {
            month: month.map(month_of),
            total: sum(groups.iter().map(|g| g.total)),
            seen: seen_now,
            of: count_of(book.monthly.len()),
            months: (until - 11..=until).map(month_of).collect(),
            groups,
        })
    })
}

// ---------- stops ----------

/// Whether a password is being tried on it now.
fn tried(inner: &Inner, s: &Statement) -> bool {
    s.trying && s.state == State::Waiting && !inner.stuck.contains_key(&s.id)
}

fn stop_row(inner: &Inner, s: &Statement) -> Option<MoneyStopRow> {
    let (from, to) = s.period();
    let period = period(from.as_deref(), to.as_deref());
    let file = mask(&s.file, None);
    let detail = if period.is_empty() {
        file
    } else {
        format!("{file}, {period}")
    };
    let state = if tried(inner, s) {
        State::Password
    } else {
        s.state
    };
    let (kind, title) = match state {
        State::Password => (
            MoneyStopKind::Password,
            "A statement needs a password".into(),
        ),
        State::Figures => (MoneyStopKind::Figures, "A statement does not add up".into()),
        State::Account => {
            let groups = unknown(&inner.store, s);
            let ending = groups
                .first()
                .and_then(|g| {
                    let section = &s.answer.as_ref()?.statements[g[0]];
                    count::visible_digits(section)
                })
                .map(|d| d[d.len().saturating_sub(4)..].to_string());
            let title = match (groups.len(), ending) {
                (0 | 1, Some(ending)) => format!("A new account: ending {ending}"),
                (0 | 1, None) => "A new account".into(),
                (n, _) => format!("{n} new accounts"),
            };
            (MoneyStopKind::Account, title)
        }
        _ => return None,
    };
    Some(MoneyStopRow {
        id: Id::Statement(s.id).to_string(),
        kind,
        title,
        detail,
    })
}

/// What waits for the user, the longest wait first.
pub(crate) fn stop_rows(inner: &Inner) -> Vec<MoneyStopRow> {
    let mut stopped: Vec<&Statement> = inner
        .store
        .data
        .statements
        .values()
        .filter(|s| s.state.stop())
        .collect();
    stopped.sort_by(|a, b| (&a.since, a.id).cmp(&(&b.since, b.id)));
    stopped.iter().filter_map(|s| stop_row(inner, s)).collect()
}

fn check(name: &str, printed: Option<i64>, read: Option<i64>, text: String) -> MoneyCheck {
    MoneyCheck {
        name: name.into(),
        printed,
        read,
        text,
    }
}

/// What did not add up in one section, in words and, where printed, in figures.
fn failures(section: &Section) -> Vec<MoneyCheck> {
    let sum = |way| {
        section
            .transactions
            .iter()
            .filter(|t| t.direction == way)
            .fold((0_i64, 0_i64), |a, t| {
                (a.0.saturating_add(t.amount_paise), a.1 + 1)
            })
    };
    let (out, outs) = sum(Direction::Debit);
    let (into, ins) = sum(Direction::Credit);
    let said = &section.summary;
    let mut all = Vec::new();
    for failed in section.checks.iter().filter(|c| c.outcome == "failed") {
        let before = all.len();
        match failed.name.as_str() {
            "summary_totals" => {
                for (name, printed, read) in [
                    ("Money out", said.total_debit_paise, out),
                    ("Money in", said.total_credit_paise, into),
                ] {
                    if let Some(printed) = printed.filter(|p| *p != read) {
                        let text = format!("{name} read does not match what is printed.");
                        all.push(check(name, Some(printed), Some(read), text));
                    }
                }
                if all.len() == before {
                    let read = said
                        .opening_paise
                        .map(|o| o.saturating_add(into).saturating_sub(out));
                    all.push(check(
                        "Closing balance",
                        said.closing_paise,
                        read,
                        "The closing balance does not follow from the payments.".into(),
                    ));
                }
            }
            "row_counts" => {
                for (name, printed, read) in [
                    ("Payments out", said.debit_count, outs),
                    ("Payments in", said.credit_count, ins),
                ] {
                    if let Some(printed) = printed.filter(|p| *p != read) {
                        let text = format!("{name}: {printed} printed, {read} read.");
                        all.push(check(name, None, None, text));
                    }
                }
            }
            _ => all.push(check(
                "Running balance",
                None,
                None,
                "The balance after some payments does not follow from the one before.".into(),
            )),
        }
        if all.len() == before {
            all.push(check(
                "A check",
                None,
                None,
                "Its figures do not add up.".into(),
            ));
        }
    }
    all
}

pub(crate) fn stop(run: &Run, id: &str) -> Result<MoneyStop, AppError> {
    run.with(|inner| {
        let gone = || AppError::not_found("That statement no longer waits.");
        let s = Id::statement(id)
            .and_then(|n| inner.store.data.statements.get(&n))
            .filter(|s| s.state.stop() || tried(inner, s))
            .ok_or_else(gone)?;
        let row = stop_row(inner, s).ok_or_else(gone)?;
        let sections: &[Section] = s.answer.as_ref().map_or(&[], |a| &a.statements);
        let accounts = if s.state == State::Account {
            let new: Vec<&Section> = unknown(&inner.store, s)
                .iter()
                .map(|group| &sections[group[0]])
                .collect();
            new.iter()
                .zip(count::suggested(&inner.store, &new))
                .zip(0..)
                .map(|((section, name), n)| MoneyNewAccount {
                    id: Id::NewAccount(n).to_string(),
                    name: mask(&name, None),
                    kind: count::kind_of(section),
                    ending: count::visible_digits(section)
                        .map(|d| d[d.len().saturating_sub(4)..].to_string()),
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut checks = Vec::new();
        if s.state == State::Figures {
            checks = sections.iter().flat_map(failures).collect();
            if checks.is_empty() {
                checks.push(check(
                    "Nothing to check it against",
                    None,
                    None,
                    "It prints no totals or balances to check what was read.".into(),
                ));
            }
        }
        let rows = sections.iter().flat_map(|s| &s.transactions);
        Ok(MoneyStop {
            row,
            wrong: s.wrong,
            trying: tried(inner, s),
            accounts,
            checks,
            transactions: count_of(rows.clone().count()),
            sample: rows
                .take(10)
                .map(|t| MoneyStopLine {
                    date: t.date.clone(),
                    text: mask(&t.description, t.reference.as_deref()),
                    amount: t.amount_paise,
                    out: t.direction == Direction::Debit,
                })
                .collect(),
        })
    })
}

// ---------- the settings page ----------

fn accounts(book: &Book) -> Vec<MoneyAccount> {
    let mut all: Vec<MoneyAccount> = book
        .accounts
        .iter()
        .map(|a| {
            let gaps: Vec<String> = a
                .covered
                .windows(2)
                .map(|w| {
                    let (from, to) = (date_of(w[0].1 + 1), date_of(w[1].0 - 1));
                    let whole = from.ends_with("-01")
                        && date_of(w[1].0).ends_with("-01")
                        && from.get(..7) == to.get(..7);
                    if whole {
                        let month = month_number(&from).map_or("", month_name);
                        format!("{month} {}", &from[..4])
                    } else {
                        format!("{} to {}", day_and_month(&from), day_and_month(&to))
                    }
                })
                .collect();
            let last = a.covered.last();
            MoneyAccount {
                id: Id::Account(a.id).to_string(),
                name: a.name.clone(),
                kind: a.kind,
                ending: a.ending.clone(),
                transactions: count_of(book.items.iter().filter(|i| i.account == a.id).count()),
                from: last.map(|s| date_of(s.0)),
                to: last.map(|s| date_of(s.1)),
                gap: (!gaps.is_empty()).then(|| format!("Nothing for {}", gaps.join(", "))),
            }
        })
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

fn statements(inner: &Inner, book: &Book) -> Vec<MoneyStatement> {
    // How many transactions only one statement has, and how many a payment app named.
    let data = &inner.store.data;
    let mut added: HashMap<u64, u32> = HashMap::new();
    let mut has: HashMap<u64, u32> = HashMap::new();
    let mut paid = HashSet::new();
    for t in data.transactions.values() {
        let mut from: Vec<u64> = t
            .printings
            .iter()
            .filter(|p| p.live)
            .map(|p| p.statement)
            .collect();
        from.sort_unstable();
        from.dedup();
        for id in &from {
            *has.entry(*id).or_default() += 1;
        }
        if let [only] = from.as_slice() {
            *added.entry(*only).or_default() += 1;
        }
    }
    for item in &book.items {
        if let Some(reference) = &item.reference {
            paid.insert((reference.as_str(), item.amount));
        }
    }
    let mut all: Vec<MoneyStatement> = data
        .statements
        .values()
        .filter(|s| s.state == State::Counted)
        .map(|s| {
            let (from, to) = s.period();
            let mut names: Vec<String> = s
                .accounts
                .iter()
                .flatten()
                .map(|a| book.account_name(*a))
                .collect();
            names.dedup();
            let sections = s.answer.iter().flat_map(|a| &a.statements);
            let rows = sections.flat_map(|s| &s.transactions);
            let (transactions, own) = if s.payments() {
                let matched = rows.clone().filter(|r| {
                    r.reference
                        .as_deref()
                        .is_some_and(|f| paid.contains(&(f, r.amount_paise)))
                });
                (count_of(rows.clone().count()), count_of(matched.count()))
            } else {
                (
                    has.get(&s.id).copied().unwrap_or_default(),
                    added.get(&s.id).copied().unwrap_or_default(),
                )
            };
            MoneyStatement {
                id: Id::Statement(s.id).to_string(),
                file: mask(&s.file, None),
                about: if s.payments() {
                    "PhonePe names".into()
                } else {
                    names.join(", ")
                },
                from,
                to,
                transactions,
                added: own,
                on: s.added.get(..10).unwrap_or_default().into(),
            }
        })
        .collect();
    all.sort_by(|a, b| (&b.to, &b.on, &b.id).cmp(&(&a.to, &a.on, &a.id)));
    all
}

pub(crate) fn holdings(run: &Run) -> Result<MoneyHoldings, AppError> {
    run.with(|inner| {
        let book = inner.book();
        let categories = book
            .categories
            .iter()
            .filter(|c| c.id != UNSORTED)
            .map(|c| MoneyCategoryUse {
                category: c.clone(),
                payees: count_of(book.payees.values().filter(|p| p.category == c.id).count()),
                transactions: count_of(
                    book.items
                        .iter()
                        .filter(|i| i.line.category.as_deref() == Some(c.id.as_str()))
                        .count(),
                ),
            })
            .collect();
        Ok(MoneyHoldings {
            reader: inner.reader.clone(),
            accounts: accounts(&book),
            statements: statements(inner, &book),
            passwords: passwords::all(&run.dir)
                .into_iter()
                .filter(|p| !p.removed)
                .map(|p| MoneySavedPassword {
                    id: Id::Password(p.id).to_string(),
                    name: mask(&p.name, None),
                    opened: p.opened,
                })
                .collect(),
            categories,
        })
    })
}
