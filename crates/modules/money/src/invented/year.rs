//! A year of invented payments, made the same every time.

use serde_json::{Value, json};

use crate::text::days;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Acct {
    Northway,
    Harbour,
    Card,
    Loan,
    NewCard,
    /// A second card on the Harbour Card's bill.
    Travel,
    /// A card no longer used.
    Old,
    /// A third Harbour card, on a bill of its own.
    Rewards,
    /// A Harbour card that has been silent since February.
    Platinum,
}

impl Acct {
    pub(super) fn printed(self) -> Value {
        let (issuer, kind, mask) = match self {
            Self::Northway => ("Northway Bank", "savings", "XXXXXXXX2041"),
            Self::Harbour => ("Harbour Bank", "savings", "XXXXXXXX7788"),
            Self::Card => ("Harbour", "credit_card", "4000XXXXXXXX5310"),
            Self::Loan => ("Northway", "loan", "XXXXXXXX9082"),
            Self::NewCard => ("Northway", "credit_card", "4000XXXXXXXX4417"),
            Self::Travel => ("Harbour", "credit_card", "4000XXXXXXXX6628"),
            Self::Old => ("Cedar", "credit_card", "4000XXXXXXXX3309"),
            Self::Rewards => ("Harbour", "credit_card", "4000XXXXXXXX1177"),
            Self::Platinum => ("Harbour", "credit_card", "4000XXXXXXXX0842"),
        };
        json!({"issuer": issuer, "kind": kind, "mask": mask})
    }

    pub(super) fn last(self) -> &'static str {
        match self {
            Self::Northway => "2041",
            Self::Harbour => "7788",
            Self::Card => "5310",
            Self::Loan => "9082",
            Self::NewCard => "4417",
            Self::Travel => "6628",
            Self::Old => "3309",
            Self::Rewards => "1177",
            Self::Platinum => "0842",
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Northway => "Northway Bank",
            Self::Harbour => "Harbour Bank",
            Self::Card => "Harbour Card",
            Self::Loan => "Northway Loan",
            Self::NewCard => "Northway Card",
            Self::Travel => "Harbour Travel Card",
            Self::Old => "Cedar Card",
            Self::Rewards => "Harbour Rewards Card",
            Self::Platinum => "Harbour Platinum Card",
        }
    }
}

const BIG: [(&str, i64, i64); 3] = [
    ("Rohan Bhandiwad", 5200, 7800),
    ("Priya Nambissan", 3400, 5800),
    ("Karthik Oruganti", 2600, 4800),
];
/// Whose names the savings banks cut, as banks do. A payment app names two of them in full.
const CUT: [&str; 3] = ["Priya Nambissan", "Karthik Oruganti", "Sandeep Harolikar"];

/// A name as a savings bank prints it.
fn printed_name(name: &str) -> String {
    let most = if CUT.contains(&name) { 10 } else { 40 };
    name.to_uppercase()
        .chars()
        .take(most)
        .collect::<String>()
        .trim()
        .to_string()
}

const MID: [&str; 5] = [
    "Neha Chitale",
    "Imran Qasmi",
    "Sandeep Harolikar",
    "Divya Pisharody",
    "Arjun Mhatre",
];
const UNSORTED: [&str; 7] = [
    "Sri Venkat Enterprise",
    "M S Traders",
    "KBR Agencies",
    "New Star Store",
    "Blue Lotus",
    "Anand Services",
    "RK Point",
];
const FIRST: [&str; 18] = [
    "Ravi", "Selvi", "Manju", "Babu", "Farida", "Gopi", "Latha", "Suresh", "Anwar", "Rekha",
    "Murali", "Shobha", "Iqbal", "Devi", "Nagesh", "Pushpa", "Salim", "Kiran",
];
const LAST: [&str; 10] = [
    "Autorickshaw",
    "Vegetables",
    "Flowers",
    "Tender Coconut",
    "Ironing",
    "Tea Stall",
    "K",
    "M",
    "R",
    "S",
];

#[derive(Clone)]
pub(super) struct Line {
    pub account: Acct,
    pub date: String,
    pub out: bool,
    /// Rupees.
    pub amount: i64,
    pub text: String,
    pub reference: String,
}

