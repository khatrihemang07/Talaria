//! Money between the user's own accounts, card bills and loans.

use super::*;

fn transfer(derived: &Derived, out: i64, back: i64) {
    assert_eq!(way(derived, out), Way::Transfer);
    assert_eq!(way(derived, back), Way::Transfer);
    assert_eq!(derived.lines[&out].other, Some(back));
    assert_eq!(derived.lines[&back].other, Some(out));
    assert_eq!(derived.lines[&out].payee, None);
}

fn moved() -> Vec<Held> {
    vec![
        paid(1, "2026-03-04", 5000, "INF/INFT/000/x/Self"),
        on(SECOND, got(2, "2026-03-05", 5000, "NEFT UTR 00")),
    ]
}

#[test]
fn an_amount_that_fits_one_pair_within_a_day_is_a_transfer() {
    transfer(&run(&moved()), 1, 2);
}

#[test]
fn two_days_apart_or_two_that_fit_are_left_alone() {
    let mut late = moved();
    late[1].date = "2026-03-06".into();
    assert_eq!(way(&run(&late), 1), Way::Out);

    let mut rival = moved();
    rival.push(on(SECOND, got(3, "2026-03-04", 5000, "NEFT UTR 01")));
    let derived = run(&rival);
    assert_eq!(way(&derived, 1), Way::Out);
    assert_eq!(way(&derived, 2), Way::In);
}

#[test]
fn a_reference_or_an_account_number_settles_a_rival() {
    let mut held = moved();
    held.push(on(SECOND, got(3, "2026-03-04", 5000, "NEFT UTR 01")));
    held[0].reference = Some("000011112222".into());
    held[2].reference = Some("000011112222".into());
    transfer(&run(&held), 1, 3);

    let mut held = moved();
    held[0] = paid(1, "2026-03-04", 5000, "NEFT to XXXXXXXX7305");
    held[1].date = "2026-03-04".into();
    held.push(on(CARD, got(3, "2026-03-04", 5000, "PAYMENT RECEIVED")));
    transfer(&run(&held), 1, 2);
}

fn bill(receipts: &[(i64, i64)]) -> Vec<Held> {
    let mut held = vec![paid(
        1,
        "2026-03-04",
        9000,
        &upi("CRED CLU", "cred.club@okx", "a"),
    )];
    for (i, (account, rupees)) in receipts.iter().enumerate() {
        let id = 2 + i64::try_from(i).unwrap_or(0);
        held.push(on(
            *account,
            got(id, "2026-03-05", *rupees, "BBPS PAYMENT RECEIVED"),
        ));
    }
    held
}

#[test]
fn one_payment_split_over_cards_points_at_the_largest() {
    let derived = run(&bill(&[(CARD, 3000), (OTHER_CARD, 6040)]));
    assert_eq!(derived.lines[&1].other, Some(3));
    for receipt in [2, 3] {
        assert_eq!(way(&derived, receipt), Way::Transfer);
        assert_eq!(derived.lines[&receipt].other, Some(1));
    }
    assert_eq!(derived.partly, 0);
}

#[test]
fn a_bill_covered_in_part_counts_as_spent_and_is_tallied() {
    let derived = run(&bill(&[(CARD, 3000)]));
    assert_eq!(way(&derived, 1), Way::Out);
    assert_eq!(category(&derived, 1), "other");
    assert_eq!(way(&derived, 2), Way::Aside);
    assert_eq!(derived.partly, 1);
}

#[test]
fn receipts_a_hair_short_of_the_payment_settle_it() {
    // Coins or cashback paid the last part.
    let derived = run(&bill(&[(CARD, 3000), (OTHER_CARD, 5950)]));
    assert_eq!(way(&derived, 1), Way::Transfer);
    assert_eq!(derived.partly, 0);
}

#[test]
fn receipts_more_than_a_hundredth_short_leave_it_spent() {
    let derived = run(&bill(&[(CARD, 3000), (OTHER_CARD, 5900)]));
    assert_eq!(way(&derived, 1), Way::Out);
    assert_eq!(derived.partly, 1);
}

#[test]
fn more_than_fifty_rupees_extra_is_no_match() {
    let derived = run(&bill(&[(CARD, 9051)]));
    assert_eq!(way(&derived, 1), Way::Out);
    assert_eq!(way(&derived, 2), Way::Aside);
}

