//! What crosses the API. `make bindings` turns this into `ui/src/modules/money/types.ts`.
//! Amounts are whole paise, never negative unless said. Dates are `2026-11-29`, months `2026-11`.
//! Ids are opaque. Printed text never holds a whole account number or a PAN.

use serde::{Deserialize, Serialize};
use specta::{Type, Types};
use specta_typescript::Number;

/// Query names, inputs and results.
pub const QUERIES: &[(&str, &str, &str)] = &[
    ("overview", "MoneyOverviewInput", "MoneyOverview"),
    ("transactions", "MoneyListInput", "MoneyList"),
    ("transaction", "MoneyIdInput", "MoneyTransaction"),
    ("payee", "MoneyIdInput", "MoneyPayee"),
    ("monthly", "null", "MoneyMonthly"),
    ("balances", "MoneyBalancesInput", "MoneyBalances"),
    ("analysis", "MoneyAnalysisInput", "MoneyAnalysis"),
    ("who", "null", "MoneyWho"),
    ("stop", "MoneyIdInput", "MoneyStop"),
    ("holdings", "null", "MoneyHoldings"),
    ("mail", "null", "MoneyMail"),
];

/// Action names and inputs.
pub const ACTS: &[(&str, &str)] = &[
    ("add_file", "MoneyFileInput"),
    ("set_up_again", "null"),
    ("password", "MoneyPasswordInput"),
    ("accept_account", "MoneyAcceptInput"),
    ("count_anyway", "MoneyIdInput"),
    ("leave_out", "MoneyIdInput"),
    ("categorise", "MoneyCategoriseInput"),
    ("place", "MoneyPlaceInput"),
    ("rename_payee", "MoneyRenameInput"),
    ("note", "MoneyNoteInput"),
    ("not_transfer", "MoneyIdInput"),
    ("category_save", "MoneyCategoryInput"),
    ("category_remove", "MoneyCategoryRemoveInput"),
    ("rename_account", "MoneyRenameInput"),
    ("password_save", "MoneyPasswordSaveInput"),
    ("password_remove", "MoneyIdInput"),
    ("statement_remove", "MoneyIdInput"),
    ("mail_find", "null"),
    ("mail_sender", "MoneySenderInput"),
    ("mail_check", "null"),
];

/// Registers every type.
pub fn types(types: Types) -> Types {
    types
        .register::<MoneyOverviewInput>()
        .register::<MoneyOverview>()
        .register::<MoneyListInput>()
        .register::<MoneyList>()
        .register::<MoneyIdInput>()
        .register::<MoneyTransaction>()
        .register::<MoneyPayee>()
        .register::<MoneyMonthly>()
        .register::<MoneyWho>()
        .register::<MoneyStop>()
        .register::<MoneyHoldings>()
        .register::<MoneyMail>()
        .register::<MoneySenderInput>()
        .register::<MoneyFileInput>()
        .register::<MoneyBalancesInput>()
        .register::<MoneyBalances>()
        .register::<MoneyAnalysisInput>()
        .register::<MoneyAnalysis>()
        .register::<MoneyPasswordInput>()
        .register::<MoneyAcceptInput>()
        .register::<MoneyCategoriseInput>()
        .register::<MoneyPlaceInput>()
        .register::<MoneyRenameInput>()
        .register::<MoneyNoteInput>()
        .register::<MoneyCategoryInput>()
        .register::<MoneyCategoryRemoveInput>()
        .register::<MoneyPasswordSaveInput>()
}

// ---------- shared pieces ----------

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyIdInput {
    pub id: String,
}

/// What a category is marked with. The interface owns the colours themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyColour {
    Blue,
    Orange,
    Violet,
    Green,
    Pink,
    Gold,
    Teal,
    Red,
    Indigo,
    Grey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyIcon {
    House,
    Heart,
    People,
    Basket,
    Bag,
    Fork,
    Train,
    Bank,
    Rising,
    Dots,
    Question,
    Pill,
    Book,
    Ticket,
    Gift,
    Phone,
    Paw,
    Tools,
}

