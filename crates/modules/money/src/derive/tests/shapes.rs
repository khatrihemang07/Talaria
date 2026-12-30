//! What each printed shape of a savings or card row reads as.

use super::*;

fn named(text: &str) -> String {
    name(&run(&[paid(1, "2026-03-04", 500, text)]), 1).to_owned()
}

#[test]
fn rows_without_a_name_say_what_they_are() {
    for (text, expected) in [
        (
            "WDL TFR ATM WDL ATM CASH 0042 MARKET ROAD",
            "Cash withdrawal",
        ),
        (
            "NFS/CASH WDL/000000000000/0001/TOWN /04-03-26/1200",
            "Cash withdrawal",
        ),
        ("CSH DEP AT 00000 MAIN", "Cash deposit"),
        ("CAM/0000ABCD/CASH DEP/04-03-26", "Cash deposit"),
        ("MAB SB CHARGES FOR FEB", "Bank charge"),
        ("ATM PENDING AMC 2025", "Bank charge"),
        ("DCARDFEE0000JAN26-DEC26+GST", "Bank charge"),
        ("SMSChgsJan26-Mar26+GST", "Bank charge"),
        ("INTEREST CREDIT", "Interest"),
        ("000000000000:Int.Pd:01-01-2026 to 31-03-2026", "Interest"),
        ("CHQ TRANSFER 004512", "Cheque 4512"),
        ("TO CLEARING-882190", "Cheque 2190"),
        ("NEFT UTR AB00000000", "NEFT transfer"),
        ("IMPS000000000000", "IMPS transfer"),
        ("RTGS UTR NO HARB000", "RTGS transfer"),
        ("TO TRANSFER-INB 00000000", "Net banking transfer"),
        ("ACH DEBIT 000000", "Auto debit"),
        ("NACH-000000000", "Auto debit"),
        ("STANDING INSTRUCTION 0001", "Standing instruction"),
        ("YONO 000000", "YONO transfer"),
        ("OTHPOS POS ATM PURCH", "Card payment"),
        ("something nobody has seen", "Bank transfer"),
    ] {
        assert_eq!(named(text), expected, "{text}");
    }
}

#[test]
fn rows_with_a_name_give_it() {
    for (text, expected) in [
        (
            "UPI/DR/000000000000/QUILL TR/HARB/quilltr@ok/rent nov",
            "Quill Tr",
        ),
        (
            "Mr Tarun Velk UPI/Tarun V/tarunv@okx/UPI/Cedar Bank/000000000000/AXL0000",
            "Tarun Velk",
        ),
        (
            "DEP TFR NEFT*HARB0000001*N000000000*NIMBUS LABS PRIVATE LIMITED",
            "Nimbus Labs",
        ),
        (
            "NEFT-HARBN00000000-Orla Fenwick-rent-000000000",
            "Orla Fenwick",
        ),
        (
            "MMT/IMPS/000000000000/gift/Orla Fenwick/Cedar Bank",
            "Orla Fenwick",
        ),
        ("RTGS-HARBR00000000-Orla Fenwick-000000", "Orla Fenwick"),
        ("INF/INFT/000000000/fees/Orla Fenwick", "Orla Fenwick"),
        ("BIL/000000000000/Metro Water/000000", "Metro Water"),
        (
            "VIN/CORNER BOOKS/202603041200/000000000000/",
            "Corner Books",
        ),
        (
            "WDL TFR OTHPOS000000000000CORNER BOOKS POS ATM PURCH",
            "Corner Books",
        ),
        ("ACH/NIMBUS MUTUAL/000000", "Nimbus Mutual"),
        ("CLG/Orla Fenwick/004512", "Orla Fenwick"),
        ("ITDTAX REFUND 2025-26 ABCDE1234F", "Income Tax Department"),
    ] {
        assert_eq!(named(text), expected, "{text}");
    }
}

#[test]
fn a_card_row_is_the_merchant() {
    for (text, expected) in [
        ("UPI-000000000000-CORNER B OOKS IN", "Corner Books"),
        ("CORNER BOOKS SPRINGFIELD IN", "Corner Books"),
        ("RAZ*Lumen Cycles", "Lumen Cycles"),
    ] {
        let derived = run(&[on(CARD, paid(1, "2026-03-04", 500, text))]);
        assert_eq!(name(&derived, 1), expected, "{text}");
    }
}

