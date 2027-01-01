//! Balances after each transaction, on data built directly: a payment app's transactions among
//! a statement's. Every name, number and amount here is invented.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use serde_json::{Value, json};

use super::latest_first;
use crate::book::{Account, Book};
use crate::derive::Readings;
use crate::store::Data;
use crate::text::days;

const BANK: u64 = 1;
const CARD: u64 = 2;
const SECOND: u64 = 3;

/// A row: date, text, rupees (below zero for money out).
type Line<'a> = (&'a str, &'a str, i64);

/// A section: account, period, opening and closing in rupees, rows.
struct Section<'a> {
    account: u64,
    period: (&'a str, &'a str),
    owed: (Option<i64>, Option<i64>),
    rows: &'a [Line<'a>],
}

fn section<'a>(
    account: u64,
    period: (&'a str, &'a str),
    owed: (Option<i64>, Option<i64>),
    rows: &'a [Line<'a>],
) -> Section<'a> {
    Section {
        account,
        period,
        owed,
        rows,
    }
}

#[derive(Default)]
struct Built {
    data: Data,
    next: u64,
}

impl Built {
    fn new() -> Self {
        let mut all = Self {
            next: 100,
            ..Self::default()
        };
        for (id, kind, digits) in [
            (BANK, "bank", "7788"),
            (CARD, "card", "5310"),
            (SECOND, "card", "6628"),
        ] {
            let account = json!({"id": id, "issuer": "Harbour", "kind": kind,
                "name": format!("Harbour {digits}"), "digits": [digits], "live": true});
            let account = serde_json::from_value(account).unwrap();
            all.data.accounts.insert(id, account);
        }
        all
    }

    fn transaction(&mut self, account: u64, line: Line, statement: u64, app: bool, place: usize) {
        self.next += 1;
        let (date, text, rupees) = line;
        let t = json!({"id": self.next, "account": account, "out": rupees < 0,
            "amount": rupees.abs() * 100,
            "printings": [{"statement": statement, "place": [0, place], "live": true,
                "app": app, "date": date, "time": null, "text": text, "balance": null,
                "reference": null, "source_id": null}]});
        let t = serde_json::from_value(t).unwrap();
        self.data.transactions.insert(self.next, t);
    }

    fn statement(mut self, sections: &[Section]) -> Self {
        self.next += 1;
        let id = self.next;
        let paise = |r: Option<i64>| r.map(|r| r * 100);
        let read: Vec<Value> = sections
            .iter()
            .map(|s| {
                let rows: Vec<Value> = s
                    .rows
                    .iter()
                    .map(|(date, text, rupees)| {
                        json!({"date": date, "description": text,
                            "amount_paise": rupees.abs() * 100,
                            "direction": if *rupees < 0 { "debit" } else { "credit" }})
                    })
                    .collect();
                json!({"account": {}, "period": {"start": s.period.0, "end": s.period.1},
                    "summary": {"opening_paise": paise(s.owed.0),
                        "closing_paise": paise(s.owed.1)},
                    "transactions": rows, "checks": []})
            })
            .collect();
        let accounts: Vec<u64> = sections.iter().map(|s| s.account).collect();
        let statement = json!({"id": id, "file": "a.pdf", "kept": "a", "hash": id.to_string(),
            "added": "2026-12-01T10:00", "state": "counted", "since": "2026-12-01T10:00",
            "answer": {"version": 2, "outcome": "read", "kind": "statement", "statements": read},
            "accounts": accounts, "forced": false, "wrong": false, "reason": ""});
        let statement = serde_json::from_value(statement).unwrap();
        self.data.statements.insert(id, statement);
        for s in sections {
            for (place, &line) in s.rows.iter().enumerate() {
                self.transaction(s.account, line, id, false, place);
            }
        }
        self
    }

    /// A payment only the app tells of.
    fn app(mut self, account: u64, line: Line) -> Self {
        self.transaction(account, line, 1, true, 0);
        self
    }

    /// The book, with the accounts only the app tells of listed too.
    fn book(self) -> Book {
        let mut book = Book::new(&self.data, &mut Readings::default());
        let missing: HashSet<u64> = book
            .items
            .iter()
            .map(|i| i.account)
            .filter(|&a| book.account(a).is_none())
            .collect();
        for id in missing {
            let account = &self.data.accounts[&id];
            book.accounts.push(Account {
                id,
                name: account.name.clone(),
                kind: account.kind,
                ending: None,
                covered: Vec::new(),
            });
        }
        book.work_out_balances(&self.data);
        last_rows_close_their_day(&book);
        book
    }
}

