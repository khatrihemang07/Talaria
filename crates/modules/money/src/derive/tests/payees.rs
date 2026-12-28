//! One payee for one real payee.

use super::*;

fn phonepe(mut held: Held, full: &str) -> Held {
    held.full_name = Some(full.into());
    held
}

#[test]
fn a_cut_name_joins_the_one_longer_name_it_can_mean() {
    let derived = run(&[
        paid(1, "2026-03-04", 500, &upi("ASHA KUM", "", "a")),
        phonepe(
            paid(2, "2026-04-04", 500, &upi("ASHA KUM", "9000@ok", "a")),
            "Asha Kumari",
        ),
    ]);
    assert_eq!(key(&derived, 1), key(&derived, 2));
    assert_eq!(name(&derived, 1), "Asha Kumari");
}

#[test]
fn a_cut_name_that_fits_two_stays_apart() {
    let derived = run(&[
        paid(1, "2026-03-04", 500, &upi("ASHA KUM", "", "a")),
        paid(2, "2026-04-04", 500, "NEFT-HARBN00000000-Asha Kumari-x-0"),
        paid(3, "2026-04-05", 500, "NEFT-HARBN00000000-Asha Kumble-x-0"),
    ]);
    assert_ne!(key(&derived, 1), key(&derived, 2));
    assert_ne!(key(&derived, 1), key(&derived, 3));
}

#[test]
fn the_upi_id_says_which_one_a_cut_name_is() {
    let derived = run(&[
        paid(1, "2026-03-04", 500, &upi("ASHA KUM", "ashakumar", "a")),
        phonepe(
            paid(
                2,
                "2026-04-04",
                500,
                &upi("ASHA KUM", "ashakumari@okx", "a"),
            ),
            "Asha Kumari",
        ),
        paid(3, "2026-04-05", 500, "NEFT-HARBN00000000-Asha Kumble-x-0"),
    ]);
    // The id is cut too, and only one longer id begins that way.
    assert_eq!(key(&derived, 1), key(&derived, 2));
}

#[test]
fn a_shared_handle_never_joins() {
    let derived = run(&[
        paid(
            1,
            "2026-03-04",
            500,
            &upi("ASHA KUM", "cf.shop@cashfree", "a"),
        ),
        paid(
            2,
            "2026-04-04",
            500,
            &upi("TARUN VE", "cf.shop@cashfree", "a"),
        ),
    ]);
    assert_ne!(key(&derived, 1), key(&derived, 2));
}

#[test]
fn names_that_disagree_under_one_id_stay_apart() {
    let derived = run(&[
        paid(1, "2026-03-04", 500, &upi("ASHA KUM", "pool@okx", "a")),
        paid(2, "2026-04-04", 500, &upi("TARUN VE", "pool@okx", "a")),
    ]);
    assert_ne!(key(&derived, 1), key(&derived, 2));
}

#[test]
fn a_known_brand_is_one_payee_however_it_is_printed() {
    let derived = run(&[
        paid(1, "2026-03-04", 500, &upi("SWIGGY", "swiggy@okx", "a")),
        on(
            CARD,
            paid(2, "2026-04-04", 500, "Swiggy Limited SPRINGFIELD IN"),
        ),
        on(
            CARD,
            paid(3, "2026-04-05", 500, "SWIGGY INSTAMART SPRINGFIELD IN"),
        ),
    ]);
    assert_eq!(key(&derived, 1), key(&derived, 2));
    assert_eq!(name(&derived, 1), "Swiggy");
    assert_eq!(name(&derived, 3), "Swiggy Instamart");
}

#[test]
fn a_key_lost_to_a_fuller_name_is_listed_and_its_choices_hold() {
    let first = paid(1, "2026-03-04", 500, &upi("ASHA KUM", "asha@okx", "a"));
    let before = run(std::slice::from_ref(&first));
    let old = key(&before, 1).to_owned();

    let mut chosen = choices();
    chosen.payees.insert(old.clone(), "family".into());
    chosen.names.insert(old.clone(), "Didi".into());
    let later = phonepe(
        paid(2, "2026-04-04", 500, &upi("ASHA KUM", "asha@okx", "a")),
        "Asha Kumari",
    );
    let after = derive(&[first, later], &own(), &chosen);

    let new = key(&after, 1);
    assert_ne!(new, old);
    assert_eq!(after.joined.get(&old).map(String::as_str), Some(new));
    assert_eq!(category(&after, 2), "family");
    assert_eq!(name(&after, 2), "Didi");
    assert_eq!(after.payees[new].read, "Asha Kumari");
    assert!(after.payees[new].placed);
}

#[test]
fn people_and_shops_are_told_apart() {
    let derived = run(&[
        paid(
            1,
            "2026-03-04",
            500,
            &upi("ASHA KUM", "9000000000@okx", "a"),
        ),
        paid(
            2,
            "2026-03-05",
            500,
            &upi("QUILL ST", "paytmqr00@paytm", "a"),
        ),
        paid(
            3,
            "2026-03-06",
            500,
            "NEFT-HARBN00000000-Nimbus Traders-x-0",
        ),
        paid(4, "2026-03-07", 500, "MAB SB CHARGES"),
    ]);
    let kind = |id| derived.payees[key(&derived, id)].kind;
    assert_eq!(kind(1), MoneyKind::Person);
    assert_eq!(kind(2), MoneyKind::Shop);
    assert_eq!(kind(3), MoneyKind::Shop);
    assert_eq!(kind(4), MoneyKind::Bank);
}

