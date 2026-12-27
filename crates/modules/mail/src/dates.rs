//! Dates as mail writes them, day first where only numbers say it, and days counted.

use std::ops::Range;

/// A day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Date {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

pub(crate) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub(crate) const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

impl Date {
    /// None for one there is not, such as 30 February.
    pub fn new(year: i64, month: i64, day: i64) -> Option<Self> {
        let date = Self { year, month, day };
        let real = (1..=12).contains(&month)
            && (1..=31).contains(&day)
            && (1970..2200).contains(&year)
            && Self::of(date.days()) == date;
        real.then_some(date)
    }

    /// Of `2026-12-26`, whatever follows it.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.get(..10)?.split('-').map(str::parse::<i64>);
        Self::new(
            parts.next()?.ok()?,
            parts.next()?.ok()?,
            parts.next()?.ok()?,
        )
    }

    /// Days since 1970.
    pub fn days(self) -> i64 {
        let year = self.year - i64::from(self.month <= 2);
        let era = year.div_euclid(400);
        let of_era = year - era * 400;
        let of_year = (153 * ((self.month + 9) % 12) + 2) / 5 + self.day - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    pub fn of(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let of_era = z - era * 146_097;
        let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * years + years / 4 - years / 100);
        let shifted = (5 * of_year + 2) / 153;
        let day = of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        Self {
            year: years + era * 400 + i64::from(month <= 2),
            month,
            day,
        }
    }

    /// Monday is 0.
    pub fn weekday(self) -> usize {
        usize::try_from((self.days() + 3).rem_euclid(7)).unwrap_or(0)
    }

    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    fn month_name(self) -> &'static str {
        usize::try_from(self.month - 1)
            .ok()
            .and_then(|m| MONTHS.get(m))
            .copied()
            .unwrap_or_default()
    }

    /// `5 Jan`.
    pub fn short(self) -> String {
        let month: String = self.month_name().chars().take(3).collect();
        format!("{} {month}", self.day)
    }

    /// `Sunday 27 December 2026`.
    pub fn long(self) -> String {
        format!(
            "{} {} {} {}",
            WEEKDAYS[self.weekday()],
            self.day,
            self.month_name(),
            self.year
        )
    }
}

/// A date a text writes.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    /// In bytes of the text.
    pub at: Range<usize>,
    pub date: Date,
    /// The year is written, not guessed.
    pub year_said: bool,
}

struct Token<'a> {
    text: &'a str,
    at: usize,
    number: bool,
}

/// Runs of digits, runs of letters and single other signs.
fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let kind = |c: char| (c.is_ascii_digit(), c.is_alphabetic());
        let mut end = at + c.len_utf8();
        if c.is_ascii_digit() || c.is_alphabetic() {
            while let Some(&(next, d)) = chars.peek()
                && kind(d) == kind(c)
            {
                end = next + d.len_utf8();
                chars.next();
            }
        }
        out.push(Token {
            text: &text[at..end],
            at,
            number: c.is_ascii_digit(),
        });
    }
    out
}

fn month(word: &str) -> Option<i64> {
    let lower = word.to_ascii_lowercase();
    let found = MONTHS.iter().position(|m| {
        let m = m.to_ascii_lowercase();
        lower == m
            || (lower.len() == 3 && m.starts_with(&lower))
            || (lower == "sept" && m == "september")
    })?;
    i64::try_from(found + 1).ok()
}

fn number(token: Option<&Token>, most: usize) -> Option<i64> {
    let token = token.filter(|t| t.number && t.text.len() <= most)?;
    token.text.parse().ok()
}

fn is(token: Option<&Token>, any: &[&str]) -> bool {
    token.is_some_and(|t| any.iter().any(|a| t.text.eq_ignore_ascii_case(a)))
}

/// A year of two or four digits at `at`.
fn year(tokens: &[Token], at: usize) -> Option<i64> {
    let token = tokens.get(at).filter(|t| t.number)?;
    // `5 Jan 10:00` says a time.
    if is(tokens.get(at + 1), &[":"]) {
        return None;
    }
    match token.text.len() {
        4 => token.text.parse().ok(),
        2 => token.text.parse::<i64>().ok().map(|y| 2000 + y),
        _ => None,
    }
}

