//! What code checks of anything AI wrote: its numbers and the names of skills in it. Nothing here
//! knows a list of technologies: the names looked for come from the user's own work and the wants.

/// Words that are names only when written exactly so: ordinary words, apart from the capital.
const ORDINARY: [&str; 17] = [
    "chef", "dart", "echo", "express", "gin", "go", "helm", "make", "next", "node", "puppet",
    "rails", "ray", "react", "rust", "spark", "swift",
];

/// Other ways the same name is written.
const ALIASES: [(&str, &str); 8] = [
    ("golang", "go"),
    ("js", "javascript"),
    ("k8s", "kubernetes"),
    ("node", "node.js"),
    ("postgres", "postgresql"),
    ("react.js", "react"),
    ("reactjs", "react"),
    ("ts", "typescript"),
];

/// A name as names are compared.
pub(crate) fn norm(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = name.to_lowercase();
    ALIASES
        .iter()
        .find(|a| a.0 == lower)
        .map_or(lower, |a| a.1.to_string())
}

/// Every way `name` may be written.
fn spellings(name: &str) -> Vec<String> {
    let norm = norm(name);
    let mut all = vec![name.trim().to_string()];
    let others = ALIASES.iter().filter(|a| a.1 == norm).map(|a| a.0);
    for other in others.chain([norm.as_str()]) {
        if !all.iter().any(|s| s.eq_ignore_ascii_case(other)) {
            all.push(other.to_string());
        }
    }
    all
}

/// Whether `text` names `name`, as a word of its own: `C` is not in `C++`, nor `Java` in
/// `JavaScript`. One-letter and ordinary names count only as written, so "go live" names no Go.
pub(crate) fn names(text: &str, name: &str) -> bool {
    let short = name.chars().count() <= 2 && name.chars().all(char::is_alphabetic);
    let exact = short || ORDINARY.contains(&name.to_lowercase().as_str());
    if exact {
        let written = name.trim();
        // Written as a name, whatever case the user typed it in.
        let capital = written
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect::<String>() + &written[c.len_utf8()..])
            .unwrap_or_default();
        return [written, &capital, &written.to_uppercase()]
            .iter()
            .filter(|s| s.chars().any(char::is_uppercase))
            .any(|s| found(text, s, written.chars().count() == 1))
            // A longer other spelling, such as "golang", says it plainly in any case.
            || spellings(name)
                .iter()
                .filter(|s| s.chars().count() > 2 && !s.eq_ignore_ascii_case(written))
                .any(|s| found(&text.to_lowercase(), &s.to_lowercase(), false));
    }
    let text = text.to_lowercase();
    spellings(name)
        .iter()
        // A short other spelling, such as "ts", is too little to go by inside prose.
        .filter(|s| s.chars().count() > 2 || s.eq_ignore_ascii_case(name.trim()))
        .any(|s| found(&text, &s.to_lowercase(), false))
}

fn found(text: &str, name: &str, letter: bool) -> bool {
    if name.is_empty() {
        return false;
    }
    let joins = |c: char| letter && matches!(c, '-' | '&' | '\'');
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let mut after = text[at + name.len()..].chars();
        let first = after.next();
        let clear_before = before.is_none_or(|c| !c.is_alphanumeric() && c != '.' && !joins(c));
        let clear_after = match first {
            None => true,
            Some('+' | '#') => false,
            Some('.') => !after.next().is_some_and(char::is_alphanumeric),
            Some(c) => !c.is_alphanumeric() && !joins(c),
        };
        clear_before && clear_after
    })
}

