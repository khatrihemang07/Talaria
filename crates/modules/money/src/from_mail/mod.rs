//! Statements from Mail (ADR 0019): what is shown of it and what the user does. The asking
//! itself is in `fetch`.

mod answers;
mod fetch;
mod kept;
mod queue;

use std::sync::atomic::Ordering;

use talaria_core::{AppError, Change};

pub(crate) use answers::File;
pub(crate) use queue::{Job, Kind, Post};

use crate::model::Sender;
use crate::run::Run;
use crate::store::Store;
use crate::types::{MoneyMail, MoneySender, MoneySenderInput, MoneySenderState};
use crate::undo::Step;

/// What Mail calls its offer.
pub(crate) const FROM: &str = "mail";
pub(crate) const OFFER: &str = "statements";
/// The setting of ours that allows it.
pub(crate) const SETTING: &str = "mail_statements";

fn allowed(run: &Run) -> bool {
    run.ctx.offers().allowed(FROM, OFFER)
}

fn must_be_allowed(run: &Run) -> Result<(), AppError> {
    if allowed(run) {
        Ok(())
    } else {
        Err(AppError::validation(
            "Turn on Get statements from Mail first.",
        ))
    }
}

pub(crate) fn mail(run: &Run) -> Result<MoneyMail, AppError> {
    let allowed = allowed(run);
    run.with(|inner| {
        let data = &inner.store.data;
        let mut senders: Vec<MoneySender> = data
            .senders
            .values()
            .map(|s| MoneySender {
                address: s.address.clone(),
                name: s.name.clone(),
                state: s.state,
                arrived: s.arrived && s.state == MoneySenderState::New,
                back: s.back,
                mails: s.mails,
                from: s.from.clone(),
                to: s.to.clone(),
                subject: s.subject.clone(),
                // The search may have seen a newer one than any that was fetched.
                latest: s.latest.clone().max(s.to.clone()),
                without_file: s.without_file,
                fetched: s.fetched,
                left: data
                    .wanted
                    .values()
                    .filter(|w| w.sender == s.address)
                    .map(|w| u32::try_from(w.files.len()).unwrap_or(u32::MAX))
                    .fold(0, u32::saturating_add),
            })
            .collect();
        let rank = |s: &MoneySender| match s.state {
            _ if s.arrived => 0,
            MoneySenderState::On => 1,
            MoneySenderState::New => 2,
            MoneySenderState::Off => 3,
        };
        senders.sort_by(|a, b| {
            let files = |s: &MoneySender| s.mails.saturating_sub(s.without_file);
            (rank(a), files(b), &a.address).cmp(&(rank(b), files(a), &b.address))
        });
        let post = &inner.post;
        let now = (run.setup.clock.now)();
        let searched = inner.store.meta(fetch::SEARCHED)?;
        let last = inner.store.meta("mail_last")?;
        Ok(MoneyMail {
            run: post.run(now).filter(|_| allowed),
            last: last.and_then(|last| serde_json::from_str(&last).ok()),
            allowed,
            trouble: post
                .unready
                .clone()
                .or_else(|| post.failed().cloned())
                .filter(|_| allowed),
            checking: allowed && post.checking,
            search: post.shown_search(now).filter(|_| allowed),
            searched: searched.and_then(|s| serde_json::from_str(&s).ok()),
            checked: inner.store.meta("mail_checked")?,
            senders,
        })
    })
}

/// The link is about to be turned on or off. What was asked for before is nobody's from now,
/// also where it is turned on again before a thread has seen that it was off.
pub(crate) fn link(run: &Run, on: bool) {
    if on == allowed(run) {
        return;
    }
    let _ = run.with(|inner| {
        run.turned.fetch_add(1, Ordering::SeqCst);
        if on {
            inner.post = Post::default();
            inner.store.set_meta("mail_on", "0")?;
        }
        Ok(())
    });
}

/// Looks for senders again, or for what is new. Quiet: what comes of it is recorded then.
pub(crate) fn ask_again(run: &Run, job: Job) -> Result<(), AppError> {
    must_be_allowed(run)?;
    run.with(|inner| {
        if job == Job::All {
            inner.post.ask_check();
            fetch::look_for_news(inner)?;
            inner.post.ask_newcomers();
        } else {
            inner.post.ask_find(run.now(), (run.setup.clock.now)());
        }
        Ok(())
    })?;
    run.post_wake();
    Ok(())
}

/// Mail says that a statement may have come: new senders and the senders that are on are looked
/// for now, not only when the six hours are over. The first look after a start is made without it.
pub(crate) fn news(run: &Run) {
    let _ = run.with(|inner| {
        if inner.post.begun {
            fetch::look_for_news(inner)?;
        }
        Ok(())
    });
    run.post_wake();
}

/// Keeps how a sender is to be from now on, and drops what it then no longer wants.
pub(crate) fn apply(store: &mut Store, sender: Sender, now: i64) -> Result<(), AppError> {
    let from = if sender.state == MoneySenderState::On {
        kept::since(&sender, now)
    } else {
        i64::MAX
    };
    store.drop_wanted(&sender.address, from)?;
    store.put_sender(sender)
}

/// Turns a sender on or off, or changes how far back.
pub(crate) fn sender(run: &Run, input: MoneySenderInput) -> Result<Change, AppError> {
    must_be_allowed(run)?;
    let now = (run.setup.clock.now)();
    let change = run.with(|inner| {
        let before: Sender = inner
            .store
            .data
            .senders
            .get(&input.address)
            .cloned()
            .ok_or_else(|| AppError::not_found("That sender is not here any more."))?;
        let state = if input.on {
            MoneySenderState::On
        } else {
            MoneySenderState::Off
        };
        if before.state == state && before.back == input.back {
            return Err(AppError::validation(if state == MoneySenderState::On {
                "It already goes back that far. Choose another time."
            } else {
                "That sender is already off."
            }));
        }
        let mut after = before.clone();
        after.state = state;
        after.back = input.back;
        if state == MoneySenderState::On && before.state != MoneySenderState::On {
            after.on_at = now;
        }
        let title = match (before.state == state, input.on) {
            (true, _) => "Sender's time changed",
            (false, true) => "Sender turned on",
            (false, false) => "Sender turned off",
        };
        let who = before.called();
        let token = inner.store.atomic(|store| {
            let name = format!("last:sender:{}", before.address);
            let last = store.meta(&name)?;
            let n = store.keep_undo(&Step::Sender {
                address: before.address.clone(),
                state: before.state,
                back: before.back,
                on_at: before.on_at,
                last,
            })?;
            store.set_meta(&name, &n.to_string())?;
            apply(store, after.clone(), now)?;
            store.token(n)
        })?;
        if input.on {
            inner.post.ask_check();
            inner.post.look(before.address.clone());
        }
        Ok(Change {
            message: format!("{title}."),
            undo: Some(token),
            title: title.into(),
            detail: who,
            item: None,
        })
    })?;
    run.post_wake();
    Ok(change)
}
