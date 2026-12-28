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

/// A label about a code or an address to check sends no application.
const ABOUT_CHECKING: [&str; 7] = [
    "code",
    "otp",
    "link",
    "email",
    "mail",
    "verification",
    "verify",
];

/// Whether a button's name says it sends: it begins with submit or send.
pub(crate) fn submit_label(name: &str) -> bool {
    let name = label(name);
    let checks = name
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| ABOUT_CHECKING.contains(&w));
    let sends = name.starts_with("submit")
        || name.starts_with("send")
        || [
            "save and submit",
            "save & submit",
            "complete application",
            "finish application",
        ]
        .contains(&name.as_str());
    sends && !checks
}

/// An Apply button opens the form on a posting, and sends it once there are answers.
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

/// A button that signs in with Google. "Apply with Google" is another thing.
pub(crate) fn google_label(name: &str) -> bool {
    let name = label(name);
    [
        "sign in with google",
        "sign up with google",
        "log in with google",
        "login with google",
        "continue with google",
    ]
    .iter()
    .any(|start| name.starts_with(start))
}

/// Whether what is answered on a page only signs in, so that it is no answer of an application.
/// It asks for a password or offers Google, and is plainly no form: a file to give, more than
/// four boxes (two with Google alone), or a button that finishes, applies or sends. A bare Submit
/// may sign in, but only where there is a password. When in doubt the answers count, since a last
/// click too many is better than one missed.
pub(crate) fn only_signs_in(
    password: bool,
    google: bool,
    file: bool,
    fields: usize,
    buttons: &[String],
) -> bool {
    (password || google)
        && !file
        && fields <= if password { 4 } else { 2 }
        && !buttons.iter().any(|b| {
            finishing_label(b)
                || label(b).starts_with("apply")
                || submit_label(b) && (!password || label(b) != "submit")
        })
}

/// Buttons that end a form that has been filled.
fn finishing_label(name: &str) -> bool {
    [
        "finish",
        "confirm",
        "complete",
        "done",
        "place application",
        "place my application",
    ]
    .contains(&label(name).as_str())
}

/// Whether a click on a button of this name is a last click, whatever the agent says.
/// `this_attempt` when it has given an answer, `ever` when the job has one.
pub(crate) fn last_label(name: &str, this_attempt: bool, ever: bool) -> bool {
    submit_label(name) || this_attempt && apply_label(name) || ever && finishing_label(name)
}

/// Whether these are the buttons of a form's last step, where no box may be left: one that sends,
/// beside one that goes back into the form. A page that only lists jobs has no such pair.
pub(crate) fn last_look(buttons: &[String]) -> bool {
    const BACK: [&str; 6] = [
        "back",
        "previous",
        "go back",
        "edit",
        "edit details",
        "edit application",
    ];
    buttons.iter().any(|b| submit_label(b) || apply_label(b))
        && buttons.iter().any(|b| BACK.contains(&label(b).as_str()))
}

/// Whether a button plainly belongs to a form that is not finished. "Apply" is left out: a page
/// that confirms often offers other jobs.
pub(crate) fn goes_on(name: &str) -> bool {
    [
        "submit",
        "submit application",
        "send application",
        "send",
        "next",
        "next step",
        "continue",
        "save and continue",
        "save & continue",
        "review",
        "review application",
        "verify",
        "sign in",
        "log in",
        "create account",
        "register",
    ]
    .contains(&label(name).as_str())
}

/// Words near a button that sent nothing.
const ERRORS: [&str; 12] = [
    "required",
    "invalid",
    "error",
    "errors",
    "must",
    "please",
    "missing",
    "select",
    "enter",
    "incorrect",
    "fix",
    "failed",
];

/// Whether an error is worded on the lines that hold `words`, or next to them.
pub(crate) fn error_near(page: &str, words: &str) -> bool {
    let plain = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let lines: Vec<String> = page.lines().map(plain).collect();
    let words = plain(words);
    let named = |line: &String| {
        line.split(|c: char| !c.is_alphanumeric())
            .any(|w| ERRORS.contains(&w))
    };
    let holds =
        |line: &String| line.contains(&words) || !line.is_empty() && words.contains(line.as_str());
    (0..lines.len()).filter(|i| holds(&lines[*i])).any(|i| {
        lines[i.saturating_sub(1)..lines.len().min(i + 2)]
            .iter()
            .any(named)
    })
}

/// Before the words, these make a sentence a condition, a promise or a denial.
const NOT_YET: [&str; 9] = [
    "once", "until", "unless", "if", "when", "after", "before", "will", "not",
];

/// Whole phrases that say it happened.
const PHRASES: [&str; 22] = [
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
    "application sent",
    "application has been sent",
    "submission has been received",
    "profile submission completed",
    "thank you for submitting your profile",
    "you have successfully applied",
    "you've successfully applied",
    "you have applied",
];

/// Said of an application named earlier in the sentence.
const ENDINGS: [&str; 10] = [
    "was sent",
    "has been sent",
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
    // "Jobs you have applied for" is a list's name.
    let listed = line[at..].starts_with(" you have applied")
        && words
            .iter()
            .any(|w| ["jobs", "positions", "roles", "filter", "filters"].contains(&w.as_str()));
    !denied && !file_only && !listed
}

/// The sentences of a text that say the application went through, as written.
pub(crate) fn confirmations(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '.', '!', '?'])
        .map(str::trim)
        .filter(|sentence| confirms(sentence))
}

const ALREADY: [&str; 4] = [
    "you have already applied",
    "you've already applied",
    "you already applied",
    "we have already received your application",
];

