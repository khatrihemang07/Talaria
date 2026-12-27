//! A second application cannot be taken back. Whether a message asks for one is decided here, by
//! the message's own words and what stands before it, never by AI's say alone. Where the words
//! leave room for doubt the answer is no, and the user is asked.

use crate::store::Event;
use crate::types::ApplyAsks;

/// Words that turn a sentence round, or make it hang on something or on a time. "once" does too,
/// but for "once more".
const NEGATIONS: [&str; 31] = [
    "not", "no", "never", "nothing", "nor", "neither", "without", "dont", "cant", "cannot", "wont",
    "doesnt", "didnt", "isnt", "wasnt", "arent", "shouldnt", "couldnt", "wouldnt", "havent",
    "hasnt", "if", "unless", "after", "when", "until", "before", "later", "maybe", "perhaps",
    "instead",
];
/// First words of a question that was written without its mark.
const ASKING: [&str; 12] = [
    "did", "have", "has", "was", "were", "is", "are", "why", "what", "when", "how", "should",
];
/// Words one of which a quote must hold to mean a second time.
const AGAIN: [&[&str]; 10] = [
    &["again"],
    &["reapply"],
    &["re", "apply"],
    &["resubmit"],
    &["resend"],
    &["redo"],
    &["twice"],
    &["second", "time"],
    &["second", "application"],
    &["once", "more"],
];
/// Words one of which a quote must hold besides, to mean sending: trying or doing something
/// again is not applying again.
const SENDING: [&str; 7] = [
    "apply",
    "reapply",
    "send",
    "resend",
    "submit",
    "resubmit",
    "application",
];
/// What can be sent again that is not the application.
const OTHER: [&str; 14] = [
    "code",
    "codes",
    "link",
    "links",
    "mail",
    "mails",
    "email",
    "emails",
    "otp",
    "message",
    "resume",
    "file",
    "document",
    "documents",
];
/// The words that say no, of those that cast doubt.
const REFUSALS: [&str; 10] = [
    "not", "no", "never", "nor", "neither", "dont", "cant", "cannot", "wont", "shouldnt",
];
/// Plainly yes, to the question just asked.
const YES: [&str; 7] = [
    "yes",
    "yes please",
    "yes apply again",
    "do it",
    "go ahead",
    "ok",
    "sure",
];
const NO: [&str; 6] = [
    "no",
    "no thanks",
    "no thank you",
    "dont",
    "do not",
    "no dont",
];
/// To apply although a limit rules it out.
const ANYWAY: [&[&str]; 4] = [
    &["anyway"],
    &["all", "the", "same"],
    &["even", "so"],
    &["regardless"],
];

/// The words of a text, lower case, an apostrophe taken out of its word.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn holds<S: AsRef<str>>(text: &[String], run: &[S]) -> bool {
    !run.is_empty()
        && text
            .windows(run.len())
            .any(|part| part.iter().zip(run).all(|(a, b)| a == b.as_ref()))
}

/// Whether a message asks, or says no, or hangs on something: then nothing that cannot be taken
/// back is done on it.
pub(crate) fn doubtful(message: &str) -> bool {
    let said = words(message);
    message.contains(['?', '？'])
        || said
            .first()
            .is_some_and(|first| ASKING.contains(&first.as_str()))
        || said.iter().any(|word| NEGATIONS.contains(&word.as_str()))
        || said
            .iter()
            .enumerate()
            .any(|(n, word)| word == "once" && said.get(n + 1).is_none_or(|next| next != "more"))
}

fn says_again(said: &[String]) -> bool {
    AGAIN.iter().any(|again| holds(said, again))
}

fn says_sending(said: &[String]) -> bool {
    said.iter().any(|word| SENDING.contains(&word.as_str()))
}

/// Whether these words of the message plainly ask for a second application: they stand in it word
/// for word, are two words at least, speak of sending and say "again" in some way, and nothing
/// casts doubt.
pub(crate) fn asked_again(message: &str, quote: &str) -> bool {
    let said = words(message);
    let quote = words(quote);
    !doubtful(message)
        && quote.len() >= 2
        && holds(&said, &quote)
        && says_again(&quote)
        && says_sending(&quote)
        && !quote.iter().any(|word| OTHER.contains(&word.as_str()))
}

/// Whether the message says no to applying again, which needs no question back.
pub(crate) fn declines(message: &str) -> bool {
    let said = words(message);
    !message.contains(['?', '？'])
        && said
            .first()
            .is_none_or(|first| !ASKING.contains(&first.as_str()))
        && said.iter().any(|word| REFUSALS.contains(&word.as_str()))
        && (says_sending(&said) || says_again(&said))
}

pub(crate) fn plain_yes(message: &str) -> bool {
    !message.contains(['?', '？']) && YES.contains(&words(message).join(" ").as_str())
}

pub(crate) fn plain_no(message: &str) -> bool {
    !message.contains(['?', '？']) && NO.contains(&words(message).join(" ").as_str())
}

/// Whether the message says to apply although something rules the job out.
pub(crate) fn anyway(message: &str) -> bool {
    let said = words(message);
    !doubtful(message) && ANYWAY.iter().any(|run| holds(&said, run))
}