/// A category as rows and charts show it. `unsorted` is the id of Not sorted, which is always
/// last, always counts as spent and cannot be changed or chosen.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyCategory {
    pub id: String,
    pub name: String,
    pub colour: MoneyColour,
    pub icon: MoneyIcon,
    /// Counts as spent. Loans and Investments do not, unless the user says so.
    pub counts: bool,
}

/// The face of a payee: initials for a person, an icon for anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyKind {
    Person,
    Shop,
    /// A bank, card or lender, or a move between the user's own accounts.
    Bank,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyFace {
    /// The payee's id. None for a transfer.
    pub id: Option<String>,
    pub name: String,
    pub kind: MoneyKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyWay {
    Out,
    In,
    /// Money back from someone it had been paid to: it lowers that category.
    Refund,
    /// Between the user's own accounts, or a card bill. Counted nowhere.
    Transfer,
    /// Inside a loan account. Counted nowhere.
    Loan,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyRow {
    pub id: String,
    pub date: String,
    pub face: MoneyFace,
    pub way: MoneyWay,
    #[specta(type = Number)]
    pub amount: i64,
    /// The category's id. None where nothing is counted, and for money in.
    pub category: Option<String>,
    /// The account's name.
    pub account: String,
    /// ₹200 or less, out, to a payee nobody placed: these fold into one row of the day.
    pub small: bool,
    pub monthly: bool,
    pub note: bool,
    /// Which part it is of a card purchase paid in instalments.
    pub instalment: Option<MoneyInstalment>,
    /// The part of a card payment that no card here shows receiving yet, while a card's
    /// statement is awaited.
    #[specta(type = Option<Number>)]
    pub waiting: Option<i64>,
}

/// Such as 3 of 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyInstalment {
    pub number: u32,
    pub of: u32,
}

/// A card purchase paid in instalments, as far as the statements here show it.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyPlan {
    /// None where the purchase cannot be told for certain.
    pub purchase: Option<MoneyRow>,
    /// Those here so far, in order, this one among them.
    pub instalments: Vec<MoneyRow>,
}

/// What one card received of a card payment.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyCardPaid {
    /// The receiving transaction's id.
    pub id: String,
    /// The card's name.
    pub card: String,
    pub date: String,
    #[specta(type = Number)]
    pub amount: i64,
}

/// One column of a payee's or category's small chart.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyColumn {
    pub month: String,
    /// Net of refunds, so it can be below zero.
    #[specta(type = Number)]
    pub amount: i64,
    pub state: MoneyMonthState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyMonthState {
    /// Every bank account is in to the end of it.
    Open,
    /// Some statements are in. Never compared.
    Partly,
    /// No statement covers it.
    None,
}

