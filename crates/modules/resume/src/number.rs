//! The numbers a text states, however written, and whether they were ever said. A share matches
//! only a share and a multiple only a multiple; "hundreds" needs a number of that size.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Plain,
    /// `40%`, "forty percent", "halved".
    Percent,
    /// `10x`, "three times", "doubled".
    Times,
    /// "hundreds", "thousands": the value is the size.
    Many,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Num {
    pub value: f64,
    pub kind: Kind,
}

pub(crate) fn plain(value: f64) -> Num {
    Num {
        value,
        kind: Kind::Plain,
    }
}

const UNITS: [&str; 19] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const SCALES: [(&str, f64); 6] = [
    ("hundred", 1e2),
    ("thousand", 1e3),
    ("lakh", 1e5),
    ("million", 1e6),
    ("crore", 1e7),
    ("billion", 1e9),
];

/// A run of digits, a run of letters or one other sign, and whether it touches the one before.
struct Token {
    text: String,
    joined: bool,
}

impl Token {
    fn number(&self) -> bool {
        self.text.starts_with(|c: char| c.is_ascii_digit())
    }
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut space = true;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            space = true;
            at += 1;
            continue;
        }
        let mut end = at + 1;
        if c.is_ascii_digit() {
            // `2,000` and `1.5` are one.
            while end < chars.len()
                && (chars[end].is_ascii_digit()
                    || matches!(chars[end], ',' | '.')
                        && chars.get(end + 1).is_some_and(char::is_ascii_digit))
            {
                end += 1;
            }
        } else if c.is_alphabetic() && c != '×' {
            while end < chars.len() && chars[end].is_alphabetic() && chars[end] != '×' {
                end += 1;
            }
        }
        out.push(Token {
            text: chars[at..end].iter().collect(),
            joined: !space,
        });
        space = false;
        at = end;
    }
    out
}

struct Reader {
    all: Vec<Token>,
}

impl Reader {
    fn word(&self, at: usize) -> String {
        self.all
            .get(at)
            .map_or_else(String::new, |t| t.text.to_lowercase())
    }

    /// Where the word after `at` is, across a hyphen.
    fn after(&self, at: usize) -> usize {
        if self.word(at) == "-" { at + 1 } else { at }
    }

    fn scale(&self, at: usize) -> Option<f64> {
        let word = self.word(at);
        SCALES.iter().find(|s| s.0 == word).map(|s| s.1)
    }

    /// Whether the digits at `at` are part of a name, such as `S3`, `p95` or `GPT-4`.
    fn named(&self, at: usize) -> bool {
        let token = &self.all[at];
        let Some(before) = at.checked_sub(1).map(|n| &self.all[n]) else {
            return false;
        };
        if !token.joined {
            return false;
        }
        if before.text.chars().all(char::is_alphabetic) {
            // `x10` alone is ten times.
            return !(before.text.eq_ignore_ascii_case("x") && !before.joined);
        }
        before.text == "-"
            && before.joined
            && at.checked_sub(2).is_some_and(|n| {
                let word = &self.all[n].text;
                word.chars().all(|c| c.is_uppercase() || c.is_ascii_digit())
            })
    }

    /// What follows a number at `at`: a scale, a percent sign or a word for times.
    fn finish(&self, at: usize, mut value: f64, mut kind: Kind) -> (Num, usize) {
        let mut at = at;
        if let Some(next) = self.all.get(at).filter(|t| t.joined) {
            // `2K`, `1.5M`, `10B`. Not a small `m` or `b`, which are metres and bytes.
            let scale = match next.text.as_str() {
                "k" | "K" => Some(1e3),
                "M" => Some(1e6),
                "B" => Some(1e9),
                _ => None,
            };
            if let Some(scale) = scale {
                value *= scale;
                at += 1;
            }
        }
        while let Some(scale) = self.scale(self.after(at)) {
            value *= scale;
            at = self.after(at) + 1;
        }
        // `30-40%`, "30 to 40%": both are shares.
        if matches!(self.word(at).as_str(), "-" | "–" | "to" | "and") && self.share_follows(at + 1)
        {
            return (
                Num {
                    value,
                    kind: Kind::Percent,
                },
                at,
            );
        }
        let next = self.after(at);
        match self.word(next).as_str() {
            "%" | "percent" | "percentage" => (kind, at) = (Kind::Percent, next + 1),
            "per" if self.word(next + 1) == "cent" => (kind, at) = (Kind::Percent, next + 2),
            "x" | "×" | "times" | "fold" => (kind, at) = (Kind::Times, next + 1),
            _ => {}
        }
        (Num { value, kind }, at)
    }

