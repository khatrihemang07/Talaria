//! A long answer may claim nothing the profile, resume and posting do not hold: no number with a
//! unit, and no employer or school.

use std::collections::BTreeSet;

/// The fewest words of an answer that is judged: an essay, not a name or a yes.
pub(crate) const ESSAY_WORDS: usize = 25;

const UNITS: &str = "% x k m b million billion thousand lakh lakhs crore crores ms millisecond \
    milliseconds second seconds minute minutes hour hours day days week weeks month months year \
    years yr yrs gb tb mb kb rps qps tps user users customer customers client clients request \
    requests engineer engineers developer developers people members reports service services \
    microservices team teams repos endpoints tickets deployments nodes servers pipelines lpa";

/// Words that are not a name, although they stand where one would.
const NOT_A_NAME: &str = "i my the a an our your backend frontend software senior junior staff \
    principal lead engineer engineering developer team role position company scale least most this \
    that these those monday tuesday wednesday thursday friday saturday sunday january february \
    march april may june july august september october november december india remote pune \
    bangalore bengaluru mumbai delhi hyderabad chennai gurgaon noida london dear hiring manager \
    sincerely regards best thanks thank applying apply application me us all both each one two \
    three years year months month mid full part open source production data platform product \
    products systems system api apis ai ml it its hr good great real high low large small new \
    other another many several work working building learning helping being doing making python \
    java javascript typescript go rust kotlin swift sql react kafka redis postgres postgresql \
    mysql mongodb aws gcp azure kubernetes docker terraform linux git spark";

const SUFFIXES: [&str; 14] = [
    "University",
    "Institute",
    "College",
    "School",
    "Lab",
    "Labs",
    "Technologies",
    "Technology",
    "Inc",
    "Ltd",
    "Corp",
    "Systems",
    "Solutions",
    "Bank",
];

const BEFORE_A_NAME: [&str; 8] = [
    "at", "with", "for", "joined", "from", "by", "leaving", "attended",
];

fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric() && !"%+$€£₹".contains(c))
}

/// Text with a number's spellings made one: `10,000` is `10000`, `40 percent` is `40%`.
fn plain(text: &str) -> Vec<String> {
    let text = text
        .to_lowercase()
        .replace(" per cent", "%")
        .replace(" percent", "%")
        .replace('~', " ");
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let word = bare(word).replace(',', "");
        if !word.is_empty() {
            words.push(word);
        }
    }
    words
}

/// Numbers that carry a unit, a currency or a plus, as `(as written, number with unit)`.
fn metrics(text: &str) -> Vec<(String, String)> {
    let words = plain(text);
    let unit = |w: &str| UNITS.split_whitespace().any(|u| u == w);
    let mut out = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let number = word.trim_start_matches(['$', '€', '£', '₹']);
        let currency = number.len() != word.len();
        let digits: String = number
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let digits = digits.trim_end_matches('.');
        if digits.is_empty() {
            continue;
        }
        let tail = &number[digits.len()..];
        let next = words.get(i + 1).map_or("", String::as_str);
        if unit(tail) {
            out.push((word.clone(), format!("{digits}{tail}")));
        } else if tail.is_empty() && unit(next) {
            out.push((format!("{word} {next}"), format!("{digits}{next}")));
        } else if tail == "+" || (tail.is_empty() && currency) {
            out.push((word.clone(), digits.to_string()));
        }
    }
    out
}

/// Whether a line of the sources states the number, with its unit or with the unit named on the
/// same line, as in "Years of experience: 4".
fn states(sources: &str, key: &str) -> bool {
    let digits: String = key
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    // `years` and `year` are one unit.
    let unit = key[digits.len()..].trim_end_matches('s');
    sources.lines().any(|line| {
        let words = plain(line);
        let named = words
            .iter()
            .any(|w| w.trim_end_matches([':', 's']) == unit);
        words.iter().enumerate().any(|(i, word)| {
            let word = word.trim_start_matches(['$', '€', '£', '₹']);
            let Some(tail) = word.strip_prefix(digits.as_str()) else {
                return false;
            };
            let tail = tail.trim_end_matches(['+', '.', ':', ';']);
            if tail.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
                return false;
            }
            let next = words.get(i + 1).map_or("", String::as_str);
            unit.is_empty()
                || tail.trim_end_matches('s') == unit
                || tail.is_empty() && (named || next.trim_end_matches('s') == unit)
        })
    })
}

