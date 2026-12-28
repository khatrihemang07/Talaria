//! What an independent review found, each held by a test.

use super::*;

type Kept<T> = Arc<Mutex<Vec<T>>>;

fn kept<T>() -> (Kept<T>, Kept<T>) {
    let one: Kept<T> = Arc::default();
    (one.clone(), one)
}

fn over(ruling: &Ruling) -> bool {
    *ruling == Ruling::Over
}

fn go(gate: &Gate) -> bool {
    *gate == Gate::Go
}

fn refusal(gate: Gate) -> String {
    match gate {
        Gate::Go => String::new(),
        Gate::Refused(why) => why,
    }
}

fn filled(desk: &dyn Desk, text: &str) -> u32 {
    let form = page(desk, text);
    desk.answer(form, vec![name()]).unwrap();
    form
}

fn stop(kind: ApplyStop) -> Claim {
    Claim::Stopped(kind, String::new())
}

#[test]
fn a_confirmation_counts_only_when_its_sentence_is_new() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let mut said = keep.lock().unwrap();
        // A banner of an earlier application stands on the form and stays after the click.
        let banner = "You have applied. Your details";
        let form = filled(desk, banner);
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
        page(desk, "You have applied. Please wait");
        said.push(over(
            &desk
                .end(Claim::Applied("You have applied.".into()))
                .unwrap(),
        ));
        said.push(go(&desk.not_sent("Please wait").unwrap()));
        said.push(over(&desk.end(Claim::Unclear(String::new())).unwrap()));
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "unclear");
    assert_eq!(*seen.lock().unwrap(), [false, true, true]);
}

#[test]
fn with_no_last_click_a_confirmation_needs_answers_and_a_page_after_them() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let mut said = keep.lock().unwrap();
        let claim = || Claim::Applied(WORDS.into());
        page(desk, WORDS);
        said.push(over(&desk.end(claim()).unwrap()));
        filled(desk, "The form");
        said.push(over(&desk.end(claim()).unwrap()));
        // Already there before the answers.
        page(desk, &format!("Next step. {WORDS}"));
        said.push(over(&desk.end(claim()).unwrap()));
        page(desk, "Your submission has been received.");
        said.push(over(
            &desk
                .end(Claim::Applied("Your submission has been received".into()))
                .unwrap(),
        ));
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(*seen.lock().unwrap(), [false, false, false, true]);
}

#[test]
fn last_clicks_are_known_by_their_labels() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let mut said = keep.lock().unwrap();
        let posting = page(desk, "The posting");
        // No answer yet: these open or move, and send nothing.
        for label in [
            "Apply",
            "Finish",
            "Send OTP",
            "Submit verification code",
            "Send me a link",
            "Send email",
        ] {
            said.push((label, go(&desk.click(posting, label, false).unwrap())));
        }
        said.push((
            "Submit details",
            go(&desk.click(posting, "Submit details", false).unwrap()),
        ));
        let form = filled(desk, "The form");
        for label in ["Send OTP", "Confirm"] {
            said.push((label, go(&desk.click(form, label, false).unwrap())));
        }
        for label in [
            "Apply",
            "Finish",
            "Complete",
            "Done",
            "Place application",
            "Send my profile",
        ] {
            said.push((label, go(&desk.click(posting, label, false).unwrap())));
        }
    });
    let id = world.add("globex", "a");
    world.run();
    world.over(&id);
    let went: Vec<bool> = seen.lock().unwrap().iter().map(|(_, g)| *g).collect();
    assert_eq!(
        went,
        [
            // Before any answer.
            true, true, true, true, true, true, false,
            // Codes and links move on; Confirm is the one last click; no second one.
            true, true, false, false, false, false, false, false,
        ]
    );
}

#[test]
fn a_refused_value_blocks_every_click_until_it_is_put_right() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let mut said = keep.lock().unwrap();
        let form = page(desk, "The form");
        let mut size = ask("Shirt size", Some("Huge"), ApplyBasis::Default);
        size.options = vec!["S".into(), "M".into()];
        size.required = false;
        desk.answer(form, vec![name(), size.clone()]).unwrap();
        desk.answer(form, vec![size.clone()]).unwrap();
        said.push(refusal(desk.click(form, "Next", false).unwrap()));
        size.value = Some("M".into());
        desk.answer(form, vec![size]).unwrap();
        said.push(refusal(desk.click(form, "Next", false).unwrap()));
    });
    let id = world.add("globex", "a");
    world.run();
    world.over(&id);
    let said = seen.lock().unwrap();
    assert!(
        said[0].contains("Shirt size") && said[0].contains("S, M"),
        "{said:?}"
    );
    assert_eq!(said[1], "");
}