    fn share_follows(&self, at: usize) -> bool {
        self.all.get(at).is_some_and(Token::number)
            && matches!(self.word(at + 1).as_str(), "%" | "percent")
    }

    /// A number written in words at `at`, such as "five hundred" or "a million".
    fn words(&self, at: usize) -> Option<(f64, usize)> {
        let word = self.word(at);
        if matches!(word.as_str(), "a" | "an") {
            return self.scale(at + 1).map(|_| (1.0, at + 1));
        }
        let ten = TENS.iter().position(|t| *t == word);
        if let Some(ten) = ten.and_then(|n| u32::try_from(n + 2).ok()) {
            let next = self.after(at + 1);
            let unit = UNITS.iter().position(|u| *u == self.word(next));
            return Some(match unit.filter(|n| *n < 9) {
                Some(unit) => (
                    f64::from(ten * 10) + f64::from(u32::try_from(unit + 1).unwrap_or(0)),
                    next + 1,
                ),
                None => (f64::from(ten * 10), at + 1),
            });
        }
        let unit = UNITS.iter().position(|u| *u == word)?;
        // "one" alone is most often no number.
        if unit == 0 && self.scale(self.after(at + 1)).is_none() {
            return None;
        }
        Some((f64::from(u32::try_from(unit + 1).ok()?), at + 1))
    }

    /// "hundreds", "thousands of thousands", or a scale with no number before it.
    fn many(&self, at: usize) -> Option<(f64, usize)> {
        let size = |word: &str| match word {
            "dozens" => Some(12.0),
            _ => word
                .strip_suffix('s')
                .and_then(|one| SCALES.iter().find(|s| s.0 == one))
                .map(|s| s.1),
        };
        let word = self.word(at);
        if let Some(mut value) = size(&word) {
            let mut at = at + 1;
            while self.word(at) == "of" {
                let Some(more) = size(&self.word(at + 1)).or_else(|| self.scale(at + 1)) else {
                    break;
                };
                value *= more;
                at += 2;
            }
            return Some((value, at));
        }
        self.scale(at).map(|value| (value, at + 1))
    }

    /// "half", "doubled", "twice" and the like.
    fn share(&self, at: usize) -> Option<Num> {
        let word = self.word(at);
        let next = self.word(at + 1);
        // "half-year" and "double-check" say nothing of an amount.
        if next == "-" {
            return None;
        }
        let of_it = matches!(next.as_str(), "the" | "its" | "their");
        let (value, kind) = match word.as_str() {
            "half" | "halved" | "halves" | "halving" => (50.0, Kind::Percent),
            "twice" | "doubled" | "doubles" | "doubling" => (2.0, Kind::Times),
            "double" if of_it => (2.0, Kind::Times),
            "tripled" | "triples" | "tripling" => (3.0, Kind::Times),
            "triple" if of_it => (3.0, Kind::Times),
            _ => {
                let whole = word.strip_suffix("fold")?;
                let unit = UNITS.iter().position(|u| *u == whole)?;
                (f64::from(u32::try_from(unit + 1).ok()?), Kind::Times)
            }
        };
        Some(Num { value, kind })
    }
}

