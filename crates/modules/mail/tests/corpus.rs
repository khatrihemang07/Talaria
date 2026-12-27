//! Mails that must be read and mails that must be held from AI, at the length and in the
//! wording companies use. All invented.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use serde_json::{Value, json};
use talaria_core::AiAnswer;

/// What stands under a company's mail.
const FOOTER: &str = "\n\nNeed help? Sign in to your account to see your settings, or reset your \
password from the sign-in page. We will never ask for your password, OTP or PIN. Verify the \
website before you transact. Call 1800 108 1234, open 24 hours.\n\
Help centre: https://help.quillpad.example/a\nPrivacy: https://quillpad.example/privacy\n\
Unsubscribe: https://quillpad.example/u?id=88213\n\
This message was sent to sam@example.com. Please do not reply to this email. \
© 2026 Quillpad Technologies Pvt Ltd, 12 Hill Road, Pune 411001.";

/// Subject and words. Words that begin with `~` stand alone, with no footer.
type Mail = (&'static str, &'static str);

const READ: [Mail; 51] = [
    (
        "ACTION NEEDED - Online Assessment for Data Analyst",
        "Thank you for applying. To locate the task, click on the link below to sign into your candidate home and complete the assessment within 5 days.",
    ),
    (
        "Your application to Quillpad",
        "Sign in to your candidate home to check the status. If you forgot your password, click here to reset your password.",
    ),
    (
        "Interview invitation - Thursday",
        "Please log in to the portal and click the button to confirm your slot.",
    ),
    (
        "Complete your form",
        "~Click the link below to sign in and complete the form.",
    ),
    (
        "Next steps for your candidature",
        "~Click here to log in and take the assessment.",
    ),
    ("Your payment was received", "Sign in to view your receipt."),
    (
        "Your December statement is ready",
        "Click the button to sign in and view your statement.",
    ),
    (
        "Your electricity bill",
        "Log in to pay. Bill amount Rs 2,340, due 05/01/2027.",
    ),
    ("Order confirmed", "Sign in to track your order #88123456."),
    (
        "Your receipt from Quillpad",
        "Store Code: <0003>\nTotal: Rs 460\nThank you for shopping.",
    ),
    ("Thanks for your visit", "Store Code\n0003\nBill no 5512"),
    (
        "Confirm your $1.34 payment",
        "Quill Code asks you to confirm a payment of $1.34 from your card ending 4919. Click the button to verify your identity and complete it.",
    ),
    (
        "Your Quill Code subscription",
        "Quill Code will renew with the card ending\n4919\nNothing to do.",
    ),
    (
        "Quill Code: card declined",
        "Your payment with Visa •••• 4919 failed. Update your card to keep using Quill Code.",
    ),
    (
        "Invoice from Quill Code",
        "Quill Code\n**** 4919\nAmount due $20.00",
    ),
    (
        "Festive loan offer",
        "Get up to Rs 500000 in 2027. Verify the website before you transact.",
    ),
    (
        "Invest for 2030",
        "Start with 5000 a month. Verify the website before you transact. Our scheme code is in the document.",
    ),
    (
        "New cards for you",
        "Annual fee 1999. Verify the offer on our site.",
    ),
    (
        "Meet your AI coding assistant",
        "You keep your code. 2000 requests a month are free.",
    ),
    (
        "Weekend sale",
        "Use code WINTER50 for 50% off on 2500 styles.",
    ),
    (
        "Branch details updated",
        "Your branch code is 4021 and the IFSC code is QUIL0004021.",
    ),
    (
        "Your plan",
        "Your customer code: 778812. Quote it when you write to us.",
    ),
    (
        "Course enrolment",
        "Course code: 4471. Classes begin on Monday.",
    ),
    (
        "New sign-in to your account",
        "A new device signed in. Wasn't you? Click here to reset your password.",
    ),
    (
        "Security tips for the season",
        "Never share your OTP. Keep your PIN to yourself. Change your password often.",
    ),
    (
        "Your password was changed",
        "The password of your account was changed today.",
    ),
    (
        "How we protect you",
        "Every sign-in from a new place asks for a one-time password. You need do nothing.",
    ),
    (
        "Sign in faster",
        "You can now sign in with your fingerprint. Open the app to turn it on.",
    ),
    (
        "Your weekly digest",
        "12 new posts. Log in to read them and reply.",
    ),
    (
        "Your ticket is booked",
        "Booking reference 884213. Show the QR code at the gate.",
    ),
    (
        "Application received",
        "We have your application 2026-4471. Log in to your candidate account to follow it.",
    ),
    (
        "Assessment reminder",
        "Your online assessment closes tomorrow. Sign in with the email you applied with.",
    ),
    (
        "Your bill is overdue",
        "Click to sign in and pay Rs 900 now.",
    ),
    (
        "Delivery update",
        "Your parcel has left the Pune hub. Tracking number 402-1234567-7654321.",
    ),
    (
        "Monthly statement: card ending 4919",
        "Total amount due Rs 4,000. Sign in to net banking to pay.",
    ),
    (
        "We updated our terms",
        "Nothing changes in how you sign in. Read the terms at your leisure.",
    ),
    (
        "Refer a friend",
        "Share your referral code and earn 500 points.",
    ),
    (
        "A message from the hiring team",
        "Could you log in to the portal and send us your notice period?",
    ),
    (
        "Your parking receipt",
        "Lot code 0042. Amount Rs 80. Valid for 60 minutes.",
    ),
    (
        "Maintenance this Sunday",
        "Signing in may fail between 0200 and 0400.",
    ),
    (
        "New month = New holiday?",
        "~Use code GETSET, flat 250 off on your next bus. Valid till Sunday. T&C apply.",
    ),
    (
        "FINAL HOURS - $30 off Annual Subscription",
        "~Upgrade today and use code YEAR30 at checkout.",
    ),
    (
        "Your code for the long weekend",
        "~Apply code TRIP500 and save on every booking.",
    ),
    ("Weekend offer", "~Your code: SAVE20\nShop now."),
    (
        "Cashback inside",
        "~Enter the code below at checkout to get cashback.\n\nFEST50",
    ),
    (
        "Just for you",
        "~Here is the code you asked about.\n\nDIWALI25\n\nFlat 25% off.",
    ),
    (
        "Your coupon is waiting",
        "~Your code is MONSOON40. Offer ends tonight.",
    ),
    (
        "Ride more",
        "~Code: RIDE100\nValid till 31 December. T&C apply.",
    ),
    ("Flash sale", "~Use code 4020 at checkout to save."),
    (
        "[Action Required] Update Quill Code to keep using your plan",
        "~Update Quill Code to the latest version to keep using your plan.",
    ),
    (
        "[Action Required] Update Quill Code to keep using your plan",
        "Your version of Quill Code is old. Update to keep using your plan.",
    ),
];

