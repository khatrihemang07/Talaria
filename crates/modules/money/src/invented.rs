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
use crate::ids::{Id, Key};
use crate::model::{State, Statement};
use crate::passwords::{self, Password, write_private};
use crate::reader::{self, Answer, Ask, Reader};
use crate::run::Run;
use crate::store::{Store, failed};
use crate::text::{days, hex};
use crate::types::MoneyAccountKind;

mod year;

use year::{Acct, year};

/// The password of every locked file of the Sandbox.
const PASSWORD: &str = "sandbox";
const SLOW: Duration = Duration::from_secs(8);

/// Who is paid: the marker in the printed text, the name the user gave and the category they
/// chose. No category for those still to be placed.
type Payee = (&'static str, Option<&'static str>, Option<&'static str>);

const PLACED: &[Payee] = &[
    ("MAHENDRA SET", Some("Rent"), Some("home")),
    ("LAXMI DEVGA", Some("Maid"), Some("home")),
    ("KAMALA VEDU", Some("Kamala Vedula"), Some("family")),
    ("GREENBASKET", None, Some("groceries")),
    ("KIRANA CORNE", None, Some("groceries")),
    ("MORNING DAIR", None, Some("groceries")),
    ("ORCHARD LANE", None, Some("groceries")),
    ("CHAI ADDA", None, Some("eating_out")),
    ("DOSA POINT", None, Some("eating_out")),
    ("SPICE ROUTE", None, Some("eating_out")),
    ("TIFFIN BOX", None, Some("eating_out")),
    ("EMBER AND OA", None, Some("eating_out")),
    ("YELLOWKITE C", None, Some("travel")),
    ("METRO TOP-UP", None, Some("travel")),
    ("RIDGEWAY FUE", None, Some("travel")),
    ("NORTHLINE RA", None, Some("travel")),
    ("CARTWHEEL ON", None, Some("shopping")),
    ("LOOMHOUSE", None, Some("shopping")),
    ("GADGET YARD", None, Some("shopping")),
    ("PAPERTRAIL B", None, Some("shopping")),
    ("VOLTGRID ELE", None, Some("home")),
    ("FIBRELINK IN", None, Some("home")),
    ("TALKWAVE MOB", None, Some("home")),
    ("BLUEJET GAS", None, Some("home")),
    ("WELLSPRING P", None, Some("other")),
    ("COMB AND CO", None, Some("other")),
    ("LAKEVIEW CLI", None, Some("other")),
    ("NORTHWAY LOAN XX9082", Some("Northway Loan"), Some("loans")),
    ("HARBOUR CARD EMI", Some("Harbour Card EMI"), Some("loans")),
    (
        "SUMMIT INDEX",
        Some("Summit Index Fund"),
        Some("investments"),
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

/// What a savings account held, and what the loan owed, before January. Rupees.
fn opened(account: Acct) -> i64 {
    match account {
        Acct::Northway => 240_000,
        Acct::Harbour => 60_000,
        Acct::Loan => 1_800_000,
        // What the card's bill of the December before came to.
        _ => 41_200,
    }
}

/// What a line adds to what its account holds, or on a card or loan to what is owed.
fn moved(line: &year::Line) -> i64 {
    let owed = matches!(line.account, Acct::Card | Acct::Loan);
    if line.out == owed {
        line.amount
    } else {
        -line.amount
    }
}

/// Whether the second card of the bill paid it: its tickets and its books.
fn travel(line: &year::Line) -> bool {
    ["NORTHLINE", "PAPERTRAIL"]
        .iter()
        .any(|shop| line.text.contains(shop))
}

/// One account's statement of one month, where it has anything in it, with the balances it
/// prints. The Harbour Card's is one bill of two cards.
fn month_of(account: Acct, month: u32, year: &[(u32, i64, Vec<year::Line>)]) -> Vec<Value> {
    let Some((_, days, lines)) = year.iter().find(|m| m.0 == month) else {
        return Vec::new();
    };
    let mut lines: Vec<&year::Line> = lines.iter().filter(|l| l.account == account).collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let before = year
        .iter()
        .filter(|m| m.0 < month)
        .flat_map(|m| &m.2)
        .filter(|l| l.account == account);
    let opening = opened(account) + before.map(moved).sum::<i64>();
    let closing = opening + lines.iter().map(|l| moved(l)).sum::<i64>();
    // December is in only up to the 18th.
    let to = if month == 12 { 18 } else { *days };
    let from = format!("2026-{month:02}-01");
    let to = format!("2026-{month:02}-{to:02}");
    let summary = json!({"opening_paise": opening * 100, "closing_paise": closing * 100});
    let printed = |account: Acct, lines: &[&year::Line]| {
        let rows: Vec<Value> = lines
            .iter()
            .map(|l| {
                let text = l
                    .text
                    .replace("POS 5310", &format!("POS {}", account.last()));
                row(&l.date, &text, l.amount, l.out, &l.reference)
            })
            .collect();
        let mut section = section(account, &from, &to, &rows);
        section["summary"] = summary.clone();
        section
    };
    if account == Acct::Card {
        let (second, first): (Vec<&year::Line>, Vec<_>) = lines.iter().partition(|l| travel(l));
        return vec![printed(Acct::Card, &first), printed(Acct::Travel, &second)];
    }
    // A savings or loan statement prints the balance after each row, day by day.
    lines.sort_by(|a, b| a.date.cmp(&b.date));
    let mut section = printed(account, &lines);
    let mut balance = opening;
    for (n, line) in lines.iter().enumerate() {
        balance += moved(line);
        section["transactions"][n]["balance_paise"] = json!(balance * 100);
    }
    vec![section]
}

/// The last statements of the card no longer used: nothing on them, and a little left owing.
fn old_card(month: u32, days: u32) -> Value {
    let from = format!("2026-{month:02}-01");
    let to = format!("2026-{month:02}-{days}");
    let mut section = section(Acct::Old, &from, &to, &[]);
    section["summary"] = json!({"opening_paise": 64_000, "closing_paise": 64_000});
    read_answer(vec![section])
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
    ];
    for account in all {
        let printed = account.printed();
        let section = serde_json::from_value(json!({"account": printed})).map_err(failed)?;
        let kind = match account {
            Acct::Card | Acct::Travel | Acct::Old => MoneyAccountKind::Card,
            Acct::Loan => MoneyAccountKind::Loan,
            _ => MoneyAccountKind::Bank,
        };
        count::new_account(store, &section, account.name(), kind)?;
    }
    Ok(())
}

/// What the user said about those who are paid: found by what was printed.
fn place(store: &mut Store) -> Result<(), AppError> {
    let book = Book::new(&store.data);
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

/// What a payment app says of those the banks cut, for the two it is used for.
fn app_names(
    store: &mut Store,
    run: &Run,
    lines: &[(String, String, i64, String)],
) -> Result<(), AppError> {
    let rows: Vec<Value> = lines
        .iter()
        .filter_map(|(date, text, amount, reference)| {
            let name = [
                ("PRIYA NAMB", "Priya Nambissan"),
                ("SANDEEP HA", "Sandeep Harolikar"),
            ]
            .iter()
            .find(|cut| text.contains(cut.0))?
            .1;
            Some(row(
                date,
                &format!("Paid to {name}"),
                *amount,
                true,
                reference,
            ))
        })
        .collect();
    let answer = json!({"version": 2, "outcome": "read", "kind": "payment_history",
        "statements": [{"account": {}, "transactions": rows, "checks": []}]});
    counted(run, store, "phonepe-2026.pdf", "2026-12-02T09:05", &answer)
}

/// Fills a fresh Sandbox: January to November in, December partly, one stop of each kind.
pub(crate) fn fill(run: &Run) -> Result<(), AppError> {
    run.with(|inner| {
        if !inner.store.data.statements.is_empty() {
            return Ok(());
        }
        inner.store.atomic(|store| {
            accounts(store)?;
            let mut paid = Vec::new();
            let year = year();
            for (month, _, lines) in &year {
                let month = *month;
                paid.extend(lines.iter().filter(|l| l.out).map(|l| {
                    (
                        l.date.clone(),
                        l.text.clone(),
                        l.amount,
                        l.reference.clone(),
                    )
                }));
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
                counted(run, store, &name, &added, &old_card(month, days))?;
            }
            app_names(store, run, &paid)?;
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