/// Every number `text` states.
pub(crate) fn numbers(text: &str) -> Vec<Num> {
    let read = Reader { all: tokens(text) };
    let mut out = Vec::new();
    let mut at = 0;
    while at < read.all.len() {
        let token = &read.all[at];
        if token.number() {
            let digits: String = token.text.chars().filter(|c| *c != ',').collect();
            if !read.named(at)
                && let Ok(value) = digits.parse::<f64>()
            {
                let times = at
                    .checked_sub(1)
                    .is_some_and(|n| token.joined && matches!(read.word(n).as_str(), "x" | "×"));
                let kind = if times { Kind::Times } else { Kind::Plain };
                let (num, next) = read.finish(at + 1, value, kind);
                out.push(num);
                at = next;
                continue;
            }
        } else if let Some((value, next)) = read.words(at) {
            let (num, next) = read.finish(next, value, Kind::Plain);
            out.push(num);
            at = next;
            continue;
        } else if let Some((value, next)) = read.many(at) {
            out.push(Num {
                value,
                kind: Kind::Many,
            });
            at = next;
            continue;
        } else if let Some(num) = read.share(at) {
            out.push(num);
        }
        at += 1;
    }
    out
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// Whether one number that is claimed stands among those said.
pub(crate) fn said(claim: Num, known: &[Num]) -> bool {
    known.iter().any(|k| match claim.kind {
        Kind::Plain => matches!(k.kind, Kind::Plain | Kind::Times) && same(k.value, claim.value),
        Kind::Percent | Kind::Times => k.kind == claim.kind && same(k.value, claim.value),
        Kind::Many => {
            let size = claim.value;
            let below = match size {
                s if s < 100.0 => 144.0,
                s if same(s, 1e3) => 1e6,
                s if same(s, 1e6) => 1e9,
                s => s * 10.0,
            };
            k.kind == Kind::Many && same(k.value, size)
                || k.kind == Kind::Plain && k.value >= size * 2.0 && k.value < below
        }
    })
}

/// Whether every number of `text` stands in `known`.
pub(crate) fn known(text: &str, known: &[Num]) -> bool {
    numbers(text).into_iter().all(|n| said(n, known))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(text: &str) -> Vec<f64> {
        numbers(text).iter().map(|n| n.value).collect()
    }

    #[test]
    fn numbers_read_the_same_however_written() {
        assert_eq!(values("2K, 2,000 and 2000"), [2000.0; 3]);
        assert_eq!(values("from 6 to 16 users"), [6.0, 16.0]);
        assert_eq!(values("S3, p95, GPT-4 and UTF-8"), Vec::<f64>::new());
        assert_eq!(values("1.5M rows in 200ms, 40% less"), [1.5e6, 200.0, 40.0]);
        assert_eq!(values("two thousand a day, no one else"), [2000.0]);
        assert_eq!(values("12,00,000 and 3 million"), [1.2e6, 3e6]);
        assert_eq!(
            values("five hundred, a million, 10B and twenty-five"),
            [500.0, 1e6, 1e10, 25.0]
        );
        assert_eq!(values("double-check the half-year plan"), Vec::<f64>::new());
    }

    #[test]
    fn only_what_was_said_in_its_own_sense_is_known() {
        for (claim, source, holds) in [
            ("40% faster", "40 minutes", false),
            ("40 percent faster", "cut by 40%", true),
            ("30-40% less", "cut 30 to 40 percent", true),
            ("x10", "10 users", false),
            ("10x", "ten times faster", true),
            ("3 runs a day", "3 times a day", true),
            ("halved", "cut it in half", true),
            ("halved", "50 users", false),
            ("doubled", "twice as many", true),
            ("hundreds of users", "about 300 users", true),
            ("hundreds of users", "30 users", false),
            ("thousands", "thousands of files", true),
            ("thousands", "12,000 files", true),
            ("a million", "1,000,000 rows", true),
        ] {
            assert_eq!(known(claim, &numbers(source)), holds, "{claim} / {source}");
        }
    }
}
