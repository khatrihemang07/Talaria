//! One account, or a group of them: what it holds now, and its patterns over a period. Money in
//! and out are those of these accounts only, so what moves between them is nothing.

use talaria_core::AppError;

use crate::book::groups::Group;
use crate::book::{Book, Item};
use crate::derive::Way;
use crate::ids::Id;
use crate::monthly::{self, ordinal};
use crate::run::Run;
use crate::text::{date_of, days, month_days, month_of};
use crate::types::{
    MoneyAccountInput, MoneyAccountKind, MoneyAccountMonth, MoneyAccountPage, MoneyAverage,
    MoneyBill, MoneyHolding, MoneyLowest, MoneyPaidFor, MoneyPeriodKind, MoneyPoint, MoneyRepeat,
};
use crate::views::analysis::{Days, arrows, asked, course_days, payees, point, sums, usual_span};
use crate::views::balances;

/// A year and this month so far.
const MONTHS: usize = 13;
/// A year of a group with three bills a month.
const BILLS: usize = 36;
const CATEGORIES: usize = 6;
const PAYEES: usize = 5;
const LOWEST: usize = 6;

/// The accounts the page is of.
struct Of<'a> {
    book: &'a Book,
    ids: Vec<u64>,
    kind: MoneyAccountKind,
    /// All their items, newest first, the receiving sides of transfers too.
    items: Vec<&'a Item>,
}

impl<'a> Of<'a> {
    fn new(book: &'a Book, ids: Vec<u64>) -> Self {
        let kind = ids
            .first()
            .and_then(|id| book.account(*id))
            .map_or(MoneyAccountKind::Bank, |a| a.kind);
        let items = book
            .items
            .iter()
            .filter(|i| ids.contains(&i.account))
            .collect();
        Self {
            book,
            ids,
            kind,
            items,
        }
    }

