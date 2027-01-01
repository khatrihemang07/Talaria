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
            "food.delivery",
            "people",
            "unsorted",
            "other.charges",
            "other.cash",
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
    chosen.transactions.insert(2, "trips.bus".into());
    let derived = derive(&held, &own(), &chosen);
    assert_eq!(category(&derived, 1), "family");
    assert_eq!(category(&derived, 2), "trips.bus");
    assert!(derived.lines[&2].only_this && !derived.lines[&1].only_this);
    assert_eq!(derived.payees[&swiggy].category, "family");
}

#[test]
fn a_removed_category_is_followed_and_never_returned() {
    let mut chosen = choices();
    chosen.categories.remove("food.delivery");
    chosen.moved.insert("food.delivery".into(), "gone".into());
    chosen.moved.insert("gone".into(), "other".into());
    let held = [shop(1, true, "SWIGGY")];
    assert_eq!(category(&derive(&held, &own(), &chosen), 1), "other");

    chosen.moved.insert("gone".into(), "food.delivery".into());
    assert_eq!(category(&derive(&held, &own(), &chosen), 1), "unsorted");

    chosen
        .moved
        .insert("food.delivery".into(), "unsorted".into());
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
        // Paid before, so what comes from it is money back. Another, never paid, sends money.
        paid(7, "2026-03-01", 500, &upi("SWIGGY", "paytmqr1@paytm", "a")),
        got(8, "2026-03-04", 500, &upi("ZOMATO", "paytmqr2@paytm", "a")),
    ]);
    assert_eq!(way(&derived, 8), Way::In);
    assert_eq!(
        (way(&derived, 1), category(&derived, 1)),
        (Way::Refund, "food.delivery")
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

fn placed_as(derived: &Derived, id: i64) -> (&str, &str, bool) {
    let payee = &derived.payees[key(derived, id)];
    (&payee.name, &payee.category, payee.placed)
}

#[test]
fn every_wording_of_a_card_bill_is_one_payee() {
    let derived = run(&[
        paid(1, "2026-03-01", 100, &upi("CRED", "", "a")),
        paid(2, "2026-03-02", 200, &upi("", "cred.club@okx", "a")),
        paid(
            3,
            "2026-03-03",
            300,
            &upi("QUILL ST", "quill@okx", "payment on CRED"),
        ),
        paid(
            4,
            "2026-03-04",
            400,
            "BIL/000000000000/Harbour BANK CREDIT CA/000000",
        ),
        paid(5, "2026-03-05", 500, "SBICARD FOR BILLDESK 000000"),
        paid(
            6,
            "2026-03-06",
            600,
            "TO TRANSFER-INB SBI CREDIT CARD PAYMENT",
        ),
    ]);
    for id in 1..=6 {
        assert_eq!(
            placed_as(&derived, id),
            ("Card bill", "other", true),
            "{id}"
        );
        assert_eq!(key(&derived, id), key(&derived, 1), "{id}");
    }
}

#[test]
fn a_note_about_a_card_does_not_make_a_person_a_card_bill() {
    let derived = run(&[paid(
        1,
        "2026-03-01",
        100,
        &upi("ASHA KUM", "asha@okx", "credit card"),
    )]);
    assert_eq!(name(&derived, 1), "Asha Kum");
}

#[test]
fn upi_lite_top_ups_and_card_instalments() {
    let derived = run(&[
        paid(1, "2026-03-01", 500, &upi("UPILITE", "", "a")),
        paid(
            2,
            "2026-03-02",
            500,
            "UPL/000000000000/Add money/Harbour/AXL0000",
        ),
        paid(
            3,
            "2026-03-03",
            500,
            &upi("ASHA KUM", "asha@okx", "UPI LITE"),
        ),
        on(
            CARD,
            paid(4, "2026-03-04", 900, "FP EMI 02/06(EXCL TAX 12.34)"),
        ),
    ]);
    for id in 1..=3 {
        assert_eq!(placed_as(&derived, id), ("UPI Lite", "other", true), "{id}");
    }
    assert_eq!(placed_as(&derived, 4), ("Card EMI", "other", true));
}

#[test]
fn plain_words_place_a_shop_and_never_a_person() {
    for (text, expected) in [
        ("Lumen Fuels", "transport.fuel"),
        ("Lumen Travels", "trips"),
        ("Orla Bus", "trips.bus"),
        ("Orla Transport", "transport"),
        // "Super" is as often "super speciality", cut off.
        ("Orla Hospital Super", "health.doctor"),
        ("Quill Super Market", "food.groceries"),
        ("Orla Dhaba", "food.eating_out"),
        ("Orla Sweets", "food.eating_out"),
        ("Quill Kirana", "food.groceries"),
        ("Quill Super Bazar", "food.groceries"),
        ("Zed Pharmacy", "health.pharmacy"),
        ("Zed Medical", "health.pharmacy"),
        ("Zed Broadband", "bills.internet"),
        ("Zed Electricity", "home.electricity"),
        ("Zed Gas", "home.gas"),
        ("Zed Water", "home.water"),
        ("Pippa College", "other"),
        ("Zed Salon", "other"),
        ("Zed Superspeciality Hospital", "health.doctor"),
        ("Zed Diagnostic", "health.doctor"),
        ("Zed Gym", "leisure.gym"),
        ("Zed Badminton", "leisure.sports"),
        ("Zed Turf", "leisure.sports"),
        ("Zed Cinema", "leisure.movies"),
        ("Zed Jewellers", "shopping"),
    ] {
        let derived = run(&[paid(1, "2026-03-01", 100, &upi(text, "q@okx", "a"))]);
        let payee = &derived.payees[key(&derived, 1)];
        assert_eq!(
            (payee.category.as_str(), payee.placed),
            (expected, true),
            "{text}"
        );
        assert_eq!(payee.kind, MoneyKind::Shop, "{text}");
    }
    // A "hotel" is as often a place to eat: a shop, and unplaced.
    for text in ["Orla Hotel", "Orla Hospitality"] {
        let derived = run(&[paid(1, "2026-03-01", 100, &upi(text, "q@okx", "a"))]);
        let payee = &derived.payees[key(&derived, 1)];
        assert_eq!(
            (payee.category.as_str(), payee.placed, payee.kind),
            ("unsorted", false, MoneyKind::Shop),
            "{text}"
        );
    }
    // Only whole words.
    let derived = run(&[paid(
        1,
        "2026-03-01",
        100,
        &upi("Asha Gascoyne", "a@okx", "a"),
    )]);
    assert_eq!(category(&derived, 1), "people");
}

#[test]
fn more_brands() {
    for (text, expected) in [
        ("AbhiBus", "trips.bus"),
        ("ASSPL", "shopping"),
        ("Amazon Seller Services", "shopping"),
        ("State Bank Collect", "other"),
        ("KSRTC", "trips.bus"),
        ("MSRTC", "trips.bus"),
        ("Swiggy", "food.delivery"),
        ("Starbucks", "food.eating_out"),
        ("Zepto", "food.groceries"),
        ("Uber", "transport.cabs"),
        ("Indian Oil", "transport.fuel"),
        ("FASTag", "transport.tolls"),
        ("Delhi Metro", "transport"),
        ("IRCTC", "trips.trains"),
        ("IndiGo", "trips.flights"),
        ("Agoda", "trips.hotels"),
        ("MakeMyTrip", "trips"),
        ("Airtel", "bills.mobile"),
        ("Hathway", "bills.internet"),
        ("Tata Play", "bills"),
        ("Netflix", "bills.subscriptions"),
        ("BESCOM", "home.electricity"),
        ("Indane", "home.gas"),
        ("Urban Company", "home"),
        ("Star Health", "insurance"),
        ("Zerodha", "investments.stocks"),
        ("Groww", "investments.mutual_funds"),
        ("ICCLGRO", "investments.mutual_funds"),
        ("PPF", "investments"),
        ("BookMyShow", "leisure.events"),
        ("PVR", "leisure.movies"),
    ] {
        let derived = run(&[paid(1, "2026-03-01", 100, &upi(text, "", "a"))]);
        assert_eq!(category(&derived, 1), expected, "{text}");
    }
}

#[test]
fn a_reversal_goes_back_to_who_was_paid() {
    let mut sent = paid(1, "2026-03-01", 500, &upi("SWIGGY", "swiggy@okx", "a"));
    let mut back = got(2, "2026-03-02", 500, "UPI/REV/000011112222");
    sent.reference = Some("000011112222".into());
    back.reference = Some("000011112222".into());
    let derived = run(&[
        sent,
        back,
        got(3, "2026-03-03", 70, "UPI/000033334444/REVERSAL"),
    ]);
    assert_eq!(key(&derived, 2), key(&derived, 1));
    assert_eq!(
        (way(&derived, 2), category(&derived, 2)),
        (Way::Refund, "food.delivery")
    );
    assert_eq!(way(&derived, 3), Way::In);
    let lone = &derived.payees[key(&derived, 3)];
    assert_eq!((lone.name.as_str(), lone.placed), ("UPI reversal", true));
}

#[test]
fn a_purchase_moved_to_instalments_is_cancelled() {
    let row = |id, date, out, rupees, text| {
        let mut held = on(CARD, paid(id, date, rupees, text));
        held.out = out;
        held
    };
    let moved = "TRANSFER TO MERCHANT EMI";
    let derived = run(&[
        row(1, "2026-01-05", true, 9000, "CROMA SPRINGFIELD IN"),
        row(2, "2026-03-01", true, 9000, "DECATHLON SPRINGFIELD IN"),
        row(3, "2026-03-02", false, 9000, moved),
        row(4, "2026-03-03", false, 9000, moved),
        row(5, "2026-03-04", false, 9000, moved),
        row(6, "2026-06-30", false, 700, moved),
        row(7, "2026-03-05", true, 1600, "FP EMI 01/06(EXCL TAX 12.34)"),
    ]);
    // Nearest first, each once.
    for (back, purchase) in [(3, 2), (4, 1)] {
        assert_eq!(way(&derived, back), Way::Refund);
        assert_eq!(key(&derived, back), key(&derived, purchase));
        assert_eq!(category(&derived, back), category(&derived, purchase));
    }
    assert_eq!(way(&derived, 5), Way::Aside);
    assert_eq!(way(&derived, 6), Way::Aside);
    assert_eq!(
        (name(&derived, 7), category(&derived, 7)),
        ("Card EMI", "other")
    );
}

#[test]
fn plain_words_in_their_other_forms() {
    for (text, expected) in [
        ("Lumen Petroleums", "transport.fuel"),
        ("Lumen Petrol Eums", "transport.fuel"),
        ("Orla Foo Ds", "food.eating_out"),
        ("Quill Bazaar", "food.groceries"),
        ("Quill Supermart", "food.groceries"),
        ("Zed And Co", "unsorted"),
        ("Zed & Co", "unsorted"),
        ("Zed Traders", "unsorted"),
        ("Zed Enterprise", "unsorted"),
        ("Zed Agency", "unsorted"),
        ("Zed Electronics", "unsorted"),
    ] {
        let derived = run(&[paid(1, "2026-03-01", 100, &upi(text, "q@okx", "a"))]);
        let payee = &derived.payees[key(&derived, 1)];
        assert_eq!(payee.category, expected, "{text}");
        assert_eq!(payee.kind, MoneyKind::Shop, "{text}");
    }
}

const TO_EMI: &str = "TRANSFER TO MERCHANT EMI";

/// A row of the card: a purchase, or with `out` off the credit that moves one to instalments.
fn carded(id: i64, date: &str, out: bool, rupees: i64, text: &str) -> Held {
    let mut held = on(CARD, paid(id, date, rupees, text));
    held.out = out;
    held
}

fn month_of(id: i64, date: &str, rupees: i64, number: u32) -> Held {
    let text = format!("FP EMI {number:02}/03(EXCL TAX 12.34)");
    carded(id, date, true, rupees, &text)
}

fn part(derived: &Derived, id: i64) -> Option<(u32, u32, Option<i64>)> {
    let part = derived.lines[&id].part;
    part.map(|p| (p.number, p.of, p.purchase))
}

/// A purchase of ₹9,000 moved to three instalments.
fn plan() -> Vec<Held> {
    vec![
        carded(1, "2026-03-04", true, 9000, "CROMA SPRINGFIELD IN"),
        carded(2, "2026-03-06", false, 9000, TO_EMI),
        month_of(3, "2026-03-17", 3100, 1),
        month_of(4, "2026-04-17", 3090, 2),
        month_of(5, "2026-05-17", 3080, 3),
    ]
}

#[test]
fn an_instalment_is_spent_as_the_purchase_it_pays_for() {
    let derived = run(&plan());
    for (id, number) in [(3, 1), (4, 2), (5, 3)] {
        assert_eq!(part(&derived, id), Some((number, 3, Some(1))), "{id}");
        assert_eq!(name(&derived, id), "Croma", "{id}");
        assert_eq!(
            (way(&derived, id), category(&derived, id)),
            (Way::Out, "shopping")
        );
        assert_eq!(derived.lines[&id].part.map(|p| p.plan), Some(3), "{id}");
    }
    // The purchase is cancelled, so that the instalments alone are spent.
    assert_eq!(way(&derived, 2), Way::Refund);
    assert_eq!(part(&derived, 1), None);
}

#[test]
fn an_instalment_no_purchase_can_be_told_for_is_card_emi_under_other() {
    // Two purchases' credits fit it.
    let mut held = plan();
    held.push(carded(6, "2026-03-07", false, 9000, TO_EMI));
    let derived = run(&held);
    for id in [3, 4, 5] {
        assert_eq!(part(&derived, id).map(|p| p.2), Some(None), "{id}");
        assert_eq!(placed_as(&derived, id), ("Card EMI", "other", true), "{id}");
        assert_eq!(way(&derived, id), Way::Out);
    }
    // Still one plan.
    assert_eq!(derived.lines[&5].part.map(|p| p.plan), Some(3));
}

#[test]
fn two_plans_at_once_each_take_their_own_purchase() {
    let mut held = plan();
    held.extend([
        carded(11, "2026-03-05", true, 30_000, "DECATHLON SPRINGFIELD IN"),
        carded(12, "2026-03-06", false, 30_000, TO_EMI),
        month_of(13, "2026-03-17", 10_300, 1),
        month_of(14, "2026-04-17", 10_280, 2),
    ]);
    let derived = run(&held);
    for id in [3, 4, 5] {
        assert_eq!(part(&derived, id).map(|p| p.2), Some(Some(1)), "{id}");
    }
    for id in [13, 14] {
        assert_eq!(part(&derived, id).map(|p| p.2), Some(Some(11)), "{id}");
        assert_eq!(name(&derived, id), "Decathlon");
        assert_eq!(derived.lines[&id].part.map(|p| p.plan), Some(13));
    }
}

#[test]
fn two_plans_that_look_alike_are_left_unlinked() {
    let mut held = plan();
    held.extend([
        carded(11, "2026-03-04", true, 9000, "DECATHLON SPRINGFIELD IN"),
        carded(12, "2026-03-06", false, 9000, TO_EMI),
        month_of(13, "2026-03-17", 3100, 1),
        month_of(14, "2026-04-17", 3090, 2),
    ]);
    let derived = run(&held);
    for id in [3, 4, 5, 13, 14] {
        assert_eq!(part(&derived, id).map(|p| p.2), Some(None), "{id}");
        assert_eq!(name(&derived, id), "Card EMI", "{id}");
    }
}

#[test]
fn the_category_chosen_for_the_instalment_comes_before_the_purchases_and_the_payees() {
    let held = plan();
    let croma = key(&run(&held), 1).to_owned();
    let mut chosen = choices();
    chosen.payees.insert(croma, "home".into());
    chosen.transactions.insert(1, "family".into());
    chosen.transactions.insert(4, "trips".into());
    let derived = derive(&held, &own(), &chosen);
    assert_eq!(category(&derived, 3), "family");
    assert_eq!(category(&derived, 4), "trips");
    assert!(derived.lines[&4].only_this && !derived.lines[&3].only_this);
    chosen.transactions.remove(&1);
    assert_eq!(category(&derive(&held, &own(), &chosen), 3), "home");
}

#[test]
fn a_purchase_moved_only_in_part_is_lowered_by_what_was_moved() {
    let derived = run(&[
        carded(1, "2026-03-04", true, 12_000, "CROMA SPRINGFIELD IN"),
        carded(2, "2026-03-06", false, 9000, TO_EMI),
        month_of(3, "2026-03-17", 3100, 1),
    ]);
    assert_eq!(way(&derived, 2), Way::Refund);
    assert_eq!(key(&derived, 2), key(&derived, 1));
    assert_eq!(part(&derived, 3), Some((1, 3, Some(1))));
}

#[test]
fn a_part_of_one_of_two_larger_purchases_or_of_an_old_one_is_not_guessed() {
    for other in ["2026-03-03", "2026-02-20"] {
        let mut held = vec![
            carded(1, "2026-03-04", true, 12_000, "CROMA SPRINGFIELD IN"),
            carded(2, "2026-03-06", false, 9000, TO_EMI),
            carded(3, other, true, 15_000, "DECATHLON SPRINGFIELD IN"),
        ];
        // More than a week before, the second is no candidate.
        if other == "2026-02-20" {
            held.remove(0);
        }
        let derived = run(&held);
        assert_eq!(way(&derived, 2), Way::Aside, "{other}");
    }
    // The amount itself comes before a larger one.
    let derived = run(&[
        carded(1, "2026-03-01", true, 9000, "CROMA SPRINGFIELD IN"),
        carded(2, "2026-03-04", true, 12_000, "DECATHLON SPRINGFIELD IN"),
        carded(3, "2026-03-06", false, 9000, TO_EMI),
    ]);
    assert_eq!(key(&derived, 3), key(&derived, 1));
}

#[test]
fn only_the_credit_that_moves_a_purchase_says_so() {
    let mut held = plan();
    held.push(carded(6, "2026-03-09", false, 100, "REVERSAL CROMA"));
    let derived = run(&held);
    assert_eq!(derived.lines[&2].moved, Some(1));
    assert_eq!(way(&derived, 6), Way::Refund);
    assert_eq!(derived.lines[&6].moved, None);
}

/// A second plan of three on the card beside [`plan`], moved two days after its purchase.
fn second(first: &str, later: &str, amounts: (i64, i64)) -> Vec<Held> {
    let mut held = plan();
    held.extend([
        carded(
            11,
            "2026-03-05",
            true,
            amounts.1 * 3 - 100,
            "DECATHLON SPRINGFIELD IN",
        ),
        carded(12, "2026-03-06", false, amounts.1 * 3 - 100, TO_EMI),
        month_of(13, first, amounts.0, 1),
        month_of(14, later, amounts.1, 2),
    ]);
    held
}

fn plans_of(held: &[Held]) -> Vec<(i64, i64)> {
    let derived = run(held);
    let mut found: Vec<(i64, i64)> = [3, 4, 5, 13, 14]
        .iter()
        .map(|&id| (id, derived.lines[&id].part.map_or(0, |p| p.plan)))
        .collect();
    found.sort_unstable();
    found
}

const TWO_PLANS: [(i64, i64); 5] = [(3, 3), (4, 3), (5, 3), (13, 13), (14, 13)];

#[test]
fn how_it_was_paid_places_it() {
    for (account, text, expected) in [
        (SAVINGS, "ATM WDL ATM CASH 0042 MARKET ROAD", "other.cash"),
        (SAVINGS, "MIN BAL CHARGES", "other.charges"),
        (CARD, "FINANCE CHARGE", "other.charges"),
        (CARD, "IGST DB @ 18.00%", "other.taxes"),
        (CARD, "ANNUAL FEE", "other.charges"),
        (SAVINGS, "ADVANCE TAX PAYMENT", "other.taxes"),
    ] {
        let derived = run(&[on(account, paid(1, "2026-03-01", 100, text))]);
        assert_eq!(category(&derived, 1), expected, "{text}");
    }
}

/// A payment to `name` with the payer's note.
fn noted(id: i64, name: &str, note: &str) -> Held {
    let upi_id = format!("{}@okx", name.to_lowercase().replace(' ', "."));
    paid(id, "2026-03-04", 500, &upi(name, &upi_id, note))
}

#[test]
fn a_clear_word_in_the_note_places_that_payment() {
    for (note, expected) in [
        ("march rent", "home.rent"),
        ("maid", "home.domestic_help"),
        ("cook salary", "home.domestic_help"),
        ("gym fees", "leisure.gym"),
        ("badminton", "leisure.sports"),
        ("football", "leisure.sports"),
        ("movie", "leisure.movies"),
        ("diesel", "transport.fuel"),
        ("vegetables", "food.groceries"),
        ("milk", "food.groceries"),
        ("dinner", "food.eating_out"),
        ("electricity", "home.electricity"),
        // A DTH or metro card recharge is no mobile one.
        ("recharge", "people"),
        ("medicine", "health.pharmacy"),
        ("doctor", "health.doctor"),
        ("parents", "people"),
        ("current", "people"),
    ] {
        let derived = run(&[noted(1, "ASHA KUM", note)]);
        assert_eq!(category(&derived, 1), expected, "{note}");
        // It says nothing of the next payment, so the person is still unplaced.
        assert!(!derived.payees[key(&derived, 1)].placed, "{note}");
    }
}

#[test]
fn a_note_places_only_what_nothing_before_it_does() {
    // A known brand and a telling name come first; money in has no category.
    let mut back = noted(3, "ASHA KUM", "rent");
    back.out = false;
    let derived = run(&[
        noted(1, "SWIGGY", "rent"),
        noted(2, "Zed Pharmacy", "rent"),
        back,
        noted(4, "ASHA KUM", "rent"),
        noted(5, "ASHA KUM", "thanks"),
    ]);
    assert_eq!(category(&derived, 1), "food.delivery");
    assert_eq!(category(&derived, 2), "health.pharmacy");
    assert_eq!(derived.lines[&3].category, None);
    assert_eq!(category(&derived, 4), "home.rent");
    assert_eq!(category(&derived, 5), "people");

    let mut chosen = choices();
    chosen
        .payees
        .insert(key(&derived, 4).to_owned(), "family".into());
    let held = [noted(4, "ASHA KUM", "rent")];
    assert_eq!(category(&derive(&held, &own(), &chosen), 4), "family");
}

#[test]
fn money_back_goes_where_the_noted_payment_went() {
    let mut sent = noted(1, "ASHA KUM", "rent");
    let mut back = got(2, "2026-03-05", 500, "UPI/REV/000011112222");
    sent.reference = Some("000011112222".into());
    back.reference = Some("000011112222".into());
    let derived = run(&[sent, back]);
    assert_eq!(
        (way(&derived, 2), category(&derived, 2)),
        (Way::Refund, "home.rent")
    );
}

#[test]
fn plans_a_week_apart_are_grouped_each_with_its_own() {
    let held = second("2026-03-24", "2026-04-24", (3100, 3090));
    assert_eq!(plans_of(&held), TWO_PLANS);
}

#[test]
fn plans_on_the_same_days_are_grouped_by_the_nearest_amount() {
    let held = second("2026-03-17", "2026-04-17", (3300, 3290));
    assert_eq!(plans_of(&held), TWO_PLANS);
}

#[test]
fn a_first_instalment_somewhat_higher_is_still_of_its_plan() {
    let mut held = plan();
    held[2].amount = 325_000;
    let derived = run(&held);
    for id in [4, 5] {
        assert_eq!(derived.lines[&id].part.map(|p| p.plan), Some(3), "{id}");
    }
}
