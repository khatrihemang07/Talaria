//! Codes, one-time passwords, sign-in links, password resets and identity checks, known on the Mac
//! from the subject and the words the reader sees, in English and Hindi. What is held here is
//! never given to AI. In doubt it is held too.

/// What a mail is when it is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    /// It carries this code.
    Code(String),
    /// A link to reset, sign in or prove who one is.
    Link(&'static str),
    /// It speaks of a code, and which it is cannot be told.
    Doubt,
}

/// Whether a character shows nothing, or only turns what is around it.
pub(crate) fn unseen(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{17b4}'
            | '\u{17b5}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{3164}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// A text with full-width and Devanagari digits and letters as ASCII, and nothing unseen.
pub(crate) fn plain(text: &str) -> String {
    text.chars()
        .filter(|&c| !unseen(c))
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
            '\u{966}'..='\u{96f}' => char::from_u32(u32::from(c) - 0x966 + 0x30).unwrap_or(c),
            '\u{a0}' | '\u{2007}' | '\u{2009}' | '\u{202f}' | '\t' | '\r' => ' ',
            '\u{2010}'..='\u{2013}' => '-',
            '’' => '\'',
            other => other,
        })
        .collect()
}

const NUMBERS: [(&str, char); 21] = [
    ("zero", '0'),
    ("one", '1'),
    ("two", '2'),
    ("three", '3'),
    ("four", '4'),
    ("five", '5'),
    ("six", '6'),
    ("seven", '7'),
    ("eight", '8'),
    ("nine", '9'),
    ("शून्य", '0'),
    ("एक", '1'),
    ("दो", '2'),
    ("तीन", '3'),
    ("चार", '4'),
    ("पांच", '5'),
    ("पाँच", '5'),
    ("छह", '6'),
    ("सात", '7'),
    ("आठ", '8'),
    ("नौ", '9'),
];

/// Four or more digits written as words, as digits.
fn spelled(line: &str) -> String {
    let digit = |word: &str| {
        let word = word
            .trim_matches(|c: char| ",.-।:".contains(c))
            .to_lowercase();
        NUMBERS.iter().find(|(n, _)| *n == word).map(|(_, d)| *d)
    };
    let words: Vec<&str> = line.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let run: String = words[i..].iter().map_while(|w| digit(w)).collect();
        let taken = run.chars().count();
        if taken >= 4 {
            out.push(run);
            i += taken;
        } else {
            out.push(words[i].into());
            i += 1;
        }
    }
    out.join(" ")
}

/// Whether `text` holds `phrase` as words of its own. Both in lower case.
pub(crate) fn has(text: &str, phrase: &str) -> bool {
    let letter = |c: char| c.is_alphanumeric();
    text.match_indices(phrase).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(letter)
            && !text[at + phrase.len()..].chars().next().is_some_and(letter)
    })
}

fn any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has(text, p))
}

/// Parts of words are enough: Hindi adds signs to its words.
fn part(text: &str, pieces: &[&str]) -> bool {
    pieces.iter().any(|p| text.contains(p))
}

/// The sentences of a line.
pub(crate) fn sentences(line: &str) -> impl Iterator<Item = &str> {
    let mut rest = line;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest
            .char_indices()
            .find(|&(at, c)| {
                c == '।'
                    || (".!?".contains(c) && rest[at + 1..].chars().next().is_none_or(|n| n == ' '))
            })
            .map_or(rest.len(), |(at, c)| at + c.len_utf8());
        let (first, after) = rest.split_at(end);
        rest = after;
        Some(first.trim())
    })
}

/// Words before a number that say it is something else.
const NOT_A_CODE: [&str; 26] = [
    "rs",
    "inr",
    "usd",
    "order",
    "invoice",
    "ticket",
    "ref",
    "reference",
    "booking",
    "transaction",
    "txn",
    "account",
    "a/c",
    "card",
    "ending",
    "policy",
    "folio",
    "pincode",
    "awb",
    "tracking",
    "parcel",
    "shipment",
    "phone",
    "helpline",
    "on",
    "since",
];

