//! Plain words for what a session did, made from the page's field labels: "Filled First name,
//! Email and 4 more". What was put in goes beside them, never into them but for a choice.

use crate::line;
use crate::types::{ApplyDoingKind, ApplyGave};

/// The most of a label a sentence holds.
const LABEL: usize = 60;

/// One thing done to the page.
#[derive(Debug, Clone, Default)]
pub(super) struct Deed {
    pub act: Act,
    /// The field's label, or the option's; empty when the page gives none.
    pub label: String,
    /// What a choice between boxes answers, as its group's heading words it.
    pub group: String,
    /// What was put in; none when it is not to be told.
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Act {
    #[default]
    Filled,
    Chosen,
    Ticked,
    Unticked,
    Uploaded,
    Clicked,
}

/// A label as a sentence takes it: without the marks a form puts after it.
pub(super) fn tidy(label: &str) -> String {
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let label = label.trim_end_matches([' ', '*', ':', '✱']);
    match label.char_indices().nth(LABEL) {
        Some((end, _)) => format!("{}...", label[..end].trim_end()),
        None => label.to_string(),
    }
}

fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [one, two, three] => format!("{one}, {two} and {three}"),
        [one, two, more @ ..] => format!("{one}, {two} and {} more", more.len()),
    }
}

/// The sentences for one round of deeds: one each for what was filled, chosen, ticked and
/// uploaded. Clicks are told only when nothing else was done.
pub(super) fn sentences(deeds: &[Deed]) -> Vec<(ApplyDoingKind, String, Vec<ApplyGave>)> {
    let of = |act: Act| deeds.iter().filter(move |d| d.act == act);
    let put = |deed: &Deed| {
        let question = if deed.group.is_empty() {
            &deed.label
        } else {
            &deed.group
        };
        deed.value.as_ref().map(|value| ApplyGave {
            question: tidy(question),
            value: value.clone(),
        })
    };
    let labels_of = |act: Act| -> Vec<String> {
        of(act)
            .map(|d| tidy(&d.label))
            .filter(|l| !l.is_empty())
            .collect()
    };
    let mut said = Vec::new();
    let filled: Vec<&Deed> = of(Act::Filled).collect();
    if !filled.is_empty() {
        let names = labels_of(Act::Filled);
        let text = if names.is_empty() {
            "Filled in the form".into()
        } else {
            format!("Filled {}", listed(&names))
        };
        let given = filled.iter().filter_map(|d| put(d)).collect();
        said.push((ApplyDoingKind::Filled, text, given));
    }
    let chosen: Vec<&Deed> = of(Act::Chosen).collect();
    if let Some(first) = chosen.first() {
        let question = tidy(if first.group.is_empty() {
            &first.label
        } else {
            &first.group
        });
        // A choice that is not to be told names its question only.
        let text = match &first.value {
            Some(value) if !question.is_empty() && tidy(value) != question => {
                format!("Chose {} for {question}", tidy(value))
            }
            Some(value) => format!("Chose {}", tidy(value)),
            None => format!("Chose an option for {question}"),
        };
        let text = match chosen.len() - 1 {
            0 => text,
            more => format!("{text} and {more} more"),
        };
        let given = chosen.iter().filter_map(|d| put(d)).collect();
        said.push((ApplyDoingKind::Filled, text, given));
    }
    for (act, verb) in [(Act::Ticked, "Ticked"), (Act::Unticked, "Unticked")] {
        let names = labels_of(act);
        if !names.is_empty() {
            let text = format!("{verb} {}", listed(&names));
            said.push((ApplyDoingKind::Filled, text, Vec::new()));
        }
    }
    if of(Act::Uploaded).next().is_some() {
        let text = "Uploaded your resume".into();
        said.push((ApplyDoingKind::Uploaded, text, Vec::new()));
    }
    let clicked: Vec<String> = labels_of(Act::Clicked)
        .iter()
        .map(|label| line::button(label))
        .collect();
    if said.is_empty() && !clicked.is_empty() {
        let text = format!("Clicked {}", listed(&clicked));
        said.push((ApplyDoingKind::Clicked, text, Vec::new()));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deed(act: Act, label: &str, value: Option<&str>) -> Deed {
        Deed {
            act,
            label: label.into(),
            group: String::new(),
            value: value.map(Into::into),
        }
    }

    #[test]
    fn what_one_round_did_is_said_a_sentence_to_a_kind() {
        let mut deeds: Vec<Deed> = [
            "First name *",
            "Email:",
            "Phone",
            "City",
            "Notice",
            "Degree",
        ]
        .iter()
        .map(|label| deed(Act::Filled, label, Some("x1")))
        .collect();
        deeds.push(deed(Act::Chosen, "Country", Some("India")));
        deeds.push(deed(Act::Ticked, "I agree", None));
        deeds.push(deed(Act::Uploaded, "Resume", None));
        deeds.push(deed(Act::Clicked, "Add another", None));
        let said = sentences(&deeds);
        let texts: Vec<&str> = said.iter().map(|s| s.1.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Filled First name, Email and 4 more",
                "Chose India for Country",
                "Ticked I agree",
                "Uploaded your resume",
            ]
        );
        assert_eq!(said[0].2.len(), 6);
        assert_eq!(said[1].2[0].question, "Country");
        let click = sentences(&[deed(Act::Clicked, "Add another", None)]);
        assert_eq!(click[0].1, "Clicked Add another");
    }
}