const UNITS: [&str; 18] = [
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
const SCALES: [(&str, f64); 5] = [
    ("thousand", 1e3),
    ("lakh", 1e5),
    ("million", 1e6),
    ("crore", 1e7),
    ("billion", 1e9),
];

/// The scale that follows a number, such as the `K` of `2K` or " million".
fn scale(rest: &str) -> f64 {
    let lower = rest.to_lowercase();
    let mut letters = lower.chars();
    let (first, second) = (letters.next(), letters.next());
    if !second.is_some_and(char::is_alphanumeric) {
        match first {
            Some('k') => return 1e3,
            // Not a small `m`, which is metres or minutes.
            Some('m') if rest.starts_with('M') => return 1e6,
            _ => {}
        }
    }
    let word = lower.trim_start_matches([' ', '-']);
    SCALES
        .iter()
        .find(|s| word.starts_with(s.0))
        .map_or(1.0, |s| s.1)
}

/// The numbers a text states, `2K`, `2,000` and "two thousand" alike. Digits that are part of a
/// name, such as `S3`, `p95` or `GPT-4`, are not numbers.
pub(crate) fn numbers(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let before = &text[..at];
        let previous = before.chars().next_back();
        let in_name = previous.is_some_and(char::is_alphabetic)
            || before.strip_suffix('-').is_some_and(|b| {
                let word = b
                    .rsplit(|c: char| !c.is_alphanumeric())
                    .next()
                    .unwrap_or("");
                !word.is_empty() && word.chars().all(|c| c.is_uppercase() || c.is_ascii_digit())
            });
        let mut end = at;
        while end < bytes.len() {
            let digit_next = bytes.get(end + 1).is_some_and(u8::is_ascii_digit);
            if bytes[end].is_ascii_digit() || matches!(bytes[end], b',' | b'.') && digit_next {
                end += 1;
            } else {
                break;
            }
        }
        let digits: String = text[at..end].chars().filter(|c| *c != ',').collect();
        if !in_name && let Ok(number) = digits.parse::<f64>() {
            out.push(number * scale(&text[end..]));
        }
        at = end;
    }
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphabetic()).collect();
    for (i, word) in words.iter().enumerate() {
        let unit = UNITS.iter().position(|u| u == word).map(|n| n + 2);
        let ten = TENS.iter().position(|t| t == word).map(|n| (n + 2) * 10);
        if let Some(n) = unit.or(ten).and_then(|n| u32::try_from(n).ok()) {
            let times = words
                .get(i + 1)
                .and_then(|next| SCALES.iter().find(|s| s.0 == *next))
                .map_or(1.0, |s| s.1);
            out.push(f64::from(n) * times);
        }
    }
    out
}

/// Whether every number of `text` stands in `known`.
pub(crate) fn numbers_known(text: &str, known: &[f64]) -> bool {
    numbers(text)
        .iter()
        .all(|n| known.iter().any(|k| (k - n).abs() < 1e-9))
}

/// Bold as `**` in pairs, and no other markup.
pub(crate) fn bold(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts: Vec<String> = text.split("**").map(|p| p.replace('*', "")).collect();
    if parts.len() % 2 == 1 {
        parts.join("**")
    } else {
        parts.concat()
    }
}

/// `text` without the bold marks, for checking it.
pub(crate) fn plain(text: &str) -> String {
    text.replace("**", "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_a_word_of_its_own() {
        for (text, name, said) in [
            ("Wrote it in C++ and C#", "C", false),
            ("Wrote it in C++ and C#", "C++", true),
            ("Systems work in C, then R/Python", "C", true),
            ("Systems work in C, then R/Python", "R", true),
            ("Ran the R&D C-suite review", "C", false),
            ("Ran the R&D C-suite review", "R", false),
            ("Helped it go live", "Go", false),
            ("Rewrote it in Go.", "Go", true),
            ("Rewrote it in golang", "Go", true),
            ("A JavaScript front", "Java", false),
            ("Served with Node.js", "Node", true),
            ("Served with Node.js.", "Node.js", true),
            ("Set up CI/CD for all", "CI/CD", true),
            ("Moved it to Postgres", "PostgreSQL", true),
            ("Ran k8s", "Kubernetes", true),
            ("Ran Kubernetes", "k8s", true),
        ] {
            assert_eq!(names(text, name), said, "{name} in {text}");
        }
    }

    #[test]
    fn numbers_read_the_same_however_written() {
        assert_eq!(numbers("2K, 2,000 and 2000"), [2000.0; 3]);
        assert_eq!(numbers("from 6 to 16 users"), [6.0, 16.0]);
        assert_eq!(numbers("S3, p95, GPT-4 and UTF-8"), Vec::<f64>::new());
        assert_eq!(
            numbers("1.5M rows in 200ms, 40% less"),
            [1.5e6, 200.0, 40.0]
        );
        assert_eq!(numbers("two thousand a day, no one else"), [2000.0]);
        assert_eq!(numbers("12,00,000 and 3 million"), [1.2e6, 3e6]);
    }

    #[test]
    fn bold_is_kept_only_in_pairs() {
        assert_eq!(bold("Cut **40%** of *it*"), "Cut **40%** of it");
        assert_eq!(bold("Cut **40% of it"), "Cut 40% of it");
    }
}