/// The last row of each day has what its account, or its card bill, closes the day with.
fn last_rows_close_their_day(book: &Book) {
    let mut seen: HashSet<(String, u64)> = HashSet::new();
    for item in latest_first(book) {
        let on = book.balances.on(days(&item.date).unwrap(), &book.accounts);
        let ids = [item.account];
        let Some(line) = on.of(&ids).next() else {
            continue;
        };
        if line
            .accounts
            .iter()
            .all(|&a| !seen.contains(&(item.date.clone(), a)))
        {
            assert_eq!(
                item.balance.as_ref().map(|b| b.amount),
                Some(line.balance.amount),
                "{} {:?}",
                item.date,
                item.printed
            );
        }
        seen.extend(line.accounts.iter().map(|&a| (item.date.clone(), a)));
    }
}

/// The balance after the transaction of an account on a day with an amount: rupees, and
/// whether estimated.
fn after(book: &Book, account: u64, date: &str, rupees: i64) -> (i64, bool) {
    let item = book
        .items
        .iter()
        .find(|i| i.account == account && i.date == date && i.amount == rupees.abs() * 100)
        .unwrap();
    let balance = item.balance.as_ref().unwrap();
    (balance.amount / 100, balance.worked_out)
}

/// What one account, or its bill, stands at on a day.
fn at(book: &Book, account: u64, date: &str) -> Option<(i64, bool)> {
    let on = book.balances.on(days(date).unwrap(), &book.accounts);
    let ids = [account];
    let line = on.of(&ids).next()?;
    Some((line.balance.amount / 100, line.balance.worked_out))
}

const SEP: (&str, &str) = ("2026-09-01", "2026-09-30");
const OCT: (&str, &str) = ("2026-10-01", "2026-10-31");
const NOV: (&str, &str) = ("2026-11-01", "2026-11-30");

#[test]
fn a_bank_is_carried_past_its_statements_and_back_before_them() {
    let book = Built::new()
        .statement(&[section(
            BANK,
            SEP,
            (Some(1000), Some(900)),
            &[("2026-09-10", "ZORBA", -100)],
        )])
        .statement(&[section(BANK, NOV, (Some(500), Some(500)), &[])])
        .app(BANK, ("2026-08-20", "Paid to Quill", -30))
        // On a covered day: it shows the running amount and moves nothing.
        .app(BANK, ("2026-09-10", "Paid to Marlin", -40))
        .app(BANK, ("2026-10-05", "Paid to Quill", -50))
        .app(BANK, ("2026-12-05", "Paid to Quill", -60))
        .app(BANK, ("2026-12-05", "Paid to Marlin", -15))
        .book();
    assert_eq!(after(&book, BANK, "2026-09-10", -100), (900, false));
    assert!(!after(&book, BANK, "2026-09-10", -40).1);
    assert_eq!(after(&book, BANK, "2026-08-20", -30), (1000, true));
    assert_eq!(at(&book, BANK, "2026-08-19"), None);
    assert_eq!(after(&book, BANK, "2026-10-05", -50), (850, true));
    assert_eq!(at(&book, BANK, "2026-10-20"), Some((850, true)));
    assert_eq!(at(&book, BANK, "2026-11-15"), Some((500, false)));
    assert_eq!(at(&book, BANK, "2026-12-10"), Some((425, true)));
}

#[test]
fn an_account_only_the_app_tells_of_starts_from_nothing() {
    let book = Built::new()
        .app(BANK, ("2026-10-05", "Paid to Quill", -50))
        .app(BANK, ("2026-11-05", "Received from Asha", 80))
        .book();
    assert_eq!(after(&book, BANK, "2026-10-05", -50), (-50, true));
    assert_eq!(after(&book, BANK, "2026-11-05", 80), (30, true));
    assert_eq!(at(&book, BANK, "2026-10-04"), None);
    let account = book.account(BANK).unwrap();
    let day = |d| days(d).unwrap();
    assert!(!book.balances.silent(account, day("2027-01-04")));
    assert!(book.balances.silent(account, day("2027-01-05")));
}

