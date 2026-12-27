//! Sample payments. Amounts are held in cents.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use specta::{Type, Types};
use specta_typescript::Number;
use talaria_core::{
    AppError, Bar, BarSegment, Change, Figure, HomeContribution, ItemRef, Manifest, Module,
    ModuleContext, QuickAct, SettingValue, Timed, WaitingItem,
};

use crate::support::{self, Journal, line, setting};

pub const QUERIES: &[(&str, &str, &str)] = &[
    ("list", "MoneyListInput", "MoneyList"),
    ("detail", "PaymentIdInput", "Payment"),
];
pub const ACTS: &[(&str, &str)] = &[
    ("categorise", "CategoriseInput"),
    ("add", "AddPaymentInput"),
];

pub fn types(types: Types) -> Types {
    types
        .register::<MoneyListInput>()
        .register::<MoneyList>()
        .register::<PaymentIdInput>()
        .register::<Payment>()
        .register::<CategoriseInput>()
        .register::<AddPaymentInput>()
}

const CATEGORIES: [&str; 4] = ["Rent", "Groceries", "Eating out", "Transport"];
const MONTH: &str = "December";
const DEFAULT_LIMIT: &str = "1800";
const LARGEST: f64 = 1_000_000.0;

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct MoneyListInput {
    #[specta(optional)]
    category: Option<String>,
}

#[derive(Serialize, Type)]
struct MoneyList {
    month: String,
    #[specta(type = Number)]
    limit: f64,
    #[specta(type = Number)]
    spent: f64,
    categories: Vec<CategoryTotal>,
    payments: Vec<Payment>,
}

#[derive(Serialize, Type)]
#[specta(inline)]
struct CategoryTotal {
    name: String,
    #[specta(type = Number)]
    total: f64,
}

#[derive(Serialize, Type)]
struct Payment {
    id: String,
    payee: String,
    at: String,
    #[specta(type = Number)]
    amount: f64,
    category: Option<String>,
    suggest: Option<String>,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct PaymentIdInput {
    id: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct CategoriseInput {
    id: String,
    category: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct AddPaymentInput {
    payee: String,
    #[specta(type = Number)]
    amount: f64,
    category: String,
}

#[derive(Clone)]
struct Item {
    id: String,
    payee: String,
    at: &'static str,
    cents: i64,
    category: Option<&'static str>,
    suggest: Option<&'static str>,
}

#[allow(clippy::cast_precision_loss)] // Household sums are far inside f64's exact range.
fn amount(cents: i64) -> f64 {
    cents as f64 / 100.0
}

/// An amount in cents, or why it cannot be one.
#[allow(clippy::cast_possible_truncation)] // Bounded by `LARGEST` before the cast.
fn cents(amount: f64) -> Result<i64, &'static str> {
    if amount > LARGEST {
        return Err("Enter 1,000,000.00 or less.");
    }
    let cents = (amount * 100.0).round();
    if cents.is_nan() || cents < 1.0 {
        return Err("Enter an amount above zero.");
    }
    if (amount * 100.0 - cents).abs() > 1e-6 {
        return Err("Use no more than two decimals.");
    }
    Ok(cents as i64)
}

/// Such as `1,284.60`.
fn shown(cents: i64) -> String {
    let whole = (cents.abs() / 100).to_string();
    let mut out = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    format!(
        "{}{out}.{:02}",
        if cents < 0 { "-" } else { "" },
        cents.abs() % 100
    )
}

fn category(name: &str) -> Result<&'static str, AppError> {
    CATEGORIES
        .into_iter()
        .find(|c| *c == name)
        .ok_or_else(|| AppError::validation("Choose a category."))
}

/// The limit as typed: digits, with at most two decimals. No signs of science such as `1e3`.
fn limit_cents(text: &str) -> Result<i64, &'static str> {
    const PLAINLY: &str = "Write the limit as a number, such as 1800 or 1800.50.";
    let text = text.trim();
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, part) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) || part.len() > 2 {
        return Err(PLAINLY);
    }
    let amount: f64 = text.parse().map_err(|_| PLAINLY)?;
    cents(amount).map_err(|why| match why {
        "Enter an amount above zero." => "Enter a limit above zero.",
        other => other,
    })
}