fn something_else(before: &str) -> bool {
    let lower = before.to_lowercase();
    let mut words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || ":#-()".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    while words
        .last()
        .is_some_and(|w| ["is", "no", "no.", "number", "num", "id", "of", "rs."].contains(w))
    {
        words.pop();
    }
    let Some(last) = words.last() else {
        return false;
    };
    let pair = words.len() >= 2 && {
        let first = words[words.len() - 2];
        *last == "code" && ["pin", "zip", "postal", "area"].contains(&first)
    };
    pair || NOT_A_CODE.contains(last) || month(last)
}

fn month(word: &str) -> bool {
    [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ]
    .iter()
    .any(|m| word.starts_with(m) && word.len() <= 9)
}

/// The digit codes a line holds: 4 to 8 digits, also spaced out or in two halves.
fn digits(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let group = |from: usize| {
        let mut to = from;
        while chars.get(to).is_some_and(char::is_ascii_digit) {
            to += 1;
        }
        to
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = group(i);
        let mut code: String = chars[i..end].iter().collect();
        let mut last = end - i;
        while chars.get(end).is_some_and(|&c| c == ' ' || c == '-') {
            let next = group(end + 1);
            let length = next - end - 1;
            let spaced = last == 1 && length == 1;
            let halves = (3..=4).contains(&last) && (3..=4).contains(&length);
            if !spaced && !halves {
                break;
            }
            code.extend(&chars[end + 1..next]);
            last = length;
            end = next;
        }
        i = end;
        if !(4..=8).contains(&code.len()) {
            continue;
        }
        let at = |n: usize| chars.get(n).copied();
        let previous = start.checked_sub(1).and_then(at);
        let earlier = start.checked_sub(2).and_then(at);
        // Part of an amount, a date, a time, a phone number or a longer word.
        let joined = previous.is_some_and(|c| c.is_alphabetic() || "₹$+*/".contains(c))
            || previous.is_some_and(|c| ".:,".contains(c))
                && earlier.is_some_and(|c| c.is_ascii_digit());
        let goes_on = at(end).is_some_and(|c| {
            c.is_alphabetic()
                || c == '%'
                || ("/.,:-".contains(c) && at(end + 1).is_some_and(|n| n.is_ascii_digit()))
        });
        let before: String = chars[..start].iter().collect();
        let after: String = chars[end..]
            .iter()
            .take(12)
            .collect::<String>()
            .to_lowercase();
        let counted = ["%", "minute", "min", "hour", "day", "rupee", "point"]
            .iter()
            .any(|w| after.trim_start().starts_with(w));
        let year = code.len() == 4
            && ("1990".."2040").contains(&code.as_str())
            && before.trim_end().ends_with(['©', ','])
            || (code.len() == 4 && before.contains('©'));
        if !joined && !goes_on && !counted && !year && !something_else(&before) {
            out.push(code);
        }
    }
    out
}

/// Codes of capitals and digits, such as `A7K9Q2`.
fn mixed(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut before = String::new();
    for word in line.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let fits = (5..=10).contains(&bare.len())
            && bare
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            && bare.chars().filter(char::is_ascii_digit).count() >= 1
            && bare.chars().filter(char::is_ascii_uppercase).count() >= 2
            && !bare.starts_with("XX");
        if fits && !something_else(&before) {
            out.push(bare.to_string());
        }
        before.push_str(word);
        before.push(' ');
    }
    out
}

fn candidates(line: &str) -> Vec<String> {
    let mut out = digits(line);
    out.extend(mixed(line));
    out
}