/// Whether the agent's question for a second application still stands: it was the last message
/// before `upto` (before now, without it), and nothing has been tried or sent since. Gives how
/// often the job had been acted on as it was asked; it holds only while that is still so.
pub(crate) fn standing(events: &[(i64, i64, Event)], upto: Option<i64>) -> Option<u32> {
    let mut stands = None;
    let mut answers = None;
    for (id, _, event) in events {
        match event {
            _ if Some(*id) == upto => answers = stands,
            Event::Message {
                you: false,
                asks: Some(ApplyAsks::ApplyAgain),
                acts,
                ..
            } => stands = Some(*acts),
            Event::Message { .. } => stands = None,
            Event::Attempt | Event::Click(_) | Event::Cleared | Event::Again { .. } => {
                stands = None;
                answers = None;
            }
            _ => {}
        }
    }
    if upto.is_some() { answers } else { stands }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_words_ask_for_a_second_application() {
        for (message, quote) in [
            ("Please apply again", "apply again"),
            ("APPLY   to it\nAGAIN.", "apply to it again"),
            ("Send it a second time, please", "Send it a second time"),
            (
                "can you redo this application, once more",
                "redo this application",
            ),
            ("Resubmit it please", "Resubmit it"),
            ("Please re-apply", "re-apply"),
        ] {
            assert!(asked_again(message, quote), "{message}");
        }
        for (message, quote) in [
            // Not in the message.
            ("Please look at it", "apply again"),
            ("Apply againt", "apply again"),
            // One word.
            ("Again", "Again"),
            // Nothing that says a second time.
            ("My notice period is 15 days", "notice period"),
            // Trying or doing again is not sending again.
            ("try again with my other resume", "try again"),
            ("do it again", "do it again"),
            ("once more", "once more"),
            ("run it again", "run it again"),
            ("Send it a second time", "a second time"),
            // A question, a negation, a condition.
            ("Should it apply again?", "apply again"),
            ("Can you apply again?", "apply again"),
            ("Did you apply again", "apply again"),
            ("Do not apply again", "apply again"),
            ("Don't apply again", "apply again"),
            ("Don’t apply again", "apply again"),
            ("Never apply again", "apply again"),
            ("No, apply again", "apply again"),
            ("Apply again is not what I want", "Apply again"),
            ("Apply again if they write", "Apply again"),
            // It hangs on a time or a doubt.
            ("I cannot say apply again", "apply again"),
            ("Apply again after Friday", "Apply again"),
            ("Apply again when they open", "Apply again"),
            ("Apply again until it works", "Apply again"),
            ("Ask me before you apply again", "apply again"),
            ("Apply again once I say so", "Apply again"),
            ("Apply again later", "Apply again"),
            ("Maybe apply again", "apply again"),
            ("Perhaps apply again", "apply again"),
            ("Apply again instead", "Apply again"),
        ] {
            assert!(!asked_again(message, quote), "{message}");
        }
        assert!(asked_again("Apply once more", "Apply once more"));
        // What is sent again is something else.
        for message in [
            "resend the code",
            "send the link again",
            "send that mail again",
            "send the e-mail again",
            "send the OTP again",
            "send your message again",
            "send my resume again",
            "send the file again",
            "submit the document again",
        ] {
            assert!(!asked_again(message, message), "{message}");
        }
    }

    #[test]
    fn a_no_that_speaks_of_applying_is_a_no() {
        for message in [
            "don't apply again",
            "Do not send it a second time",
            "No, do not try again",
            "never resubmit",
        ] {
            assert!(declines(message), "{message}");
        }
        for message in [
            "My notice period is not 15 days",
            "Apply again if they write",
            "Should it not apply again?",
            "apply again",
            "no",
        ] {
            assert!(!declines(message), "{message}");
        }
    }

    #[test]
    fn yes_is_one_of_a_few_words() {
        for message in [
            "yes",
            "Yes.",
            "Yes, please",
            "yes, apply again",
            "Do it!",
            "go ahead",
            "OK",
            "Sure",
        ] {
            assert!(plain_yes(message), "{message}");
        }
        for message in [
            "yes?",
            "yes but wait",
            "not sure",
            "Yes and use my other resume",
            "okay then",
            "",
        ] {
            assert!(!plain_yes(message), "{message}");
        }
    }

    fn said(you: bool, asks: bool) -> Event {
        Event::Message {
            you,
            text: String::new(),
            asks: asks.then_some(ApplyAsks::ApplyAgain),
            acts: 7,
        }
    }

    fn events(list: Vec<Event>) -> Vec<(i64, i64, Event)> {
        (1..).zip(list).map(|(id, e)| (id, 0, e)).collect()
    }

    #[test]
    fn a_question_stands_until_something_is_said_or_tried() {
        assert_eq!(standing(&events(vec![said(false, true)]), None), Some(7));
        let answered = events(vec![said(false, true), said(true, false)]);
        assert_eq!(standing(&answered, Some(2)), Some(7));
        assert_eq!(standing(&answered, None), None);
        // Asked after the yes was written: the user had not seen it.
        let later = events(vec![said(true, false), said(false, true)]);
        assert_eq!(standing(&later, Some(1)), None);
        for between in [
            said(true, false),
            said(false, false),
            Event::Attempt,
            Event::Cleared,
            Event::Click("Submit".into()),
        ] {
            let list = events(vec![said(false, true), between, said(true, false)]);
            assert_eq!(standing(&list, Some(3)), None);
        }
        let after = events(vec![said(false, true), said(true, false), Event::Attempt]);
        assert_eq!(standing(&after, Some(2)), None);
    }
}
