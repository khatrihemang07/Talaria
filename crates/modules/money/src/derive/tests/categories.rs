//! What money was for, and money back.

use super::*;

fn shop(id: i64, out: bool, text: &str) -> Held {
    let mut held = paid(id, "2026-03-04", 500, &upi(text, "paytmqr1@paytm", "a"));
    held.out = out;
    held
}

#[test]
fn brands_people_banks_and_the_rest() {
    let derived = run(&[
        shop(1, true, "SWIGGY"),
        paid(
            2,
            "2026-03-04",
            500,
            &upi("ASHA KUM", "9000000000@okx", "a"),
        ),
        shop(3, true, "QUILL ST"),
        paid(4, "2026-03-04", 500, "MAB SB CHARGES"),
        paid(
            5,
            "2026-03-04",
            500,
            "WDL TFR ATM WDL ATM CASH 0042 MARKET ROAD",
        ),
        paid(6, "2026-03-04", 500, "ACH/BAJAJ FINANCE/000"),
    ]);
    let all: Vec<&str> = (1..=6).map(|id| category(&derived, id)).collect();
    assert_eq!(
        all,
        [
            "eating_out",
            "friends",
            "unsorted",
            "other",
            "unsorted",
            "loans"
        ]
    );
    let placed = |id| derived.payees[key(&derived, id)].placed;
    assert!(placed(1) && !placed(2) && !placed(3));
}

#[test]
fn the_users_choices_come_first() {
    let held = [shop(1, true, "SWIGGY"), shop(2, true, "SWIGGY")];
    let swiggy = key(&run(&held), 1).to_owned();
    let mut chosen = choices();
    chosen.payees.insert(swiggy.clone(), "family".into());
    chosen.transactions.insert(2, "travel".into());
    let derived = derive(&held, &own(), &chosen);
    assert_eq!(category(&derived, 1), "family");
    assert_eq!(category(&derived, 2), "travel");
    assert!(derived.lines[&2].only_this && !derived.lines[&1].only_this);
    assert_eq!(derived.payees[&swiggy].category, "family");
}

#[test]
fn a_removed_category_is_followed_and_never_returned() {
    let mut chosen = choices();
    chosen.categories.remove("eating_out");
    chosen.moved.insert("eating_out".into(), "gone".into());
    chosen.moved.insert("gone".into(), "other".into());
    let held = [shop(1, true, "SWIGGY")];
    assert_eq!(category(&derive(&held, &own(), &chosen), 1), "other");

    chosen.moved.insert("gone".into(), "eating_out".into());
    assert_eq!(category(&derive(&held, &own(), &chosen), 1), "unsorted");

    chosen.moved.insert("eating_out".into(), "unsorted".into());
    assert_eq!(category(&derive(&held, &own(), &chosen), 1), "unsorted");
}

#[test]
fn money_back_is_a_refund_from_a_shop_and_never_from_a_person() {
    let derived = run(&[
        shop(1, false, "SWIGGY"),
        got(2, "2026-03-04", 50, &upi("ASHA KUM", "9000000000@okx", "a")),
        paid(3, "2026-03-03", 50, &upi("ASHA KUM", "9000000000@okx", "a")),
        got(
            4,
            "2026-03-04",
            90_000,
            "NEFT-HARBN00000000-Nimbus Technologies-salary-0",
        ),
        got(5, "2026-03-04", 10, "CMS/ 0000 REFUND/x"),
        got(6, "2026-03-04", 40, "INTEREST CREDIT"),
    ]);
    assert_eq!(
        (way(&derived, 1), category(&derived, 1)),
        (Way::Refund, "eating_out")
    );
    assert_eq!(way(&derived, 2), Way::In);
    assert_eq!(way(&derived, 4), Way::In);
    assert_eq!(way(&derived, 5), Way::Refund);
    assert_eq!(way(&derived, 6), Way::In);
    assert_eq!(derived.lines[&4].category, None);
}

#[test]
fn a_company_paid_before_sends_money_back() {
    let neft = "NEFT-HARBN00000000-Nimbus Traders-x-0";
    let derived = run(&[
        paid(1, "2026-03-01", 500, neft),
        got(2, "2026-03-04", 500 - 1, neft),
    ]);
    assert_eq!(way(&derived, 2), Way::Refund);
}