#[test]
fn the_users_own_answer_cannot_be_passed_over() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |brief, desk, _| {
        let form = page(desk, "The form");
        if brief.answered.iter().all(|(q, _)| q != "Nickname") {
            desk.answer(form, vec![ask("Nickname", None, ApplyBasis::Default)])
                .unwrap();
            desk.end(stop(ApplyStop::Questions)).unwrap();
            return;
        }
        let wrong = ask("Nickname", Some("Other"), ApplyBasis::Default);
        desk.answer(form, vec![name(), wrong]).unwrap();
        keep.lock()
            .unwrap()
            .push(refusal(desk.click(form, "Submit", true).unwrap()));
        desk.answer(form, vec![ask("Nickname", Some("Sammy"), ApplyBasis::You)])
            .unwrap();
        keep.lock()
            .unwrap()
            .push(refusal(desk.click(form, "Submit", true).unwrap()));
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
    world.answer(&world.questions()[0], "Sammy");
    assert_eq!(world.stop_of(&id), "unclear");
    let said = seen.lock().unwrap();
    assert!(
        said[0].contains("Nickname") && said[0].contains("Sammy"),
        "{said:?}"
    );
    assert_eq!(said[1], "");
}

#[test]
fn not_sent_needs_an_error_or_a_form_still_there() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let mut said = keep.lock().unwrap();
        let form = filled(desk, "The form");
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
        page(desk, "We are looking into it. Hang tight");
        said.push(go(&desk.not_sent("Hang tight").unwrap()));
        page(desk, "Phone number\nThis field is required");
        said.push(go(&desk.not_sent("Phone number").unwrap()));
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
        desk.seen(Seen {
            text: "Tell us your availability".into(),
            fields: 2,
            buttons: vec!["Next".into()],
            ..Seen::default()
        })
        .unwrap();
        said.push(go(&desk.not_sent("your availability").unwrap()));
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
        // Words that are no confirmation the desk knows, on a page with a search and other jobs.
        desk.seen(Seen {
            text: "All done, Sam. Browse more jobs".into(),
            fields: 1,
            buttons: vec!["Easy Apply".into(), "Search".into(), "Send feedback".into()],
            ..Seen::default()
        })
        .unwrap();
        said.push(go(&desk.not_sent("Browse more jobs").unwrap()));
        desk.seen(Seen {
            text: "Check your details".into(),
            fields: 1,
            buttons: vec!["Submit application".into()],
            ..Seen::default()
        })
        .unwrap();
        said.push(go(&desk.not_sent("your details").unwrap()));
        // A click that only led to the last look at the form, where no box is left. Other jobs
        // beside a page that is no step of a form say nothing.
        for buttons in [
            ["Back to jobs", "Apply now", "Share"],
            ["Edit details", "Back", "Apply now"],
        ] {
            let _ = desk.click(form, "Submit", true).unwrap();
            desk.seen(Seen {
                text: format!("{}. One last look, then submit", buttons[0]),
                buttons: buttons.map(Into::into).to_vec(),
                ..Seen::default()
            })
            .unwrap();
            said.push(go(&desk.not_sent("One last look, then submit").unwrap()));
        }
        desk.end(stop(ApplyStop::Code)).unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    world.over(&id);
    assert_eq!(
        *seen.lock().unwrap(),
        [false, true, true, false, true, false, true]
    );
}