    fn within(&self, span: Days) -> Vec<&'a Item> {
        let (from, to) = (date_of(span.from), date_of(span.to));
        self.items
            .iter()
            .filter(|i| i.date >= from && i.date <= to)
            .copied()
            .collect()
    }

    fn covered(&self) -> impl Iterator<Item = &(i64, i64)> {
        self.ids
            .iter()
            .filter_map(|id| self.book.account(*id))
            .flat_map(|a| &a.covered)
    }

    /// Whether statements have all of the days, of every account that had begun and is not
    /// long silent.
    fn full(&self, span: Days) -> bool {
        let needed: Vec<_> = self
            .ids
            .iter()
            .filter_map(|id| self.book.account(*id))
            .filter(|a| a.covered.first().is_some_and(|s| s.0 <= span.to))
            .filter(|a| {
                a.covered.last().is_some_and(|s| s.1 >= span.to)
                    || !self.book.balances.silent(a, span.to)
            })
            .collect();
        !needed.is_empty()
            && needed.iter().all(|a| {
                let began = a.covered.first().map_or(span.from, |s| s.0.max(span.from));
                a.covered.iter().any(|s| s.0 <= began && s.1 >= span.to)
            })
    }

    /// Whether the other side of a transfer is one of these accounts too.
    fn inside(&self, item: &Item) -> bool {
        let paid_from = item
            .line
            .other
            .and_then(|o| self.book.item(u64::try_from(o).ok()?));
        let mut others = self
            .book
            .received(item.id)
            .chain(paid_from)
            .map(|o| o.account)
            .peekable();
        others.peek().is_some() && others.all(|a| self.ids.contains(&a))
    }

    /// Adds what one item did to its month.
    fn add(&self, month: &mut MoneyAccountMonth, item: &Item) {
        let amount = item.amount;
        let counts = item
            .line
            .category
            .as_deref()
            .is_some_and(|c| self.book.counts(c));
        let to = match item.line.way {
            // A loan's months are what was paid towards it.
            _ if self.kind == MoneyAccountKind::Loan => (!item.out).then_some(&mut month.own_in),
            Way::Out | Way::Refund => {
                if counts {
                    month.money_out = month.money_out.saturating_add(item.net());
                }
                None
            }
            Way::In => Some(&mut month.money_in),
            Way::Transfer if self.inside(item) => None,
            Way::Transfer | Way::Loan if item.out => Some(&mut month.own_out),
            Way::Transfer => Some(&mut month.own_in),
            // A bill payment a card received that nothing pairs with. A purchase moved to
            // instalments is no money at all.
            Way::Aside => (!item.out && item.line.moved.is_none()).then_some(&mut month.own_in),
            Way::Loan => None,
        };
        if let Some(to) = to {
            *to = to.saturating_add(amount);
        }
    }

    /// Whether there is a transaction or a statement in the days.
    fn anything(&self, span: Days) -> bool {
        self.covered().any(|s| s.0 <= span.to && s.1 >= span.from) || !self.within(span).is_empty()
    }

    /// The months of the period, oldest first, from the first with anything.
    fn months(&self, span: Days) -> Vec<MoneyAccountMonth> {
        let mut kept: Vec<_> = span
            .slices()
            .skip_while(|(_, slice)| !self.anything(*slice))
            .collect();
        kept.drain(..kept.len().saturating_sub(MONTHS));
        kept.into_iter()
            .map(|(number, slice)| {
                let (first, last) = month_days(number);
                let mut month = MoneyAccountMonth {
                    month: month_of(number),
                    part: slice.from != first || slice.to != last || !self.full(slice),
                    money_in: 0,
                    money_out: 0,
                    own_in: 0,
                    own_out: 0,
                };
                for item in self.within(slice) {
                    self.add(&mut month, item);
                }
                month
            })
            .collect()
    }

    /// What was spent from them, by category: the largest, and the rest together.
    fn categories(&self, items: &[&Item]) -> Vec<MoneyPaidFor> {
        let sums = sums(items);
        let under = |parent: Option<&str>| {
            let mut all: Vec<MoneyPaidFor> = self
                .book
                .categories
                .iter()
                .filter(|c| c.counts && c.parent.as_deref() == parent)
                .filter_map(|c| {
                    let all = sums.iter().map(|(id, s)| (*id, *s));
                    let (amount, payments) = self.book.sum_of(all, &c.id);
                    (amount > 0).then(|| MoneyPaidFor {
                        category: Some(c.id.clone()),
                        amount,
                        payments,
                        subcategories: Vec::new(),
                    })
                })
                .collect();
            all.sort_by(|a, b| (b.amount, &a.category).cmp(&(a.amount, &b.category)));
            all
        };
        let mut all = under(None);
        if all.len() > CATEGORIES {
            let rest = all.split_off(CATEGORIES - 1);
            all.push(MoneyPaidFor {
                category: None,
                amount: rest.iter().map(|r| r.amount).sum(),
                payments: rest.iter().map(|r| r.payments).sum(),
                subcategories: Vec::new(),
            });
        }
        for top in &mut all {
            if let Some(id) = &top.category {
                top.subcategories = under(Some(id));
            }
        }
        all
    }

    /// What repeats on them, both ways, by the day of the month.
    fn repeats(&self, today: i64) -> Vec<MoneyRepeat> {
        let now = date_of(today);
        let mut all: Vec<(u32, MoneyRepeat)> = [(Way::Out, false), (Way::In, true)]
            .into_iter()
            .flat_map(|(way, incoming)| {
                let found = monthly::among(self.book, self.items.iter().copied(), way);
                found
                    .into_iter()
                    .map(move |(payee, seen)| (payee, seen, incoming))
            })
            .map(|(payee, seen, incoming)| {
                let repeat = MoneyRepeat {
                    face: self.book.payee_face(payee),
                    category: self.book.payees.get(payee).map(|p| p.category.clone()),
                    amount: seen.latest(),
                    incoming,
                    day: format!("Around the {}", ordinal(seen.day)),
                    seen: seen.amounts.keys().any(|m| now.starts_with(&month_of(*m))),
                };
                (seen.day, repeat)
            })
            .collect();
        all.sort_by(|a, b| (a.0, &a.1.face.name).cmp(&(b.0, &b.1.face.name)));
        all.into_iter().map(|r| r.1).collect()
    }

    /// The lowest close of each month of the period, newest first. Only days on which all of it
    /// is known.
    fn lowest(&self, span: Days) -> Vec<MoneyLowest> {
        if self.kind != MoneyAccountKind::Bank {
            return Vec::new();
        }
        let known = self
            .ids
            .iter()
            .filter_map(|&id| self.book.balances.known(id));
        let newest = known.map(|k| k.1).max().unwrap_or(span.from);
        let months: Vec<_> = span.slices().collect();
        months
            .into_iter()
            .rev()
            .filter_map(|(number, slice)| {
                (slice.from..=slice.to.min(newest))
                    .map(|day| point(self.book, day, Some(&self.ids)))
                    .filter(|p| !p.incomplete)
                    .filter_map(|p| Some((p.amount?, p.day, p.estimated)))
                    .min_by_key(|p| p.0)
                    .map(|(amount, day, estimated)| MoneyLowest {
                        month: month_of(number),
                        day,
                        amount,
                        estimated,
                    })
            })
            .take(LOWEST)
            .collect()
    }

    /// The bills of the period, newest first.
    fn bills(&self, span: Days) -> Vec<MoneyBill> {
        if self.kind != MoneyAccountKind::Card {
            return Vec::new();
        }
        self.book
            .balances
            .bills_of(&self.ids)
            .into_iter()
            .rev()
            .filter(|b| (span.from..=span.to).contains(&b.day))
            .take(BILLS)
            .map(|b| MoneyBill {
                day: date_of(b.day),
                cards: b.cards.iter().map(|&c| self.book.account_name(c)).collect(),
                amount: b.amount,
                paid: b.paid,
                paid_on: b.paid_on.map(date_of),
            })
            .collect()
    }

    fn course(&self, span: Days) -> Vec<MoneyPoint> {
        course_days(self.book, span, Some(&self.ids))
            .into_iter()
            .map(|day| point(self.book, day, Some(&self.ids)))
            .skip_while(|p| p.amount.is_none())
            .collect()
    }

    /// What Accounts shows of it on `today`.
    fn holding(&self, group: Option<&Group>, today: i64) -> MoneyHolding {
        let on = self.book.balances.on(today, &self.book.accounts);
        let course = balances::course_days(today);
        balances::holding(self.book, &on, &self.ids, group, &course)
    }
}

