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

/// What a `code` may be of that is not to be entered to prove anything.
const LABELLED: [&str; 16] = [
    "pin", "zip", "postal", "area", "store", "branch", "outlet", "merchant", "product", "item",
    "ifsc", "swift", "customer", "employee", "course", "scheme",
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
        *last == "code" && LABELLED.contains(&first)
    };
    // `**** 4919` and `•••• 4919` are a card's.
    let masked = last.chars().all(|c| "*•x".contains(c));
    pair || masked || NOT_A_CODE.contains(last) || month(last)
}

fn month(word: &str) -> bool {
    [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ]
    .iter()
    .any(|m| word.starts_with(m) && word.len() <= 9)
}

/// Where a number ends that is too long for a code: a toll-free telephone's, or one of parts
/// joined by hyphens, such as an order's.
fn long_number(chars: &[char], from: usize) -> Option<usize> {
    if from
        .checked_sub(1)
        .is_some_and(|b| chars[b].is_ascii_digit())
    {
        return None;
    }
    let first: String = chars[from..].iter().take(4).collect();
    let free = first == "1800" || first == "1860";
    let (mut end, mut count) = (from, 0);
    while let Some(&c) = chars.get(end) {
        let joins =
            (c == '-' || free && c == ' ') && chars.get(end + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() {
            count += 1;
        } else if !joins {
            break;
        }
        end += 1;
    }
    (count > 8 || free && count == 8).then_some(end)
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
        if let Some(end) = long_number(&chars, i) {
            i = end;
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
        let joined = previous.is_some_and(|c| c.is_alphabetic() || "₹$+*/#".contains(c))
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
const OTHER_CODES: [&str; 24] = [
    "store code",
    "branch code",
    "outlet code",
    "merchant code",
    "product code",
    "item code",
    "ifsc code",
    "swift code",
    "customer code",
    "employee code",
    "course code",
    "scheme code",
    "lot code",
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
const WARNING: [&str; 19] = [
    "protect your",
    "keep your otp",
    "to yourself",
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

/// Whether words with `code` in them say that it is one of the reader's to enter.
fn to_enter(s: &str) -> bool {
    // What follows `code`: nothing, the code itself, or words that hand it over.
    let followed = s.match_indices("code").any(|(at, _)| {
        let (before, after) = (&s[..at], &s[at + 4..]);
        if before
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
            || after.chars().next().is_some_and(char::is_alphanumeric)
        {
            return false;
        }
        let rest = after.trim_start_matches(|c: char| " :-.!|".contains(c));
        let first = rest.split_whitespace().next().unwrap_or_default();
        rest.is_empty()
            || first.chars().any(|c| c.is_ascii_digit())
            || [
                "below",
                "you ",
                "to verify",
                "to log in",
                "to login",
                "to sign",
                "to continue",
                "to confirm",
                "to complete",
                "to authori",
                "to authenticate",
                "to reset",
                "to access",
                "to finish",
            ]
            .iter()
            .any(|w| after.trim_start().starts_with(w))
    });
    followed || s.contains("is your")
}

/// Whether `code is` or `code:` is followed by what could be one: `Quill Code is old` is not.
fn handed(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    ["code is", "code:"].iter().any(|words| {
        lower.match_indices(words).any(|(at, _)| {
            let rest = sentence[at + words.len()..].trim_start_matches([' ', ':', '-']);
            let next = rest.split_whitespace().next().unwrap_or_default();
            let next = next.trim_end_matches(['.', ',', '!']);
            next.is_empty()
                || next.eq_ignore_ascii_case("below")
                || next.chars().any(|c| c.is_ascii_digit())
                || next.len() >= 4 && next.chars().all(|c| c.is_ascii_uppercase() || c == '-')
        })
    })
}

/// Words of a discount, beside which a code buys something and proves nothing.
fn discount(s: &str) -> bool {
    let s = s.to_lowercase();
    any(&s, &["off", "save"])
        || part(
            &s,
            &[
                "coupon",
                "promo",
                "discount",
                "voucher",
                "offer",
                "cashback",
                "checkout",
                "valid till",
                "t&c",
                "use code",
                "apply code",
            ],
        )
}

/// Words that say a code is to prove who one is. A warning's words say nothing of it.
fn proof(text: &str) -> bool {
    sentences(&text.to_lowercase()).any(|s| {
        !part(s, &WARNING)
            && part(
                s,
                &[
                    "verify",
                    "verification",
                    "log in",
                    "log-in",
                    "login",
                    "sign in",
                    "sign-in",
                    "signing in",
                    "authoris",
                    "authoriz",
                    "authenticat",
                    "otp",
                    "one-time",
                    "one time",
                    "password",
                    "passcode",
                    "security code",
                    "ओटीपी",
                    "सत्यापन",
                    "लॉगिन",
                ],
            )
    })
}

/// Whether a sentence speaks of a code that proves who one is.
fn speaks(sentence: &str) -> bool {
    let s = sentence
        .to_lowercase()
        .replace("otp-free", "")
        .replace("otp free", "");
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
    // A company may have `Code` in its name: the words must say that one is to be entered.
    if has(&s, "code") {
        return to_enter(&s) || numbered && any(&s, &["enter", "use", "type", "share"]);
    }
    // `Your PIN: 4829`, `Use 482913 to sign in`, `आपका 482913 कोड`.
    if numbered && (has(&s, "pin") || has(&s, "verification")) {
        return true;
    }
    let asked = any(&s, &["enter", "use", "type"]) && any(&s, &TO_DO_IT);
    numbered && (part(&s, &["कोड", "पिन"]) || asked)
}

/// Words that say a code is in this very mail, not only that there are codes.
const ANNOUNCES: [&str; 21] = [
    "otp is",
    "otp:",
    "pin is",
    "pin:",
    "passcode is",
    "passcode:",
    "password is",
    "password:",
    "your verification code",
    "your one-time",
    "your one time",
    "your otp",
    "your login code",
    "your security code",
    "enter this code",
    "code below",
    "code you requested",
    "following code",
    "कोड है",
    "आपका कोड",
    "आपका ओटीपी",
];
/// What a number standing alone near these may be a code for.
const CUES: [&str; 16] = [
    "otp",
    "passcode",
    "pin",
    "verification",
    "verify",
    "sign in",
    "signing in",
    "sign up",
    "signing up",
    "log in",
    "logging in",
    "login",
    "2-step",
    "two-step",
    "two-factor",
    "authenticat",
];

fn cues(text: &str) -> bool {
    let mut s = text.to_lowercase();
    if part(&s, &COUPON) {
        return false;
    }
    for other in OTHER_CODES {
        s = s.replace(other, "");
    }
    has(&s, "code") && to_enter(&s)
        || any(&s, &NAMED)
        || CUES.iter().any(|c| has(&s, c))
        || part(&s, &["authenticat", "कोड", "ओटीपी"])
}

/// Whether the line above a lone number names it as something else.
fn labels_the_next(line: &str) -> bool {
    let lower = line.to_lowercase();
    let mut words = lower
        .split(|c: char| c.is_whitespace() || ":#-()<".contains(c))
        .filter(|w| !w.is_empty())
        .rev();
    let (last, before) = (words.next(), words.next());
    match (before, last) {
        (_, Some("ending")) => true,
        (Some(first), Some("code")) => LABELLED.contains(&first) || first == "lot",
        _ => false,
    }
}

/// Subjects of mail that asks something of its reader or tells of money.
const MATTERS: [&str; 7] = [
    "application",
    "assessment",
    "interview",
    "payment",
    "order",
    "bill",
    "statement",
];

fn names(text: &str, words: &[&str]) -> bool {
    words
        .iter()
        .any(|w| has(text, w) || has(text, &format!("{w}s")))
}

/// Whether a subject is of something that matters and does not itself name a code.
pub(crate) fn matters(subject: &str) -> bool {
    let s = plain(subject).to_lowercase();
    names(&s, &MATTERS) && !(any(&s, &NAMED) || has(&s, "otp") || part(&s, &HINDI))
}

/// The most words of a mail that says little else than its link.
const SHORT: usize = 80;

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
            "recover your account",
        ],
    ) || ["sign in to ", "log in to "]
        .iter()
        .any(|p| s.starts_with(p))
        && !part(
            &s,
            &[
                " to see",
                " to view",
                " to check",
                " to claim",
                " to get",
                " to pay",
                " to track",
                " to read",
                " to complete",
            ],
        )
        || has(&s, "reset") && has(&s, "password")
        || has(&s, "secure link to")
        || part(
            &s,
            &["पासवर्ड रीसेट", "पासवर्ड बदलें", "पहचान सत्यापित", "ईमेल सत्यापित"],
        );
    linked.then(|| kind(&s))
}

/// A warning of a sign-in that was made, which offers help rather than carries what was asked
/// for.
fn warns_of_a_sign_in(whole: &str) -> bool {
    part(
        whole,
        &["new sign-in", "new sign in", "new login", "new device"],
    ) && part(
        whole,
        &["wasn't you", "was not you", "not you?", "was this you"],
    )
}

fn body_link(subject: &str, line: &str, whole: &str) -> Option<&'static str> {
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
    if part(&l, &["forgot", "in case", "any time", "anytime"]) || warns_of_a_sign_in(whole) {
        return None;
    }
    // A payment to confirm is for its owner to see, and no way into an account.
    let paying = has(&subject.to_lowercase(), "payment");
    let clicks = sentences(&l).find(|s| {
        if s.contains("if ") {
            return false;
        }
        let verb = any(s, &["click", "tap", "use", "follow", "open"]);
        let password = has(s, "password") && (has(s, "reset") || s.contains("new password"));
        let proves = !paying
            && part(
                s,
                &[
                    "to verify your email",
                    "to verify your account",
                    "to verify your identity",
                    "to confirm your email",
                    "to activate your account",
                ],
            );
        // Every shop says how to sign in. A link to sign in by runs out, or is the whole of
        // what the sentence asks.
        let signs = part(s, &["to sign in", "to log in", "to login"])
            && (part(
                whole,
                &[
                    "expires",
                    "valid for",
                    "only once",
                    "did not request",
                    "didn't request",
                ],
            ) || (part(s, &["link", "button", "tap to", "click to"])
                && !part(
                    s,
                    &[
                        " and ",
                        " to see",
                        " to view",
                        " to check",
                        " to claim",
                        " to get",
                    ],
                )));
        verb && (password || proves || signs)
    });
    clicks.map(kind)
}

/// Whether a line ends in what could be a code, as `Code 482913` does.
fn ends_in_one(line: &str) -> bool {
    let line = line.trim_end_matches(['.', '!', ' ']);
    candidates(line).iter().any(|c| {
        line.ends_with(c.as_str())
            || line
                .split([':', ' '])
                .next_back()
                .is_some_and(|last| !last.is_empty() && c.ends_with(last))
    })
}

/// Whether a line gives how to join a meeting by telephone: it says so, or it ends a PIN with
/// `#` and it or a line beside it speaks of dialling, joining or a meeting. A parcel's locker
/// ends its PIN so too.
fn dialled(lines: &[&str], n: usize) -> bool {
    let lower = |n: usize| lines.get(n).map_or_else(String::new, |l| l.to_lowercase());
    let line = lower(n);
    let meets = |l: &str| {
        [
            "dial",
            "join by phone",
            "join the call",
            "join the meeting",
            "google meet",
            "meeting",
            "conference",
        ]
        .iter()
        .any(|w| l.contains(w))
    };
    // A number with its country's code, to ring before giving the PIN, as a call's invitation
    // writes it. One after it, or on another line, may be anyone's helpline.
    let rung = line.split_once("pin").is_some_and(|(before, _)| {
        before
            .split('+')
            .skip(1)
            .any(|after| after.starts_with(|c: char| c.is_ascii_digit()))
    });
    line.contains("join by phone")
        || line.contains("dial-in")
        || has(&line, "pin")
            && line.trim_end().ends_with('#')
            && (rung
                || meets(&line)
                || n.checked_sub(1).is_some_and(|n| meets(&lower(n)))
                || meets(&lower(n + 1)))
}

/// Whether a mail is held back from AI, and why. `words` are those its reader sees.
#[allow(clippy::too_many_lines)] // One question after another.
pub(crate) fn look(subject: &str, words: &str) -> Option<Held> {
    let subject = spelled(&plain(subject));
    let words = plain(words);
    let written: Vec<&str> = words.lines().filter(|l| !l.trim().is_empty()).collect();
    // The number of a meeting, dialled by telephone, is no code.
    let lines: Vec<String> = (0..written.len())
        .filter(|&n| !dialled(&written, n))
        .map(|n| spelled(written[n].trim()))
        .collect();
    let whole = lines.join("\n").to_lowercase();
    let warns = |s: &str| part(&s.to_lowercase(), &WARNING);
    // A company may be called Code: a subject says the code is the reader's, names its kind,
    // or carries it.
    let theirs = {
        let s = subject.to_lowercase();
        has(&s, "your") || any(&s, &NAMED) || part(&s, &HINDI)
    };
    // The same of a subject, by what it and the lines that speak of a code say.
    let of_codes = || lines.iter().filter(|l| has(&l.to_lowercase(), "code"));
    let shops = (discount(&subject) || of_codes().any(|l| discount(l)))
        && !proof(&subject)
        && !of_codes().any(|l| proof(l));
    let in_subject = !shops
        && speaks(&subject)
        && (!candidates(&subject).is_empty() || theirs && !warns(&subject));
    // A line that is nothing but a number.
    let alone: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let found = digits(&lines[i]);
            let signs = lines[i].chars().filter(char::is_ascii_digit).count();
            found.len() == 1
                && signs == lines[i].chars().filter(|c| c.is_alphanumeric()).count()
                && !(i > 0 && labels_the_next(&lines[i - 1]))
        })
        .collect();
    let window = |t: usize| t.saturating_sub(2)..(t + 4).min(lines.len());
    // A sentence that speaks of a code tells of one in this mail when the code is in it or near
    // it, or it says so. A warning's own words say nothing: only a number set apart does.
    let tells = |i: usize, s: &str| {
        speaks(s)
            && (!candidates(s).is_empty()
                || if warns(s) {
                    window(i).any(|n| alone.contains(&n))
                } else {
                    part(&s.to_lowercase(), &ANNOUNCES)
                        || handed(s)
                        || window(i).any(|n| alone.contains(&n) || ends_in_one(&lines[n]))
                })
    };
    // A shop's code: a discount is spoken of beside it and nothing says it proves anything.
    let sells = |i: usize| {
        let beside = &lines[i.saturating_sub(2)..(i + 3).min(lines.len())];
        let close = &lines[i.saturating_sub(1)..(i + 2).min(lines.len())];
        (discount(&subject) || beside.iter().any(|l| discount(l)))
            && !proof(&subject)
            && !close.iter().any(|l| proof(l))
    };
    let lines_that_tell: Vec<usize> = (0..lines.len())
        .filter(|&i| sentences(&lines[i]).any(|s| tells(i, s)) && !sells(i))
        .collect();
    // A number set apart, a little after or before words that could be about it. A year is not.
    let cued: Vec<usize> = alone
        .iter()
        .copied()
        .filter(|&i| {
            let year = digits(&lines[i])
                .iter()
                .any(|d| d.len() == 4 && ("1990".."2040").contains(&d.as_str()));
            !year
                && !sells(i)
                && (cues(&subject)
                    || (i.saturating_sub(3)..(i + 2).min(lines.len())).any(|n| cues(&lines[n])))
        })
        .collect();
    let runs_out = part(&whole, &["expire", "valid"])
        && part(&whole, &["minute", " min", "मिनट"])
        && !alone.iter().all(|&i| sells(i));
    let code = in_subject
        || !lines_that_tell.is_empty()
        || !cued.is_empty()
        || (runs_out && !alone.is_empty());
    // Signing in must be what the mail is for: its subject says so, or it says little else. A
    // task, a form, an order or a bill that asks its reader to sign in is none of this.
    let lower = subject.to_lowercase();
    let short =
        whole.split_whitespace().count() <= SHORT && !part(&whole, &["assessment", "interview"]);
    let link = (!names(&lower, &MATTERS) && !names(&lower, &["task", "form", "invoice"]))
        .then(|| {
            subject_link(&subject).or_else(|| {
                short
                    .then(|| lines.iter().find_map(|l| body_link(&subject, l, &whole)))
                    .flatten()
            })
        })
        .flatten();
    if !code {
        return link.map(Held::Link);
    }
    // Near what speaks of it: the lines before and after, where a layout puts a code.
    let near = |i: usize| {
        in_subject && lines_that_tell.is_empty()
            || lines_that_tell.iter().any(|&t| window(t).contains(&i))
            || cued.contains(&i)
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

/// A text without its web addresses: any of them may be the key to an account.
pub(crate) fn unlinked(text: &str) -> String {
    let address = |word: &str| {
        let lower = word.to_lowercase();
        let host = lower.split_once('/').map(|(host, _)| host);
        lower.contains("://")
            || lower.contains("www.")
            // `example.com/k/…`, with no scheme.
            || host.and_then(|h| h.rsplit_once('.')).is_some_and(|(name, end)| {
                !name.is_empty() && end.len() >= 2 && end.chars().all(char::is_alphabetic)
            })
    };
    text.split_inclusive(char::is_whitespace)
        .map(|piece| {
            let word = piece.trim_end();
            if address(word) {
                format!("[link]{}", &piece[word.len()..])
            } else {
                piece.to_string()
            }
        })
        .collect()
}

/// A text with nothing in it that could be a code: every number of four digits or more, also
/// spaced out or written in words, every word that mixes letters and digits, and every word of
/// five capitals or more.
pub(crate) fn unnumbered(text: &str) -> String {
    const GONE: &str = "[number]";
    let line = |line: &str| {
        let chars: Vec<char> = spelled(&plain(line)).chars().collect();
        let digit = |n: usize| chars.get(n).is_some_and(char::is_ascii_digit);
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            if !digit(i) {
                out.push(chars[i]);
                i += 1;
                continue;
            }
            let (mut end, mut count) = (i, 0);
            while digit(end) || " -.,".contains(*chars.get(end).unwrap_or(&'x')) && digit(end + 1) {
                count += usize::from(digit(end));
                end += 1;
            }
            if count >= 4 {
                out.push_str(GONE);
            } else {
                out.extend(&chars[i..end]);
            }
            i = end;
        }
        out.split(' ')
            .map(|word| {
                let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
                let mixed = bare.chars().any(|c| c.is_ascii_digit())
                    && bare.chars().any(|c| c.is_ascii_alphabetic());
                let shouted = bare.len() >= 5 && bare.chars().all(|c| c.is_ascii_uppercase());
                if mixed || shouted { GONE } else { word }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// A subject as Activity keeps it: without what could be a code.
pub(crate) fn masked(subject: &str) -> String {
    let words: Vec<&str> = subject.split_whitespace().collect();
    let shown: Vec<String> = words.iter().map(|w| plain(w)).collect();
    // Digits set apart, one or two to a word, or written as words.
    let weight = |w: &String| {
        let bare = w.trim_matches(|c: char| ",.-।:".contains(c));
        let lower = bare.to_lowercase();
        if NUMBERS.iter().any(|(n, _)| *n == lower) {
            1
        } else if bare.len() <= 2 && bare.chars().all(|c| c.is_ascii_digit()) {
            bare.len()
        } else {
            0
        }
    };
    let spread = |i: usize| {
        let run = |w: &&String| weight(w) > 0;
        let before: usize = shown[..i].iter().rev().take_while(run).map(weight).sum();
        let after: usize = shown[i..].iter().take_while(run).map(weight).sum();
        weight(&shown[i]) > 0 && before + after >= 4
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