#[test]
fn after_a_last_click_every_stop_is_unclear_unless_the_page_says_why() {
    for (kind, page_says, expected) in [
        (ApplyStop::Captcha, "Are you a robot", "unclear"),
        (ApplyStop::Code, "Enter the code", "unclear"),
        (ApplyStop::Trouble, "Error 500", "unclear"),
        (ApplyStop::CompanyLimit, "No more", "unclear"),
        (ApplyStop::Closed, "Something else", "unclear"),
        (
            ApplyStop::Closed,
            "We are no longer accepting applications",
            "closed",
        ),
        (ApplyStop::AlreadyApplied, "Oops", "unclear"),
        // Said right after this attempt's own click, it is that click's confirmation.
        (
            ApplyStop::AlreadyApplied,
            "You have already applied",
            "applied",
        ),
    ] {
        let world = World::ready();
        world.attempt(move |_, desk, _| {
            let form = filled(desk, "The form");
            assert!(go(&desk.click(form, "Submit", true).unwrap()));
            page(desk, page_says);
            desk.looked();
            assert!(over(&desk.end(stop(kind)).unwrap()));
        });
        let id = world.add("globex", "a");
        world.run();
        assert_eq!(world.stop_of(&id), expected, "{kind:?} {page_says}");
    }
}

#[test]
fn a_fault_after_a_last_click_is_unclear() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let form = filled(desk, "The form");
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
    });
    world
        .fake
        .faults
        .lock()
        .unwrap()
        .push_back(AppError::new(ErrorCode::Ai, "AI is out of reach."));
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "unclear");
}

#[test]
fn an_approved_job_sends_only_what_was_seen() {
    let world = World::ready();
    let phone = Arc::new(Mutex::new("+91 90000-00000".to_string()));
    let value = phone.clone();
    world.attempt(move |_, desk, _| {
        let form = page(desk, "The form");
        let given = value.lock().unwrap().clone();
        desk.answer(
            form,
            vec![name(), ask("Phone", Some(&given), ApplyBasis::Default)],
        )
        .unwrap();
        if go(&desk.click(form, "Submit", true).unwrap()) {
            page(desk, WORDS);
            desk.end(Claim::Applied(WORDS.into())).unwrap();
        } else {
            desk.end(stop(ApplyStop::Review)).unwrap();
        }
    });
    let link = "https://jobs.globex.example/roles/a";
    world.act(
        "add",
        json!({"links": link, "review": true, "tailor": false, "resume": null, "start": true}),
    );
    world.run();
    assert_eq!(world.stop_of("j1"), "review");
    "+91 98888 00000".clone_into(&mut phone.lock().unwrap());
    world.act("send", json!({"id": "j1"}));
    until(|| (world.fake.ran.lock().unwrap().len() == 2).then_some(()));
    assert_eq!(world.stop_of("j1"), "review");
    assert_eq!(answers(&world.job("j1"))[1]["value"], "+91 98888 00000");
    // The same number written another way is what was seen.
    "+919888800000".clone_into(&mut phone.lock().unwrap());
    world.act("send", json!({"id": "j1"}));
    until(|| (world.job("j1")["row"]["state"] == "applied").then_some(()));
}

#[test]
fn a_click_the_browser_did_not_make_was_not_sent() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let form = filled(desk, "The form");
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
        desk.unmade().unwrap();
        keep.lock()
            .unwrap()
            .push(go(&desk.click(form, "Submit", true).unwrap()));
    });
    let id = world.add("globex", "a");
    world.run();
    world.over(&id);
    assert_eq!(*seen.lock().unwrap(), [true]);
}

#[test]
fn a_question_that_a_submit_reveals_needs_not_sent_first_and_is_then_sent() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |brief, desk, _| {
        let known = brief.answered.iter().find(|(q, _)| q == "Nickname");
        let form = filled(desk, "The form");
        if let Some((_, nickname)) = known {
            desk.answer(form, vec![ask("Nickname", Some(nickname), ApplyBasis::You)])
                .unwrap();
            assert!(go(&desk.click(form, "Submit", true).unwrap()));
            page(desk, WORDS);
            desk.end(Claim::Applied(WORDS.into())).unwrap();
            return;
        }
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
        let more = page(desk, "Nickname is required");
        desk.answer(more, vec![ask("Nickname", None, ApplyBasis::Default)])
            .unwrap();
        for kind in [ApplyStop::Questions, ApplyStop::Review] {
            let ruling = desk.end(stop(kind)).unwrap();
            keep.lock().unwrap().push(format!("{ruling:?}"));
        }
        assert!(go(&desk.not_sent("Nickname is required").unwrap()));
        assert!(over(&desk.end(stop(ApplyStop::Questions)).unwrap()));
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "questions");
    assert!(
        seen.lock().unwrap().iter().all(|r| r.contains("not-sent")),
        "{seen:?}"
    );
    world.answer(&world.questions()[0], "Sammy");
    until(|| (world.job(&id)["row"]["state"] == "applied").then_some(()));
}

