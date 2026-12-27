//! The agent's own words, as they are shown to the user: one short sentence, without passwords,
//! mail codes or what a mail said, and only when it says something new. They are never taken as
//! fact by any rule.

use std::sync::{Arc, Mutex, PoisonError};

use super::commands::{is_code, words_of};

/// The longest sentence shown.
const LONGEST: usize = 160;
/// The longest answer to the user, with the dots of a cut one.
const MESSAGE: usize = 297;
/// This many words in a row from a mail are the mail's text.
const RUN: usize = 4;

#[derive(Default)]
struct Heard {
    /// What is never said, and what stands for it.
    hidden: Vec<(String, String)>,
    /// The mails the session has read.
    mails: Vec<String>,
    last: String,
}

/// What the session knows that its words must not say. Clones share it.
#[derive(Clone, Default)]
pub(super) struct Voice(Arc<Mutex<Heard>>);

/// The words of a text, for finding a run of them in another.
fn bare(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Replaces a code wherever it stands, however it is written: in any case, apart by spaces or
/// by signs.
fn without(said: &str, code: &str, stands: &str) -> String {
    let code: Vec<char> = code
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let text: Vec<char> = said.chars().collect();
    // The letters and digits alone, each with where it stands.
    let bare: Vec<(usize, char)> = text
        .iter()
        .enumerate()
        .filter(|(_, c)| c.is_alphanumeric())
        .map(|(at, c)| (at, c.to_ascii_lowercase()))
        .collect();
    let edge = |at: Option<usize>| {
        at.and_then(|i| text.get(i))
            .is_none_or(|c| !c.is_alphanumeric())
    };
    let mut out = String::new();
    let (mut copied, mut from) = (0, 0);
    while !code.is_empty() && from + code.len() <= bare.len() {
        let part = &bare[from..from + code.len()];
        let (start, end) = (part[0].0, part[code.len() - 1].0 + 1);
        if part.iter().map(|(_, c)| c).eq(&code) && edge(start.checked_sub(1)) && edge(Some(end)) {
            out.extend(&text[copied..start]);
            out.push_str(stands);
            copied = end;
            from += code.len();
        } else {
            from += 1;
        }
    }
    out.extend(&text[copied..]);
    out
}

/// Words that name the session's own tools: they mean nothing to the user.
const TOOLS: [&str; 7] = [
    "recorder", "talaria", "command", "commands", "json", "ref", "refs",
];

/// The first sentence of the first line that has words, without the marks of formatting.
fn first(words: &str) -> String {
    let line = words
        .lines()
        .map(|l| l.trim().trim_start_matches(['#', '-', '>', ' ']))
        .find(|l| !l.is_empty() && !l.starts_with("```"))
        .unwrap_or_default()
        .replace(['*', '`'], "");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = line
        .match_indices(['.', '!', '?'])
        .find(|(at, _)| line[at + 1..].starts_with(' '))
        .map_or(line.len(), |(at, _)| at + 1);
    line[..end].to_string()
}

/// At most `most` characters, and three dots where more stood.
fn short(text: &str, most: usize) -> String {
    let Some((end, _)) = text.char_indices().nth(most) else {
        return text.to_string();
    };
    let cut = text[..end].rfind(' ').unwrap_or(end);
    format!("{}...", &text[..cut])
}

impl Voice {
    /// What the session knows now.
    pub fn learn(&self, hidden: Vec<(String, String)>, mails: Vec<String>) {
        let mut heard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        heard.hidden = hidden;
        heard.mails = mails;
    }

    /// The sentence to show for what the agent wrote, when there is one.
    pub fn sentence(&self, words: &str) -> Option<String> {
        let mut heard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let said = short(&Self::clean(&heard, first(words))?, LONGEST);
        // What is written for a program, or again, is not shown.
        if said.is_empty() || said.starts_with(['{', '[']) || said == heard.last {
            return None;
        }
        heard.last.clone_from(&said);
        Some(said)
    }

    /// What the agent answers the user with: kept out of it is what is kept out of its
    /// sentences, and it may be a little longer.
    pub fn message(&self, words: &str) -> Option<String> {
        let heard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let said = short(&Self::clean(&heard, line)?, MESSAGE);
        (!said.is_empty()).then_some(said)
    }

    /// The words without what is never said; `None` when nothing of them may be.
    fn clean(heard: &Heard, mut said: String) -> Option<String> {
        for (secret, stands) in &heard.hidden {
            said = if stands == "(password)" {
                said.replace(secret.as_str(), stands)
            } else {
                without(&said, secret, stands)
            };
        }
        let named = bare(&said);
        if named.iter().any(|word| TOOLS.contains(&word.as_str())) {
            return None;
        }
        let spoken = named.join(" ");
        for mail in &heard.mails {
            let theirs = bare(mail);
            if theirs
                .windows(RUN)
                .any(|run| spoken.contains(&run.join(" ")))
            {
                return None;
            }
            for (code, _) in words_of(mail).iter().filter(|(c, _)| is_code(c)) {
                said = without(&said, code, "(code)");
            }
        }
        Some(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_tidy_sentence_is_shown_once() {
        let voice = Voice::default();
        let said =
            voice.sentence("\n**Uploaded** the resume, now filling `My Information`. Then more.");
        assert_eq!(
            said.as_deref(),
            Some("Uploaded the resume, now filling My Information.")
        );
        assert_eq!(
            voice.sentence("Uploaded the resume, now filling My Information."),
            None
        );
        assert_eq!(voice.sentence("{\"a\": 1}"), None);
        let long = voice.sentence(&"very ".repeat(60)).unwrap_or_default();
        assert!(long.len() <= LONGEST + 3 && long.ends_with("..."), "{long}");
    }

    #[test]
    fn no_password_code_or_mail_text_is_said() {
        let voice = Voice::default();
        voice.learn(
            vec![("Invented-pw@9x".into(), "(password)".into())],
            vec!["Your sign-in code is 582014. Please keep it to yourself today.".into()],
        );
        for (words, said) in [
            ("Typing Invented-pw@9x now.", Some("Typing (password) now.")),
            (
                "Entering 582014 in the box.",
                Some("Entering (code) in the box."),
            ),
            ("It says please keep it to yourself today.", None),
        ] {
            assert_eq!(voice.sentence(words).as_deref(), said, "{words}");
        }
    }

    #[test]
    fn a_code_is_kept_out_however_it_is_written() {
        let voice = Voice::default();
        voice.learn(
            vec![("XK99QZ".into(), "(code)".into())],
            vec!["Your codes are 582014 and AB12-CD7.".into()],
        );
        for (words, said) in [
            ("Entering 582 014 now.", "Entering (code) now."),
            ("Typing ab12cd7 here.", "Typing (code) here."),
            ("The boxes take 5-8-2-0-1-4.", "The boxes take (code)."),
            ("Using xk 99 qz next.", "Using (code) next."),
            ("It is AB 12 CD 7.", "It is (code)."),
        ] {
            assert_eq!(voice.sentence(words).as_deref(), Some(said), "{words}");
        }
    }

    #[test]
    fn a_sentence_about_the_tools_is_not_shown() {
        let voice = Voice::default();
        for words in [
            "The recorder shows the form is filled.",
            "Running talaria-apply submit now.",
            "The next command will send it.",
            "I will read the JSON again.",
            "Clicking ref 12 on the page.",
        ] {
            assert_eq!(voice.sentence(words), None, "{words}");
        }
        let kept = "Referees are asked for on this page.";
        assert_eq!(voice.sentence(kept).as_deref(), Some(kept));
    }
}