#[test]
fn an_app_purchase_and_the_payment_of_a_bill_count_once() {
    let built = || {
        Built::new()
            .statement(&[section(
                CARD,
                OCT,
                (Some(0), Some(4000)),
                &[("2026-10-05", "ZORBA", -4000)],
            )])
            .statement(&[section(BANK, OCT, (Some(9000), Some(9000)), &[])])
            .app(BANK, ("2026-11-10", "Paid to HARBOUR CARD XX5310", -4000))
            .app(CARD, ("2026-11-12", "Paid to Quill", -300))
    };
    let book = built().book();
    assert_eq!(at(&book, CARD, "2026-11-09"), Some((4000, true)));
    assert_eq!(at(&book, CARD, "2026-11-10"), Some((0, true)));
    assert_eq!(after(&book, CARD, "2026-11-12", -300), (300, true));
    assert_eq!(after(&book, BANK, "2026-11-10", -4000), (5000, true));
    // The receipt comes on a later statement: still taken off once, and the purchase, now
    // on the statement's own day, is not added a second time.
    let book = built()
        .statement(&[section(
            CARD,
            NOV,
            (Some(4000), Some(300)),
            &[
                ("2026-11-12", "PAYMENT RECEIVED - THANK YOU", 4000),
                ("2026-11-13", "QUILL", -300),
            ],
        )])
        .book();
    assert_eq!(at(&book, CARD, "2026-11-11"), Some((4000, false)));
    assert_eq!(at(&book, CARD, "2026-11-30"), Some((300, false)));
}

#[test]
fn a_card_with_no_statement_is_owed_from_nothing() {
    let book = Built::new()
        .app(CARD, ("2026-10-05", "Paid to Quill", -50))
        .app(CARD, ("2026-11-05", "Paid to Quill", -70))
        .book();
    assert_eq!(after(&book, CARD, "2026-10-05", -50), (50, true));
    assert_eq!(after(&book, CARD, "2026-11-05", -70), (120, true));
    assert_eq!(at(&book, CARD, "2026-10-04"), None);
}

#[test]
fn before_a_first_bill_the_card_is_gone_back_from_it() {
    let book = Built::new()
        .statement(&[section(
            CARD,
            NOV,
            (None, Some(900)),
            &[
                ("2026-11-05", "ZORBA", -400),
                // Two alike are two.
                ("2026-11-06", "QUILL", -50),
                ("2026-11-06", "QUILL", -50),
            ],
        )])
        .app(CARD, ("2026-10-05", "Paid to Quill", -50))
        .book();
    assert_eq!(after(&book, CARD, "2026-10-05", -50), (400, true));
    assert_eq!(at(&book, CARD, "2026-11-30"), Some((900, false)));
    assert_eq!(at(&book, CARD, "2026-11-04"), Some((400, true)));
}

#[test]
fn cards_of_one_bill_have_one_balance_one_not_listed_too() {
    let shared = [
        section(
            CARD,
            OCT,
            (Some(0), Some(300)),
            &[("2026-10-05", "ZORBA", -300)],
        ),
        section(SECOND, OCT, (Some(0), Some(300)), &[]),
    ];
    let book = Built::new()
        .statement(&shared)
        .statement(&[section(CARD, NOV, (Some(300), Some(300)), &[])])
        .app(CARD, ("2026-12-03", "Paid to Quill", -20))
        .app(SECOND, ("2026-12-03", "Paid to Marlin", -5))
        .book();
    assert_eq!(at(&book, CARD, "2026-12-03"), Some((325, true)));
    assert_eq!(at(&book, SECOND, "2026-12-03"), Some((325, true)));
    let both = [CARD, SECOND];
    let mut others: Vec<u64> = latest_first(&book)
        .filter(|i| i.date == "2026-12-03")
        .flat_map(|i| book.balances.shared_after(i.id).to_vec())
        .collect();
    others.sort_unstable();
    assert_eq!(others, both);
}