#[test]
fn a_message_is_kept_only_when_it_says_something() {
    let message = |note: &str| {
        let derived = run(&[paid(
            1,
            "2026-03-04",
            500,
            &upi("ASHA KUM", "asha@ok", note),
        )]);
        derived.lines[&1].message.clone()
    };
    assert_eq!(message("rent nov").as_deref(), Some("rent nov"));
    for empty in ["UPI", "payment", "Paymen", "NA", "Sent", "000000", ""] {
        assert_eq!(message(empty), None, "{empty}");
    }
}

#[test]
fn a_whole_account_number_or_pan_never_shows() {
    let derived = run(&[
        paid(
            1,
            "2026-03-04",
            500,
            &upi("ASHA KUM", "asha@ok", "to 123456789012 ABCDE1234F"),
        ),
        paid(
            2,
            "2026-03-04",
            500,
            "NEFT*HARB0000001*N0*ACME 9876543210 ABCDE1234F",
        ),
    ]);
    let shown = format!("{:?}{:?}", derived.lines, derived.payees.values());
    assert!(!shown.contains("123456789012"), "{shown}");
    assert!(!shown.contains("9876543210"), "{shown}");
    assert!(!shown.to_lowercase().contains("abcde1234f"), "{shown}");
}

#[test]
fn odd_text_does_not_stop_it() {
    let long = "x/".repeat(20_000);
    for text in [
        "",
        "   ",
        "///",
        "UPI/DR///",
        "नमस्ते दुकान",
        "مرحبا بكم",
        "🙂🙂 🙂",
        &long,
    ] {
        for account in [SAVINGS, CARD, LOAN] {
            let derived = run(&[on(account, paid(1, "2026-03-04", 5, text))]);
            assert_eq!(derived.lines.len(), 1);
        }
    }
    let derived = run(&[paid(1, "not a date", 5, "x")]);
    assert_eq!(derived.lines.len(), 1);
}

#[test]
fn a_payment_that_speaks_of_charges_is_not_the_banks_charge() {
    assert_eq!(
        named("NEFT-HARBN00000000-Orla Housing-maintenance charges-0"),
        "Orla Housing"
    );
    assert_eq!(named("NEFT CHARGES"), "Bank charge");
}