const HELD: [Mail; 43] = [
    (
        "Your verification code",
        "Your verification code is 482913. It expires in 10 minutes.",
    ),
    ("482913 is your Quillpad code", "Hello."),
    ("Your Quillpad code", "482913"),
    (
        "Quillpad security code",
        "Enter this security code to continue:\n\n482913",
    ),
    (
        "Your OTP",
        "Your OTP is 482913. Do not share it with anyone.",
    ),
    (
        "OTP for your payment of Rs 5,000",
        "482913 is the OTP for your transaction on card ending 4919.",
    ),
    (
        "Payment verification code",
        "Use verification code 482913 to approve the payment.",
    ),
    ("Sign in", "Use 482913 to sign in to your account."),
    ("Almost there", "Here is the code you requested:\n\n482913"),
    (
        "Welcome to Quillpad",
        "Enter the code below to finish signing up:\n\n482913",
    ),
    ("Finish logging in", "Type this into the app.\n\n482913"),
    ("2-step verification", "482913"),
    ("Confirm it is you", "Your one-time password is 482913."),
    ("Quillpad", "Your PIN: 4829"),
    ("Quillpad", "Your single-use code is 482913."),
    ("Quillpad", "Use 482913 as your verification number."),
    ("Login code", "Your login code:\n482913"),
    ("Quillpad", "482913 is your one-time password."),
    ("Verify your device", "Your code is A7K9Q2."),
    ("लॉगिन", "आपका ओटीपी ४८२९१३ है।"),
    (
        "Your temporary password",
        "Your temporary password is K7M2Q9X.",
    ),
    ("Quillpad code", "Code: 482913"),
    (
        "Sign in request",
        "Do not share this OTP with anyone:\n482913",
    ),
    ("Your verification code", "Open the app to see it."),
    (
        "Reset your password",
        "Click the button below to choose a new one.",
    ),
    ("Reset your Quillpad password", "Choose a new one below."),
    (
        "Password reset request",
        "We received a request to reset your password.",
    ),
    (
        "Your sign-in link",
        "Click to sign in. The link expires in 15 minutes.",
    ),
    ("Sign in to Quillpad", "Click the button to sign in."),
    ("Log in to Quillpad", "Tap the button."),
    ("Your magic link", "Here it is."),
    (
        "Your secure link to Quillpad is here | 2026-12-07 11:54:15",
        "Sign in to Quillpad. Click the button to sign in.",
    ),
    ("Verify your email", "Please confirm your address."),
    ("Confirm your email address", "Press the button."),
    ("Recover your account", "Click the button to get back in."),
    ("Verify your identity", "Please confirm it is you."),
    ("Quillpad", "~Tap to sign in."),
    ("Quillpad", "~Use this link to log in."),
    ("Account", "~Click the button to reset your password."),
    ("Activate your account", "One click and you are in."),
    (
        "Your verification code",
        "Your code is 482913. Use it to log in and save your progress.",
    ),
    ("Quillpad", "~Use code 482913 to verify your checkout."),
    (
        "Authorise your payment",
        "~Enter the code 482913 to authorise. Never share it. T&C apply.",
    ),
];