/// The average of the months that are whole, where there are two or more.
fn average(months: &[MoneyAccountMonth]) -> Option<MoneyAverage> {
    let whole: Vec<&MoneyAccountMonth> = months.iter().filter(|m| !m.part).collect();
    let numbers: Vec<i32> = (0..).take(whole.len()).collect();
    let of = |field: fn(&MoneyAccountMonth) -> i64| {
        Book::average(&numbers, |n| {
            usize::try_from(n)
                .ok()
                .and_then(|n| whole.get(n))
                .map_or(0, |m| field(m))
        })
    };
    (whole.len() >= 2).then(|| MoneyAverage {
        money_in: of(|m| m.money_in),
        money_out: of(|m| m.money_out),
        own_in: of(|m| m.own_in),
        own_out: of(|m| m.own_out),
    })
}

pub(crate) fn account(run: &Run, input: MoneyAccountInput) -> Result<MoneyAccountPage, AppError> {
    let kind = input.kind.unwrap_or(MoneyPeriodKind::Twelve);
    let asked = asked(input.span.as_ref())?;
    if asked.is_none() && kind == MoneyPeriodKind::Custom {
        return Err(AppError::validation("Choose the first and last day."));
    }
    let today = days(run.now().get(..10).unwrap_or_default()).unwrap_or_default();
    run.with(|inner| {
        let book = inner.book();
        let ids = book
            .accounts_of(&input.id)
            .ok_or_else(|| AppError::not_found("That account is not here."))?;
        let group = book.groups.iter().find(|g| g.id == input.id);
        let of = Of::new(&book, ids);
        let span = asked.unwrap_or_else(|| usual_span(&book, kind, today));
        let (earlier, later) = arrows(kind, span, today);
        let first = of.covered().map(|s| s.0).min();
        let items = of.within(span);
        let months = of.months(span);
        let holding = of.holding(group, today);
        let only = match of.ids.as_slice() {
            [only] if group.is_none() => Some(Id::Account(*only).to_string()),
            _ => None,
        };
        let shared_with = only.as_ref().map_or_else(Vec::new, |id| {
            let cards = holding.lines.iter().flat_map(|l| &l.accounts);
            cards
                .filter(|a| a.id != *id)
                .map(|a| a.name.clone())
                .collect()
        });
        let within = only
            .and_then(|_| book.group_of(*of.ids.first()?))
            .map(Group::said);
        // A transfer's receiving side counts nowhere among what was spent.
        let paying: Vec<&Item> = items.iter().filter(|i| !i.hidden()).copied().collect();
        let mut paid = payees(&book, &paying);
        paid.truncate(PAYEES);
        Ok(MoneyAccountPage {
            holding,
            shared_with,
            within,
            today: date_of(today),
            kind,
            span: span.span(),
            earlier: earlier
                .filter(|e| first.is_some_and(|first| e.to >= first))
                .map(Days::span),
            later: later.map(Days::span),
            course: of.course(span),
            average: average(&months),
            months,
            categories: of.categories(&paying),
            payees: paid,
            repeats: of.repeats(today),
            lowest: of.lowest(span),
            bills: of.bills(span),
        })
    })
}
