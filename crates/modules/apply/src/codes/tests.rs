//! Asking Mail, with a Mail that says what the test gives it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use talaria_core::{AppError, ErrorCode};

use super::{Head, Mail, Mails, Outcome, Patience, recent};
use crate::reach::Halt;

struct Fake {
    allowed: bool,
    answers: Mutex<VecDeque<Result<Vec<Head>, AppError>>>,
    asked: Mutex<Vec<i64>>,
}

fn fake(answers: Vec<Result<Vec<Head>, AppError>>) -> Fake {
    Fake {
        allowed: true,
        answers: Mutex::new(answers.into()),
        asked: Mutex::default(),
    }
}

impl Mails for Fake {
    fn allowed(&self) -> bool {
        self.allowed
    }

    fn recent(&self, since: i64, _: Duration, _: &Halt) -> Result<Vec<Head>, AppError> {
        self.asked.lock().unwrap().push(since);
        self.answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(Vec::new()))
    }

    fn read(&self, _: i64, _: &str, _: Duration, _: &Halt) -> Result<Option<Mail>, AppError> {
        Ok(None)
    }
}

const SHORT: Patience = Patience {
    total: Duration::from_millis(200),
    every: Duration::from_millis(20),
    ask: Duration::from_secs(1),
};

fn wait(mails: &Fake) -> Outcome<Vec<Head>> {
    recent(mails, 900, SHORT, &Halt::default())
}

fn head() -> Head {
    Head {
        id: "m1".into(),
        sender: "no-reply@globex.example".into(),
        subject: "Verify".into(),
        at: 1000,
    }
}

fn offline() -> Result<Vec<Head>, AppError> {
    Err(AppError::new(ErrorCode::Io, "Google could not be reached."))
}

#[test]
fn it_asks_again_until_a_mail_is_there() {
    let mails = fake(vec![Ok(Vec::new()), offline(), Ok(vec![head()])]);
    assert_eq!(wait(&mails), Outcome::Given(vec![head()]));
    assert_eq!(*mails.asked.lock().unwrap(), [900; 3]);
}

#[test]
fn it_says_why_there_is_none() {
    let mut not_allowed = fake(Vec::new());
    not_allowed.allowed = false;
    assert_eq!(
        wait(&not_allowed),
        Outcome::Missing("Allow Auto Apply to get codes from Mail, or enter it yourself".into())
    );
    assert!(not_allowed.asked.lock().unwrap().is_empty());

    let off = fake(vec![Err(AppError::validation("Mail is turned off."))]);
    assert_eq!(
        wait(&off),
        Outcome::Missing("Mail is turned off. Or enter the code yourself.".into())
    );
    assert_eq!(off.asked.lock().unwrap().len(), 1);

    let away = fake((0..40).map(|_| offline()).collect());
    assert_eq!(
        wait(&away),
        Outcome::Missing("Google could not be reached. Or enter the code yourself.".into())
    );
    assert!(away.asked.lock().unwrap().len() > 1);

    assert_eq!(wait(&fake(Vec::new())), Outcome::Nothing);
}

#[test]
fn a_halted_job_stops_waiting() {
    let halt = Halt::default();
    halt.halt();
    let mails = fake(Vec::new());
    let outcome = recent(&mails, 0, Patience::default(), &halt);
    assert_eq!(outcome, Outcome::Nothing);
    assert_eq!(mails.asked.lock().unwrap().len(), 1);
}

#[test]
fn by_default_it_looks_once_and_once_more_twenty_seconds_later() {
    let patience = Patience::default();
    assert_eq!(patience.every, Duration::from_secs(20));
    assert!(patience.total >= patience.every && patience.total < patience.every * 2);
}