/// A job whose last click may have gone through.
fn unclear(world: &World) -> String {
    world.attempt(|_, desk, _| {
        let form = filled(desk, "The form");
        assert!(go(&desk.click(form, "Submit", true).unwrap()));
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "unclear");
    id
}

#[test]
fn neither_not_applying_nor_tell_forgets_a_last_click() {
    let world = World::ready();
    let id = unclear(&world);
    let told = world.say(&id, "Use the other resume.");
    assert_eq!(told["row"]["stop"], "unclear", "{told}");
    world.act("not_applying", json!({"id": id}));
    let told = world.say(&id, "Try once more.");
    assert_eq!(told["row"]["stop"], "not_applying", "{told}");
    assert_eq!(world.fake.ran.lock().unwrap().len(), 1);
    let again = world.act("try_again", json!({"id": id}));
    assert!(
        again["message"].as_str().unwrap().contains("twice"),
        "{again}"
    );
    until(|| (world.fake.ran.lock().unwrap().len() == 2).then_some(()));
}

fn network() -> AppError {
    AppError::new(ErrorCode::Ai, "The usage limit is reached.")
}

#[test]
fn a_fault_of_the_world_holds_the_queue_and_tries_again_later() {
    let world = World::ready();
    let fail = |n: usize| {
        let mut faults = world.fake.faults.lock().unwrap();
        faults.extend((0..n).map(|_| network()));
    };
    let ran = || world.fake.ran.lock().unwrap().len();
    let held = || world.query("list", Value::Null)["held"].clone();
    let later = |seconds: i64| {
        world.fake.now.fetch_add(seconds, Ordering::SeqCst);
        // Anything that wakes the queue without being an order to try.
        world.fact("Nickname", "Sam");
    };
    let fake = world.fake.clone();
    world.attempt(move |_, desk, _| {
        // A session that fails did nothing.
        if fake.faults.lock().unwrap().is_empty() {
            fill(desk, vec![name()]);
        }
    });
    fail(1);
    let id = world.add("globex", "a");
    let other = world.add("initech", "b");
    world.run();
    until(|| (held() == "The usage limit is reached.").then_some(()));
    assert_eq!(world.job(&id)["row"]["state"], "queued");
    assert_eq!(world.job(&other)["row"]["state"], "queued");
    // After a minute, then five, then every fifteen.
    for (wait, expected) in [(59, 1), (1, 2), (299, 2), (1, 3), (899, 3), (1, 4)] {
        if expected > ran() {
            fail(1);
        }
        later(wait);
        std::thread::sleep(Duration::from_millis(60));
        until(|| (ran() >= expected).then_some(()));
        assert_eq!(ran(), expected, "after {wait} more seconds");
    }
    assert_eq!(world.fake.told.lock().unwrap().len(), 1);
    // Resume tries at once, and a run that gets through lets the queue go.
    world.run();
    assert_eq!(world.stop_of(&id), "applied");
    assert_eq!(world.stop_of(&other), "applied");
    assert_eq!(held(), Value::Null);
}

#[test]
fn a_fault_of_one_page_is_that_jobs_trouble_after_a_fresh_attempt() {
    let world = World::ready();
    let blank = || AppError::not_found("The posting's page stayed blank.");
    world.fake.faults.lock().unwrap().extend([blank(), blank()]);
    let fake = world.fake.clone();
    world.attempt(move |_, desk, _| {
        if fake.faults.lock().unwrap().is_empty() {
            fill(desk, vec![name()]);
        }
    });
    let id = world.add("globex", "a");
    let other = world.add("initech", "b");
    world.run();
    assert_eq!(world.stop_of(&id), "trouble");
    assert_eq!(
        world.job(&id)["row"]["line"],
        "The posting's page stayed blank."
    );
    assert_eq!(world.stop_of(&other), "applied");
}

#[test]
fn a_place_rules_out_only_when_its_country_is_known_to_be_elsewhere() {
    let world = World::ready();
    world.act(
        "limits_save",
        json!({"maxYears": null, "places": ["India", "Berlin"], "remote": true, "graduationYear": null}),
    );
    *world.fake.read.lock().unwrap() = Arc::new(|brief| {
        let (place, country, remote) = match brief.link.rsplit('/').next().unwrap() {
            "city-only" => ("Springfield", "", false),
            "city" => ("Bengaluru", "India", false),
            "named" => ("Berlin", "Germany", false),
            "remote" => ("London", "United Kingdom", true),
            _ => ("London", "United Kingdom", false),
        };
        Posting {
            place: place.into(),
            country: country.into(),
            remote,
            ..posting(brief)
        }
    });
    let ids: Vec<_> = ["city-only", "city", "named", "remote", "abroad"]
        .iter()
        .enumerate()
        .map(|(n, t)| world.add(&format!("c{n}"), t))
        .collect();
    world.run();
    for id in &ids[..4] {
        assert_eq!(world.stop_of(id), "applied", "{id}");
    }
    assert_eq!(world.stop_of(&ids[4]), "not_eligible");
    assert_eq!(
        world.job(&ids[4])["rule"],
        "The job is in London, United Kingdom."
    );
}

#[test]
fn only_ones_own_health_is_sensitive_and_declining_is_always_allowed() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let form = page(desk, "The form");
        let mut race = ask("Ethnicity", Some("Prefer not to say"), ApplyBasis::Default);
        race.options = vec!["A".into(), "Prefer not to say".into()];
        let proposed = vec![
            ask(
                "Are you open to working PAN India?",
                Some("Yes"),
                ApplyBasis::Default,
            ),
            ask(
                "Have you done healthcare or health-tech work?",
                Some("No"),
                ApplyBasis::Default,
            ),
            ask(
                "Do you have a disability?",
                Some("I do not wish to answer"),
                ApplyBasis::Default,
            ),
            ask(
                "Criminal record",
                Some("Decline to self-identify"),
                ApplyBasis::Default,
            ),
            race,
            ask("PAN", Some("ABCDE1234F"), ApplyBasis::Default),
            ask(
                "Do you have a medical condition?",
                Some("No"),
                ApplyBasis::Default,
            ),
        ];
        desk.answer(form, proposed).unwrap();
        desk.end(stop(ApplyStop::Questions)).unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    let job = world.over(&id);
    assert_eq!(answers(&job).len(), 5);
    let open: Vec<_> = job["open"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["question"].as_str().unwrap())
        .collect();
    assert_eq!(open, ["PAN", "Do you have a medical condition?"]);
}

