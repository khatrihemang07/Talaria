//! The Sandbox's invented statements and the reader that "reads" them, after the data of the
//! approved design. No real bank, person or shop.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use talaria_core::AppError;

use crate::book::Book;
use crate::count;
use crate::derive::Readings;
use crate::ids::{Id, Key};
use crate::model::{State, Statement};
use crate::passwords::{self, Password, write_private};
use crate::reader::{self, Answer, Ask, Reader};
use crate::run::Run;
use crate::store::{Store, failed};
use crate::text::{days, hex};
use crate::types::MoneyAccountKind;

mod months;
mod year;

use months::{card_bills, month_of, quiet_card, rewards};
use year::{Acct, year};

/// The password of every locked file of the Sandbox.
const PASSWORD: &str = "sandbox";
const SLOW: Duration = Duration::from_secs(8);

/// Who is paid: the marker in the printed text, the name the user gave and the category they
/// chose. No category for those still to be placed.
type Payee = (&'static str, Option<&'static str>, Option<&'static str>);

const PLACED: &[Payee] = &[
    ("MAHENDRA SET", Some("Rent"), Some("home.rent")),
    ("LAXMI DEVGA", Some("Maid"), Some("home.domestic_help")),
    ("KAMALA VEDU", Some("Kamala Vedula"), Some("family")),
    ("GREENBASKET", None, Some("food.groceries")),
    ("KIRANA CORNE", None, Some("food.groceries")),
    ("MORNING DAIR", None, Some("food.groceries")),
    ("ORCHARD LANE", None, Some("food.groceries")),
    ("CHAI ADDA", None, Some("food.eating_out")),
    ("DOSA POINT", None, Some("food.eating_out")),
    ("SPICE ROUTE", None, Some("food.eating_out")),
    ("TIFFIN BOX", None, Some("food.delivery")),
    ("EMBER AND OA", None, Some("food.eating_out")),
    ("YELLOWKITE C", None, Some("transport.cabs")),
    ("METRO TOP-UP", None, Some("transport")),
    ("RIDGEWAY FUE", None, Some("transport.fuel")),
    ("NORTHLINE RA", None, Some("trips.trains")),
    ("CARTWHEEL ON", None, Some("shopping")),
    ("LOOMHOUSE", None, Some("shopping")),
    ("GADGET YARD", None, Some("shopping")),
    ("PAPERTRAIL B", None, Some("leisure.events")),
    ("VOLTGRID ELE", None, Some("home.electricity")),
    ("FIBRELINK IN", None, Some("bills.internet")),
    ("TALKWAVE MOB", None, Some("bills.mobile")),
    ("BLUEJET GAS", None, Some("home.gas")),
    ("WELLSPRING P", None, Some("health.pharmacy")),
    ("COMB AND CO", None, Some("other")),
    ("LAKEVIEW CLI", None, Some("health.doctor")),
    ("NORTHWAY LOAN XX9082", Some("Northway Loan"), Some("loans")),
    ("HARBOUR CARD EMI", Some("Harbour Card EMI"), Some("loans")),
    (
        "SUMMIT INDEX",
        Some("Summit Index Fund"),
        Some("investments.mutual_funds"),
    ),
    (
        "NORTHWAY RECURRING",
        Some("Northway Recurring Deposit"),
        Some("investments"),
    ),
];

fn row(date: &str, text: &str, rupees: i64, out: bool, reference: &str) -> Value {
    json!({
        "date": date,
        "description": text,
        "amount_paise": rupees * 100,
        "direction": if out { "debit" } else { "credit" },
        "reference": reference,
    })
}

fn section(account: Acct, from: &str, to: &str, rows: &[Value]) -> Value {
    json!({
        "account": account.printed(),
        "period": {"start": from, "end": to},
        "summary": {},
        "transactions": rows,
        "checks": [{"name": "balance_chain", "outcome": "passed"}],
    })
}

fn read_answer(sections: Vec<Value>) -> Value {
    json!({"version": 2, "outcome": "read", "kind": "statement", "statements": sections})
}

fn short(account: Acct, to: u32, lines: &[(u32, &str, i64)], salt: &str) -> Value {
    let rows: Vec<Value> = lines
        .iter()
        .zip(0_u32..)
        .map(|(l, i)| {
            let reference = format!("63{salt}{i:04}");
            row(&format!("2026-12-{:02}", l.0), l.1, l.2, true, &reference)
        })
        .collect();
    read_answer(vec![section(
        account,
        "2026-12-01",
        &format!("2026-12-{to:02}"),
        &rows,
    )])
}

/// What the Harbour Bank statement behind the password holds.
fn locked() -> Value {
    short(
        Acct::Harbour,
        15,
        &[
            (
                2,
                "UPI/DR/633600000201/LAXMI DEVGAN/NWBK/laxmi.devgan@nw/salary",
                4500,
            ),
            (4, "UPI/DR/633800000417/CHAI ADDA/NWBK/chai.adda@nw/upi", 85),
            (
                9,
                "UPI/DR/634300000985/TALKWAVE MOBILE/NWBK/talkwave.mobile@nw/NA",
                599,
            ),
            (
                11,
                "UPI/DR/634500001112/KIRANA CORNER/NWBK/kirana.corner@nw/upi",
                1240,
            ),
            (
                13,
                "UPI/DR/634700001530/NEW STAR STORE/NWBK/new.star.store@nw/payment",
                740,
            ),
        ],
        "000001",
    )
}

fn new_account() -> Value {
    short(
        Acct::NewCard,
        12,
        &[
            (3, "POS 4417XXXXXX LOOMHOUSE BENGALURU IN", 2350),
            (6, "POS 4417XXXXXX SPICE ROUTE KITCHEN BENGALURU IN", 890),
            (12, "POS 4417XXXXXX NORTHLINE RAIL TICKETS IN", 3100),
        ],
        "000002",
    )
}

fn does_not_add_up() -> Value {
    let mut answer = short(
        Acct::Northway,
        10,
        &[
            (
                2,
                "UPI/DR/633600000333/MAHENDRA SETHWAL/NWBK/mahendra.sethwal@nw/rent",
                19_500,
            ),
            (5, "ACH D- NORTHWAY LOAN XX9082 EMI 633900000001", 42_350),
            (5, "ACH D- SUMMIT INDEX FUND SIP 633900000002", 25_000),
            (
                9,
                "UPI/DR/634300000777/VOLTGRID ELECTRICITY/NWBK/voltgrid@nw/NA",
                2410,
            ),
        ],
        "000003",
    );
    answer["statements"][0]["summary"] = json!({"total_debit_paise": 9_046_000});
    answer["statements"][0]["checks"] = json!([{"name": "summary_totals", "outcome": "failed"}]);
    answer
}

/// The month of one account of the invented year, where the name is one Mail's invented mails
/// use: `harbour-bank-2026-11.pdf`, `harbour-card-locked-2026-11.pdf`. The same payments as the
/// statement already there, so that they count once.
fn monthly(name: &str) -> Option<Value> {
    let stem = name.strip_suffix(".pdf")?;
    let (account, rest) = [
        (Acct::Harbour, "harbour-bank-"),
        (Acct::Card, "harbour-card-locked-"),
    ]
    .into_iter()
    .find_map(|(account, start)| Some((account, stem.strip_prefix(start)?)))?;
    let month: u32 = rest.strip_prefix("2026-")?.parse().ok()?;
    let sections = month_of(account, month, &year());
    (!sections.is_empty()).then(|| read_answer(sections))
}

/// ICICI's date-range layout, which prints the payee after the payer's remark and gives no
/// reference. The last row has the remark alone.
fn at_the_end() -> Value {
    let lines = [
        (3, "orla", "Orla Fenwick", 1_111),
        (6, "tarun", "Tarun Velk", 2_222),
        (9, "green", "Greenbasket Mart", 333),
        (14, "quill", "Quill Books", 444),
        (18, "corner", "Corner Bakery", 555),
        (22, "lumen", "", 666),
    ];
    let rows: Vec<Value> = lines
        .iter()
        .map(|&(day, id, name, rupees)| {
            let txn = &hex(&Sha256::digest(id.as_bytes()))[..32];
            json!({
                "date": format!("2026-12-{day:02}"),
                "description": format!(
                    "UPI/XX{id}@okx/UPI/CEDAR BANK LTD/IBL{txn}/DELE-asha fenwi{name}"
                ),
                "amount_paise": rupees * 100,
                "direction": "debit",
            })
        })
        .collect();
    read_answer(vec![section(
        Acct::Harbour,
        "2026-12-01",
        "2026-12-24",
        &rows,
    )])
}

/// What a file of this name holds. Its content only makes one differ from another.
fn file(name: &str, content: &[u8]) -> Value {
    let name = name.to_lowercase();
    if let Some(month) = monthly(&name) {
        return month;
    }
    if name.contains("new-account") {
        return new_account();
    }
    if name.contains("does-not-add-up") {
        return does_not_add_up();
    }
    if name.contains("name-at-the-end") {
        return at_the_end();
    }
    if name.contains("card-bills") {
        return read_answer(card_bills(&year()));
    }
    if name.contains("unreadable") {
        return json!({"version": 2, "outcome": "no_table"});
    }
    let hash = Sha256::digest([name.as_bytes(), content].concat());
    let salt = 100_000 + u32::from(hash[0]) * 256 + u32::from(hash[1]);
    short(
        Acct::Card,
        24,
        &[
            (19, "POS 5310XXXXXX DOSA POINT BENGALURU IN", 340),
            (
                22,
                "POS 5310XXXXXX GADGET YARD BENGALURU IN",
                1890 + i64::from(hash[2]),
            ),
        ],
        &salt.to_string(),
    )
}

pub(crate) struct InventedReader;

impl Reader for InventedReader {
    fn set_up(&self, _data: &Path, _stop: &AtomicBool) -> Result<(), String> {
        Ok(())
    }

    fn read(&self, _data: &Path, asked: &Ask, stop: &AtomicBool) -> Result<Vec<u8>, String> {
        let name = asked.name.to_lowercase();
        if name.contains("crash") {
            return Err("The reader could not read it.".into());
        }
        if name.contains("slow") {
            for _ in 0..SLOW.as_millis() / 100 {
                if stop.load(Ordering::Relaxed) {
                    return Err("It was stopped.".into());
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        let content = fs::read(asked.file).unwrap_or_default();
        if name.contains("locked") {
            let Some(at) = asked.passwords.iter().position(|p| p == PASSWORD) else {
                return Ok(br#"{"version":2,"outcome":"locked"}"#.to_vec());
            };
            let mut answer = monthly(&name).unwrap_or_else(locked);
            answer["unlocked_with"] = json!(at);
            return Ok(answer.to_string().into_bytes());
        }
        Ok(file(&name, &content).to_string().into_bytes())
    }
}

/// The invented data starts over with the app.
pub(crate) fn erase(dir: &Path) -> Result<(), AppError> {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let gone = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        gone.map_err(failed)?;
    }
    Ok(())
}

/// Keeps one statement as if it had been added and read.
fn keep(
    run: &Run,
    store: &mut Store,
    name: &str,
    added: &str,
    state: State,
    answer: Option<Answer>,
) -> Result<u64, AppError> {
    let id = store.next()?;
    let kept = format!("{}.pdf", Id::Statement(id));
    write_private(&run.dir.join("files").join(&kept), name.as_bytes()).map_err(failed)?;
    store.put_statement(Statement {
        id,
        file: name.into(),
        kept,
        hash: hex(&Sha256::digest(name.as_bytes())),
        added: added.into(),
        state,
        since: added.into(),
        answer,
        accounts: Vec::new(),
        forced: false,
        wrong: false,
        trying: false,
        asker: None,
        reason: String::new(),
        acts: Vec::new(),
    })?;
    Ok(id)
}

fn checked(value: &Value) -> Result<Answer, AppError> {
    // The Sandbox's day is 26 December 2026.
    let today = days("2026-12-26").unwrap_or_default();
    reader::answer(value.to_string().as_bytes(), today).map_err(AppError::validation)
}

fn counted(
    run: &Run,
    store: &mut Store,
    name: &str,
    added: &str,
    value: &Value,
) -> Result<(), AppError> {
    let id = keep(
        run,
        store,
        name,
        added,
        State::Waiting,
        Some(checked(value)?),
    )?;
    count::advance(store, id, added).map(drop)
}

fn accounts(store: &mut Store) -> Result<(), AppError> {
    let all = [
        Acct::Northway,
        Acct::Harbour,
        Acct::Card,
        Acct::Loan,
        Acct::Travel,
        Acct::Old,
        Acct::Rewards,
        Acct::Platinum,
    ];
    for account in all {
        let printed = account.printed();
        let section = serde_json::from_value(json!({"account": printed})).map_err(failed)?;
        let kind = match account {
            Acct::Card | Acct::Travel | Acct::Old | Acct::Rewards | Acct::Platinum => {
                MoneyAccountKind::Card
            }
            Acct::Loan => MoneyAccountKind::Loan,
            _ => MoneyAccountKind::Bank,
        };
        count::new_account(store, &section, account.name(), kind)?;
    }
    Ok(())
}

/// What the user said about those who are paid: found by what was printed.
fn place(store: &mut Store) -> Result<(), AppError> {
    let book = Book::new(&store.data, &mut Readings::default());
    for item in &book.items {
        let Some(key) = &item.line.payee else {
            continue;
        };
        let said = PLACED
            .iter()
            .find(|p| item.printed.iter().any(|t| t.1.contains(p.0)));
        if let Some((_, name, category)) = said
            && !store
                .data
                .choices
                .contains_key(&Key::Payee(key).to_string())
        {
            store.set_choice(&Key::Payee(key).to_string(), *category)?;
            if let Some(name) = name {
                store.set_choice(&Key::Name(key).to_string(), Some(name))?;
            }
        }
    }
    Ok(())
}

/// The payments of a payment app that no statement has: one on a day of November the bank's
/// statement covers, and those of December, when no bank statement is in yet. The account,
/// month, day, who, rupees and reference.
const APP_ONLY: &[(Acct, u32, u32, &str, i64, &str)] = &[
    (Acct::Harbour, 11, 9, "Farida Flowers", 120, "639900000001"),
    (Acct::Harbour, 12, 20, "Kirana Corner", 365, "639900000002"),
    (Acct::Northway, 12, 21, "Dosa Point", 145, "639900000003"),
    (Acct::Harbour, 12, 22, "Chai Adda", 60, "639900000004"),
    (
        Acct::Harbour,
        12,
        24,
        "Priya Nambissan",
        4200,
        "639900000005",
    ),
];

/// One payment as an app's export lists it, with a time of day as it prints one.
fn paid_in_app(date: &str, name: &str, rupees: i64, reference: &str) -> Value {
    let mut row = row(date, &format!("Paid to {name}"), rupees, true, reference);
    let drawn: u64 = reference.bytes().map(|b| u64::from(b) * 37).sum();
    row["time"] = json!(format!("{:02}:{:02}:00", 8 + drawn % 14, drawn % 60));
    row
}

fn history(sections: &[Value]) -> Value {
    json!({"version": 2, "outcome": "read", "kind": "payment_history", "statements": sections})
}

/// A second export, whose label leads to no account and has no digits, so that it asks.
fn unknown_label() -> Value {
    let rows: Vec<Value> = [
        (14, "Orchard Lane Fruits", 433, "639910000001"),
        (19, "Tiffin Box", 1277, "639910000002"),
        (23, "Metro Top-up", 211, "639910000003"),
    ]
    .iter()
    .map(|&(day, name, rupees, reference)| {
        paid_in_app(&format!("2026-12-{day:02}"), name, rupees, reference)
    })
    .collect();
    history(&[json!({"account": {"mask": "LANTERN R"}, "transactions": rows, "checks": []})])
}

/// What a payment app exports: the payments the banks cut, named in full for the two it is used
/// for, and a few no statement has.
fn app_payments(store: &mut Store, run: &Run, lines: &[year::Line]) -> Result<(), AppError> {
    let sections: Vec<Value> = [Acct::Northway, Acct::Harbour, Acct::Card]
        .into_iter()
        .map(|account| {
            let named = lines.iter().filter(|l| l.out && l.account == account);
            let mut rows: Vec<Value> = named
                .filter_map(|l| {
                    let name = [
                        ("PRIYA NAMB", "Priya Nambissan"),
                        ("SANDEEP HA", "Sandeep Harolikar"),
                        // Shops named in full, and so ones AI may be asked about.
                        ("SRI VENKAT", "Sri Venkat Enterprise"),
                        ("M S TRADERS", "M S Traders"),
                    ]
                    .iter()
                    .find(|cut| l.text.contains(cut.0))?
                    .1;
                    Some(paid_in_app(&l.date, name, l.amount, &l.reference))
                })
                .collect();
            rows.extend(APP_ONLY.iter().filter(|p| p.0 == account).map(
                |&(_, month, day, name, rupees, reference)| {
                    let date = format!("2026-{month:02}-{day:02}");
                    paid_in_app(&date, name, rupees, reference)
                },
            ));
            // The app prints the last four digits of the number, and no more.
            let label = format!("XXXXXX{}", account.last());
            json!({"account": {"mask": label}, "transactions": rows, "checks": []})
        })
        .collect();
    let answer = history(&sections);
    counted(run, store, "phonepe-2026.pdf", "2026-12-26T09:05", &answer)
}

/// Fills a fresh Sandbox: January to November in, December partly, one stop of each kind, and
/// one for a label of a payment app.
pub(crate) fn fill(run: &Run) -> Result<(), AppError> {
    run.with(|inner| {
        if !inner.store.data.statements.is_empty() {
            return Ok(());
        }
        inner.store.atomic(|store| {
            accounts(store)?;
            let year = year();
            for (month, _, _) in &year {
                let month = *month;
                let added = if month == 12 {
                    "2026-12-19T09:00".to_string()
                } else {
                    format!("2026-{:02}-02T09:00", month + 1)
                };
                for account in [Acct::Northway, Acct::Harbour, Acct::Card, Acct::Loan] {
                    let sections = month_of(account, month, &year);
                    // No loan statement came for August.
                    if sections.is_empty() || (account == Acct::Loan && month == 8) {
                        continue;
                    }
                    let answer = read_answer(sections);
                    let slug = account.name().to_lowercase().replace(' ', "-");
                    let name = format!("{slug}-2026-{month:02}.pdf");
                    counted(run, store, &name, &added, &answer)?;
                }
            }
            for (month, days) in [(1, 31), (2, 28)] {
                let name = format!("cedar-card-2026-{month:02}.pdf");
                let added = format!("2026-{:02}-02T09:00", month + 1);
                counted(
                    run,
                    store,
                    &name,
                    &added,
                    &quiet_card(Acct::Old, 640, month, days),
                )?;
                let name = format!("harbour-platinum-card-2026-{month:02}.pdf");
                let quiet = quiet_card(Acct::Platinum, 0, month, days);
                counted(run, store, &name, &added, &quiet)?;
            }
            for month in 10..=12 {
                let name = format!("harbour-rewards-card-2026-{month:02}.pdf");
                let added = if month == 12 {
                    "2026-12-19T09:00".to_string()
                } else {
                    format!("2026-{:02}-02T09:00", month + 1)
                };
                counted(run, store, &name, &added, &rewards(month))?;
            }
            let lines: Vec<year::Line> = year.iter().flat_map(|m| m.2.iter().cloned()).collect();
            app_payments(store, run, &lines)?;
            place(store)?;
            let at = "2026-12-26T09:10";
            keep(
                run,
                store,
                "harbour-bank-locked-1-15-dec.pdf",
                at,
                State::Password,
                None,
            )?;
            let id = keep(
                run,
                store,
                "northway-new-account-dec.pdf",
                at,
                State::Waiting,
                Some(checked(&new_account())?),
            )?;
            count::advance(store, id, at)?;
            let id = keep(
                run,
                store,
                "phonepe-lantern-2026.pdf",
                at,
                State::Waiting,
                Some(checked(&unknown_label())?),
            )?;
            count::advance(store, id, at)?;
            let id = keep(
                run,
                store,
                "northway-bank-does-not-add-up.pdf",
                at,
                State::Waiting,
                Some(checked(&does_not_add_up())?),
            )?;
            count::advance(store, id, at)?;
            Ok(())
        })?;
        passwords::keep(
            &run.dir,
            &[Password {
                id: 1_000_000,
                name: "Northway statements".into(),
                secret: "invented".into(),
                removed: false,
                opened: Some("northway-bank-2026-11.pdf".into()),
            }],
        )
    })
}