/// The design's generator: the same numbers every time.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0 * 16807 % 2_147_483_647;
        self.0
    }

    fn int(&mut self, from: i64, to: i64) -> i64 {
        let span = u64::try_from(to - from + 1).unwrap_or(1);
        from + i64::try_from(self.next() % span).unwrap_or(0)
    }

    fn round(&mut self, from: i64, to: i64, step: i64) -> i64 {
        (self.int(from, to) + step / 2) / step * step
    }

    fn chance(&mut self, percent: i64) -> bool {
        self.int(1, 100) <= percent
    }

    fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        let i = usize::try_from(self.next()).unwrap_or(0) % list.len();
        &list[i]
    }
}

struct Month {
    random: Random,
    lines: Vec<Line>,
    number: u32,
    days: i64,
    /// What the card was used for, paid the month after.
    card: i64,
}

impl Month {
    fn date(&self, day: i64) -> String {
        format!("2026-{:02}-{:02}", self.number, day.clamp(1, self.days))
    }

    fn any(&mut self) -> i64 {
        self.random.int(1, self.days)
    }

    fn reference(&mut self) -> String {
        format!(
            "{:06}{:06}",
            self.random.int(600_000, 699_999),
            self.random.int(0, 999_999)
        )
    }

    fn push(&mut self, account: Acct, day: i64, out: bool, amount: i64, text: &str) {
        let reference = self.reference();
        let text = text.replace("{ref}", &reference);
        // December: only the card statement is in, up to the 18th.
        if self.number == 12 && (account != Acct::Card || day > 18) {
            return;
        }
        if account == Acct::Card && out {
            self.card += amount;
        }
        self.lines.push(Line {
            account,
            date: self.date(day),
            out,
            amount,
            text,
            reference,
        });
    }

    /// A payment as the account prints it.
    fn pay(&mut self, account: Acct, day: i64, amount: i64, name: &str) {
        let text = if account == Acct::Card {
            format!("POS 5310XXXXXX {} BENGALURU IN", name.to_uppercase())
        } else {
            let id = name.to_lowercase().replace(' ', ".");
            let note = *self.random.pick(&["payment", "upi", "sent", "NA"]);
            format!("UPI/DR/{{ref}}/{}/NWBK/{id}@nw/{note}", printed_name(name))
        };
        self.push(account, day, true, amount, &text);
    }

    fn any_pay(&mut self, account: Acct, amount: i64, name: &str) {
        let day = self.any();
        self.pay(account, day, amount, name);
    }

    fn either(&mut self, percent: i64, first: Acct, second: Acct) -> Acct {
        if self.random.chance(percent) {
            first
        } else {
            second
        }
    }

    fn regular(&mut self) {
        use Acct::{Card, Harbour, Loan, Northway};
        let rent = if self.number < 5 { 18_000 } else { 19_500 };
        self.pay(Northway, 3, rent, "Mahendra Sethwal");
        self.pay(Northway, 2, 4500, "Laxmi Devgan");
        let home = self.random.round(11_000, 13_500, 500);
        self.pay(Northway, 4, home, "Kamala Vedula");
        for (name, from, to) in BIG {
            let day = self.random.int(5, 14);
            let amount = self.random.round(from, to, 100);
            self.pay(Northway, day, amount, name);
            if self.random.chance(45) {
                let day = self.random.int(16, 28);
                let amount = self.random.round(900, 2600, 50);
                self.pay(Harbour, day, amount, name);
            }
        }
        for name in MID {
            if self.random.chance(85) {
                let amount = self.random.round(1200, 4800, 50);
                let account = self.either(67, Northway, Harbour);
                self.any_pay(account, amount, name);
            }
        }
        self.push(
            Northway,
            5,
            true,
            42_350,
            "ACH D- NORTHWAY LOAN XX9082 EMI {ref}",
        );
        self.push(Loan, 5, false, 42_350, "EMI RECEIVED {ref}");
        let emi = if self.number == 12 { 7 } else { 12 };
        self.push(Card, emi, true, 9800, "HARBOUR CARD EMI 04 OF 12 {ref}");
        self.push(
            Northway,
            5,
            true,
            25_000,
            "ACH D- SUMMIT INDEX FUND SIP {ref}",
        );
        self.push(
            Northway,
            10,
            true,
            12_000,
            "ACH D- NORTHWAY RECURRING DEPOSIT SIP {ref}",
        );
        let power = self.random.int(2150, 2750);
        self.pay(Northway, 9, power, "Voltgrid Electricity");
        self.pay(Card, 7, 1179, "Fibrelink Internet");
        self.pay(Harbour, 15, 599, "Talkwave Mobile");
        if self.number % 2 == 1 {
            let day = self.random.int(18, 25);
            self.pay(Harbour, day, 1105, "Bluejet Gas Agency");
        }
    }