#[test]
fn a_question_proposed_again_as_optional_is_open_no_longer() {
    let world = World::ready();
    let (seen, keep) = kept();
    world.attempt(move |_, desk, _| {
        let form = filled(desk, "The form");
        let mut hobby = ask("Hobby", None, ApplyBasis::Default);
        desk.answer(form, vec![hobby.clone()]).unwrap();
        keep.lock()
            .unwrap()
            .push(go(&desk.click(form, "Next", false).unwrap()));
        hobby.required = false;
        desk.answer(form, vec![hobby]).unwrap();
        keep.lock()
            .unwrap()
            .push(go(&desk.click(form, "Next", false).unwrap()));
        desk.end(stop(ApplyStop::Code)).unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    world.over(&id);
    assert_eq!(*seen.lock().unwrap(), [false, true]);
}

#[test]
fn the_same_page_is_written_down_once_with_its_latest_picture() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        let at = |text: &str, picture: u8| {
            desk.seen(Seen {
                address: "https://a.example/".into(),
                text: text.into(),
                picture: vec![picture],
                ..Seen::default()
            })
            .unwrap()
        };
        assert_eq!(at("One", 1), 1);
        assert_eq!(at("One", 2), 1);
        assert_eq!(at("Two", 3), 2);
        desk.end(stop(ApplyStop::Code)).unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    assert_eq!(world.stop_of(&id), "code");
    assert_eq!(pages(&world.over(&id)).len(), 2);
    let picture = world.query("picture", json!({"id": id, "page": 1, "after": false}));
    assert_eq!(picture["data"], STANDARD.encode([2]));
}

#[test]
fn a_removed_resume_is_deleted_unless_it_was_sent() {
    let world = World::ready();
    let id = world.add("globex", "a");
    world.run();
    world.over(&id);
    world.act("pause", Value::Null);
    let resumes = || world.query("profile", Value::Null)["resumes"].clone();
    let sent = resumes()[0]["id"].as_str().unwrap().to_string();
    let pdf = STANDARD.encode("%PDF-1.4\nAn unused resume about llamas.");
    world.act(
        "resume_add",
        json!({"name": "Spare", "about": "", "data": pdf}),
    );
    let spare = resumes()[1]["id"].as_str().unwrap().to_string();
    let data = world.dir.path().join("modules/apply");
    let file = |id: &str| data.join("resumes").join(format!("{id}.pdf"));

    let kept = world.act("resume_remove", json!({"id": sent}));
    assert!(kept["message"].as_str().unwrap().contains("kept"), "{kept}");
    assert!(file(&sent).exists());

    let gone = world.act("resume_remove", json!({"id": spare}));
    assert_eq!(gone["undo"], Value::Null);
    assert!(!file(&spare).exists());
    for name in ["apply.db", "apply.db-wal"] {
        let bytes = fs::read(data.join(name)).unwrap_or_default();
        let db = rusqlite::Connection::open(data.join("apply.db")).unwrap();
        db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .unwrap();
        let after = fs::read(data.join(name)).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&after).contains("llamas"),
            "{name} {}",
            bytes.len()
        );
    }
}