impl Item {
    fn payment(&self) -> Payment {
        Payment {
            id: self.id.clone(),
            payee: self.payee.clone(),
            at: self.at.into(),
            amount: amount(self.cents),
            category: self.category.map(Into::into),
            suggest: self.suggest.map(Into::into),
        }
    }
}

enum Before {
    Item(Box<Item>),
    Added(String),
}

pub struct Money {
    ctx: Option<ModuleContext>,
    payments: Vec<Item>,
    added: u32,
    journal: Journal<Before>,
}

impl Default for Money {
    fn default() -> Self {
        Self {
            ctx: None,
            payments: samples(),
            added: 0,
            journal: Journal::new("money"),
        }
    }
}

impl Money {
    fn limit(&self) -> i64 {
        let set = support::text_setting(self.ctx.as_ref(), "limit");
        limit_cents(&set)
            .or_else(|_| limit_cents(DEFAULT_LIMIT))
            .unwrap_or_default()
    }

    /// Spending with a category; uncategorised payments are not counted yet.
    fn spent(&self) -> i64 {
        self.payments
            .iter()
            .filter(|p| p.category.is_some())
            .map(|p| p.cents)
            .sum()
    }

    fn total(&self, category: &str) -> i64 {
        self.payments
            .iter()
            .filter(|p| p.category == Some(category))
            .map(|p| p.cents)
            .sum()
    }

    fn find(&mut self, id: &str) -> Result<&mut Item, AppError> {
        self.payments
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| AppError::not_found("That payment is not here any more."))
    }

    fn figure(&self) -> Figure {
        let (spent, limit) = (self.spent(), self.limit());
        let left = if spent <= limit {
            format!("{} left", shown(limit - spent))
        } else {
            format!("{} over", shown(spent - limit))
        };
        Figure {
            value: shown(spent),
            unit: format!("of {}", shown(limit)),
            detail: Some(format!("{left} in {MONTH}")),
            bar: Some(Bar {
                segments: CATEGORIES
                    .map(|c| BarSegment {
                        label: c.into(),
                        value: amount(self.total(c)),
                        display: shown(self.total(c)),
                        colour: None,
                    })
                    .into(),
                total: amount(limit.max(spent)),
            }),
            link: None,
        }
    }

    fn categorise(&mut self, input: CategoriseInput) -> Result<Change, AppError> {
        let to = category(&input.category)?;
        let payment = self.find(&input.id)?;
        let before = Before::Item(Box::new(payment.clone()));
        let first = payment.category.replace(to).is_none();
        let (payee, cents) = (payment.payee.clone(), payment.cents);
        let message = if first {
            format!("{payee} filed under {to}.")
        } else {
            format!("Filed under {to}.")
        };
        let detail = format!("{}, {to}", shown(cents));
        Ok(self
            .journal
            .record(before, message, &payee, detail, Some(&input.id)))
    }

    fn add(&mut self, input: AddPaymentInput) -> Result<Change, AppError> {
        let payee = input.payee.trim().to_string();
        if payee.is_empty() {
            return Err(AppError::validation("Say who you paid."));
        }
        let cents = cents(input.amount).map_err(AppError::validation)?;
        let to = category(&input.category)?;
        self.added += 1;
        let id = format!("new-{}", self.added);
        let item = Item {
            id: id.clone(),
            payee: payee.clone(),
            at: "Today",
            cents,
            category: Some(to),
            suggest: None,
        };
        self.payments.insert(0, item);
        Ok(self.journal.record(
            Before::Added(id.clone()),
            format!("Added {} to {payee}.", shown(cents)),
            &payee,
            format!("{}, {to}", shown(cents)),
            Some(&id),
        ))
    }
}

impl Module for Money {
    fn manifest(&self) -> Manifest {
        Manifest {
            contract: talaria_money::CONTRACT,
            undo_survives_restart: false,
            ai_purposes: Vec::new(),
            quiet_acts: &[],
            offers: &[],
            takes: &[],
            id: "money",
            name: "Transactions",
            description: "Tracks spending and sorts it into categories",
            prerequisites: Vec::new(),
            settings: vec![setting(
                "limit",
                "Monthly limit",
                None,
                line(DEFAULT_LIMIT, false),
            )],
        }
    }