/// A purchase moved to instalments in a bill whose totals leave those rows out.
#[test]
fn instalments_move_nothing_where_a_bill_adds_up_without_them() {
    let rows: &[Line] = &[
        ("2026-11-04", "ZORBA TRADERS", -9000),
        ("2026-11-06", "TRANSFER TO MERCHANT EMI SPRINGFIELD", 9000),
        ("2026-11-17", "FP EMI 01/03(EXCL TAX 1.00)", -3100),
    ];
    let book = |closing| {
        Built::new()
            .statement(&[section(CARD, NOV, (Some(0), Some(closing)), rows)])
            .book()
    };
    let without = book(9000);
    assert_eq!(after(&without, CARD, "2026-11-04", -9000), (9000, false));
    assert_eq!(after(&without, CARD, "2026-11-06", 9000), (9000, false));
    assert_eq!(after(&without, CARD, "2026-11-17", -3100), (9000, false));
    let with = book(3100);
    assert_eq!(after(&with, CARD, "2026-11-06", 9000), (0, false));
    assert_eq!(after(&with, CARD, "2026-11-17", -3100), (3100, false));
}

#[test]
fn a_bill_that_prints_no_opening_is_borne_out_from_the_closing_before() {
    let october: &[Line] = &[("2026-10-05", "ZORBA", -300)];
    let november: &[Line] = &[("2026-11-05", "QUILL", -200)];
    let book = Built::new()
        .statement(&[section(CARD, OCT, (Some(0), Some(300)), october)])
        .statement(&[section(CARD, NOV, (None, Some(500)), november)])
        .book();
    assert_eq!(after(&book, CARD, "2026-11-05", -200), (500, false));
    assert_eq!(at(&book, CARD, "2026-11-03"), Some((300, false)));
}

/// Cards 5310 and 6628 share October's and December's bill. November's two list the first
/// alone, and each is held in two files, as one came by mail and the other by hand.
#[test]
fn a_card_left_out_of_a_bill_held_twice_is_still_within_it() {
    let alone = |period| [section(CARD, period, (Some(3000), Some(3000)), &[])];
    let early = alone(("2026-11-01", "2026-11-15"));
    let late = alone(("2026-11-16", "2026-11-30"));
    let book = Built::new()
        .statement(&[
            section(
                CARD,
                ("2026-10-01", "2026-10-31"),
                (Some(0), Some(3000)),
                &[("2026-10-05", "ZORBA TRADERS", -2000)],
            ),
            section(
                SECOND,
                ("2026-10-01", "2026-10-31"),
                (Some(0), Some(3000)),
                &[("2026-10-09", "QUILL PAPER", -1000)],
            ),
        ])
        .statement(&early)
        .statement(&early)
        .statement(&late)
        .statement(&late)
        .statement(&[
            section(
                CARD,
                ("2026-12-01", "2026-12-20"),
                (Some(3000), Some(3700)),
                &[("2026-12-08", "ZORBA TRADERS", -500)],
            ),
            section(
                SECOND,
                ("2026-12-01", "2026-12-20"),
                (Some(3000), Some(3700)),
                &[("2026-12-05", "QUILL PAPER", -200)],
            ),
        ])
        .book();
    assert_eq!(after(&book, SECOND, "2026-12-05", 200), (3200, false));
    assert_eq!(after(&book, CARD, "2026-12-08", 500), (3700, false));
    last_rows_close_their_day(&book);
}

/// Some banks round what a bill comes to: by less than a rupee it still adds up.
#[test]
fn a_bill_rounded_to_the_rupee_is_borne_out() {
    let built = |paise: i64| {
        let mut all = Built::new()
            .statement(&[section(
                CARD,
                ("2026-10-01", "2026-10-31"),
                (Some(0), Some(1000)),
                &[("2026-10-05", "ZORBA TRADERS", -1000)],
            )])
            .statement(&[section(
                CARD,
                ("2026-11-01", "2026-11-30"),
                (Some(1000), Some(1500)),
                &[
                    ("2026-11-05", "QUILL PAPER", -300),
                    ("2026-11-09", "ZORBA TRADERS", -200),
                ],
            )]);
        let statement = all.data.statements.values_mut().last().unwrap();
        let bill = &mut statement.answer.as_mut().unwrap().statements[0];
        bill.summary.closing_paise = Some(150_000 + paise);
        all.book()
    };
    let estimated = |paise| after(&built(paise), CARD, "2026-11-05", 300).1;
    assert!(!estimated(-40));
    assert!(!estimated(99));
    assert!(estimated(100));
}
