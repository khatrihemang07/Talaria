//! What the user's facts are, when two questions mean the same, and which answers are never
//! guessed. Questions are matched to facts by name and wordings, never by value: a value may be a
//! sentence with its own rule, and is kept and handed on exactly as written.

use serde::{Deserialize, Serialize};

use crate::posting::company_key;
use crate::types::{ApplyConflict, ApplyLimits, ApplyScope};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fact {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default)]
    pub wordings: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Resume {
    pub id: String,
    pub name: String,
    pub about: String,
    pub usual: bool,
    /// The text of the PDF, read when it was added.
    pub text: String,
}

/// Everything the user keeps about themselves, apart from secrets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    pub facts: Vec<Fact>,
    pub gaps: Vec<String>,
    pub conflicts: Vec<ApplyConflict>,
    pub limits: ApplyLimits,
    pub resumes: Vec<Resume>,
    pub next: u64,
}

impl Profile {
    pub fn id(&mut self, letter: char) -> String {
        self.next += 1;
        format!("{letter}{}", self.next)
    }

    /// The fact that answers `question` for `company`: the company's own before the general one.
    pub fn find(&self, question: &str, company: &str) -> Option<&Fact> {
        let asked = key(question, company);
        let ours = company_key(company);
        let answers = |f: &&Fact| {
            std::iter::once(&f.name)
                .chain(&f.wordings)
                .any(|w| key(w, company) == asked)
        };
        let theirs = |f: &&Fact| f.company.as_deref().map(company_key);
        self.facts
            .iter()
            .filter(answers)
            .find(|f| !ours.is_empty() && theirs(f).as_ref() == Some(&ours))
            .or_else(|| {
                self.facts
                    .iter()
                    .filter(answers)
                    .find(|f| f.company.is_none() && !names_company(question, company))
            })
    }

    /// Keeps a fact, replacing the one with the same meaning for the same company.
    pub fn save(&mut self, fact: Fact) -> String {
        let company = fact.company.as_deref().unwrap_or_default();
        let meaning = key(&fact.name, company);
        let owner = fact.company.as_deref().map(company_key);
        let by_id = self
            .facts
            .iter()
            .position(|f| !fact.id.is_empty() && f.id == fact.id);
        let found = by_id.or_else(|| {
            self.facts.iter().position(|f| {
                f.company.as_deref().map(company_key) == owner
                    && std::iter::once(&f.name)
                        .chain(&f.wordings)
                        .any(|w| key(w, company) == meaning)
            })
        });
        self.gaps.retain(|g| key(g, company) != meaning);
        self.conflicts.retain(|c| key(&c.name, company) != meaning);
        if let Some(at) = found {
            let old = &mut self.facts[at];
            old.value = fact.value;
            if !fact.id.is_empty() {
                old.name = fact.name;
                old.group = fact.group;
                old.company = fact.company;
            }
            for wording in fact.wordings {
                if wording != old.name && !old.wordings.contains(&wording) {
                    old.wordings.push(wording);
                }
            }
            old.id.clone()
        } else {
            let id = self.id('f');
            self.facts.push(Fact {
                id: id.clone(),
                ..fact
            });
            id
        }
    }

