//! Which job a mail is about: decided by code, from the record Mail made of it. A job is chosen
//! alone only where nothing else could be meant; anything less is a suggestion the user answers.
//! Nothing is read or written here.

use std::cmp::Reverse;

use crate::types::ApplyHeard;

/// How long after a send a mail that names no job can be its confirmation, in seconds.
const CONFIRMS: i64 = 15 * 60;
/// How far the mail's clock may be behind the send's.
pub(crate) const SLACK: i64 = 120;
/// Said of a job that was applied to a second time, where a mail may speak of either.
const TWICE: &str = "You applied there twice";

/// What a company's name may end in that says nothing of which company it is.
const FORMS: [&str; 22] = [
    "company",
    "co",
    "corp",
    "corporation",
    "and",
    "inc",
    "incorporated",
    "ltd",
    "llc",
    "llp",
    "plc",
    "pvt",
    "private",
    "limited",
    "gmbh",
    "careers",
    "hiring",
    "recruiting",
    "recruitment",
    "talent",
    "team",
    "jobs",
];

/// A job that was sent, or may have been.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)] // Facts of one application, each its own.
pub(crate) struct Sent {
    pub job: i64,
    pub company: String,
    pub title: String,
    pub number: String,
    /// When it was sent; for one with no click of ours, when its link was added.
    pub at: i64,
    /// A last click of ours says when.
    pub clicked: bool,
    /// A mail can be placed on it: it is applied, or may be.
    pub takes: bool,
    /// A mail on it already says more than that it arrived.
    pub answered: bool,
    /// A second application was made for it.
    pub twice: bool,
}

/// What a mail's record says.
#[derive(Debug, Clone, Default)]
pub(crate) struct Mail {
    pub company: String,
    pub title: String,
    pub number: String,
    pub sender: String,
    pub subject: String,
    pub at: i64,
    pub kind: Option<ApplyHeard>,
}

/// What is known of the mail's conversation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Thread {
    #[default]
    New,
    /// A mail of it is on this job; `last` is when the newest placed one came.
    On { job: i64, last: i64 },
    /// The user said it is about none of them.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    Alone(i64),
    Suggest {
        job: i64,
        /// The other jobs it could be.
        others: Vec<i64>,
        why: String,
    },
    Nothing,
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

fn company(name: &str) -> Vec<String> {
    let mut kept = words(name);
    while kept.len() > 1 && kept.last().is_some_and(|w| FORMS.contains(&w.as_str())) {
        kept.pop();
    }
    kept
}

/// A number as compared; one without a digit is none.
fn number(number: &str) -> String {
    let kept = words(number).concat();
    if kept.chars().any(|c| c.is_ascii_digit()) {
        kept
    } else {
        String::new()
    }
}

/// Whether the mail is from the job's company: `Some(true)` by the same name, `Some(false)` by
/// one that may be the same, such as a longer form of it.
fn close(mail: &Mail, job: &Sent) -> Option<bool> {
    let theirs = company(&job.company);
    if theirs.is_empty() {
        return None;
    }
    let said = company(&mail.company);
    if said.is_empty() {
        // Named by nothing but who wrote: never enough to place it alone.
        let inside = |text: &str| words(text).windows(theirs.len()).any(|w| w == theirs);
        return (inside(&mail.sender) || inside(&mail.subject)).then_some(false);
    }
    if said == theirs {
        return Some(true);
    }
    (said.starts_with(&theirs) || theirs.starts_with(&said)).then_some(false)
}

fn after(mail: &Mail, job: &Sent) -> bool {
    mail.at >= job.at - SLACK
}

/// The mail names a title or a number, and the job has another.
fn differs(mail: &Mail, job: &Sent) -> bool {
    let (title, theirs) = (words(&mail.title), words(&job.title));
    let (said, has) = (number(&mail.number), number(&job.number));
    (!title.is_empty() && !theirs.is_empty() && title != theirs)
        || (!said.is_empty() && !has.is_empty() && said != has)
}