#[test]
fn a_password_is_only_for_a_safe_page() {
    let world = World::ready();
    world.act("import", json!({"text": IMPORT}));
    world.act("import_accept", Value::Null);
    world.attempt(|_, desk, _| {
        assert!(desk.login("http://jobs.globex.example/signin").is_none());
        assert!(
            desk.new_login("http://careers.globex.example/join", 8, false)
                .is_err()
        );
        assert!(desk.login("https://jobs.globex.example/signin").is_some());
        assert!(desk.new_login("http://127.0.0.1:9/join", 8, false).is_ok());
        assert!(desk.new_login("http://localhost/join", 8, false).is_ok());
        desk.end(stop(ApplyStop::Code)).unwrap();
    });
    let id = world.add("globex", "a");
    world.run();
    // A failed assertion in there would leave the job as trouble.
    assert_eq!(world.stop_of(&id), "code");
}

#[test]
fn pick_leaves_alone_what_has_had_an_attempt() {
    let world = World::ready();
    world.attempt(|_, desk, _| {
        page(desk, "A code, please");
        desk.end(stop(ApplyStop::Code)).unwrap();
    });
    let tried = world.add("globex", "a");
    world.run();
    world.over(&tried);
    world.act("pause", Value::Null);
    world.act("try_again", json!({"id": tried}));
    let others: Vec<_> = ["b", "c", "d"]
        .iter()
        .map(|t| world.add("globex", t))
        .collect();
    assert_eq!(world.job(&tried)["row"]["state"], "queued");
    for id in &others {
        assert_eq!(world.job(id)["row"]["stop"], "pick");
    }
}

#[test]
fn links_that_differ_by_a_route_in_the_fragment_are_two_postings() {
    let world = World::ready();
    let added = world.act(
        "add",
        json!({"links": "https://jobs.example.com/#/job/1 https://jobs.example.com/#!/job/2 \
            https://jobs.example.com/careers#apply https://jobs.example.com/careers#top",
            "review": false, "tailor": false, "resume": null, "start": true}),
    );
    assert_eq!(added["message"], "Added 3 jobs.");
}

#[test]
fn a_job_whose_turn_failed_lets_the_others_go_first() {
    let world = World::ready();
    let fake = world.fake.clone();
    world.attempt(move |_, desk, _| {
        if fake.faults.lock().unwrap().is_empty() {
            fill(desk, vec![name()]);
        }
    });
    world.fake.faults.lock().unwrap().push_back(network());
    let first = world.add("globex", "a");
    let second = world.add("initech", "b");
    world.run();
    until(|| (!world.query("list", Value::Null)["held"].is_null()).then_some(()));
    world.fake.now.fetch_add(60, Ordering::SeqCst);
    world.fact("Nickname", "Sam");
    assert_eq!(world.stop_of(&second), "applied");
    assert_eq!(world.stop_of(&first), "applied");
    let ran = world.fake.ran.lock().unwrap().clone();
    let companies: Vec<bool> = ran.iter().map(|link| link.contains("globex")).collect();
    assert_eq!(companies, [true, false, true]);
}