const NAMED: [&str; 26] = [
    "otp",
    "one time password",
    "one-time password",
    "one time passcode",
    "one-time passcode",
    "one time code",
    "one-time code",
    "one time pin",
    "one-time pin",
    "verification code",
    "security code",
    "login code",
    "log-in code",
    "sign-in code",
    "sign in code",
    "authentication code",
    "confirmation code",
    "access code",
    "activation code",
    "passcode",
    "2fa code",
    "your code",
    "enter this code",
    "your pin",
    "pin is",
    "temporary password",
];
const HINDI: [&str; 9] = [
    "ओटीपी",
    "वन टाइम पासवर्ड",
    "वन-टाइम पासवर्ड",
    "सत्यापन कोड",
    "सुरक्षा कोड",
    "लॉगिन कोड",
    "कोड है",
    "आपका कोड",
    "पासकोड",
];
const OTHER_CODES: [&str; 11] = [
    "source code",
    "qr code",
    "pin code",
    "zip code",
    "postal code",
    "error code",
    "dress code",
    "bar code",
    "area code",
    "code of",
    "code review",
];
const FOR_A_CODE: [&str; 9] = [
    "verify",
    "verification",
    "sign in",
    "log in",
    "login",
    "confirm",
    "authenticate",
    "security",
    "one-time",
];
const WARNING: [&str; 16] = [
    "never share",
    "do not share",
    "don't share",
    "not to share",
    "never ask",
    "never asks",
    "not ask",
    "won't ask",
    "never disclose",
    "do not disclose",
    "never reveal",
    "beware",
    "किसी को न बताएं",
    "साझा न करें",
    "शेयर न करें",
    "साझा न करे",
];
const COUPON: [&str; 6] = [
    "coupon", "promo", "discount", "voucher", "referral", "% off",
];

const TO_DO_IT: [&str; 7] = [
    "to verify",
    "to continue",
    "to sign in",
    "to log in",
    "to login",
    "to confirm",
    "to complete",
];

/// Whether a sentence speaks of a code that proves who one is.
fn speaks(sentence: &str) -> bool {
    let s = sentence.to_lowercase();
    if part(&s, &COUPON) || part(&s, &["offer code", "gift code"]) {
        return false;
    }
    if any(&s, &NAMED) || part(&s, &HINDI) {
        return true;
    }
    if OTHER_CODES.iter().any(|c| s.contains(c)) {
        return false;
    }
    let numbered = !digits(sentence).is_empty();
    if has(&s, "code") {
        return numbered || any(&s, &FOR_A_CODE) || has(&s, "code is") || has(&s, "is your");
    }
    // `Use 482913 to sign in`, `आपका 482913 कोड`.
    let asked = any(&s, &["enter", "use", "type"]) && any(&s, &TO_DO_IT);
    numbered && (part(&s, &["कोड", "पिन"]) || asked)
}

/// A link's kind, when a subject or a sentence names one.
fn kind(text: &str) -> &'static str {
    if part(text, &["password", "पासवर्ड"]) {
        "Password reset"
    } else if part(text, &["sign", "log in", "login", "log-in", "magic"]) {
        "Sign-in link"
    } else {
        "Identity check"
    }
}

fn subject_link(subject: &str) -> Option<&'static str> {
    let s = subject.to_lowercase();
    // A change that was made is a notice.
    if part(
        &s,
        &[
            "successful",
            "has been",
            "was changed",
            "was reset",
            "was updated",
        ],
    ) {
        return None;
    }
    let linked = any(
        &s,
        &[
            "reset your password",
            "password reset",
            "reset password",
            "set a new password",
            "create a new password",
            "forgot password",
            "forgot your password",
            "sign-in link",
            "sign in link",
            "login link",
            "log in link",
            "log-in link",
            "magic link",
            "link to sign in",
            "link to log in",
            "verify your email",
            "verify your identity",
            "verify your account",
            "verify it's you",
            "confirm your identity",
            "confirm your email",
            "activate your account",
        ],
    ) || part(
        &s,
        &["पासवर्ड रीसेट", "पासवर्ड बदलें", "पहचान सत्यापित", "ईमेल सत्यापित"],
    );
    linked.then(|| kind(&s))
}

fn body_link(line: &str, whole: &str) -> Option<&'static str> {
    let l = line.to_lowercase();
    let asked = sentences(&l).find(|s| {
        !s.contains("if ")
            && part(
                s,
                &[
                    "request to reset",
                    "requested a password reset",
                    "requested to reset",
                    "asked to reset",
                    "password reset request",
                    "requested a new password",
                    "requested a sign-in link",
                ],
            )
    });
    if let Some(sentence) = asked {
        return Some(kind(sentence));
    }
    // A footer's offer of help is not a request.
    if part(
        &l,
        &[
            "forgot", "if you", "if this", "in case", "any time", "anytime",
        ],
    ) {
        return None;
    }
    let clicks = sentences(&l).find(|s| {
        let verb = any(s, &["click", "tap", "use", "follow", "open"]);
        let proves = part(
            s,
            &[
                "to reset your password",
                "to set a new password",
                "to create a new password",
                "to verify your email",
                "to verify your account",
                "to verify your identity",
                "to confirm your email",
                "to activate your account",
            ],
        );
        // Every shop says how to sign in; a link that runs out is another thing.
        let signs = part(s, &["to sign in", "to log in"])
            && part(
                whole,
                &[
                    "expires",
                    "valid for",
                    "only once",
                    "did not request",
                    "didn't request",
                ],
            );
        verb && (proves || signs)
    });
    clicks.map(kind)
}