/// The sentences that say the user has applied, without a condition or a denial before it.
pub(crate) fn applied_already(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '.', '!', '?'])
        .map(str::trim)
        .filter(|sentence| {
            let line = sentence.to_lowercase();
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            ALREADY.iter().any(|phrase| {
                line.find(phrase).is_some_and(|at| {
                    !line[..at]
                        .split(' ')
                        .any(|w| NOT_YET.contains(&w) || w == "cannot" || w.ends_with("n't"))
                })
            })
        })
}

/// Whether the text says the application went through.
pub(crate) fn confirmed(text: &str) -> bool {
    confirmations(text).next().is_some()
}

const CLOSED: [&str; 8] = [
    "no longer accepting",
    "no longer available",
    "no longer open",
    "not accepting applications",
    "applications are closed",
    "is now closed",
    "job is closed",
    "position is closed",
];

/// Words that close a posting only in a sentence that speaks of the job: codes and sessions
/// expire too, and forms get filled.
const CLOSED_IF_THE_JOB: [&str; 2] = ["has been filled", "has expired"];

const THE_JOB: [&str; 11] = [
    "job",
    "jobs",
    "position",
    "positions",
    "posting",
    "role",
    "vacancy",
    "opening",
    "requisition",
    "application",
    "applications",
];

/// With one of these before them they say what will be, not what is.
const NOT_SO_YET: [&str; 6] = ["until", "once", "when", "if", "unless", "after"];

const APPLIED_BEFORE: [&str; 3] = [
    "already applied",
    "already submitted",
    "already received your application",
];

/// Whether a page says, in words of its own, why nothing more can be sent there.
pub(crate) fn says_closed(page: &str) -> bool {
    holds(page, &CLOSED) || closed_sentence(page).is_some()
}

/// Whether one sentence says that the job is over.
fn closes(sentence: &str) -> bool {
    if holds(sentence, &CLOSED) {
        return true;
    }
    let line = sentence.to_lowercase();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = |text: &str, any: &[&str]| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|word| any.contains(&word))
    };
    words(&line, &THE_JOB)
        && CLOSED_IF_THE_JOB.iter().any(|phrase| {
            line.find(phrase)
                .is_some_and(|at| !words(&line[..at], &NOT_SO_YET))
        })
}

pub(crate) fn says_applied_before(page: &str) -> bool {
    holds(page, &APPLIED_BEFORE)
}

/// The sentence that says it is closed, as written.
pub(crate) fn closed_sentence(page: &str) -> Option<&str> {
    sentences(page).find(|s| closes(s))
}

/// The sentence that says it was applied to before, as written.
pub(crate) fn applied_before_sentence(page: &str) -> Option<&str> {
    sentence(page, &APPLIED_BEFORE)
}

fn sentences(page: &str) -> impl Iterator<Item = &str> {
    page.split(['\n', '.', '!', '?']).map(str::trim)
}

fn sentence<'a>(page: &'a str, phrases: &[&str]) -> Option<&'a str> {
    sentences(page).find(|s| holds(s, phrases))
}

fn holds(page: &str, phrases: &[&str]) -> bool {
    let page = page
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    phrases.iter().any(|p| page.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_expired_or_was_filled_closes_only_a_job() {
        for page in [
            "Sorry, this job has expired.",
            "This position has been filled. Thank you",
            "The requisition has expired",
            "Applications for this vacancy are over: it has been filled",
        ] {
            assert!(says_closed(page), "{page}");
            assert!(closed_sentence(page).is_some(), "{page}");
        }
        for page in [
            "Your code has expired. Request a new one",
            "Your session has expired",
            "The role is open until the position has been filled.",
            "We stop reading applications once the job has been filled",
            "Your code has expired. See the job below",
            "The form has been filled",
        ] {
            assert!(!says_closed(page), "{page}");
            assert_eq!(closed_sentence(page), None, "{page}");
        }
    }

    #[test]
    fn a_page_only_signs_in_when_nothing_on_it_applies() {
        let signs_in = |password, google, buttons: &[&str]| {
            let buttons: Vec<String> = buttons.iter().map(|b| (*b).into()).collect();
            only_signs_in(password, google, false, 2, &buttons)
        };
        assert!(signs_in(true, false, &["Sign in"]));
        assert!(signs_in(true, false, &["Submit"]));
        assert!(signs_in(false, true, &["Next", "Continue with Google"]));
        for buttons in [["Apply"], ["Submit application"], ["Send"]] {
            assert!(!signs_in(true, true, &buttons), "{buttons:?}");
        }
        assert!(!signs_in(false, true, &["Submit"]));
        // A button that finishes, or that begins with apply, is a form's.
        for button in [
            "Finish",
            "Confirm",
            "Complete",
            "Done",
            "Place application",
            "Apply for Data Analyst",
            "Apply with Google",
        ] {
            assert!(!signs_in(true, true, &[button]), "{button}");
        }
        // Google alone, with no password box, has next to nothing to fill.
        let google_with = |fields| only_signs_in(false, true, false, fields, &[]);
        assert!(google_with(2));
        assert!(!google_with(3));
        assert!(only_signs_in(true, true, false, 4, &[]));
        assert!(!signs_in(false, false, &["Next"]));
    }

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
    fn only_a_forms_own_buttons_say_it_goes_on() {
        assert!(
            goes_on("Send")
                && goes_on("Submit")
                && goes_on("Save and Continue")
                && goes_on("Next →")
        );
        for name in ["Send feedback", "Apply", "Easy Apply", "Search", "Done"] {
            assert!(!goes_on(name), "{name}");
        }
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
            "Send OTP",
            "Submit code",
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
            "Profile Submission Completed!",
            "Thank you for submitting your profile to Engineer position",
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
            "Once profile submission completed, you get a mail",
            "Complete your profile",
        ] {
            assert!(!confirmed(text), "{text}");
        }
    }
}
