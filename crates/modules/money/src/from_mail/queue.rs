//! What is still to ask Mail, in order.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::types::{MoneyMailBusy, MoneyMailRun};

/// How often a search for new senders is dropped for what came after it, before it is let
/// finish: asked for again and again, it would else never end.
const GIVES_WAY: u32 = 2;

/// The seconds between two moments.
pub(super) fn seconds(from: i64, to: i64) -> u32 {
    u32::try_from(to - from).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Job {
    /// Look for senders, and then at those already on where `then_fetch`.
    Find {
        then_fetch: bool,
    },
    /// Look for senders not yet known among the mails since they were last looked for.
    Newcomers,
    /// Look at every sender that is on.
    All,
    Look(Look),
}

/// One look at a sender's mails.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Look {
    pub address: String,
    /// Mail has named them all.
    pub(super) listed: bool,
    /// Which asking for this look it is: one asked anew takes the place of the one before.
    pub(super) nth: u64,
    /// How often each mail's file could not be had in this look.
    pub(super) tried: BTreeMap<String, u32>,
    /// When it first asked Mail, in seconds.
    pub(super) began: Option<i64>,
}

/// The looks at senders from the first that waits until none does.
pub(crate) struct Round {
    pub started: String,
    pub senders: BTreeSet<String>,
    pub statements: u32,
    /// A look of it ended other than by a failure.
    pub over: bool,
    /// The seconds spent at it, and from when it has gone on since: nothing while it stands
    /// still, for a pause, Mail or the reader.
    spent: u32,
    since: Option<i64>,
}

impl Round {
    pub fn new(started: String) -> Round {
        Round {
            started,
            senders: BTreeSet::new(),
            statements: 0,
            over: false,
            spent: 0,
            since: None,
        }
    }

    pub fn worked(&self, now: i64) -> u32 {
        let since = self.since.map_or(0, |since| seconds(since, now));
        self.spent.saturating_add(since)
    }
}

impl Job {
    fn about_the_same(&self, other: &Job) -> bool {
        match (self, other) {
            (Job::Find { .. }, Job::Find { .. })
            | (Job::Newcomers, Job::Newcomers)
            | (Job::All, Job::All) => true,
            (Job::Look(a), Job::Look(b)) => a.address == b.address,
            _ => false,
        }
    }
}

#[derive(Default)]
pub(crate) struct Post {
    pub(super) jobs: VecDeque<Job>,
    looks: u64,
    /// This start has had its first look.
    pub(super) begun: bool,
    /// Why Mail could not give now, and why the last ask failed.
    pub unready: Option<String>,
    pub failed: Option<String>,
    pub(super) failures: u32,
    pub(super) paused_until: i64,
    pub busy: Option<MoneyMailBusy>,
    pub round: Option<Round>,
    /// When the search for senders that Mail is at was asked for, as said and in seconds.
    pub(super) search: Option<(String, i64)>,
    /// How often the search for new senders was dropped since one last ended.
    gave_way: u32,
}

impl Post {
    pub fn add(&mut self, mut job: Job) {
        if let Job::Find { then_fetch } = &mut job {
            *then_fetch |= self.jobs.contains(&Job::Find { then_fetch: true });
        }
        self.jobs.retain(|j| !j.about_the_same(&job));
        match job {
            // It only asks which senders are on, so it waits for nothing.
            Job::All => self.jobs.push_front(job),
            Job::Newcomers => self.jobs.push_back(job),
            // The search for new senders is long: everything else is done before it.
            _ => self.before_newcomers(job),
        }
    }

    fn before_newcomers(&mut self, job: Job) {
        let at = self.jobs.iter().position(|j| *j == Job::Newcomers);
        self.jobs.insert(at.unwrap_or(self.jobs.len()), job);
    }

    /// Looks at one sender anew.
    pub fn look(&mut self, address: String) {
        self.looks += 1;
        self.add(Job::Look(Look {
            address,
            nth: self.looks,
            ..Look::default()
        }));
    }