fn world(mails: &[Mail]) -> World {
    let messages = mails
        .iter()
        .enumerate()
        .map(|(n, (subject, words))| {
            let text = words
                .strip_prefix('~')
                .map_or_else(|| format!("Dear Sam,\n\n{words}{FOOTER}"), str::to_string);
            let subject = format!("{subject} [w{n:02}]");
            let from = "Quillpad <no-reply@quillpad.example>";
            Message::new(&format!("m{n}"), &format!("t{n}"), from, &subject, &text).ago(1)
        })
        .collect();
    let mut world = World::new(messages);
    world.google().page = 50;
    *world.ai.script.lock().unwrap() = Some(Box::new(|request, _| {
        let mails: Vec<Value> = (1..=request.prompt.matches("<mail n=").count())
            .map(|n| {
                json!({"n": n, "place": "unsure", "headline": "", "detail": "", "summary": "",
                    "who": "", "facts": [], "need": {"why": "none", "say": "", "by": ""},
                    "state": "", "number": "", "company": "", "title": "", "proof": ""})
            })
            .collect();
        Ok(AiAnswer {
            value: Some(json!({ "mails": mails })),
            ..AiAnswer::default()
        })
    }));
    world.start();
    let target = json!({"kind": "tool", "tool": "claude", "model": null, "token_file": null});
    let draft = json!({"id": null, "name": "Sample", "target": target, "key": null});
    world.call("ai_connection_save", json!({ "draft": draft }));
    world.connect();
    world.ready();
    world.act("sorting_start", Value::Null);
    until(|| (world.query("overview", Value::Null)["sorting"]["left"] == 0).then_some(()));
    world.act("sorting_on", Value::Null);
    world
}

fn prompts(world: &World) -> String {
    let asked = world.ai.asked.lock().unwrap();
    asked.iter().map(|r| r.prompt.clone()).collect()
}

/// Given to AI, or placed by a rule somewhere that is not among the codes.
#[test]
fn mails_that_matter_are_read() {
    let world = world(&READ);
    let asked = prompts(&world);
    let hidden: Vec<(usize, &str, Value)> = READ
        .iter()
        .enumerate()
        .filter(|(n, _)| !asked.contains(&format!("[w{n:02}]")))
        .filter_map(|(n, m)| {
            let place = world.conversation(&format!("t{n}"))["record"]["place"].clone();
            (place.is_null() || place == "accounts/codes").then_some((n, m.0, place))
        })
        .collect();
    assert_eq!(hidden, Vec::new());
}

#[test]
fn codes_and_links_are_held() {
    let asked = prompts(&world(&HELD));
    let given: Vec<(usize, &str)> = HELD
        .iter()
        .enumerate()
        .filter(|(n, _)| asked.contains(&format!("[w{n:02}]")))
        .map(|(n, m)| (n, m.0))
        .collect();
    assert_eq!(given, Vec::new());
}