    fn shops(&mut self) {
        use Acct::{Card, Harbour, Northway};
        let groceries = [
            "Greenbasket Mart",
            "Kirana Corner",
            "Morning Dairy",
            "Orchard Lane Fruits",
        ];
        let eating = [
            "Chai Adda",
            "Dosa Point",
            "Spice Route Kitchen",
            "Tiffin Box",
            "Ember and Oat Cafe",
        ];
        let travel = [
            "Yellowkite Cabs",
            "Metro Top-up",
            "Ridgeway Fuel",
            "Northline Rail Tickets",
        ];
        let shopping = [
            "Cartwheel Online",
            "Loomhouse",
            "Gadget Yard",
            "Papertrail Books",
        ];
        let late = self.number == 11;
        for _ in 0..7 {
            let amount = self.random.int(320, 1900);
            let name = *self.random.pick(&groceries);
            let account = self.either(50, Card, Northway);
            self.any_pay(account, amount, name);
        }
        for _ in 0..if late { 9 } else { 7 } {
            let amount = self.random.int(240, if late { 1600 } else { 1350 });
            let name = *self.random.pick(&eating);
            let account = self.either(65, Card, Harbour);
            self.any_pay(account, amount, name);
        }
        for _ in 0..if late { 4 } else { 6 } {
            let amount = self.random.int(230, if late { 900 } else { 1900 });
            let name = *self.random.pick(&travel);
            let account = self.either(50, Card, Northway);
            self.any_pay(account, amount, name);
        }
        for _ in 0..5 {
            let amount = self.random.int(450, 3900) * if late { 135 } else { 100 } / 100;
            let name = *self.random.pick(&shopping);
            let account = self.either(85, Card, Northway);
            self.any_pay(account, amount, name);
        }
        let day = self.random.int(8, 24);
        let amount = self.random.int(350, 1600);
        let account = self.either(50, Card, Harbour);
        self.pay(account, day, amount, "Wellspring Pharmacy");
        if self.random.chance(60) {
            let amount = self.random.int(400, 900);
            self.any_pay(Harbour, amount, "Comb and Co Salon");
        }
        if self.number == 3 || self.number == 6 {
            let day = self.random.int(10, 20);
            self.pay(Northway, day, 1800, "Lakeview Clinic");
        }
    }

    /// Small payments, many bunched on the same days.
    fn small(&mut self) {
        use Acct::{Card, Harbour, Northway};
        for _ in 0..4 {
            let amount = self.random.int(260, 1400);
            let name = *self.random.pick(&UNSORTED);
            let account = self.either(33, Northway, Harbour);
            self.any_pay(account, amount, name);
        }
        let busy: Vec<i64> = (0..8).map(|_| self.any()).collect();
        for i in 0..29 {
            let day = if i < 20 {
                *self.random.pick(&busy)
            } else {
                self.any()
            };
            let n = usize::try_from(self.random.int(0, 89)).unwrap_or(0);
            let name = format!("{} {}", FIRST[n % 18], LAST[(n * 3 + n / 18) % 10]);
            let amount = self.random.round(10, 100, 5);
            let account = self.either(70, Harbour, Northway);
            self.pay(account, day, amount, &name);
        }
        for _ in 0..4 {
            let day = *self.random.pick(&busy);
            let amount = self.random.round(20, 120, 5);
            let name = *self.random.pick(&UNSORTED);
            self.pay(Harbour, day, amount, name);
        }
        for _ in 0..6 {
            let amount = self.random.round(20, 110, 5);
            let name =
                *self
                    .random
                    .pick(&["Chai Adda", "Chai Adda", "Morning Dairy", "Metro Top-up"]);
            let account = self.either(25, Card, Harbour);
            self.any_pay(account, amount, name);
        }
    }