    /// Looks at one sender as part of looking at all. A look that waits or runs keeps its
    /// place and what it tried, and lists the mails once more, as more may have come.
    pub(super) fn look_again(&mut self, address: String) {
        let running = self.jobs.iter_mut().find_map(|j| match j {
            Job::Look(l) if l.address == address => Some(l),
            _ => None,
        });
        match running {
            Some(look) => look.listed = false,
            None => self.look(address),
        }
    }

    pub(super) fn looking(&self, address: &str) -> bool {
        self.jobs
            .iter()
            .any(|j| matches!(j, Job::Look(l) if l.address == address))
    }

    /// What goes on and for how long: a search for senders, or the round of looks.
    pub(super) fn run(&self, now: i64) -> Option<MoneyMailRun> {
        if self.busy? == MoneyMailBusy::Fetching {
            return self.round_run(now);
        }
        let (started, began) = self.search.as_ref()?;
        Some(MoneyMailRun {
            at: 0,
            of: 0,
            started: started.clone(),
            seconds: seconds(*began, now),
        })
    }

    /// How far the round has come. One looked at again counts as not done.
    fn round_run(&self, now: i64) -> Option<MoneyMailRun> {
        let round = self.round.as_ref()?;
        let waiting: BTreeSet<&String> = self.waiting_looks().collect();
        if waiting.is_empty() {
            return None;
        }
        let mut all: BTreeSet<&String> = round.senders.iter().collect();
        all.extend(&waiting);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Some(MoneyMailRun {
            at: count(all.len() - waiting.len() + 1),
            of: count(all.len()),
            started: round.started.clone(),
            seconds: round.worked(now),
        })
    }

    /// The round goes on from now.
    pub(super) fn work(&mut self, now: i64) {
        if let Some(round) = &mut self.round {
            round.since.get_or_insert(now);
        }
    }

    /// The round stands still from now.
    pub(super) fn stall(&mut self, now: i64) {
        if let Some(round) = &mut self.round {
            round.spent = round.worked(now);
            round.since = None;
        }
    }

    /// Whose looks wait or run.
    pub(super) fn waiting_looks(&self) -> impl Iterator<Item = &String> {
        self.jobs.iter().filter_map(|j| match j {
            Job::Look(l) => Some(&l.address),
            _ => None,
        })
    }

    pub(super) fn finding(&self) -> bool {
        self.jobs.iter().any(|j| matches!(j, Job::Find { .. }))
    }

    /// Where this very job stands, if nothing has taken its place.
    fn place(&self, job: &Job) -> Option<usize> {
        self.jobs.iter().position(|j| match (j, job) {
            (Job::Look(a), Job::Look(b)) => a.nth == b.nth,
            _ => j.about_the_same(job),
        })
    }

    /// Whether the search for new senders that runs is still waited for. The one thread that
    /// asks Mail gives it up for whatever is queued before it, and asks again afterwards.
    pub(super) fn waits_for_newcomers(&self) -> bool {
        if self.gave_way < GIVES_WAY {
            self.jobs.front() == Some(&Job::Newcomers)
        } else {
            self.jobs.contains(&Job::Newcomers)
        }
    }

    /// A search for new senders was dropped while it is still to be made.
    pub(super) fn gave_way(&mut self) {
        if self.jobs.contains(&Job::Newcomers) {
            self.gave_way = self.gave_way.saturating_add(1);
        }
    }

    pub(super) fn done(&mut self, job: &Job) {
        if *job == Job::Newcomers {
            self.gave_way = 0;
        }
        if let Some(at) = self.place(job) {
            self.jobs.remove(at);
        }
    }

    /// Behind the others: one that failed holds none of them up.
    pub(super) fn behind(&mut self, job: &Job) {
        if let Some(job) = self.place(job).and_then(|at| self.jobs.remove(at)) {
            self.before_newcomers(job);
        }
    }

    pub(super) fn change(&mut self, job: &Job, change: impl FnOnce(&mut Look)) {
        if let Some(at) = self.place(job)
            && let Some(Job::Look(look)) = self.jobs.get_mut(at)
        {
            change(look);
        }
    }

    /// What the user asks for is done now, whatever failed before, and shows as under way at
    /// once.
    pub fn now(&mut self, doing: MoneyMailBusy) {
        self.busy = Some(doing);
        self.failures = 0;
        self.paused_until = 0;
        self.failed = None;
    }
}
