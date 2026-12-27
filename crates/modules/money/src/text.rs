//! Dates, months, amounts in words, and what is hidden in printed text.

const MONTHS: [&str; 12] = [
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

/// Amounts added up. Never wraps, however much is held.
pub(crate) fn total(amounts: impl IntoIterator<Item = i64>) -> i64 {
    amounts.into_iter().fold(0, i64::saturating_add)
}

/// Bytes written out, two characters each.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .filter_map(|n| char::from_digit(u32::from(n), 16))
        .collect()
}

/// Days since 1970 of a `2026-11-29`, or none when it is no date.
pub(crate) fn days(date: &str) -> Option<i64> {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let part = date.get(from..to)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    if !(1..=12).contains(&month) || !(1..=i64::from(length(year, month))).contains(&day) {
        return None;
    }
    // Howard Hinnant's days-from-civil.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let shifted = (month + 9) % 12;
    let of_year = (153 * shifted + 2) / 5 + day - 1;
    Some(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468)
}

fn length(year: i64, month: i64) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

/// A month as a count, so that months can be added. `2026-11` or any date in it.
pub(crate) fn month_number(month: &str) -> Option<i32> {
    let year: i32 = month.get(0..4)?.parse().ok()?;
    let of_year: i32 = month.get(5..7)?.parse().ok()?;
    (1..=12)
        .contains(&of_year)
        .then_some(year * 12 + of_year - 1)
}

pub(crate) fn month_of(number: i32) -> String {
    format!(
        "{:04}-{:02}",
        number.div_euclid(12),
        number.rem_euclid(12) + 1
    )
}

/// The first and last day of a month.
pub(crate) fn month_days(number: i32) -> (i64, i64) {
    let month = month_of(number);
    let first = days(&format!("{month}-01")).unwrap_or(0);
    let next = days(&format!("{}-01", month_of(number + 1))).unwrap_or(first + 31);
    (first, next - 1)
}

pub(crate) fn month_name(number: i32) -> &'static str {
    MONTHS[usize::try_from(number.rem_euclid(12)).unwrap_or(0)]
}

/// The day of the month of a date.
pub(crate) fn day_of(date: &str) -> u32 {
    date.get(8..10).and_then(|d| d.parse().ok()).unwrap_or(1)
}

/// Such as `3 December`.
pub(crate) fn day_and_month(date: &str) -> String {
    let month = month_number(date).map_or("", month_name);
    format!("{} {month}", day_of(date))
}

/// The date of a count of days, the other way round from [`days`].
pub(crate) fn date_of(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day = z.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02}")
}

/// A period for the user, such as `1 to 30 November 2026`.
pub(crate) fn period(from: Option<&str>, to: Option<&str>) -> String {
    let (Some(from), Some(to)) = (from, to) else {
        return String::new();
    };
    let year = &to[..to.len().min(4)];
    if from.get(..7) == to.get(..7) {
        format!("{} to {} {year}", day_of(from), day_and_month(to))
    } else if from.get(..4) == to.get(..4) {
        format!("{} to {} {year}", day_and_month(from), day_and_month(to))
    } else {
        let first = &from[..from.len().min(4)];
        format!(
            "{} {first} to {} {year}",
            day_and_month(from),
            day_and_month(to)
        )
    }
}

/// Digits grouped as in India: `1,28,340`.
pub(crate) fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let n = digits.len();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        let left = n - i;
        if i > 0 && (left == 3 || (left > 3 && (left - 3).is_multiple_of(2))) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Whole rupees, such as `₹13,568`.
pub(crate) fn rupees(paise: i64) -> String {
    let whole = (paise.unsigned_abs() + 50) / 100;
    let sign = if paise < 0 && whole > 0 { "−" } else { "" };
    format!("{sign}₹{}", grouped(whole))
}

/// What is shown of a number that could be an account's: its last four digits.
fn hidden_number(token: &str) -> String {
    let last: String = token
        .chars()
        .skip(token.chars().count().saturating_sub(4))
        .collect();
    format!("XXXX{last}")
}

/// A PAN: five letters, four digits, a letter.
fn is_pan(token: &str) -> bool {
    let b = token.as_bytes();
    b.len() == 10
        && b[..5].iter().all(u8::is_ascii_alphabetic)
        && b[5..9].iter().all(u8::is_ascii_digit)
        && b[9].is_ascii_alphabetic()
}

/// A run of letters and digits with what must not be shown taken out: a PAN, and any run of
/// nine or more digits, other than `keep`, the payment's own reference.
fn hide_token(token: &str, keep: Option<&str>) -> String {
    if keep == Some(token) {
        return token.into();
    }
    if is_pan(token) {
        return "XXXXXXXXXX".into();
    }
    let digits = token.bytes().filter(u8::is_ascii_digit).count();
    let masked = token
        .chars()
        .all(|c| c.is_ascii_digit() || c == 'X' || c == 'x');
    if masked && digits >= 4 && token.len() >= 9 {
        return hidden_number(token);
    }
    // Digits inside other letters, such as `AC123456789012`.
    let mut out = String::new();
    let mut run = String::new();
    for c in token.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            run.push(c);
            continue;
        }
        if run.len() >= 9 && keep != Some(run.as_str()) {
            out.push_str(&hidden_number(&run));
        } else {
            out.push_str(&run);
        }
        run.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// Printed text, a file's name or a payee's name as it may be shown.
pub(crate) fn mask(text: &str, keep: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    for c in text.chars().chain(['\0']) {
        if c.is_ascii_alphanumeric() {
            token.push(c);
            continue;
        }
        if !token.is_empty() {
            out.push_str(&hide_token(&token, keep));
            token.clear();
        }
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// Text with nothing that hides or reorders what follows, cut to `limit` characters.
pub(crate) fn clean(text: &str, limit: usize) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .take(limit)
        .collect::<String>()
        .trim()
        .to_string()
}