// ---------- overview ----------

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyOverviewInput {
    /// The month to show. The latest open one when absent, else the latest with anything in it.
    #[specta(optional)]
    pub month: Option<String>,
    /// The last month of the 12 columns. Now when absent.
    #[specta(optional)]
    pub until: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyOverview {
    pub reader: MoneyReader,
    /// "Get statements from Mail" is on.
    pub from_mail: bool,
    /// Senders Mail found that the user has not decided about, while it is on.
    pub new_senders: u32,
    /// Nothing has been counted yet.
    pub empty: bool,
    /// What is being read now, and what waits.
    pub reading: MoneyReading,
    /// Oldest wait first.
    pub stops: Vec<MoneyStopRow>,
    /// In the user's order, Not sorted last.
    pub categories: Vec<MoneyCategory>,
    pub accounts: Vec<MoneyAccountName>,
    /// None while empty.
    pub month: Option<MoneyMonth>,
    /// Twelve, oldest first.
    pub columns: Vec<MoneyStack>,
    /// `until` for the arrows, where there is anything to see.
    pub earlier: Option<String>,
    pub later: Option<String>,
    /// Every month with anything in it, newest first, for the month filter.
    pub months: Vec<String>,
    pub who: MoneyWhoStrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyReaderState {
    Ready,
    SettingUp,
    Failed,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyReader {
    pub state: MoneyReaderState,
    /// Why it failed, for the user.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyReading {
    /// The name of the file being read.
    pub now: Option<String>,
    /// Files after it.
    pub waiting: u32,
    /// Since the queue was last empty.
    pub done: u32,
    /// Files that could not be read at all, until the user dismisses them with `leave_out`.
    pub failed: Vec<MoneyFailed>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyFailed {
    pub id: String,
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyAccountName {
    pub id: String,
    pub name: String,
    /// A new account can only be said to be one of its own kind.
    pub kind: MoneyAccountKind,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMonth {
    pub month: String,
    pub state: MoneyMonthState,
    /// How far it goes. An open month names the cards behind, such as "Harbour Card up to 17
    /// November"; a partly one says "Statements up to" or "Cards up to" a day. None when
    /// everything is in.
    pub cover: Option<String>,
    #[specta(type = Number)]
    pub spent: i64,
    /// `spent` less a usual month. None when it cannot be compared.
    #[specta(type = Option<Number>)]
    pub change: Option<i64>,
    /// One sentence on what changed, such as "₹13,568 more than usual, mostly Shopping."
    pub sentence: String,
    /// Those with anything in them, largest first, that count as spent. They add up to `spent`.
    pub categories: Vec<MoneyShare>,
    /// Loans, Investments and any other that does not count, in the user's order.
    pub beside: Vec<MoneyShare>,
    #[specta(type = Number)]
    pub money_in: i64,
    pub money_in_columns: Vec<MoneyColumn>,
    /// Net balance at the end of the month. None where no bank account has a balance.
    pub net: Option<MoneyNetTile>,
    pub transactions: u32,
    /// The largest payments out that count as spent, at most five.
    pub largest: Vec<MoneyRow>,
    /// What repeats, seen in this month first, at most five.
    pub monthly: Vec<MoneyMonthlySeen>,
    /// Of the `monthly_of`, how many were paid in this month.
    pub monthly_seen: u32,
    pub monthly_of: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyShare {
    pub category: String,
    /// Net of refunds, so it can be below zero.
    #[specta(type = Number)]
    pub amount: i64,
    pub payments: u32,
    #[specta(type = Option<Number>)]
    pub change: Option<i64>,
    /// The same 12 months as the chart. Filled for `beside` only.
    pub columns: Vec<MoneyColumn>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMonthlySeen {
    pub face: MoneyFace,
    pub category: Option<String>,
    #[specta(type = Number)]
    pub amount: i64,
    pub seen: bool,
}

/// One column of the main chart.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyStack {
    pub month: String,
    pub state: MoneyMonthState,
    #[specta(type = Number)]
    pub spent: i64,
    /// In the user's order. Only those above zero.
    pub parts: Vec<MoneyPart>,
    /// What was usual before this month. None when it cannot be said.
    #[specta(type = Option<Number>)]
    pub usual: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyPart {
    pub category: String,
    #[specta(type = Number)]
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyWhoStrip {
    pub count: u32,
    #[specta(type = Number)]
    pub total: i64,
    /// The first four.
    pub faces: Vec<MoneyFace>,
}

// ---------- the list ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyDirection {
    Out,
    In,
}

#[derive(Debug, Default, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyListInput {
    /// All months when absent.
    #[specta(optional)]
    pub month: Option<String>,
    /// First and last day, both included, in place of a month. Either may stand alone.
    #[specta(optional)]
    pub from: Option<String>,
    #[specta(optional)]
    pub to: Option<String>,
    #[specta(optional)]
    pub category: Option<String>,
    #[specta(optional)]
    pub account: Option<String>,
    /// `out` includes refunds, so it agrees with the category's amount. Neither has transfers.
    #[specta(optional)]
    pub direction: Option<MoneyDirection>,
    #[specta(optional)]
    pub payee: Option<String>,
    /// Words in the payee, the note, the account, the category or what was printed, or an amount.
    #[specta(optional)]
    pub search: Option<String>,
    /// `next` of the page before.
    #[specta(optional)]
    pub after: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyList {
    /// Of everything asked for, not only this page.
    pub count: u32,
    /// Payments less refunds.
    #[specta(type = Number)]
    pub out: i64,
    #[specta(type = Number)]
    pub money_in: i64,
    /// Newest first, whole days, about 100 rows to a page.
    pub days: Vec<MoneyDay>,
    pub next: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyDay {
    pub date: String,
    /// Payments less refunds, of the rows here.
    #[specta(type = Number)]
    pub out: i64,
    #[specta(type = Number)]
    pub money_in: i64,
    /// What the account held or owed at the end of the day, where the list is of one account and
    /// nothing else narrows it but the month or days. None for a card that shares its bill.
    pub balance: Option<MoneyDayBalance>,
    /// Net balance at the end of the day, where no account is asked for and nothing else narrows
    /// the list but the month or days. None where it is not known. Never beside `balance`.
    pub net: Option<MoneyPoint>,
    pub rows: Vec<MoneyRow>,
}

// ---------- one transaction, one payee ----------

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyTransaction {
    pub row: MoneyRow,
    /// Such as "Harbour Card, ending 5310".
    pub account: String,
    /// The account's name without its ending.
    pub account_name: String,
    pub time: Option<String>,
    pub note: String,
    /// The balance printed right after it. None on a card.
    pub after: Option<MoneyDayBalance>,
    /// Net balance at the end of its day, whatever kind the account is. None where not known.
    pub net: Option<MoneyPoint>,
    /// Each different way a statement printed it, fullest first.
    pub printed: Vec<MoneyPrinted>,
    /// The other side of a transfer, such as "To Harbour Bank".
    pub transfer: Option<String>,
    /// The instalments and the purchase, on each of them. None on anything else.
    pub plan: Option<MoneyPlan>,
    /// On a card payment, what each card received, largest first. Empty on anything else.
    pub cards_paid: Vec<MoneyCardPaid>,
    /// It is a transfer the user may say is none.
    pub can_unlink: bool,
    /// The category was chosen for this one alone.
    pub only_this: bool,
    /// None for a transfer and inside a loan account.
    pub payee: Option<MoneyPayee>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyPrinted {
    /// The file it is from.
    pub from: String,
    pub text: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyPayee {
    pub face: MoneyFace,
    /// The name read from the statements, when the user gave another.
    pub was: Option<String>,
    pub category: Option<String>,
    /// The user or a known shop's name decided its category.
    pub placed: bool,
    #[specta(type = Number)]
    pub paid: i64,
    #[specta(type = Number)]
    pub received: i64,
    pub payments: u32,
    /// Everything with this payee, both ways: how many rows `transactions` lists for it.
    pub entries: u32,
    /// What it costs a month and since when, such as "Every month, around the 3rd".
    pub monthly: Option<String>,
    /// The last 12 months: of what was paid, less money back. Of what was received, where the
    /// payee was never paid, or where this is inside a transaction that is money in.
    pub columns: Vec<MoneyColumn>,
    /// The newest 30. The rest are in `transactions` with this payee.
    pub latest: Vec<MoneyRow>,
}

// ---------- every month ----------

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMonthly {
    /// The month the counts below are about: the latest open one.
    pub month: Option<String>,
    #[specta(type = Number)]
    pub total: i64,
    pub seen: u32,
    pub of: u32,
    /// Twelve, oldest first: the months of the dots.
    pub months: Vec<String>,
    pub groups: Vec<MoneyMonthlyGroup>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMonthlyGroup {
    /// "Loans and investments", "Home and bills", "People" or "Other".
    pub name: String,
    #[specta(type = Number)]
    pub total: i64,
    pub rows: Vec<MoneyMonthlyRow>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMonthlyRow {
    pub face: MoneyFace,
    pub category: Option<String>,
    /// The latest amount.
    #[specta(type = Number)]
    pub amount: i64,
    /// Such as "Around the 3rd".
    pub day: String,
    /// Such as "₹1,500 more since Sep" or "Amount varies".
    pub note: Option<String>,
    pub dots: Vec<MoneyDot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyDot {
    Seen,
    /// The month is open and it was not there.
    Missed,
    /// The month is not open yet, or not covered.
    Unknown,
    /// Before the first payment.
    Before,
}

// ---------- who is this ----------

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyWho {
    /// Largest first, at most ten.
    pub names: Vec<MoneyWhoName>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyWhoName {
    pub face: MoneyFace,
    #[specta(type = Number)]
    pub total: i64,
    pub payments: u32,
    /// The month of the first one counted.
    pub since: String,
    /// The newest three, with what was printed in place of a note.
    pub latest: Vec<MoneyWhoPayment>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyWhoPayment {
    pub date: String,
    pub account: String,
    #[specta(type = Number)]
    pub amount: i64,
    /// The message sent with it, where there was one worth showing.
    pub message: Option<String>,
}

// ---------- stops and statements ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyStopKind {
    Password,
    Account,
    Figures,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyStopRow {
    /// The statement's id.
    pub id: String,
    pub kind: MoneyStopKind,
    /// Such as "A statement needs a password".
    pub title: String,
    /// The file and what period it covers, where known.
    pub detail: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyStop {
    pub row: MoneyStopRow,
    /// A password was tried and did not open it.
    pub wrong: bool,
    /// One is being tried now: `wrong` is false until it has been.
    pub trying: bool,
    /// The new accounts of an `account` stop.
    pub accounts: Vec<MoneyNewAccount>,
    /// The checks that failed of a `figures` stop, or a sentence that nothing could be checked.
    pub checks: Vec<MoneyCheck>,
    pub transactions: u32,
    /// The first ten, as they would count.
    pub sample: Vec<MoneyStopLine>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyNewAccount {
    pub id: String,
    /// Suggested, such as "Harbour Card".
    pub name: String,
    pub kind: MoneyAccountKind,
    /// The last digits, where printed.
    pub ending: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyAccountKind {
    Bank,
    Card,
    Loan,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyCheck {
    /// Such as "Money out".
    pub name: String,
    #[specta(type = Option<Number>)]
    pub printed: Option<i64>,
    #[specta(type = Option<Number>)]
    pub read: Option<i64>,
    pub text: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyStopLine {
    pub date: String,
    pub text: String,
    #[specta(type = Number)]
    pub amount: i64,
    pub out: bool,
}

/// What the settings page shows.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyHoldings {
    pub reader: MoneyReader,
    pub accounts: Vec<MoneyAccount>,
    /// Newest period first.
    pub statements: Vec<MoneyStatement>,
    pub passwords: Vec<MoneySavedPassword>,
    pub categories: Vec<MoneyCategoryUse>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyAccount {
    pub id: String,
    pub name: String,
    pub kind: MoneyAccountKind,
    pub ending: Option<String>,
    pub transactions: u32,
    /// The first and last day covered without a gap up to now, and the days missing before it.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Such as "Nothing for March 2026".
    pub gap: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyStatement {
    pub id: String,
    pub file: String,
    /// The accounts in it, or "PhonePe names".
    pub about: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub transactions: u32,
    /// Of those, how many no other statement had. For PhonePe, how many got a name.
    pub added: u32,
    /// The day it was added.
    pub on: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneySavedPassword {
    pub id: String,
    /// What the user called it. Never the password.
    pub name: String,
    /// The last file it opened.
    pub opened: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyCategoryUse {
    pub category: MoneyCategory,
    pub payees: u32,
    pub transactions: u32,
}

// ---------- statements from Mail ----------

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMail {
    /// The setting `mail_statements` is on.
    pub allowed: bool,
    /// Why Mail could not give now, for the user.
    pub trouble: Option<String>,
    /// The senders that are on are being looked at for new statements.
    pub checking: bool,
    /// How far that has come, once it is known.
    pub run: Option<MoneyMailRun>,
    /// How the last finished round of looking at them went.
    pub last: Option<MoneyMailLast>,
    /// When the senders that are on were last looked at, `2026-12-27T21:00`.
    pub checked: Option<String>,
    /// The search for senders that goes on, which may be beside a check.
    pub search: Option<MoneyMailSearch>,
    /// How the last search of all the mail ended. Nothing before the first.
    pub searched: Option<MoneyMailSearched>,
    /// Those that arrived first, then on, then those to decide about, then those turned off; the
    /// most mails first.
    pub senders: Vec<MoneySender>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMailRun {
    /// Which sender is being looked at, from 1.
    pub at: u32,
    pub of: u32,
    /// When it started, as `checked` is written.
    pub started: String,
    /// How long it has gone on, without what it stood still.
    pub seconds: u32,
}

#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMailLast {
    pub seconds: u32,
    /// New statements it brought.
    pub statements: u32,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMailSearch {
    /// All the mail is searched, not only the latest.
    pub whole: bool,
    /// When it was asked for, as `checked` is written.
    pub started: String,
    pub seconds: u32,
}

#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyMailSearched {
    /// When it ended, as `checked` is written.
    pub at: String,
    /// Senders to decide about that were not known before. Those with only links do not count.
    pub found: u32,
    /// It ran out of time before all the mail was searched.
    pub late: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneySenderState {
    New,
    On,
    Off,
}

/// How far back to fetch, in months where it is a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyBack {
    New,
    Three,
    Six,
    Twelve,
    All,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneySender {
    /// The whole address, lower case. It is also its id.
    pub address: String,
    /// The name it writes from.
    pub name: String,
    pub state: MoneySenderState,
    /// Found by itself since the senders were looked for, and not yet decided.
    pub arrived: bool,
    pub back: MoneyBack,
    /// Statement mails found, and the oldest and newest of them, `2026-12-02`.
    pub mails: u32,
    pub from: Option<String>,
    pub to: Option<String>,
    /// The newest one's subject, with long numbers masked.
    pub subject: String,
    /// The day of the newest mail whose statement file was fetched; before any was, `to`.
    pub latest: Option<String>,
    /// Of the mails, how many have no file, only words or a link.
    pub without_file: u32,
    /// Files fetched, and those still to fetch.
    pub fetched: u32,
    pub left: u32,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneySenderInput {
    pub address: String,
    pub on: bool,
    pub back: MoneyBack,
}

// ---------- actions ----------

/// A file, in parts of at most 700,000 characters of base64: a paired device's request is limited.
/// Quiet: the module records the file once it is read. The same part twice changes nothing.
#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyFileInput {
    /// Chosen by the sender, the same for every part.
    pub upload: String,
    pub name: String,
    pub part: u32,
    pub parts: u32,
    pub data: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyPasswordInput {
    /// The stop's id.
    pub id: String,
    pub password: String,
    /// Try it on later files too.
    pub keep: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyAcceptInput {
    /// The stop's id.
    pub id: String,
    pub accounts: Vec<MoneyAcceptAccount>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyAcceptAccount {
    pub id: String,
    pub name: String,
    pub kind: MoneyAccountKind,
    /// It is this account, which is already here.
    #[specta(optional)]
    pub same: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyCategoriseInput {
    /// One or many transactions.
    pub ids: Vec<String>,
    pub category: String,
    /// All payments to their payees, past and to come, in place of these alone.
    pub payee: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyPlaceInput {
    /// The payee's id.
    pub id: String,
    pub category: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyRenameInput {
    pub id: String,
    /// Empty brings back a payee's own name.
    pub name: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyNoteInput {
    pub id: String,
    /// Empty removes it.
    pub text: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyCategoryInput {
    /// For a new one an id the sender chose, so that it can be used at once.
    pub id: String,
    pub new: bool,
    pub name: String,
    pub colour: MoneyColour,
    pub icon: MoneyIcon,
    pub counts: bool,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyCategoryRemoveInput {
    pub id: String,
    /// Where its payees go. `unsorted` is allowed here.
    pub to: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyPasswordSaveInput {
    pub name: String,
    pub password: String,
}

// ---------- balances ----------

/// What an account held, or on a card or loan what was owed.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyDayBalance {
    /// Below zero where a bank account was overdrawn, or more was paid than owed.
    #[specta(type = Number)]
    pub amount: i64,
    /// It is what was owed, not held.
    pub owed: bool,
    /// Worked out from the transactions since a printed amount, not itself printed.
    pub worked_out: bool,
}

/// The tile on the overview.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyNetTile {
    /// The last day of the month shown.
    pub day: String,
    #[specta(type = Number)]
    pub amount: i64,
    /// An account is behind, or left out as nothing is known of it yet.
    pub incomplete: bool,
    /// The same 12 months as the chart, each at its last day. `partly` where incomplete.
    pub columns: Vec<MoneyColumn>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyBalancesInput {
    /// The last day of the latest open month when absent.
    #[specta(optional)]
    pub day: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyBalances {
    pub day: String,
    pub today: String,
    /// The nearest month end before and after, where there is anything to see.
    pub earlier: Option<String>,
    pub later: Option<String>,
    /// What the bank accounts held, which is `held`. Cards and loans are never in it. None where
    /// nothing is known of any bank account on this day.
    #[specta(type = Option<Number>)]
    pub net: Option<i64>,
    #[specta(type = Number)]
    pub held: i64,
    /// On the cards listed. Not in net.
    #[specta(type = Number)]
    pub owed: i64,
    /// Names of bank accounts in net by an amount older than the day.
    pub behind: Vec<String>,
    /// Names of bank accounts that existed already and of which nothing is known on the day: no
    /// statement this far back, or no balance printed. Not in net.
    pub unknown: Vec<String>,
    /// The same of cards: no statement this far back, no bill amount printed, or a card that
    /// left a shared bill and has no bill of its own yet.
    pub unknown_cards: Vec<String>,
    pub bank: Vec<MoneyBalance>,
    /// One for each card bill, however many cards it lists.
    pub cards: Vec<MoneyBalance>,
    /// Never in net.
    pub loans: Vec<MoneyBalance>,
    /// Bank accounts and cards whose statements stopped more than 60 days before. Not in net.
    pub old: Vec<MoneyBalance>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyBalance {
    /// The accounts it is of: several where cards share a bill.
    pub accounts: Vec<MoneyAccountName>,
    /// The last digits of each, in the same order, where printed.
    pub endings: Vec<Option<String>>,
    pub balance: MoneyDayBalance,
    /// The last day it is known for, where that is before the day asked for.
    pub as_of: Option<String>,
}

// ---------- analysis ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MoneyPeriodKind {
    Three,
    Six,
    Twelve,
    /// April to March.
    Year,
    Custom,
}

/// First and last day, both included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneySpan {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct MoneyAnalysisInput {
    /// Six months when absent.
    #[specta(optional)]
    pub kind: Option<MoneyPeriodKind>,
    /// Needed for `custom`. Otherwise the one that ends with the latest open month when absent;
    /// a financial year then ends with that month too.
    #[specta(optional)]
    pub span: Option<MoneySpan>,
    /// Whose balance over time: an `id` of `choices`. Net balance when absent.
    #[specta(optional)]
    pub account: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyAnalysis {
    pub kind: MoneyPeriodKind,
    pub span: MoneySpan,
    /// The one before and after of the same length, for the arrows. `later` never reaches past
    /// the last month with anything in it.
    pub earlier: Option<MoneySpan>,
    pub later: Option<MoneySpan>,
    /// What categories are compared with. None where statements do not cover both.
    pub compared: Option<MoneySpan>,
    /// Oldest first. The first and last may be part of a month.
    pub months: Vec<MoneyFlow>,
    pub total: MoneyFlow,
    /// The total of `compared`. None where `compared` is None.
    pub before: Option<MoneyFlow>,
    /// What `balance` can be of, Net balance aside.
    pub choices: Vec<MoneyChoice>,
    /// The course of the balance, oldest first. The first point is the close of the day before
    /// the span, so that the last less it is what the span did, or else of the first day known.
    /// Then every day of a span of 92 days or less, else every seventh day back from the span's
    /// last, each month's end and the first and last day. None before anything is known, and
    /// none past the newest day statements cover.
    pub balance: Vec<MoneyPoint>,
    /// Net balance on one list of days that `accounts` shares, oldest first, whatever account
    /// was asked for: every day that the course of Net balance or of any account has a point for.
    pub net: Vec<MoneyPoint>,
    /// The course of each of `choices`, in that order. One with no amount known on any of the
    /// days, or only of long before, is left out.
    pub accounts: Vec<MoneyCourse>,
    /// Those that count as spent, largest first.
    pub categories: Vec<MoneyCompared>,
    /// Paid the most in categories that count as spent, at most ten.
    pub payees: Vec<MoneyPaid>,
}

/// left = in - spent - beside, and left = aside + stayed.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyFlow {
    /// None for the total.
    pub month: Option<String>,
    pub state: MoneyMonthState,
    #[specta(type = Number)]
    pub money_in: i64,
    #[specta(type = Number)]
    pub spent: i64,
    /// What was paid towards loans and in any other category that does not count as spent, less
    /// refunds. Investments are not in it: they are `aside`.
    #[specta(type = Number)]
    pub beside: i64,
    /// Below zero where more went out than came in.
    #[specta(type = Number)]
    pub left: i64,
    /// Put into Investments, unless the user counts that as spent.
    #[specta(type = Number)]
    pub aside: i64,
    #[specta(type = Number)]
    pub stayed: i64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyChoice {
    pub id: String,
    pub name: String,
    pub kind: MoneyAccountKind,
}

/// What one of the choices held or owed over the period.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyCourse {
    /// As in `choices`, with its name and kind.
    pub id: String,
    pub name: String,
    pub kind: MoneyAccountKind,
    /// The last digits of each account in it, in the order of the name, where printed.
    pub endings: Vec<Option<String>>,
    /// The day its last amount is known for, where that is before the last day of `net`.
    pub as_of: Option<String>,
    /// Its statements stopped more than 60 days before the last day of `net`, as in the `old` of
    /// [`MoneyBalances`]. A bank account that did is not in Net balance on that day.
    pub old: bool,
    /// One for each day of `net`: held on a bank account, owed on a card or loan. None where
    /// nothing is known, and once it is `old`, so that the banks of any day add up to `net`.
    #[specta(type = Vec<Option<Number>>)]
    pub amounts: Vec<Option<i64>>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyPoint {
    /// The amount is as at its end, and Balances can open on it.
    pub day: String,
    /// None where nothing is known.
    #[specta(type = Option<Number>)]
    pub amount: Option<i64>,
    /// An account is behind or unknown: of Net balance, a bank account.
    pub incomplete: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyCompared {
    pub category: String,
    #[specta(type = Number)]
    pub amount: i64,
    pub payments: u32,
    /// `amount` less that of the span compared with.
    #[specta(type = Option<Number>)]
    pub change: Option<i64>,
    /// Its amount in each of the analysis's `months`, in the same order.
    #[specta(type = Vec<Number>)]
    pub months: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoneyPaid {
    pub face: MoneyFace,
    pub category: Option<String>,
    /// Net of refunds.
    #[specta(type = Number)]
    pub amount: i64,
    pub payments: u32,
}