#[test]
fn a_bill_of_a_card_with_no_statements_is_spent_under_other() {
    let derived = run(&bill(&[]));
    assert_eq!(
        (way(&derived, 1), category(&derived, 1)),
        (Way::Out, "other")
    );
    assert_eq!(derived.partly, 0);
}

#[test]
fn loans() {
    let derived = run(&[
        paid(1, "2026-03-04", 7000, "ACH/LANTERN/000"),
        on(LOAN, got(2, "2026-03-04", 7000, "EMI RECEIVED")),
        on(LOAN, paid(3, "2026-03-05", 90, "INTEREST")),
        paid(4, "2026-04-04", 7000, "NEFT to 000000006677"),
    ]);
    assert_eq!(
        (way(&derived, 1), category(&derived, 1)),
        (Way::Out, "loans")
    );
    assert_eq!(
        (way(&derived, 4), category(&derived, 4)),
        (Way::Out, "loans")
    );
    for id in [2, 3] {
        assert_eq!(way(&derived, id), Way::Loan);
        assert_eq!(derived.lines[&id].payee, None);
    }
}

#[test]
fn what_the_user_says_is_no_transfer_never_pairs_again() {
    let mut chosen = choices();
    chosen.not_transfers = [1, 2].into();
    let derived = derive(&moved(), &own(), &chosen);
    assert_eq!(way(&derived, 1), Way::Out);
    assert_eq!(way(&derived, 2), Way::In);

    chosen.not_transfers = [1, 2].into();
    let derived = derive(&bill(&[(CARD, 9000)]), &own(), &chosen);
    assert_eq!(way(&derived, 1), Way::Out);
    assert_eq!(way(&derived, 2), Way::Aside);
}

/// The bill of [`bill`], where the second card's statements end on `end`.
fn ending(end: &str, held: &[Held], chosen: &Choices) -> Derived {
    let mut own = own();
    for account in &mut own {
        if account.id == OTHER_CARD {
            let day = crate::text::days(end).unwrap_or_default();
            account.covered = vec![(day - 30, day)];
        }
    }
    derive(held, &own, chosen)
}

fn awaiting(held: &[Held]) -> Derived {
    ending("2026-02-28", held, &choices())
}

fn waiting(derived: &Derived, id: i64) -> Option<i64> {
    derived.lines[&id].waiting
}

#[test]
fn a_payment_part_received_while_a_card_is_awaited_counts_nowhere() {
    let derived = awaiting(&bill(&[(CARD, 3000)]));
    assert_eq!(way(&derived, 1), Way::Transfer);
    assert_eq!(derived.lines[&1].category, None);
    assert_eq!(derived.lines[&1].payee, None);
    assert_eq!(waiting(&derived, 1), Some(600_000));
    assert_eq!(derived.lines[&1].other, Some(2));
    assert_eq!(way(&derived, 2), Way::Transfer);
    assert_eq!(derived.lines[&2].other, Some(1));
    assert_eq!(waiting(&derived, 2), None);
}

#[test]
fn a_payment_not_received_at_all_while_a_card_is_awaited_waits_whole() {
    let derived = awaiting(&bill(&[]));
    assert_eq!(way(&derived, 1), Way::Transfer);
    assert_eq!(derived.lines[&1].other, None);
    assert_eq!(waiting(&derived, 1), Some(900_000));
}

#[test]
fn the_late_statement_settles_it() {
    let held = bill(&[(CARD, 3000), (OTHER_CARD, 6000)]);
    let derived = ending("2026-03-31", &held, &choices());
    assert_eq!(way(&derived, 1), Way::Transfer);
    assert_eq!(waiting(&derived, 1), None);
    assert_eq!(derived.lines[&1].other, Some(3));
}

#[test]
fn a_card_is_awaited_from_the_day_after_its_statements_for_45_days() {
    // The payment is of 4 March.
    for (end, expected) in [
        ("2026-03-04", Way::Out),
        ("2026-03-03", Way::Transfer),
        ("2026-01-18", Way::Transfer),
        ("2026-01-17", Way::Out),
    ] {
        let derived = ending(end, &bill(&[(CARD, 3000)]), &choices());
        assert_eq!(way(&derived, 1), expected, "{end}");
    }
}