#[test]
fn phonepe_calling_a_shop_something_else_does_not_split_it() {
    let row = |id, date| paid(id, date, 500, &upi("ASHA DEV", "quill@okx", "a"));
    let derived = run(&[
        phonepe(row(1, "2026-03-04"), "Quill Stationery"),
        row(2, "2026-04-04"),
        paid(3, "2026-05-04", 500, &upi("ASHA DEV", "", "a")),
    ]);
    assert_eq!(key(&derived, 1), key(&derived, 2));
    assert_eq!(name(&derived, 2), "Quill Stationery");
}

#[test]
fn a_shared_handle_still_says_which_brand_was_paid() {
    let derived = run(&[paid(1, "2026-03-04", 500, &upi("", "cred.club@okx", "a"))]);
    assert_eq!(name(&derived, 1), "Card bill");
}

fn neft(id: i64, name: &str) -> Held {
    paid(
        id,
        "2026-03-04",
        500,
        &format!("NEFT-HARBN00000000-{name}-x-0"),
    )
}

#[test]
fn a_name_that_is_a_upi_id_gives_its_letters() {
    let bare = |id, full| phonepe(paid(id, "2026-03-04", 500, &upi("", "", "a")), full);
    let derived = run(&[
        bare(1, "tarun4821 okbank"),
        bare(2, "tarun4821@okbank"),
        bare(3, "orla9911 okbank"),
        phonepe(
            paid(4, "2026-03-04", 500, &upi("QUILL ST", "q@okx", "a")),
            "quill77 okbank",
        ),
        neft(5, "zed5150 okbank"),
    ]);
    let names: Vec<&str> = (1..=5).map(|id| name(&derived, id)).collect();
    assert_eq!(names, ["Tarun", "Tarun", "Orla", "Quill St", "Zed"]);
    assert_ne!(key(&derived, 1), key(&derived, 3));
}

#[test]
fn a_name_run_together_is_split_into_words() {
    for (printed, shown) in [
        ("AsmitaRaoKulkarni", "Asmita Rao Kulkarni"),
        ("PhonePe", "PhonePe"),
        ("JioMart", "JioMart"),
        ("McDonald's", "McDonald's"),
        ("AsmitaRao", "AsmitaRao"),
    ] {
        assert_eq!(name(&run(&[neft(1, printed)]), 1), shown);
    }
}

#[test]
fn a_qr_code_is_no_name() {
    let derived = run(&[
        phonepe(
            paid(1, "2026-03-04", 500, &upi("", "", "a")),
            "paytmqr1a2b3c",
        ),
        paid(2, "2026-03-04", 500, &upi("Q12345678@ybl", "", "a")),
        paid(
            3,
            "2026-03-04",
            500,
            &upi("paytmqr9z8y7x", "paytmqr9z8y7x@paytm", "a"),
        ),
    ]);
    for id in 1..=3 {
        let payee = &derived.payees[key(&derived, id)];
        assert_eq!(
            (payee.name.as_str(), payee.kind),
            ("UPI payment", MoneyKind::Shop),
            "{id}"
        );
    }
    assert_ne!(key(&derived, 1), key(&derived, 2));
}

#[test]
fn longer_names_that_are_beginnings_of_one_another_are_one_payee() {
    let cut = |id, name| paid(id, "2026-03-04", 500, &upi(name, "", "a"));
    let derived = run(&[
        cut(1, "SUNRISEB"),
        neft(2, "Sunrisebake"),
        neft(3, "Sunrisebakery"),
    ]);
    assert_eq!(key(&derived, 1), key(&derived, 2));
    assert_eq!(key(&derived, 1), key(&derived, 3));
    assert_eq!(name(&derived, 1), "Sunrisebakery");
    // All of them cut.
    let derived = run(&[cut(1, "SUNRISEB"), cut(2, "SUNRISEBAKE")]);
    assert_eq!(key(&derived, 1), key(&derived, 2));
}

/// ICICI's monthly statement prints the payee first, its date-range one last.
#[test]
fn both_places_icici_prints_a_name_give_one_payee() {
    let fields = "UPI/XXXshop@okx/UPI/CEDAR BANK LTD/IBL0123456789abcdef0123456789abcdef";
    let derived = run(&[
        paid(
            1,
            "2026-03-04",
            500,
            &format!("Quill Books {fields}/DELE-asha fenwi"),
        ),
        paid(
            2,
            "2026-03-05",
            500,
            &format!("{fields}/DELE-asha fenwiQuill Books"),
        ),
    ]);
    assert_eq!(name(&derived, 1), "Quill Books");
    assert_eq!(name(&derived, 2), "Quill Books");
    assert_eq!(key(&derived, 1), key(&derived, 2));
}

/// A choice made while date-range rows had no name still holds once they part ways by name.
#[test]
fn a_choice_made_before_the_payee_after_the_remark_was_read_is_kept() {
    let line = |payee: &str| {
        format!("UPI/XXXshop@okx/UPI/CEDAR BANK LTD/IBL0123456789abcdef/DELE-asha fenwi{payee}")
    };
    let unread = run(&[paid(1, "2026-03-04", 500, &line(""))]);
    assert_eq!(name(&unread, 1), "UPI payment");
    let mut chosen = choices();
    chosen
        .payees
        .insert(key(&unread, 1).to_owned(), "family".into());
    let held = [
        paid(1, "2026-03-04", 500, &line("Orla Fenwick")),
        paid(2, "2026-03-05", 500, &line("Orla Fenwick")),
        paid(3, "2026-03-06", 500, &line("Quill Books")),
    ];
    let derived = derive(&held, &own(), &chosen);
    assert_eq!(name(&derived, 1), "Orla Fenwick");
    assert_eq!(category(&derived, 1), "family");
}