fn capital(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

fn name_word(word: &str) -> bool {
    let lower: String = word
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect();
    // `AI-first` describes; `Hewlett-Packard` names.
    let described = word
        .split_once('-')
        .is_some_and(|(_, tail)| !capital(tail));
    !described && !NOT_A_NAME.split_whitespace().any(|w| w == lower)
}

/// Proper names standing where an employer or school would.
fn organisations(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut keep = |words: &[&str]| {
        let mut words: Vec<&str> = words.iter().map(|w| bare(w)).collect();
        while words.first().is_some_and(|w| !name_word(w)) {
            words.remove(0);
        }
        while words.last().is_some_and(|w| !name_word(w)) {
            words.pop();
        }
        if !words.is_empty() {
            found.insert(words.join(" "));
        }
    };
    for sentence in text.split(['.', '!', '?', '\n', ';']) {
        let words: Vec<&str> = sentence.split_whitespace().collect();
        for (i, word) in words.iter().enumerate() {
            let after: Vec<&str> = words[i + 1..]
                .iter()
                .enumerate()
                .take_while(|(n, w)| {
                    *n < 5
                        && (capital(w) || **w == "of" || **w == "the")
                        && (*n == 0 || !words[i + n].ends_with(','))
                })
                .map(|(_, w)| *w)
                .collect();
            if BEFORE_A_NAME.contains(&word.to_lowercase().as_str()) && !after.is_empty() {
                keep(&after);
            }
            if SUFFIXES.contains(&bare(word)) {
                let start = (0..i)
                    .rev()
                    .take(3)
                    .take_while(|n| capital(words[*n]) && !words[*n].ends_with(','))
                    .last()
                    .unwrap_or(i);
                keep(&words[start..=i]);
            }
        }
    }
    found
}

/// What a draft claims that none of the sources holds. `posting` is the employer's own text:
/// repeating its numbers and names is no claim.
pub(crate) fn unsupported(draft: &str, sources: &str, posting: &str) -> Vec<String> {
    let all = format!("{sources}\n{posting}");
    let held = plain(&all);
    let text = format!(" {} ", held.join(" "));
    let mut claims: Vec<String> = metrics(draft)
        .into_iter()
        .filter(|(_, key)| !states(&all, key))
        .map(|(written, _)| written)
        .collect();
    for name in organisations(draft) {
        if !text.contains(&format!(" {} ", plain(&name).join(" "))) {
            claims.push(name);
        }
    }
    claims
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: &str = "Built payment APIs in Go handling 10,000 requests a day at Acme Payments.\n\
        Used Kafka for event streaming between services.\n\
        Worked on the Postgres migration; cut query time by ~40%.\n\
        B.Tech, Example Institute of Technology.\n- Years of experience: 4";

    fn check(draft: &str) -> Vec<String> {
        unsupported(draft, SOURCES, "We are 500 engineers. Initech is hiring.")
    }

    #[test]
    fn a_draft_that_keeps_to_the_sources_passes() {
        for draft in [
            "At Acme Payments I built payment APIs in Go that handled 10000 requests a day, and cut query time by 40 percent.",
            "Your team of 500 engineers is why I applied in 2026.",
            "I would love to join Initech.",
            "I have 4 years of experience and studied at Example Institute of Technology.",
        ] {
            assert_eq!(check(draft), Vec::<String>::new(), "{draft}");
        }
    }

    #[test]
    fn a_number_employer_or_school_from_nowhere_is_refused() {
        assert_eq!(
            check("I cut query time by 70% and served 2 million users."),
            ["70%", "2 million"]
        );
        assert_eq!(
            check("Before that I worked at Globex Corporation on billing."),
            ["Globex Corporation"]
        );
        assert_eq!(
            check("I studied at Stanford University."),
            ["Stanford University"]
        );
    }
}
