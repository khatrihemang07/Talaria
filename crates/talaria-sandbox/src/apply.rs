//! Sample job applications.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::{Type, Types};
use talaria_core::{
    AppError, Bar, BarSegment, Change, Figure, FigureLink, HomeContribution, ItemRef, Manifest,
    Module, ModuleContext, PrerequisiteDef, Timed, WaitingItem,
};

use crate::support::{self, Journal, choice, line, setting};

pub const QUERIES: &[(&str, &str, &str)] = &[
    ("list", "ApplyListInput", "ApplyList"),
    ("detail", "ApplyIdInput", "ApplicationDetail"),
];
pub const ACTS: &[(&str, &str)] = &[
    ("approve", "ApproveInput"),
    ("skip", "ApplyIdInput"),
    ("find", "FindInput"),
];

pub fn types(types: Types) -> Types {
    types
        .register::<ApplyListInput>()
        .register::<ApplyList>()
        .register::<ApplyIdInput>()
        .register::<ApplicationDetail>()
        .register::<ApproveInput>()
        .register::<FindInput>()
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
enum Status {
    NeedsApproval,
    Interview,
    InReview,
    Applied,
    Skipped,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct ApplyListInput {
    #[specta(optional)]
    status: Option<Status>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct ApplyList {
    sent: u32,
    interview: u32,
    in_review: u32,
    applied: u32,
    applications: Vec<Application>,
}

#[derive(Serialize, Type)]
struct Application {
    id: String,
    role: String,
    company: String,
    place: String,
    status: Status,
    at: String,
}

#[derive(Serialize, Type)]
struct ApplicationDetail {
    id: String,
    role: String,
    company: String,
    place: String,
    status: Status,
    at: String,
    r#match: Vec<String>,
    gap: Option<String>,
    note: Option<String>,
    resume: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct ApplyIdInput {
    id: String,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct ApproveInput {
    id: String,
    /// The cover note, when edited.
    #[specta(optional)]
    note: Option<String>,
}

#[derive(Deserialize, Type)]
#[serde(deny_unknown_fields)]
struct FindInput {
    role: String,
}

#[derive(Clone)]
struct Item {
    id: &'static str,
    role: &'static str,
    company: &'static str,
    place: &'static str,
    status: Status,
    at: &'static str,
    note: Option<String>,
}

impl Item {
    fn row(&self) -> Application {
        Application {
            id: self.id.into(),
            role: self.role.into(),
            company: self.company.into(),
            place: self.place.into(),
            status: self.status,
            at: self.at.into(),
        }
    }
}

/// What the one prepared application says about itself.
const PREPARED: &str = "a1";
const MATCH: [&str; 3] = [
    "Five years building web products",
    "Has led small teams",
    "Overlaps with your preferred hours",
];
const GAP: &str = "Asks for Go, which is not on your resume";
const NOTE: &str = "I like building products from the first sketch to the support inbox, and Northwind gives engineers that whole span. In my last role I led a team of three through a rebuild that halved our response times.";

enum Before {
    Item(Box<Item>),
    Search(u32),
}

pub struct Apply {
    ctx: Option<ModuleContext>,
    applications: Vec<Item>,
    searches: Vec<u32>,
    journal: Journal<Before>,
}

impl Default for Apply {
    fn default() -> Self {
        let mut journal = Journal::new("apply");
        journal.seed(
            "2026-12-23",
            "23 Dec",
            "Applied",
            "UI Engineer at Pinecrest",
            "a6",
        );
        journal.seed(
            "2026-12-18",
            "18 Dec",
            "Interview",
            "Frontend Engineer at Fieldnote",
            "a2",
        );
        Self {
            ctx: None,
            applications: samples(),
            searches: Vec::new(),
            journal,
        }
    }
}

impl Apply {
    fn count(&self, status: Status) -> u32 {
        let n = self
            .applications
            .iter()
            .filter(|a| a.status == status)
            .count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    fn sent(&self) -> u32 {
        [Status::Interview, Status::InReview, Status::Applied]
            .map(|s| self.count(s))
            .iter()
            .sum()
    }

    fn find(&mut self, id: &str) -> Result<&mut Item, AppError> {
        self.applications
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| AppError::not_found("That application is not here any more."))
    }

    fn figure(&self) -> Figure {
        let segments = [
            (Status::Interview, "interview"),
            (Status::InReview, "in review"),
            (Status::Applied, "waiting"),
        ]
        .map(|(status, label)| {
            let n = self.count(status);
            BarSegment {
                label: label.into(),
                value: f64::from(n),
                display: n.to_string(),
            }
        });
        Figure {
            value: self.sent().to_string(),
            unit: "sent".into(),
            detail: None,
            bar: Some(Bar {
                segments: segments.into(),
                total: f64::from(self.sent()),
            }),
            link: self
                .applications
                .iter()
                .find(|a| a.status == Status::Interview)
                .map(|a| FigureLink {
                    label: format!("{} wants to meet", a.company),
                    item: ItemRef::new("apply", a.id),
                }),
        }
    }

    fn detail(&self, id: &str) -> Result<ApplicationDetail, AppError> {
        let a = self
            .applications
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| AppError::not_found("That application is not here any more."))?;
        let prepared = a.id == PREPARED;
        Ok(ApplicationDetail {
            id: a.id.into(),
            role: a.role.into(),
            company: a.company.into(),
            place: a.place.into(),
            status: a.status,
            at: a.at.into(),
            r#match: if prepared {
                MATCH.map(Into::into).into()
            } else {
                Vec::new()
            },
            gap: prepared.then(|| GAP.into()),
            note: a.note.clone(),
            resume: support::text_setting(self.ctx.as_ref(), "resume"),
        })
    }

    /// Approves (with the note as edited) or skips an application awaiting approval.
    fn decide(&mut self, id: &str, to: Status, note: Option<String>) -> Result<Change, AppError> {
        let a = self.find(id)?;
        if a.status != Status::NeedsApproval {
            return Err(AppError::validation(
                "That application is not waiting for approval.",
            ));
        }
        let before = Before::Item(Box::new(a.clone()));
        a.status = to;
        let (role, company) = (a.role, a.company);
        let (message, title) = if to == Status::Applied {
            a.at = "Today";
            a.note = note.or_else(|| a.note.take());
            (
                format!("Approved. Application to {company} queued to send."),
                "Applied",
            )
        } else {
            (format!("Skipped {company}."), "Skipped")
        };
        Ok(self.journal.record(
            before,
            message,
            title,
            format!("{role} at {company}"),
            Some(id),
        ))
    }

    fn search(&mut self, role: &str) -> Result<Change, AppError> {
        let role = role.trim();
        if role.is_empty() {
            return Err(AppError::validation("Describe the role you want."));
        }
        let number = self.searches.last().map_or(1, |n| n + 1);
        self.searches.push(number);
        Ok(self.journal.record(
            Before::Search(number),
            format!("Looking for “{role}”. Matches will appear under waiting on Home."),
            "Search saved",
            role.into(),
            None,
        ))
    }
}

impl Module for Apply {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "apply",
            name: "Auto Apply",
            description: "Finds matching roles and prepares applications for your approval",
            prerequisites: vec![PrerequisiteDef {
                id: "ai_connection",
                label: "An AI connection",
            }],
            settings: vec![
                setting(
                    "role",
                    "Role preferences",
                    None,
                    line("Product engineering, remote or hybrid", false),
                ),
                setting(
                    "resume",
                    "Resume used",
                    None,
                    choice(
                        "Product engineering",
                        &[
                            ("General", "General"),
                            ("Product engineering", "Product engineering"),
                        ],
                    ),
                ),
            ],
        }
    }

    fn start(&mut self, ctx: ModuleContext) -> Result<(), AppError> {
        if support::fresh_folder(&ctx)? {
            *self = Self::default();
        }
        self.ctx = Some(ctx);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        Ok(())
    }

    fn home(&self) -> Result<HomeContribution, AppError> {
        Ok(HomeContribution {
            waiting: self
                .applications
                .iter()
                .filter(|a| a.status == Status::NeedsApproval)
                .map(|a| Timed {
                    at: "2026-12-26T08:20".into(),
                    value: WaitingItem {
                        item: ItemRef::new("apply", a.id),
                        title: "Approve application".into(),
                        subtitle: format!("{} at {}", a.role, a.company),
                        since: "2 h".into(),
                        action: "Approve".into(),
                        quick_act: None,
                    },
                })
                .collect(),
            figures: vec![self.figure()],
            activity: self.journal.activity(),
            ..HomeContribution::default()
        })
    }

    fn query(&self, name: &str, value: Value) -> Result<Value, AppError> {
        match name {
            "list" => {
                let ApplyListInput { status } = support::input(value)?;
                support::output(ApplyList {
                    sent: self.sent(),
                    interview: self.count(Status::Interview),
                    in_review: self.count(Status::InReview),
                    applied: self.count(Status::Applied),
                    applications: self
                        .applications
                        .iter()
                        .filter(|a| status.is_none_or(|s| a.status == s))
                        .map(Item::row)
                        .collect(),
                })
            }
            "detail" => support::output(self.detail(&support::input::<ApplyIdInput>(value)?.id)?),
            _ => Err(AppError::not_found(format!(
                "Auto Apply has nothing called {name}."
            ))),
        }
    }

    fn act(&mut self, name: &str, value: Value) -> Result<Change, AppError> {
        match name {
            "approve" => {
                let ApproveInput { id, note } = support::input(value)?;
                self.decide(&id, Status::Applied, note)
            }
            "skip" => {
                let ApplyIdInput { id } = support::input(value)?;
                self.decide(&id, Status::Skipped, None)
            }
            "find" => self.search(&support::input::<FindInput>(value)?.role),
            _ => Err(AppError::not_found(format!("Auto Apply cannot {name}."))),
        }
    }

    fn undo(&mut self, token: &str) -> Result<Change, AppError> {
        match self.journal.take(token)? {
            Before::Item(before) => {
                let id = before.id;
                *self.find(id)? = *before;
            }
            Before::Search(number) => self.searches.retain(|n| *n != number),
        }
        Ok(support::undone())
    }
}

#[allow(clippy::too_many_lines)] // One fixture per line, spread out by rustfmt.
fn samples() -> Vec<Item> {
    use Status::{Applied, InReview, Interview, NeedsApproval};
    [
        (
            "a1",
            "Product Engineer",
            "Northwind",
            "Remote",
            NeedsApproval,
            "08:20",
        ),
        (
            "a2",
            "Frontend Engineer",
            "Fieldnote",
            "Hybrid",
            Interview,
            "18 Dec",
        ),
        (
            "a3",
            "Software Engineer",
            "Marlow Systems",
            "Remote",
            InReview,
            "17 Dec",
        ),
        (
            "a4",
            "Product Engineer",
            "Oakline",
            "On site",
            InReview,
            "16 Dec",
        ),
        (
            "a5",
            "Full Stack Engineer",
            "Tidewater",
            "Remote",
            InReview,
            "15 Dec",
        ),
        (
            "a6",
            "UI Engineer",
            "Pinecrest",
            "Remote",
            Applied,
            "23 Dec",
        ),
        (
            "a7",
            "Product Engineer",
            "Arden Labs",
            "Hybrid",
            Applied,
            "23 Dec",
        ),
        (
            "a8",
            "Software Engineer",
            "Bellweather",
            "Remote",
            Applied,
            "22 Dec",
        ),
        (
            "a9",
            "Frontend Engineer",
            "Copperfield",
            "On site",
            Applied,
            "22 Dec",
        ),
        (
            "a10",
            "Design Engineer",
            "Lantern",
            "Remote",
            Applied,
            "21 Dec",
        ),
        (
            "a11",
            "Software Engineer",
            "Greystone",
            "Hybrid",
            Applied,
            "21 Dec",
        ),
        (
            "a12",
            "Product Engineer",
            "Sable",
            "Remote",
            Applied,
            "20 Dec",
        ),
        (
            "a13",
            "Web Engineer",
            "Juniper Row",
            "Remote",
            Applied,
            "19 Dec",
        ),
    ]
    .into_iter()
    .map(|(id, role, company, place, status, at)| {
        let note = (id == PREPARED).then(|| NOTE.into());
        Item {
            id,
            role,
            company,
            place,
            status,
            at,
            note,
        }
    })
    .collect()
}