#[test]
fn nothing_given_out_holds_a_upi_id_a_phone_or_a_long_number() {
    let held = [
        paid(
            1,
            "2026-03-04",
            500,
            &upi("ASHA KUM", "9876501234@okx", "call 98765 01234"),
        ),
        paid(
            2,
            "2026-03-04",
            500,
            &upi("", "9812345670@okx", "pay ref 481516"),
        ),
        paid(
            3,
            "2026-03-04",
            500,
            &upi("TARUN VE", "tarun.velk@okx", "to tarun.velk@okx now"),
        ),
        paid(
            4,
            "2026-03-04",
            500,
            "NEFT-HARBN00000000-Orla 314159 Fenwick-x-0",
        ),
        paid(
            5,
            "2026-03-04",
            500,
            "Orla 9123456780@okx UPI/Orla F/9123456780@okx/rent/Cedar/000000000000/AXL0000",
        ),
        on(
            CARD,
            paid(6, "2026-03-04", 500, "LUMEN 271828182845 SPRINGFIELD IN"),
        ),
    ];
    let derived = run(&held);
    let mut given: Vec<&str> = Vec::new();
    for line in derived.lines.values() {
        given.extend(line.payee.as_deref());
        given.extend(line.message.as_deref());
    }
    for (key, payee) in &derived.payees {
        given.extend([key.as_str(), &payee.name, &payee.read]);
    }
    for (old, new) in &derived.joined {
        given.extend([old.as_str(), new.as_str()]);
    }
    let taken = [
        "9876501234",
        "98765 01234",
        "9812345670",
        "481516",
        "tarun.velk",
        "314159",
        "9123456780",
        "271828",
        "@",
    ];
    for text in given {
        for secret in taken {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
    }
    let opaque = |key: &str| key.len() == 17 && key.starts_with('p');
    assert!(derived.payees.keys().all(|key| opaque(key)));
}

#[test]
fn a_request_in_phonepe_names_the_owner_not_the_payee() {
    let mut held = paid(1, "2026-03-04", 500, &upi("QUILL ST", "quill@okx", "a"));
    held.full_name = Some("Requested by Asha Kumari".into());
    assert_eq!(name(&run(&[held]), 1), "Quill St");
}

#[test]
fn a_move_to_a_numbered_account() {
    let derived = run(&[
        paid(
            1,
            "2026-03-04",
            500,
            "DIRECT DR 00000001234 OF Mr. ASHA KUMARI AT 00000 MAIN",
        ),
        paid(
            2,
            "2026-03-05",
            600,
            "WDL TFR 00000006677 OF Mr. ASHA KUMARI AT 00000 MAIN",
        ),
        got(
            3,
            "2026-03-06",
            700,
            "DEP TFR 00000001234 OF Mr. ASHA KUMARI AT 00000 MAIN",
        ),
        paid(
            4,
            "2026-03-09",
            800,
            "WDL TFR 00000007305 OF Mr. ASHA KUMARI AT 00000 MAIN",
        ),
        on(SECOND, got(5, "2026-03-09", 800, "NEFT UTR 00")),
    ]);
    // No own account has these digits: the printed name is who holds it.
    assert_eq!(name(&derived, 1), "Asha Kumari");
    assert_eq!(key(&derived, 1), key(&derived, 3));
    assert_eq!(
        (name(&derived, 2), category(&derived, 2)),
        ("Lantern Finance", "loans")
    );
    assert_eq!(
        (way(&derived, 4), way(&derived, 5)),
        (Way::Transfer, Way::Transfer)
    );
}

#[test]
fn a_upi_handle_with_no_name_names_the_person_by_its_letters() {
    let row = |handle: &str| format!("UPI/{handle}/UPI/Cedar Bank/000000000000/AXL0000");
    assert_eq!(named(&row("tarun.velk42@okx")), "Tarunvelk");
    assert_eq!(named(&row("9000000000@okx")), "UPI payment");
    assert_eq!(named(&row("ab12@okx")), "UPI payment");
    // A printed name under the same handle wins, and they are one payee.
    let derived = run(&[
        paid(1, "2026-03-04", 500, &row("tvelk@okx")),
        paid(2, "2026-03-05", 500, &upi("TARUN VE", "tvelk@okx", "a")),
    ]);
    assert_eq!(key(&derived, 1), key(&derived, 2));
    assert_eq!(name(&derived, 1), "Tarun Ve");
}

#[test]
fn a_point_of_sale_row_gives_the_merchant_without_the_city() {
    for text in [
        "POS ATM PURCH OTHPOS000000000000CORNER BOOKS SPRINGFIELD",
        "POS ATM PURCH 000000 CORNER BOOKS SPRINGFIELD",
    ] {
        assert_eq!(named(text), "Corner Books", "{text}");
    }
}

#[test]
fn the_holder_printed_after_of_mr_is_the_payee() {
    let derived = run(&[
        paid(
            1,
            "2026-03-04",
            500,
            "WDL TFR OF Mr. ORLA FENWICK QUILL AT 00000 MAIN",
        ),
        paid(
            2,
            "2026-03-05",
            500,
            "NEFT-HARBN00000000-Orla Fenwick Quillerton-x-0",
        ),
        paid(
            3,
            "2026-03-06",
            500,
            "TO TRANSFER-INB 00000 OF Mr. ORLA FENWICK QUILL AT 00000 MAIN",
        ),
        paid(4, "2026-03-07", 500, "DIRECT DR 00000001234 AT 00000 MAIN"),
        paid(
            5,
            "2026-03-08",
            500,
            "WDL TFR 00000006677 OF Mr. TARUN VELK AT 00000 MAIN",
        ),
    ]);
    assert_eq!(name(&derived, 1), "Orla Fenwick Quillerton");
    assert_eq!(key(&derived, 1), key(&derived, 3));
    assert_eq!(derived.payees[key(&derived, 1)].kind, MoneyKind::Person);
    assert_eq!(name(&derived, 5), "Lantern Finance");
}

#[test]
fn a_upi_id_that_begins_like_a_brand_is_that_brand() {
    for text in [
        upi("", "amazonpay@apl", "a"),
        "UPI/amznpayments@apl/UPI/Cedar Bank/000000000000/AXL0000".to_owned(),
        "000000000000 UPI/000000000000/a/amazonpay@apl/Cedar/AXL0000/".to_owned(),
    ] {
        assert_eq!(named(&text), "Amazon", "{text}");
    }
}

fn icici(fields: &str) -> String {
    format!("UPI/{fields}/000000000000/AXL0000")
}

#[test]
fn a_shops_or_gateways_handle_names_the_brand() {
    for (text, expected) in [
        (icici("spotify.bdsi@ic/Monthly/Cedar Bank"), "Spotify"),
        (icici("paytm-jiomobili/Recharge/Cedar Bank"), "Jio"),
        (icici("billdeskpg.appl/APPLAMP/Cedar Bank"), "Apple"),
        (icici("billdesk@okx/Order/Cedar Bank"), "UPI payment"),
        (
            "UPI/000000000000/MandateRequest/spotify.bdsi@ic/Cedar Bank/AXL0000".into(),
            "Spotify",
        ),
        (
            "UPI/000000000000/MandateRequest/orlafen@okx/Cedar Bank/AXL0000".into(),
            "Orlafen",
        ),
        (upi("APPLE SE", "", "a"), "Apple"),
        (upi("APPLE ME", "", "a"), "Apple"),
        (upi("APPLE IN", "", "a"), "Apple"),
    ] {
        assert_eq!(named(&text), expected, "{text}");
    }
    let derived = run(&[paid(
        1,
        "2026-03-04",
        500,
        &icici("billdeskpg.appl/APPLAMP/Cedar"),
    )]);
    assert_eq!(derived.lines[&1].message, None);
}

#[test]
fn a_persons_handle_names_them_and_the_words_are_the_message() {
    for text in [
        icici("tarunvelkar./gloves/State Bank Of India"),
        icici("tarunvelka/gloves/State Bank Of India"),
        "UPI/000000000000/UPI/tarunvelkar50@oks/State Bank Of India/AXL0000".into(),
    ] {
        let derived = run(&[paid(1, "2026-03-04", 500, &text)]);
        assert!(name(&derived, 1).starts_with("Tarunvelk"), "{text}");
        assert_eq!(category(&derived, 1), "friends");
    }
    let derived = run(&[paid(
        1,
        "2026-03-04",
        500,
        &icici("tarunvelkar./gloves/Cedar"),
    )]);
    assert_eq!(derived.lines[&1].message.as_deref(), Some("gloves"));
}

#[test]
fn a_bill_paid_by_number_through_the_bill_app() {
    let derived = run(&[paid(
        1,
        "2026-03-04",
        500,
        &icici("000000000000@axis/Paid via CRED/Axis Bank"),
    )]);
    assert_eq!(name(&derived, 1), "Card bill");
}

#[test]
fn a_qr_companys_name_is_no_name_but_a_shop() {
    for text in [
        upi("BHARATPE", "", "a"),
        upi("WEB UPI", "", "a"),
        icici("Bharatpe/Veri/Cedar Bank"),
        icici("q123456789@ybl/Payment/Yes Bank"),
    ] {
        let derived = run(&[paid(1, "2026-03-04", 500, &text)]);
        let payee = &derived.payees[key(&derived, 1)];
        assert_eq!(
            (payee.name.as_str(), payee.kind),
            ("UPI payment", MoneyKind::Shop),
            "{text}"
        );
        assert_eq!(derived.lines[&1].message, None, "{text}");
    }
}

/// A choice made while these rows had no name still holds once they have one.
#[test]
fn a_choice_made_before_a_row_was_read_is_kept() {
    let unread = run(&[paid(1, "2026-03-04", 500, "something nobody has seen")]);
    let old = key(&unread, 1).to_owned();
    let mut chosen = choices();
    chosen.payees.insert(old.clone(), "family".into());
    let held = [
        paid(1, "2026-03-04", 500, &icici("tarunvelkar./gloves/Cedar")),
        paid(2, "2026-03-05", 500, &icici("tarunvelkar./gloves/Cedar")),
        paid(3, "2026-03-06", 500, &icici("orlafen@okx/a/Cedar")),
    ];
    let derived = derive(&held, &own(), &chosen);
    assert_eq!(
        derived.joined.get(&old).map(String::as_str),
        Some(key(&derived, 1))
    );
    assert_eq!(category(&derived, 1), "family");
    // Still the payee of rows that stay unread.
    let mut held = held.to_vec();
    held.push(paid(4, "2026-03-07", 500, "something nobody has seen"));
    let derived = derive(&held, &own(), &chosen);
    assert_eq!(key(&derived, 4), old);
    assert_eq!(category(&derived, 4), "family");
}

/// ICICI's date-range layout: any payee comes straight after the payer's remark.
fn ranged(id: &str, tail: &str) -> String {
    format!("UPI/{id}/UPI/CEDAR BANK LTD/IBL0123456789abcdef0123456789abcdef/DELE-{tail}")
}

#[test]
fn a_payee_printed_after_the_payers_remark_is_read() {
    assert_eq!(
        named(&ranged("XXXshop@okx", "asha fenwiQuill Books")),
        "Quill Books"
    );
}

/// The bank stops the line at a hundred characters up to the end of the remark.
#[test]
fn a_long_line_leaves_a_shorter_remark_before_the_payee() {
    // 93 characters up to "DELE-", so seven of the remark.
    let id = "quillbooksandstationery1@okx";
    assert_eq!(named(&ranged(id, "asha feQuill Books")), "Quill Books");
    // The bank sometimes cuts one shorter still.
    assert_eq!(named(&ranged(id, "asha dQuill Books")), "Quill Books");
    assert_eq!(named(&ranged(id, "asha dQUILL BOOKS")), "Quill Books");
}

/// Older statements of this layout end with the remark, a closing "/" or not.
#[test]
fn a_remark_with_nothing_after_it_names_nobody() {
    let id = "XXXshop@okx";
    for tail in ["asha fenwi", "asha fenwi/", "ash a fenwi/", "asha f", ""] {
        assert_eq!(named(&ranged(id, tail)), "UPI payment", "{tail}");
    }
}

#[test]
fn the_remark_is_counted_in_characters() {
    let text = ranged("XXXshop@okx", "आशा फेनविकQuill Books");
    assert_eq!(named(&text), "Quill Books");
}

/// A shop's QR code may stand where its name belongs.
#[test]
fn a_qr_codes_id_after_the_remark_is_no_name() {
    let text = ranged(
        "XXXshop@okx",
        "asha fenwiSBIBHIMINSTANT00000000000000000okx",
    );
    assert_eq!(named(&text), "UPI payment");
}

/// Only a closing "/" says that no payee follows.
#[test]
fn a_payee_after_the_remark_may_hold_a_slash() {
    let text = ranged("XXXshop@okx", "asha fenwiM/s Quill Books");
    assert_eq!(named(&text), "Quill Books");
}

/// What was kept from the last reading gives the same answer as reading afresh, also when a
/// row is new or its account turns out to be a card.
#[test]
fn what_was_read_before_gives_the_same_answer() {
    let text = "UPI/000000000000/REVERSALS";
    let mut held = vec![got(1, "2026-03-04", 500, text)];
    let mut readings = Readings::default();
    for (account, next) in [(SAVINGS, 2), (CARD, 3), (SAVINGS, 4)] {
        held[0].account = account;
        for _ in 0..2 {
            let kept = derive_keeping(&held, &own(), &choices(), &mut readings);
            let fresh = run(&held);
            assert_eq!(kept.lines, fresh.lines);
            assert_eq!(kept.payees, fresh.payees);
            // A shape the words alone would miss, and only on savings.
            assert_eq!(kept.reversals.contains(&1), account == SAVINGS);
        }
        held.push(paid(next, "2026-03-05", 40, "POS 1/QUILL"));
    }
}
