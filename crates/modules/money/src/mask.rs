//! The one place that hides what printed text must not show: PANs and long numbers.
//!
//! What is decided:
//! - A PAN is hidden wherever it stands, also glued to other letters or digits.
//! - A number is hidden to its last four digits when it has nine or more digits, whether printed
//!   in one piece or in groups split by single spaces or hyphens. A number partly starred out
//!   counts from four digits.
//! - Left as printed: dates (`03-11-2026`, `2026-11-03`), amounts and times (commas, stops and
//!   colons end a number), shorter numbers, and the payment's own reference, which the user
//!   needs to take a payment up with the bank.

/// What counts as too long, and what stands for what was hidden.
pub(crate) struct Rule {
    /// Digits of a number in one piece.
    pub alone: usize,
    /// Digits of a number split into groups.
    pub split: usize,
    pub stub: &'static str,
}

const SHOWN: Rule = Rule {
    alone: 9,
    split: 9,
    stub: "XXXX",
};

/// A PAN: five letters, four digits, a letter.
fn is_pan(at: &[u8]) -> bool {
    at.len() == 10
        && at[..5].iter().all(u8::is_ascii_alphabetic)
        && at[5..9].iter().all(u8::is_ascii_digit)
        && at[9].is_ascii_alphabetic()
}

/// `text` with every PAN replaced by `by`.
pub(crate) fn pans(text: &str, by: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while at + 10 <= bytes.len() {
        // All ten bytes are ASCII, so the cuts fall between characters.
        if is_pan(&bytes[at..at + 10]) {
            out.push_str(&text[copied..at]);
            out.push_str(by);
            at += 10;
            copied = at;
        } else {
            at += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// A run of letters, digits and stars, and where it is.
#[derive(Clone, Copy)]
struct Word<'a> {
    from: usize,
    text: &'a str,
}

impl Word<'_> {
    fn end(&self) -> usize {
        self.from + self.text.len()
    }

    fn digits(&self) -> usize {
        self.text.bytes().filter(u8::is_ascii_digit).count()
    }

    fn starred(&self) -> bool {
        self.text.bytes().any(|b| matches!(b, b'x' | b'X' | b'*'))
    }

    /// Digits and what stands for hidden ones, with nothing else.
    fn numeric(&self) -> bool {
        let part = |b: u8| b.is_ascii_digit() || matches!(b, b'x' | b'X' | b'*');
        self.text.bytes().all(part) && (self.digits() > 0 || self.text.len() > 1)
    }
}

fn words(text: &str) -> Vec<Word<'_>> {
    let mut all = Vec::new();
    let mut from = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c.is_ascii_alphanumeric() || c == '*' {
            from.get_or_insert(i);
        } else if let Some(start) = from.take() {
            all.push(Word {
                from: start,
                text: &text[start..i],
            });
        }
    }
    all
}

/// The separator that may join two groups of one number.
fn joined(text: &str, a: Word, b: Word) -> bool {
    matches!(&text[a.end()..b.from], " " | "-")
}

/// Whether three words are a date, day first or year first.
fn date(text: &str, three: &[Word]) -> bool {
    let [a, b, c] = three else {
        return false;
    };
    let gaps = [&text[a.end()..b.from], &text[b.end()..c.from]];
    if gaps[0] != gaps[1] || !matches!(gaps[0], "-" | "/" | " ") {
        return false;
    }
    let number = |w: &Word| w.text.parse::<u32>().ok();
    let day = |w: &Word| w.text.len() <= 2 && number(w).is_some_and(|n| (1..=31).contains(&n));
    let month = |w: &Word| w.text.len() <= 2 && number(w).is_some_and(|n| (1..=12).contains(&n));
    let year =
        |w: &Word| w.text.len() == 4 && number(w).is_some_and(|n| (1990..=2100).contains(&n));
    month(b) && (day(a) && year(c) || year(a) && day(c))
}

/// `text` with numbers hidden by `rule`, but for `keep`.
pub(crate) fn numbers(text: &str, keep: Option<&str>, rule: &Rule) -> String {
    let words = words(text);
    let mut dated = vec![false; words.len()];
    for i in 0..words.len().saturating_sub(2) {
        if date(text, &words[i..i + 3]) {
            dated[i..i + 3].fill(true);
        }
    }
    let counts = |i: usize| words[i].numeric() && !dated[i] && keep != Some(words[i].text);
    let stubbed = |digits: &str| {
        let count = digits.chars().filter(char::is_ascii_digit).count();
        let last = digits
            .chars()
            .filter(char::is_ascii_digit)
            .skip(count.saturating_sub(4));
        format!("{}{}", rule.stub, last.collect::<String>())
    };
    let mut hidden: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        if !counts(i) {
            if !word.numeric() && keep != Some(word.text) {
                // Digits among other letters, such as `AC123456789012`.
                let mut from = None;
                for (at, c) in word.text.char_indices().chain([(word.text.len(), ' ')]) {
                    if c.is_ascii_digit() {
                        from.get_or_insert(at);
                    } else if let Some(start) = from.take() {
                        let run = &word.text[start..at];
                        if run.len() >= rule.alone && keep != Some(run) {
                            hidden.push((word.from + start, word.from + at, stubbed(run)));
                        }
                    }
                }
            }
            i += 1;
            continue;
        }
        let mut last = i;
        while last + 1 < words.len()
            && counts(last + 1)
            && joined(text, words[last], words[last + 1])
        {
            last += 1;
        }
        let group = &words[i..=last];
        let digits: usize = group.iter().map(Word::digits).sum();
        let chars: usize = group.iter().map(|w| w.text.len()).sum();
        let long = digits
            >= if group.len() > 1 {
                rule.split
            } else {
                rule.alone
            };
        if long || (digits >= 4 && chars >= 9 && group.iter().any(Word::starred)) {
            let (from, to) = (word.from, words[last].end());
            hidden.push((from, to, stubbed(&text[from..to])));
        }
        i = last + 1;
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (from, to, by) in hidden {
        out.push_str(&text[copied..from]);
        out.push_str(&by);
        copied = to;
    }
    out.push_str(&text[copied..]);
    out
}

/// Printed text, a file's name or a payee's name as it may be shown.
pub(crate) fn mask(text: &str, keep: Option<&str>) -> String {
    numbers(&pans(text, "XXXXXXXXXX"), keep, &SHOWN)
}