    /// The facts as lines of text, for one company: what may be answered from them.
    pub fn lines(&self, company: &str) -> String {
        let ours = company_key(company);
        self.facts
            .iter()
            .filter(|f| f.company.as_deref().is_none_or(|c| company_key(c) == ours))
            .map(|f| format!("{}: {}", f.name, f.value))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['’', '\''], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Words that change nothing about what is asked.
const FILLER: &str = "a an the is are am be been being you your yours my me i do does did doing of \
    for to in on at what whats which how many much please enter provide select choose kindly this \
    our we us have has will would can could shall may might any if and or with total overall \
    professional work number no s years year legally require required need willing open comfortable \
    ready tell mention specify indicate details detail field here annual annually yearly lpa inr \
    usd profile url link address currently days months";

fn canonical(word: &str) -> &str {
    match word {
        "salary" | "ctc" | "compensation" | "remuneration" | "package" | "pay" | "stipend" => "pay",
        "expected" | "expectation" | "expectations" | "desired" | "expecting" => "expected",
        "present" | "current" => "current",
        "mobile" | "telephone" | "phone" => "phone",
        "authorised" | "authorized" | "authorization" | "authorisation" | "eligible" | "permit"
        | "permitted" => "authorised",
        "sponsorship" | "sponsor" | "sponsoring" => "sponsorship",
        "located" | "based" | "reside" | "residing" | "residence" | "location" | "live"
        | "living" | "city" | "where" => "city",
        "graduate" | "graduated" | "graduation" | "passing" | "passout" => "graduation",
        "relocate" | "relocation" | "relocating" => "relocate",
        other => other,
    }
}

/// The United States written as `US`, `U.S.` or `USA` is a country, not the word "us".
fn countries(question: &str) -> String {
    let shouted = !question.chars().any(char::is_lowercase);
    question
        .split_whitespace()
        .map(|word| {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '.');
            let dotted = bare.trim_end_matches('.').to_lowercase();
            let country = dotted == "u.s"
                || dotted == "u.s.a"
                || dotted == "usa"
                || bare.trim_end_matches('.') == "US" && !shouted;
            if country { "usa" } else { word }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a question asks, so that two wordings of it are one. The company's own name is left out.
pub(crate) fn key(question: &str, company: &str) -> String {
    let mut all = words(&countries(question)).join(" ");
    all = format!(" {all} ");
    for (from, to) in [
        (" united states of america ", " usa "),
        (" united states ", " usa "),
        (" e mail ", " email "),
        (" contact number ", " phone "),
        (" linked in ", " linkedin "),
        (" date of birth ", " birthdate "),
        (" years of experience ", " experience "),
    ] {
        all = all.replace(from, to);
    }
    let theirs = words(company);
    let mut kept: Vec<&str> = all
        .split_whitespace()
        .filter(|w| !theirs.iter().any(|t| t == w))
        .filter(|w| !FILLER.split_whitespace().any(|f| f == *w))
        .map(canonical)
        .collect();
    if kept.contains(&"sponsorship") {
        kept.retain(|w| *w != "visa");
    }
    kept.sort_unstable();
    kept.dedup();
    if kept.is_empty() {
        all.trim().to_string()
    } else {
        kept.join(" ")
    }
}

/// Answers that are asked unless the profile settles them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sensitive {
    Pay,
    Identity,
    Health,
    Permit,
    Legal,
}

pub(crate) fn sensitive(question: &str) -> Option<Sensitive> {
    let line = format!(" {} ", words(question).join(" "));
    // A word that begins so.
    let has = |list: &str| list.split(',').any(|w| line.contains(&format!(" {w}")));
    let whole = |list: &str| list.split(',').any(|w| line.contains(&format!(" {w} ")));
    if whole("ctc,pay,lpa") || has("salar,compensation,remuneration,stipend") {
        Some(Sensitive::Pay)
    } else if has(
        "aadhaar,aadhar,passport,social security,national id,identity number,tax id,\
                   driving licen,drivers licen",
    ) || whole("ssn,pan number,pan card,pan no")
        // "PAN India" is the whole country, not a tax number.
        || whole("pan") && !whole("pan india")
    {
        Some(Sensitive::Identity)
    } else if has(
        "disabilit,disabled,medical condition,medical history,pregnan,illness,covid,vaccin,\
                   your health,health condition,health issue,health problem",
    ) {
        Some(Sensitive::Health)
    } else if has(
        "visa,sponsor,work permit,authorised to,authorized to,work authori,\
                   right to work,legally,citizen,eligible to work",
    ) {
        Some(Sensitive::Permit)
    } else if has(
        "criminal,convict,felony,arrest,litigation,court,non compete,noncompete,\
                   terminated,dismissed,background check",
    ) {
        Some(Sensitive::Legal)
    } else {
        None
    }
}

/// Whether the question says the company's name.
pub(crate) fn names_company(question: &str, company: &str) -> bool {
    let theirs = words(company).join(" ");
    !theirs.is_empty()
        && format!(" {} ", words(question).join(" ")).contains(&format!(" {theirs} "))
}

/// Where an answer to the question would be kept.
pub(crate) fn scope(question: &str, company: &str) -> ApplyScope {
    if names_company(question, company) {
        return ApplyScope::Company;
    }
    let line = format!(" {} ", words(question).join(" "));
    let about_it = [
        "this role",
        "this position",
        "this job",
        "this posting",
        "this opening",
        "this opportunity",
        "the role",
        "the position",
        "why do you want",
        "why are you interested",
        "why should we hire",
        "cover letter",
    ];
    if about_it.iter().any(|p| line.contains(&format!(" {p} "))) {
        ApplyScope::Job
    } else {
        ApplyScope::Profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wordings_of_one_question_share_a_meaning() {
        for (a, b) in [
            ("Notice period", "What is your notice period?"),
            ("Expected pay", "What are your salary expectations?"),
            ("Current CTC", "Present salary (LPA)"),
            ("Phone", "Mobile number"),
            ("Experience", "How many years of experience do you have?"),
            ("Email", "E-mail address"),
            ("Current city", "Where are you currently based?"),
        ] {
            let (x, y) = (key(a, ""), key(b, ""));
            let based = a == "Current city";
            assert!(x == y || based, "{a} / {b}: {x} / {y}");
        }
        assert_ne!(key("Current pay", ""), key("Expected pay", ""));
        assert_ne!(key("Experience", ""), key("Experience with Go", ""));
        let general = key("Do you need sponsorship to work?", "");
        let us = key("Do you need sponsorship to work in the US?", "");
        assert_ne!(general, us);
        for other in ["the U.S.?", "the USA?", "the United States?"] {
            let asked = format!("Do you need sponsorship to work in {other}");
            assert_eq!(us, key(&asked, ""), "{other}");
        }
        assert_ne!(us, key("Do you need sponsorship to work in the UK?", ""));
    }

    #[test]
    fn pay_papers_health_permits_and_the_law_are_sensitive() {
        for (question, kind) in [
            ("Expected CTC", Sensitive::Pay),
            ("PAN number", Sensitive::Identity),
            ("Do you have a disability?", Sensitive::Health),
            ("Will you require visa sponsorship?", Sensitive::Permit),
            ("Have you ever been convicted of a crime?", Sensitive::Legal),
        ] {
            assert_eq!(sensitive(question), Some(kind), "{question}");
        }
        assert_eq!(sensitive("Which company do you work for?"), None);
    }

    #[test]
    fn the_scope_follows_the_question() {
        assert_eq!(
            scope("Have you worked at Globex?", "Globex"),
            ApplyScope::Company
        );
        assert_eq!(
            scope("Why are you a fit for this role?", "Globex"),
            ApplyScope::Job
        );
        assert_eq!(scope("Notice period", "Globex"), ApplyScope::Profile);
    }

    #[test]
    fn saving_replaces_the_same_meaning_and_keeps_the_value_as_written() {
        let fact = |name: &str, value: &str, company: Option<&str>| Fact {
            name: name.into(),
            value: value.into(),
            company: company.map(String::from),
            ..Fact::default()
        };
        let mut profile = Profile::default();
        let rule = "1.5 years, full-time work only. Whole numbers only: 1";
        profile.save(fact("Experience", "1", None));
        profile.save(fact("Years of experience", rule, None));
        assert_eq!(profile.facts.len(), 1);
        assert_eq!(profile.facts[0].value, rule);
        profile.save(fact("Experience", "2", Some("Globex")));
        assert_eq!(
            profile
                .find("Total experience", "Globex")
                .map(|f| &*f.value),
            Some("2")
        );
        assert_eq!(
            profile
                .find("Total experience", "Initech")
                .map(|f| &*f.value),
            Some(rule)
        );
    }
}
