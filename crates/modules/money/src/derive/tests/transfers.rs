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
