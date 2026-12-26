//! The one place that decides about a last click and what a page confirms. Pure.

/// Why a click may not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    Open,
    Unconfirmed,
    NoForm,
    Review,
}

impl Refusal {
    /// What the agent is told.
    pub fn text(self) -> &'static str {
        match self {
            Self::Open => {
                "An open question waits for the user. Click nothing; call stop questions."
            }
            Self::Unconfirmed => {
                "A last click was made and may have gone through: no second one. If the page shows \
                 that it sent nothing, an error or a further step, say so with talaria-apply \
                 not-sent \"<those words>\"; else say how it ended."
            }
            Self::NoForm => {
                "No question of an application has been answered, so there is nothing to send. \
                 Find the form first."
            }
            Self::Review => "The user wants to see this first. Call stop review.",
        }
    }
}

/// What a click is judged on.
#[derive(Debug, Clone, Copy, Default)]
// Five facts, each of which is so or is not.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Click {
    /// A required question is open.
    pub open: bool,
    /// The click sends the application.
    pub last: bool,
    /// An earlier last click of this job may have gone through.
    pub clicked: bool,
    /// Questions answered on this job.
    pub answered: usize,
    pub review: bool,
    pub approved: bool,
}

/// Whether the click may happen.
pub(crate) fn decide(click: Click) -> Result<(), Refusal> {
    if click.open {
        return Err(Refusal::Open);
    }
    if !click.last {
        return Ok(());
    }
    if click.clicked {
        Err(Refusal::Unconfirmed)
    } else if click.answered == 0 {
        Err(Refusal::NoForm)
    } else if click.review && !click.approved {
        Err(Refusal::Review)
    } else {
        Ok(())
    }
}

/// A button's name as labels are compared: no trailing marks or arrows, one space, lower case.
fn label(name: &str) -> String {
    name.trim()
        .trim_end_matches(|c: char| c.is_whitespace() || ".!>»›→▶".contains(c))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whether a button's whole name says it sends.
pub(crate) fn submit_label(name: &str) -> bool {
    [
        "submit",
        "submit my",
        "submit your",
        "submit application",
        "submit my application",
        "submit your application",
        "send application",
        "send my application",
        "save and submit",
        "save & submit",
        "submit and finish",
        "complete application",
        "finish application",
    ]
    .contains(&label(name).as_str())
}

/// An Apply button opens the form on a posting, and sends it on a page that has answers.
pub(crate) fn apply_label(name: &str) -> bool {
    [
        "apply",
        "apply now",
        "apply for this job",
        "apply for this position",
        "apply for this role",
        "submit and apply",
    ]
    .contains(&label(name).as_str())
}

/// Before the words, these make a sentence a condition, a promise or a denial.
const NOT_YET: [&str; 9] = [
    "once", "until", "unless", "if", "when", "after", "before", "will", "not",
];

/// Whole phrases that say it happened.
const PHRASES: [&str; 14] = [
    "application submitted",
    "application successfully submitted",
    "application received",
    "application completed",
    "application complete",
    "successfully submitted",
    "successfully been submitted",
    "thank you for applying",
    "thanks for applying",
    "thank you for your application",
    "thank you for your job application",
    "thank you for submitting your application",
    "thank you for submitting your job application",
    "received your application",
];

/// Said of an application named earlier in the sentence.
const ENDINGS: [&str; 8] = [
    "was submitted",
    "was received",
    "was successfully submitted",
    "was successfully received",
    "has been submitted",
    "has been received",
    "has been successfully submitted",
    "has been successfully received",
];

fn confirms(sentence: &str) -> bool {
    let words: Vec<String> = sentence
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect();
    let line = format!(" {} ", words.join(" "));
    let find = |phrase: &str| line.find(&format!(" {phrase} "));
    let at = PHRASES.iter().filter_map(|p| find(p)).min().or_else(|| {
        let application = find("application")?;
        ENDINGS
            .iter()
            .filter_map(|e| find(e))
            .find(|at| *at > application)
    });
    let Some(at) = at else {
        return false;
    };
    let denied = line[..at]
        .split(' ')
        .any(|w| NOT_YET.contains(&w) || w == "cannot" || w.ends_with("n't") || w.ends_with("n’t"));
    let file_only = words.iter().any(|w| w == "resume" || w == "cv")
        && !words.iter().any(|w| w == "application" || w == "applying");
    !denied && !file_only
}

/// Whether the text says the application went through.
pub(crate) fn confirmed(text: &str) -> bool {
    text.split(['\n', '.', '!', '?']).any(confirms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_last_click_is_refused_for_each_reason() {
        let fine = Click {
            last: true,
            answered: 2,
            ..Click::default()
        };
        assert_eq!(decide(fine), Ok(()));
        let with = |change: fn(&mut Click)| {
            let mut click = fine;
            change(&mut click);
            decide(click)
        };
        assert_eq!(with(|c| c.open = true), Err(Refusal::Open));
        assert_eq!(with(|c| c.clicked = true), Err(Refusal::Unconfirmed));
        assert_eq!(with(|c| c.answered = 0), Err(Refusal::NoForm));
        assert_eq!(with(|c| c.review = true), Err(Refusal::Review));
        assert_eq!(
            with(|c| {
                c.review = true;
                c.approved = true;
            }),
            Ok(())
        );
        // An open question blocks every click.
        assert_eq!(
            with(|c| {
                c.open = true;
                c.last = false;
            }),
            Err(Refusal::Open)
        );
    }

    #[test]
    fn submit_and_apply_labels_are_whole_names() {
        for name in [
            "Submit",
            " submit  application → ",
            "Send Application!",
            "Save & Submit",
        ] {
            assert!(submit_label(name), "{name}");
        }
        for name in [
            "Apply",
            "Next",
            "Save and Continue",
            "Submit resume",
            "Review",
        ] {
            assert!(!submit_label(name), "{name}");
        }
        assert!(apply_label("Apply now »"));
        assert!(!apply_label("Apply filters"));
    }

    #[test]
    fn a_completed_sentence_confirms() {
        for text in [
            "Your application was submitted successfully. Thank you for applying.",
            "Your application has successfully been submitted.",
            "Your application for Software Engineer has been received.",
            "Application submitted!",
            "Thank you for applying to Acme",
            "Thank you for your job application",
            "You have successfully submitted your application.",
            "We have received your application.",
        ] {
            assert!(confirmed(text), "{text}");
        }
    }

    #[test]
    fn conditions_denials_and_uploads_do_not_confirm() {
        for text in [
            "Your application was not submitted",
            "Application not submitted: fix the errors",
            "Before you submit, review your application",
            "Once your application is submitted, you cannot edit it.",
            "If your application has been received you get a mail.",
            "Your resume was successfully submitted",
            "Thank you for submitting your resume",
            "Your application hasn't been submitted",
            "You will see Thank you for applying",
            "Date Submitted",
            "Please complete the application",
        ] {
            assert!(!confirmed(text), "{text}");
        }
    }
}