    fn check_setting(&self, key: &str, value: &SettingValue) -> Result<(), AppError> {
        match value {
            SettingValue::Text(text) if key == "limit" => {
                limit_cents(text).map(|_| ()).map_err(AppError::validation)
            }
            _ => Ok(()),
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        if support::fresh_folder(&ctx)? {
            *self = Self::default();
        }
        self.ctx = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        Ok(HomeContribution {
            waiting: self
                .payments
                .iter()
                .filter(|p| p.category.is_none())
                .map(|p| Timed {
                    at: "2026-12-26T10:00".into(),
                    value: WaitingItem {
                        item: ItemRef::new("money", &p.id),
                        title: "Categorise payment".into(),
                        subtitle: format!("{}, {}", p.payee, shown(p.cents)),
                        since: "today".into(),
                        action: p
                            .suggest
                            .map_or_else(|| "Categorise".into(), |s| format!("File as {s}")),
                        quick_act: p.suggest.map(|s| QuickAct {
                            name: "categorise".into(),
                            input: json!({"id": p.id, "category": s}),
                        }),
                    },
                })
                .collect(),
            figures: vec![self.figure()],
            ..HomeContribution::default()
        })
    }

    fn query(&self, name: &str, value: Value) -> Result<Value, AppError> {
        match name {
            "list" => {
                let MoneyListInput { category: only } = support::input(value)?;
                support::output(MoneyList {
                    month: MONTH.into(),
                    limit: amount(self.limit()),
                    spent: amount(self.spent()),
                    categories: CATEGORIES
                        .map(|c| CategoryTotal {
                            name: c.into(),
                            total: amount(self.total(c)),
                        })
                        .into(),
                    payments: self
                        .payments
                        .iter()
                        .filter(|p| only.as_deref().is_none_or(|c| p.category == Some(c)))
                        .map(Item::payment)
                        .collect(),
                })
            }
            "detail" => {
                let PaymentIdInput { id } = support::input(value)?;
                let payment = self.payments.iter().find(|p| p.id == id);
                support::output(
                    payment
                        .map(Item::payment)
                        .ok_or_else(|| AppError::not_found("That payment is not here any more."))?,
                )
            }
            _ => Err(AppError::not_found(format!(
                "Transactions has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, value: Value) -> Result<Change, AppError> {
        match name {
            "categorise" => self.categorise(support::input(value)?),
            "add" => self.add(support::input(value)?),
            _ => Err(AppError::not_found(format!("Transactions cannot {name}."))),
        }
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        match self.journal.take(token)? {
            Before::Item(before) => {
                let id = before.id.clone();
                *self.find(&id)? = *before;
            }
            Before::Added(id) => self.payments.retain(|p| p.id != id),
        }
        Ok(support::undone())
    }
}

fn samples() -> Vec<Item> {
    [
        ("t1", "Kestrel Coffee", "Today", 640, None),
        ("t2", "Corner Market", "24 Dec", 8_435, Some("Groceries")),
        ("t3", "Metro pass", "23 Dec", 4_900, Some("Transport")),
        ("t4", "Olive and Thyme", "22 Dec", 4_680, Some("Eating out")),
        ("t5", "Corner Market", "19 Dec", 6_210, Some("Groceries")),
        ("t6", "Rail ticket", "18 Dec", 2_700, Some("Transport")),
        ("t7", "Noodle House", "17 Dec", 3_250, Some("Eating out")),
        ("t8", "Green Grocer", "13 Dec", 5_125, Some("Groceries")),
        ("t9", "City Cabs", "12 Dec", 1_800, Some("Transport")),
        ("t10", "The Lamp Room", "11 Dec", 2_800, Some("Eating out")),
        ("t11", "Corner Market", "6 Dec", 3_850, Some("Groceries")),
        ("t12", "Sunday Bakery", "5 Dec", 2_710, Some("Eating out")),
        ("t13", "Rent", "1 Dec", 82_000, Some("Rent")),
    ]
    .into_iter()
    .map(|(id, payee, at, cents, category)| Item {
        id: id.into(),
        payee: payee.into(),
        at,
        cents,
        category,
        suggest: category.is_none().then_some("Eating out"),
    })
    .collect()
}