#[test]
fn a_receipt_two_open_payments_could_take_is_given_to_neither() {
    let mut held = bill(&[(CARD, 3000)]);
    let text = upi("CRED CLU", "cred.club@okx", "a");
    held.push(paid(3, "2026-03-05", 7000, &text));
    let derived = awaiting(&held);
    assert_eq!(way(&derived, 2), Way::Aside);
    for (id, paise) in [(1, 900_000), (3, 700_000)] {
        assert_eq!(way(&derived, id), Way::Transfer, "{id}");
        assert_eq!(waiting(&derived, id), Some(paise), "{id}");
    }
    // One too small for the receipt is no rival.
    held[2].amount = 200_000;
    let derived = awaiting(&held);
    assert_eq!(waiting(&derived, 1), Some(600_000));
    assert_eq!(waiting(&derived, 3), Some(200_000));
}

#[test]
fn receipts_that_could_settle_it_two_ways_are_not_linked() {
    let derived = awaiting(&bill(&[(CARD, 9000), (CARD, 9000)]));
    assert_eq!(waiting(&derived, 1), Some(900_000));
    assert_eq!(way(&derived, 2), Way::Aside);
}

#[test]
fn a_waiting_payment_said_to_be_no_transfer_counts() {
    let mut chosen = choices();
    chosen.not_transfers = [1, 2].into();
    let derived = ending("2026-02-28", &bill(&[(CARD, 3000)]), &chosen);
    assert_eq!(
        (way(&derived, 1), category(&derived, 1)),
        (Way::Out, "other")
    );
    assert_eq!(waiting(&derived, 1), None);
    assert_eq!(way(&derived, 2), Way::Aside);
}

#[test]
fn a_card_long_silent_beside_the_newest_statement_is_not_awaited() {
    let day = |date| crate::text::days(date).unwrap_or_default();
    // The card stopped on 28 February; the bank account's statements run on.
    for (newest, expected) in [("2026-04-29", Way::Transfer), ("2026-04-30", Way::Out)] {
        let mut own = own();
        for account in &mut own {
            let end = match account.id {
                SAVINGS => day(newest),
                OTHER_CARD => day("2026-02-28"),
                _ => continue,
            };
            account.covered = vec![(end - 30, end)];
        }
        let derived = derive(&bill(&[(CARD, 3000)]), &own, &choices());
        assert_eq!(way(&derived, 1), expected, "{newest}");
    }
}

#[test]
fn a_receipt_is_one_however_any_of_its_printings_begins() {
    let mut held = bill(&[(CARD, 9000)]);
    held[1].printed = vec![
        "Currency Points 100200 BBPS PAYMENT 12AB34CD56 INR".into(),
        "BBPS PAYMENT 12AB34CD56".into(),
    ];
    let derived = run(&held);
    assert_eq!(way(&derived, 1), Way::Transfer);
    assert_eq!(derived.lines[&1].other, Some(2));
    // Words about a payment further on make no receipt of a purchase given back.
    held[1].printed = vec!["ZORBA BBPS PAYMENT SERVICES SPRINGFIELD IN".into()];
    assert_eq!(way(&run(&held), 1), Way::Out);
}

/// Two payments of ₹9,000 and `receipts`, all on the days of [`bill`].
fn twice(receipts: &[(i64, i64)]) -> Vec<Held> {
    let mut held = bill(receipts);
    let text = upi("CRED CLU", "cred.club@okx", "a");
    held.push(paid(9, "2026-03-04", 9000, &text));
    held
}

#[test]
fn equal_payments_take_the_equal_receipts_in_order_while_a_card_is_awaited() {
    let held = twice(&[(CARD, 9000), (CARD, 9000)]);
    let derived = awaiting(&held);
    for (payment, receipt) in [(1, 2), (9, 3)] {
        assert_eq!(derived.lines[&payment].other, Some(receipt), "{payment}");
        assert_eq!(waiting(&derived, payment), None, "{payment}");
        assert_eq!(derived.lines[&receipt].other, Some(payment));
    }
    // With no card awaited, as before.
    assert_eq!(way(&run(&held), 1), Way::Out);
}

#[test]
fn one_receipt_for_two_equal_payments_is_given_to_neither() {
    let derived = awaiting(&twice(&[(CARD, 9000)]));
    assert_eq!(way(&derived, 2), Way::Aside);
    for id in [1, 9] {
        assert_eq!(waiting(&derived, id), Some(900_000), "{id}");
    }
}
