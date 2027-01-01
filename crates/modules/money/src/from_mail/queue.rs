//! What is still to ask Mail, in order: checks of the senders that are on, and searches for
//! senders. Each has its own thread, so that neither waits for an answer of the other.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::types::{MoneyMailRun, MoneyMailSearch};

/// The seconds between two moments.
pub(super) fn seconds(from: i64, to: i64) -> u32 {
    u32::try_from(to - from).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Checks,
    Searches,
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
    pub(super) fn kind(&self) -> Kind {
        match self {
            Job::Find { .. } | Job::Newcomers => Kind::Searches,
            Job::All | Job::Look(_) => Kind::Checks,
        }
    }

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

/// The jobs of one kind, and how asking Mail for them has gone.
#[derive(Default)]
pub(crate) struct Lane {
    pub(super) jobs: VecDeque<Job>,
    /// Why the last ask failed.
    pub(super) failed: Option<String>,
    pub(super) failures: u32,
    pub(super) paused_until: i64,
}

impl Lane {
    /// What the user asks for is done now, whatever failed before.
    pub(super) fn forget_failures(&mut self) {
        self.failed = None;
        self.failures = 0;
        self.paused_until = 0;
    }

    /// Where this very job stands, if nothing has taken its place.
    fn place(&self, job: &Job) -> Option<usize> {
        self.jobs.iter().position(|j| match (j, job) {
            (Job::Look(a), Job::Look(b)) => a.nth == b.nth,
            _ => j.about_the_same(job),
        })
    }
}

#[derive(Default)]
pub(crate) struct Post {
    checks: Lane,
    searches: Lane,
    looks: u64,
    /// This start has had its first look.
    pub(super) begun: bool,
    /// Why Mail could not give now.
    pub unready: Option<String>,
    /// The senders that are on are being looked at.
    pub checking: bool,
    pub round: Option<Round>,
    /// When the search for senders that is shown was asked for, as said and in seconds.
    pub(super) search: Option<(String, i64)>,
    /// Mail is being asked for senders.
    pub(super) asking: bool,
    /// How often new senders were to be searched for.
    pub(super) newcomers: u64,
}

impl Post {
    pub(super) fn lane(&mut self, kind: Kind) -> &mut Lane {
        match kind {
            Kind::Checks => &mut self.checks,
            Kind::Searches => &mut self.searches,
        }
    }

    /// Why the last ask failed, of either kind.
    pub fn failed(&self) -> Option<&String> {
        self.checks
            .failed
            .as_ref()
            .or(self.searches.failed.as_ref())
    }

    pub fn add(&mut self, mut job: Job) {
        if let Job::Find { then_fetch } = &mut job {
            *then_fetch |= self.searches.jobs.contains(&Job::Find { then_fetch: true });
            // All the mail holds the latest too.
            self.searches.jobs.retain(|j| *j != Job::Newcomers);
        } else if job == Job::Newcomers && self.finding() {
            return;
        }
        if job == Job::Newcomers {
            self.newcomers += 1;
        }
        let jobs = &mut self.lane(job.kind()).jobs;
        jobs.retain(|j| !j.about_the_same(&job));
        // It only asks which senders are on, so it waits for nothing.
        if job == Job::All {
            jobs.push_front(job);
        } else {
            jobs.push_back(job);
        }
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
        let running = self.checks.jobs.iter_mut().find_map(|j| match j {
            Job::Look(l) if l.address == address => Some(l),
            _ => None,
        });
        match running {
            Some(look) => look.listed = false,
            None => self.look(address),
        }
    }

    pub(super) fn looking(&self, address: &str) -> bool {
        self.waiting_looks().any(|a| a == address)
    }

    /// The job to ask Mail about now. New senders are searched for once no check is left, also
    /// not one that waits after a failure; all the mail waits for none.
    pub(super) fn next(&self, kind: Kind, now: i64) -> Option<Job> {
        let lane = match kind {
            Kind::Checks => &self.checks,
            Kind::Searches => &self.searches,
        };
        if now < lane.paused_until {
            return None;
        }
        lane.jobs
            .front()
            .filter(|job| **job != Job::Newcomers || self.checks.jobs.is_empty())
            .cloned()
    }

    /// Whether the six hours may bring a check: none is left, and none is to come with a search.
    pub(super) fn may_check(&self) -> bool {
        let brings_one = |j: &Job| matches!(j, Job::Newcomers | Job::Find { then_fetch: true });
        self.checks.jobs.is_empty() && !self.searches.jobs.iter().any(brings_one)
    }

    pub(super) fn checks_left(&self) -> bool {
        !self.checks.jobs.is_empty()
    }

    pub(super) fn searches_left(&self) -> bool {
        !self.searches.jobs.is_empty()
    }

    pub(super) fn all_to_come(&self) -> bool {
        self.checks.jobs.contains(&Job::All)
    }

    pub(super) fn finding(&self) -> bool {
        self.searches
            .jobs
            .iter()
            .any(|j| matches!(j, Job::Find { .. }))
    }

    pub(super) fn then_fetch(&self) -> bool {
        self.searches.jobs.contains(&Job::Find { then_fetch: true })
    }

    pub(super) fn waits_for(&self, job: &Job) -> bool {
        match job.kind() {
            Kind::Checks => self.checks.place(job).is_some(),
            Kind::Searches => self.searches.place(job).is_some(),
        }
    }

    /// How far the round of checks has come, while it is shown.
    pub(super) fn run(&self, now: i64) -> Option<MoneyMailRun> {
        let round = self.round.as_ref().filter(|_| self.checking)?;
        let waiting: BTreeSet<&String> = self.waiting_looks().collect();
        if waiting.is_empty() {
            return None;
        }
        // One looked at again counts as not done.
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

    /// The search that is shown, and for how long.
    pub(super) fn shown_search(&self, now: i64) -> Option<MoneyMailSearch> {
        let (started, since) = self.search.as_ref()?;
        Some(MoneyMailSearch {
            whole: self.finding(),
            started: started.clone(),
            seconds: seconds(*since, now),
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
        self.checks.jobs.iter().filter_map(|j| match j {
            Job::Look(l) => Some(&l.address),
            _ => None,
        })
    }

    pub(super) fn done(&mut self, job: &Job) {
        let lane = self.lane(job.kind());
        if let Some(at) = lane.place(job) {
            lane.jobs.remove(at);
        }
        if self.searches.jobs.is_empty() {
            self.search = None;
        }
    }

    /// Behind the others: one that failed holds none of them up.
    pub(super) fn behind(&mut self, job: &Job) {
        let lane = self.lane(job.kind());
        if let Some(job) = lane.place(job).and_then(|at| lane.jobs.remove(at)) {
            lane.jobs.push_back(job);
        }
    }

    pub(super) fn change(&mut self, job: &Job, change: impl FnOnce(&mut Look)) {
        let lane = self.lane(job.kind());
        if let Some(at) = lane.place(job)
            && let Some(Job::Look(look)) = lane.jobs.get_mut(at)
        {
            change(look);
        }
    }

    /// A check the user asks for shows as under way at once.
    pub fn ask_check(&mut self) {
        self.checks.forget_failures();
        self.checking = true;
    }

    /// So does a search of all the mail. One asked for already keeps its time.
    pub fn ask_find(&mut self, now: String, at: i64) {
        if !self.finding() {
            self.search = None;
        }
        self.search.get_or_insert((now, at));
        self.searches.forget_failures();
        self.add(Job::Find { then_fetch: false });
    }

    /// The search for new senders that came with a check the user asked for.
    pub fn ask_newcomers(&mut self) {
        if self.searches.jobs.contains(&Job::Newcomers) {
            self.searches.forget_failures();
        }
    }
}