/// The year that puts a date nearest after `near`, within two months before it.
fn guessed(month: i64, day: i64, near: Date) -> Option<Date> {
    let date = Date::new(near.year, month, day)?;
    let apart = date.days() - near.days();
    if apart < -60 {
        Date::new(near.year + 1, month, day)
    } else if apart > 300 {
        Date::new(near.year - 1, month, day)
    } else {
        Some(date)
    }
}

/// The date that starts at token `at`, and the token after it.
fn date_at(tokens: &[Token], at: usize, near: Date) -> Option<(Date, bool, usize)> {
    let dated = |month, day, said: Option<i64>, end| match said {
        Some(said_year) => Date::new(said_year, month, day).map(|d| (d, true, end)),
        None => guessed(month, day, near).map(|d| (d, false, end)),
    };
    if let Some(first) = number(tokens.get(at), 4) {
        let sep = tokens.get(at + 1).map(|s| s.text)?;
        if ["-", "/", "."].contains(&sep)
            && let Some(second) = number(tokens.get(at + 2), 2)
            && is(tokens.get(at + 3), &[sep])
        {
            if tokens[at].text.len() == 4 {
                let day = number(tokens.get(at + 4), 2)?;
                return dated(second, day, Some(first), at + 5);
            }
            if tokens[at].text.len() <= 2 {
                return dated(second, first, Some(year(tokens, at + 4)?), at + 5);
            }
        }
        if tokens[at].text.len() > 2 {
            return None;
        }
        // `5 Jan 2027`, `5th January`, `05-Jan-26`.
        let mut next = at + 1;
        if is(tokens.get(next), &["st", "nd", "rd", "th"]) {
            next += 1;
        }
        while is(tokens.get(next), &[" ", "-", "/"]) {
            next += 1;
        }
        let month = month(tokens.get(next)?.text)?;
        let mut after = next + 1;
        while is(tokens.get(after), &[" ", "-", "/", ",", "."]) {
            after += 1;
        }
        return match year(tokens, after) {
            Some(said_year) => dated(month, first, Some(said_year), after + 1),
            None => dated(month, first, None, next + 1),
        };
    }
    // `January 05, 2027`, `Jan 5`.
    let month = month(tokens.get(at)?.text)?;
    let mut next = at + 1;
    while is(tokens.get(next), &[" ", "."]) {
        next += 1;
    }
    let day = number(tokens.get(next), 2)?;
    let mut end = next + 1;
    if is(tokens.get(end), &["st", "nd", "rd", "th"]) {
        end += 1;
    }
    let mut after = end;
    while is(tokens.get(after), &[" ", ","]) {
        after += 1;
    }
    match year(tokens, after)
        .filter(|_| tokens.get(after).is_some_and(|token| token.text.len() == 4))
    {
        Some(said_year) => dated(month, day, Some(said_year), after + 1),
        None => dated(month, day, None, end),
    }
}

/// Every date the text writes, in order. `near` is the mail's own day, for those with no year.
pub(crate) fn found(text: &str, near: Date) -> Vec<Found> {
    let tokens = tokens(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match date_at(&tokens, i, near) {
            Some((date, year_said, end)) => {
                let last = &tokens[end - 1];
                out.push(Found {
                    at: tokens[i].at..last.at + last.text.len(),
                    date,
                    year_said,
                });
                i = end;
            }
            None => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_in_indian_forms_are_read() {
        let near = Date::parse("2026-12-26").unwrap_or(Date::of(0));
        let read = |text: &str| -> Vec<String> {
            found(text, near).iter().map(|f| f.date.iso()).collect()
        };
        for text in [
            "05/01/2027",
            "05-01-27",
            "5 Jan 2027",
            "05-Jan-27",
            "5th January",
            "January 05, 2027",
            "2027-01-05",
            "Jan 5",
        ] {
            assert_eq!(read(text), ["2027-01-05"], "{text}");
        }
        assert_eq!(read("28 Dec and 30/02/2027"), ["2026-12-28"]);
        assert_eq!(near.long(), "Saturday 26 December 2026");
    }
}