fn only<'a>(mut all: impl Iterator<Item = &'a (&'a Sent, bool)>) -> Option<&'a (&'a Sent, bool)> {
    let first = all.next()?;
    all.next().is_none().then_some(first)
}

/// Two jobs of one company, as far as their names tell.
fn same_firm(a: &Sent, b: &Sent) -> bool {
    let (a, b) = (company(&a.company), company(&b.company));
    !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
}

/// Where a mail belongs among the jobs that were sent.
pub(crate) fn decide(mail: &Mail, thread: Thread, sent: &[Sent]) -> Verdict {
    let twice = |id: i64| sent.iter().any(|j| j.job == id && j.twice);
    // After a second application a mail may speak of the first: only the user can tell.
    match choose(mail, thread, sent) {
        Verdict::Alone(job) if twice(job) => {
            if mail.kind.is_none() {
                return Verdict::Nothing;
            }
            let others = sent
                .iter()
                .filter(|j| j.job != job && j.takes && after(mail, j))
                .filter(|j| close(mail, j).is_some())
                .map(|j| j.job)
                .collect();
            Verdict::Suggest {
                job,
                others,
                why: TWICE.into(),
            }
        }
        Verdict::Suggest { job, others, .. } if twice(job) => Verdict::Suggest {
            job,
            others,
            why: TWICE.into(),
        },
        verdict => verdict,
    }
}

/// As if no job had been applied to twice.
fn choose(mail: &Mail, thread: Thread, sent: &[Sent]) -> Verdict {
    // Every job at the mail's company, whenever it was sent.
    let mut there: Vec<(&Sent, bool)> = sent
        .iter()
        .filter_map(|job| close(mail, job).map(|same| (job, same)))
        .collect();
    let may = |job: &Sent, same: bool| same && job.takes && after(mail, job);

    let said = number(&mail.number);
    if !said.is_empty()
        && let Some((job, same)) = only(there.iter().filter(|(j, _)| number(&j.number) == said))
        && may(job, *same)
    {
        return Verdict::Alone(job.job);
    }
    let title = words(&mail.title);
    if !title.is_empty()
        && let Some((job, same)) = only(there.iter().filter(|(j, _)| words(&j.title) == title))
        && may(job, *same)
        && !differs(mail, job)
    {
        return Verdict::Alone(job.job);
    }
    match thread {
        Thread::On { job: on, last } => {
            let named = !company(&mail.company).is_empty();
            let held = sent
                .iter()
                .find(|j| j.job == on)
                .filter(|j| !named || close(mail, j).is_some());
            if let Some(job) = held {
                let same_job = (!said.is_empty() && number(&job.number) == said)
                    || (!title.is_empty() && words(&job.title) == title);
                // Another send there since: the conversation may now be about that one.
                let since = sent
                    .iter()
                    .any(|o| o.job != job.job && o.at > last && same_firm(o, job));
                if job.takes && after(mail, job) && !differs(mail, job) && (same_job || !since) {
                    return Verdict::Alone(job.job);
                }
                if !there.iter().any(|(j, _)| j.job == on) {
                    there.push((job, true));
                }
            }
            // A conversation that could not place it alone leaves it to the user.
            return suggest(mail, &there);
        }
        Thread::Refused => return Verdict::Nothing,
        Thread::New => {}
    }
    if mail.kind == Some(ApplyHeard::Received)
        && let Some((job, same)) = only(there.iter())
        && may(job, *same)
        && job.clicked
        && mail.at - job.at <= CONFIRMS
        // A job's number is often its page's own: with the title and the minute right, another in
        // the mail is the company's name for the same one.
        && (!differs(mail, job) || !title.is_empty() && words(&job.title) == title)
    {
        return Verdict::Alone(job.job);
    }
    suggest(mail, &there)
}

fn suggest(mail: &Mail, there: &[(&Sent, bool)]) -> Verdict {
    // One that says nothing of where the application stands changes nothing: no need to ask.
    if mail.kind.is_none() {
        return Verdict::Nothing;
    }
    let (said, title) = (number(&mail.number), words(&mail.title));
    let mut could: Vec<&(&Sent, bool)> = there
        .iter()
        .filter(|(j, _)| j.takes && after(mail, j))
        .collect();
    could.sort_by_key(|(j, same)| {
        Reverse((
            !said.is_empty() && number(&j.number) == said,
            !title.is_empty() && words(&j.title) == title,
            *same,
            !j.answered,
            j.at,
            j.job,
        ))
    });
    let Some(&&(best, same)) = could.first() else {
        return Verdict::Nothing;
    };
    let name = &best.company;
    let count = could.len();
    let titled = could.iter().filter(|(j, _)| words(&j.title) == title);
    let why = if !same && !company(&mail.company).is_empty() {
        format!("The mail names {}, which may be {name}.", mail.company)
    } else if !title.is_empty() && titled.clone().next().is_none() {
        format!(
            "It speaks of “{}”, which is not a title you applied to at {name}.",
            mail.title
        )
    } else if !title.is_empty() && titled.count() > 1 {
        format!("You applied to “{}” at {name} more than once.", mail.title)
    } else if count == 1 {
        format!("The mail names no job, and this is your one application at {name}.")
    } else if !best.answered && could.iter().filter(|(j, _)| !j.answered).count() == 1 {
        format!(
            "The mail names no job. Of your {count} applications at {name}, only this one has had \
             no answer."
        )
    } else {
        format!(
            "The mail names no job, and you sent {count} applications to {name}. This is the \
             latest."
        )
    };
    Verdict::Suggest {
        job: best.job,
        others: could.iter().skip(1).map(|(j, _)| j.job).collect(),
        why,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SENT: i64 = 1_798_000_000;
    const DAY: i64 = 86_400;

    fn job(job: i64, company: &str, title: &str) -> Sent {
        Sent {
            job,
            company: company.into(),
            title: title.into(),
            number: String::new(),
            at: SENT,
            clicked: true,
            takes: true,
            answered: false,
            twice: false,
        }
    }

    fn mail(company: &str, kind: ApplyHeard, later: i64) -> Mail {
        Mail {
            company: company.into(),
            sender: format!("{company} Careers"),
            subject: "Your application".into(),
            at: SENT + later,
            kind: Some(kind),
            ..Mail::default()
        }
    }

    fn three() -> Vec<Sent> {
        vec![
            job(1, "Oakline", "Backend Engineer"),
            job(2, "Oakline", "Data Analyst"),
            job(3, "Oakline", "Platform Engineer"),
        ]
    }

    fn suggested(verdict: &Verdict) -> (i64, Vec<i64>, &str) {
        match verdict {
            Verdict::Suggest { job, others, why } => (*job, others.clone(), why),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_confirmation_in_minutes_of_the_only_send_is_placed_alone() {
        let one = [job(1, "Oakline", "Backend Engineer")];
        let received = mail("Oakline", ApplyHeard::Received, 180);
        assert_eq!(decide(&received, Thread::New, &one), Verdict::Alone(1));
        // Sixteen minutes on, or a rejection in three, is only suggested.
        let late = mail("Oakline", ApplyHeard::Received, 16 * 60);
        assert_eq!(suggested(&decide(&late, Thread::New, &one)).0, 1);
        let rejected = mail("Oakline", ApplyHeard::Rejected, 180);
        assert_eq!(suggested(&decide(&rejected, Thread::New, &one)).0, 1);
        // A send we never saw says nothing of when.
        let by_hand = [Sent {
            clicked: false,
            ..one[0].clone()
        }];
        assert_eq!(suggested(&decide(&received, Thread::New, &by_hand)).0, 1);
    }

    #[test]
    fn a_rejection_that_names_no_job_of_three_is_only_suggested() {
        let mut jobs = three();
        jobs[0].answered = true;
        jobs[2].answered = true;
        let verdict = decide(
            &mail("Oakline", ApplyHeard::Rejected, 3 * DAY),
            Thread::New,
            &jobs,
        );
        let (job, mut others, why) = suggested(&verdict);
        others.sort_unstable();
        assert_eq!((job, others), (2, vec![1, 3]));
        assert_eq!(
            why,
            "The mail names no job. Of your 3 applications at Oakline, only this one has had no \
             answer."
        );
    }

    #[test]
    fn its_title_places_it_when_one_job_there_has_it_and_no_other() {
        let mut titled = mail("Oakline", ApplyHeard::Rejected, DAY);
        titled.title = "data  analyst".into();
        assert_eq!(decide(&titled, Thread::New, &three()), Verdict::Alone(2));
        let mut twice = three();
        twice.push(job(4, "Oakline", "Data Analyst"));
        let verdict = decide(&titled, Thread::New, &twice);
        assert_eq!(
            suggested(&verdict).2,
            "You applied to “data  analyst” at Oakline more than once."
        );
        // The same title under a longer form of the name counts against it too.
        let mut longer = three();
        longer.push(job(4, "Oakline Labs", "Data Analyst"));
        assert_eq!(suggested(&decide(&titled, Thread::New, &longer)).0, 2);
    }

    /// A career site's address often holds a number of its own, not the one the company uses.
    #[test]
    fn a_confirmation_in_minutes_with_the_title_is_placed_whatever_number_it_gives() {
        let one = Sent {
            number: "1448438800".into(),
            ..job(1, "Oakline", "Data Analyst")
        };
        let named = |title: &str, after: i64| Mail {
            title: title.into(),
            number: "114922".into(),
            ..mail("Oakline", ApplyHeard::Received, after)
        };
        let alone =
            |mail: &Mail, sent: &[Sent]| decide(mail, Thread::New, sent) == Verdict::Alone(1);
        let sent = [one.clone()];
        assert!(alone(&named("Data Analyst", 3), &sent));
        // Another title, much later, or with a second application there, it is asked about.
        assert!(!alone(&named("Data Engineer", 3), &sent));
        assert!(!alone(&named("Data Analyst", DAY), &sent));
        let two = [one, job(2, "Oakline", "Data Analyst")];
        assert!(!alone(&named("Data Analyst", 3), &two));
    }

    #[test]
    fn its_number_at_that_company_places_it_and_another_company_never() {
        let mut jobs = three();
        jobs[2].number = "R-20931".into();
        jobs.push(Sent {
            number: "R-20931".into(),
            ..job(9, "Fernhill", "Engineer")
        });
        let mut numbered = mail("Oakline", ApplyHeard::Asks, DAY);
        numbered.number = "r20931".into();
        assert_eq!(decide(&numbered, Thread::New, &jobs), Verdict::Alone(3));
        // A number that is another than the job's keeps its title from placing it alone.
        numbered.number = "R-1".into();
        numbered.title = "Platform Engineer".into();
        assert_eq!(suggested(&decide(&numbered, Thread::New, &jobs)).0, 3);
    }

    #[test]
    fn a_placed_conversation_places_its_later_mails() {
        let later = mail("Oakline", ApplyHeard::Interview, 5 * DAY);
        assert_eq!(
            decide(
                &later,
                Thread::On {
                    job: 1,
                    last: SENT + 60
                },
                &three()
            ),
            Verdict::Alone(1)
        );
        assert_eq!(decide(&later, Thread::Refused, &three()), Verdict::Nothing);
        // But not over to another company's mail.
        let other = mail("Fernhill", ApplyHeard::Interview, 5 * DAY);
        assert_eq!(
            decide(
                &other,
                Thread::On {
                    job: 1,
                    last: SENT + 60
                },
                &three()
            ),
            Verdict::Nothing
        );
    }

    #[test]
    fn nothing_is_guessed_across_companies_or_from_before_the_application() {
        let other = mail("Fernhill", ApplyHeard::Rejected, DAY);
        assert_eq!(decide(&other, Thread::New, &three()), Verdict::Nothing);
        // A company's name inside another company's mail.
        let mut inside = other.clone();
        inside.subject = "Fernhill, for people from Oakline".into();
        assert_eq!(decide(&inside, Thread::New, &three()), Verdict::Nothing);
        let older = mail("Oakline", ApplyHeard::Rejected, -DAY);
        assert_eq!(decide(&older, Thread::New, &three()), Verdict::Nothing);
        assert_eq!(
            decide(
                &older,
                Thread::On {
                    job: 1,
                    last: SENT + 60
                },
                &three()
            ),
            Verdict::Nothing
        );
    }

    #[test]
    fn one_company_under_two_names() {
        let legal = [job(1, "Oakline Private Limited", "Backend Engineer")];
        let received = mail("Oakline", ApplyHeard::Received, 60);
        assert_eq!(decide(&received, Thread::New, &legal), Verdict::Alone(1));
        // The mail's name may carry the form, and it may be written several ways.
        let plain = [job(1, "Oakline", "Backend Engineer")];
        for name in [
            "Oakline & Company",
            "Oakline & Co.",
            "Oakline and Co",
            "Oakline Corp.",
        ] {
            let received = mail(name, ApplyHeard::Received, 60);
            assert_eq!(
                decide(&received, Thread::New, &plain),
                Verdict::Alone(1),
                "{name}"
            );
        }
        let longer = [job(1, "Oakline Software Labs", "Backend Engineer")];
        let verdict = decide(&received, Thread::New, &longer);
        assert_eq!(
            suggested(&verdict).2,
            "The mail names Oakline, which may be Oakline Software Labs."
        );
    }

    #[test]
    fn a_job_still_running_is_counted_and_takes_nothing() {
        let mut jobs = vec![job(1, "Oakline", "Backend Engineer")];
        jobs.push(Sent {
            takes: false,
            at: SENT + DAY,
            ..job(2, "Oakline", "Data Analyst")
        });
        let received = mail("Oakline", ApplyHeard::Received, DAY + 60);
        assert_eq!(suggested(&decide(&received, Thread::New, &jobs)).0, 1);
    }

    #[test]
    fn after_a_second_application_nothing_is_placed_alone_on_a_job() {
        let mut one = vec![job(1, "Oakline", "Backend Engineer")];
        one[0].twice = true;
        one[0].number = "R-7".into();
        let received = mail("Oakline", ApplyHeard::Received, 60);
        let mut titled = received.clone();
        titled.title = "Backend Engineer".into();
        let mut numbered = received.clone();
        numbered.number = "R-7".into();
        for (mail, thread) in [
            (&received, Thread::New),
            (&titled, Thread::New),
            (&numbered, Thread::New),
            (
                &received,
                Thread::On {
                    job: 1,
                    last: SENT + 30,
                },
            ),
        ] {
            let verdict = decide(mail, thread, &one);
            let (job, _, why) = suggested(&verdict);
            assert_eq!((job, why), (1, "You applied there twice"));
        }
    }

    #[test]
    fn a_conversation_does_not_carry_a_mail_past_a_later_send_there() {
        // Sent to one, whose mail is placed; then to another; then the same words again.
        let mut jobs = vec![job(1, "Oakline", "Backend Engineer")];
        jobs.push(Sent {
            at: SENT + DAY,
            ..job(2, "Oakline", "Data Analyst")
        });
        let thread = Thread::On {
            job: 1,
            last: SENT + 180,
        };
        let again = mail("Oakline", ApplyHeard::Received, DAY + 60);
        assert!(matches!(
            decide(&again, thread, &jobs),
            Verdict::Suggest { .. }
        ));
        // Unless it names the conversation's job.
        let mut named = again.clone();
        named.title = "Backend Engineer".into();
        assert_eq!(decide(&named, thread, &jobs), Verdict::Alone(1));
    }

    #[test]
    fn a_conversation_does_not_carry_a_mail_that_names_something_else() {
        let one = [job(1, "Oakline", "Backend Engineer")];
        let thread = Thread::On {
            job: 1,
            last: SENT + 180,
        };
        let mut other = mail("Oakline", ApplyHeard::Interview, 2 * DAY);
        other.title = "Designer".into();
        assert_eq!(suggested(&decide(&other, thread, &one)).0, 1);
    }

    #[test]
    fn a_mail_that_says_nothing_of_the_application_asks_nothing() {
        let mut note = mail("Oakline", ApplyHeard::Received, DAY);
        note.kind = None;
        assert_eq!(decide(&note, Thread::New, &three()), Verdict::Nothing);
    }
}