    /// Money in and between own accounts.
    fn moves(&mut self, bill: i64) {
        use Acct::{Card, Harbour, Northway};
        if self.number == 12 {
            return;
        }
        let salary = if self.number < 4 { 236_000 } else { 248_000 };
        self.push(
            Northway,
            1,
            false,
            salary,
            "NEFT CR-LUMN0000-LUMENFIELD SYSTEMS-SALARY {ref}",
        );
        let interest = self.random.int(610, 940);
        self.push(
            Northway,
            self.days,
            false,
            interest,
            "CREDIT INTEREST CAPITALISED XX2041",
        );
        let day = self.random.int(6, 14);
        let amount = self.random.round(1500, 5500, 100);
        let from = self.random.pick(&BIG).0;
        let id = from.to_lowercase().replace(' ', ".");
        let text = format!("UPI/CR/{{ref}}/{}/NWBK/{id}@nw/upi", printed_name(from));
        self.push(Northway, day, false, amount, &text);
        let to = format!("IMPS/DR/{{ref}}/OWN HARBOUR BANK XX{}", Harbour.last());
        self.push(Northway, 2, true, 30_000, &to);
        let reference = self
            .lines
            .last()
            .map(|l| l.reference.clone())
            .unwrap_or_default();
        self.paired(
            Harbour,
            2,
            30_000,
            format!("IMPS/CR/{reference} FROM XX2041"),
            reference,
        );
        let to = format!("IMPS/DR/{{ref}}/OWN HARBOUR CARD XX{}", Card.last());
        self.push(Northway, 16, true, bill, &to);
        let reference = self
            .lines
            .last()
            .map(|l| l.reference.clone())
            .unwrap_or_default();
        let text = format!("PAYMENT RECEIVED - THANK YOU {reference} FROM XX2041");
        self.paired(Card, 16, bill, text, reference);
        if self.number == 11 {
            self.push(
                Card,
                19,
                false,
                1499,
                "POS 5310XXXXXX LOOMHOUSE REFUND BENGALURU IN",
            );
        }
    }

    /// A purchase paid in three instalments, from September.
    fn instalments(&mut self) {
        const BOUGHT: i64 = 36_000;
        let (number, amount) = match self.number {
            9 => (1, 12_350),
            10 => (2, 12_290),
            11 => (3, 12_250),
            _ => return,
        };
        if number == 1 {
            self.pay(Acct::Card, 8, BOUGHT, "Gadget Yard");
            self.push(Acct::Card, 10, false, BOUGHT, "TRANSFER TO MERCHANT EMI");
            // Moved off the card's bill again.
            self.card -= BOUGHT;
        }
        let text = format!("FP EMI 0{number}/03(EXCL TAX 96.00)");
        self.push(Acct::Card, 18, true, amount, &text);
    }

    /// The other side of a move, with the same reference.
    fn paired(&mut self, account: Acct, day: i64, amount: i64, text: String, reference: String) {
        self.lines.push(Line {
            account,
            date: self.date(day),
            out: false,
            amount,
            text,
            reference,
        });
    }
}

/// Every month's lines, and how many days each month has.
pub(super) fn year() -> Vec<(u32, i64, Vec<Line>)> {
    let mut random = Random(20_261_224);
    let mut bill = 41_200;
    let mut months: Vec<(u32, i64, Vec<Line>)> = (1..=12)
        .map(|month| {
            let days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month as usize - 1];
            let mut m = Month {
                random: Random(random.next()),
                lines: Vec::new(),
                number: month,
                days,
                card: 0,
            };
            m.regular();
            m.shops();
            m.small();
            m.moves(bill);
            // Last, so that the numbers drawn above stay the same.
            m.instalments();
            bill = m.card;
            (month, days, m.lines)
        })
        .collect();
    tell_apart(&mut months);
    months
}

/// The months' numbers are drawn from streams that overlap, so that a payment late in one month
/// can come again, reference and all, early in the next, and the two be counted as one. The
/// later is given a reference of its own.
fn tell_apart(months: &mut [(u32, i64, Vec<Line>)]) {
    for month in 1..months.len() {
        let (before, rest) = months.split_at_mut(month);
        let (Some(last), Some(this)) = (before.last(), rest.first_mut()) else {
            continue;
        };
        for line in &mut this.2 {
            let again = last.2.iter().any(|l| {
                (l.account, l.out, l.amount, &l.reference)
                    == (line.account, line.out, line.amount, &line.reference)
                    && days(&line.date)
                        .zip(days(&l.date))
                        .is_some_and(|d| d.0 - d.1 <= 4)
            });
            if again && let Ok(number) = line.reference.parse::<u64>() {
                let own = format!("{:012}", number + 1);
                line.text = line.text.replace(&line.reference, &own);
                line.reference = own;
            }
        }
    }
}