/// Whether a mail is held back from AI, and why. `words` are those its reader sees.
pub(crate) fn look(subject: &str, words: &str) -> Option<Held> {
    let subject = spelled(&plain(subject));
    let lines: Vec<String> = plain(words)
        .lines()
        .map(|l| spelled(l.trim()))
        .filter(|l| !l.is_empty())
        .collect();
    let whole = lines.join("\n").to_lowercase();
    // A warning says nothing of this mail unless a code stands in it.
    let tells =
        |s: &str| speaks(s) && (!part(&s.to_lowercase(), &WARNING) || !candidates(s).is_empty());
    let in_subject = tells(&subject);
    let lines_that_tell: Vec<usize> = (0..lines.len())
        .filter(|&i| sentences(&lines[i]).any(tells))
        .collect();
    let runs_out = part(&whole, &["expire", "valid"]) && part(&whole, &["minute", " min", "मिनट"]);
    let alone: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let found = digits(&lines[i]);
            let signs = lines[i].chars().filter(char::is_ascii_digit).count();
            found.len() == 1 && signs == lines[i].chars().filter(|c| c.is_alphanumeric()).count()
        })
        .collect();
    let code = in_subject || !lines_that_tell.is_empty() || (runs_out && !alone.is_empty());
    let link = subject_link(&subject).or_else(|| lines.iter().find_map(|l| body_link(l, &whole)));
    if !code {
        return link.map(Held::Link);
    }
    // Near what speaks of it: the lines before and after, where a layout puts a code.
    let near = |i: usize| {
        in_subject && lines_that_tell.is_empty()
            || lines_that_tell.iter().any(|&t| i + 2 >= t && i <= t + 3)
            || (runs_out && alone.contains(&i))
    };
    let mut found = candidates(&subject);
    for (i, line) in lines.iter().enumerate() {
        if near(i) {
            // A warning's own numbers, such as a helpline, are no codes.
            found.extend(candidates(line));
        }
    }
    found.sort();
    found.dedup();
    Some(match found.as_slice() {
        [one] => Held::Code(one.clone()),
        [] => link.map_or(Held::Doubt, Held::Link),
        _ => Held::Doubt,
    })
}

/// A subject as Activity keeps it: without what could be a code.
pub(crate) fn masked(subject: &str) -> String {
    let words: Vec<&str> = subject.split_whitespace().collect();
    let shown: Vec<String> = words.iter().map(|w| plain(w)).collect();
    // Digits set apart, one to a word.
    let single = |w: &String| w.len() == 1 && w.chars().all(|c| c.is_ascii_digit());
    let spread = |i: usize| {
        let before = shown[..i].iter().rev().take_while(|w| single(w)).count();
        let after = shown[i..].iter().take_while(|w| single(w)).count();
        single(&shown[i]) && before + after >= 4
    };
    words
        .iter()
        .enumerate()
        .map(|(i, word)| {
            let digits = shown[i].chars().filter(char::is_ascii_digit).count();
            let signs = shown[i].chars().filter(|c| c.is_alphanumeric()).count();
            if digits >= 3 || digits > 0 && signs >= 4 || spread(i) {
                "•••"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_loses_what_could_be_a_code() {
        assert_eq!(
            masked("Your code: 482913, or A7K9Q2 (123-456) for step 2 of 3"),
            "Your code: ••• or ••• ••• for step 2 of 3"
        );
        assert_eq!(masked("४८२९१३ and 4 8 2 9"), "••• and ••• ••• ••• •••");
    }
}
