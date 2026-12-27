//! The invented mail around the sample day, and the pictures and files in it.

use std::fmt::Write;

use crate::actions::snippet;
use crate::html;
use crate::service::{Body, Head, Letter, Part};
use crate::types::MailPerson;

pub(super) fn person(name: &str, address: &str) -> MailPerson {
    MailPerson {
        name: name.into(),
        address: address.into(),
    }
}

fn sam() -> MailPerson {
    person("Sam Carter", super::ADDRESS)
}

const MINUTE: i64 = 1;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

struct Mail<'a> {
    thread: &'a str,
    /// Minutes before now.
    ago: i64,
    from: MailPerson,
    to: Vec<MailPerson>,
    cc: Vec<MailPerson>,
    subject: &'a str,
    text: &'a str,
    html: Option<String>,
    labels: &'a [&'a str],
    files: Vec<Part>,
}

impl<'a> Mail<'a> {
    fn new(thread: &'a str, ago: i64, from: MailPerson, subject: &'a str, text: &'a str) -> Self {
        Self {
            thread,
            ago,
            from,
            to: vec![sam()],
            cc: Vec::new(),
            subject,
            text,
            html: None,
            labels: &["INBOX"],
            files: Vec::new(),
        }
    }
}

fn add(letters: &mut Vec<Letter>, now: i64, mail: Mail) {
    let number = letters.len() + 1;
    let id = format!("i{number}");
    let text = match &mail.html {
        Some(source) if mail.text.is_empty() => html::text_of(source),
        _ => mail.text.into(),
    };
    let references = letters
        .iter()
        .filter(|l| l.thread == mail.thread)
        .map(|l| l.head.message_id.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    letters.push(Letter {
        thread: mail.thread.into(),
        at: (now - mail.ago * 60) * 1000,
        labels: mail.labels.iter().map(|l| (*l).to_string()).collect(),
        head: Head {
            from: mail.from,
            to: mail.to,
            cc: mail.cc,
            reply_to: Vec::new(),
            subject: mail.subject.into(),
            snippet: snippet(&text),
            message_id: format!("<{id}@mail.example.com>"),
            references,
            files: mail.files,
            ours: String::new(),
            bulk: false,
        },
        body: Body {
            text,
            html: mail.html,
        },
        id,
    });
}

fn attached(id: &str, name: &str, mime: &str, key: &str) -> Part {
    Part {
        id: id.into(),
        name: name.into(),
        mime: mime.into(),
        size: content(key).map_or(0, |c| u32::try_from(c.len()).unwrap_or(0)),
        attachment: Some(key.into()),
        ..Part::default()
    }
}

#[allow(clippy::too_many_lines)] // One fixture after another.
fn conversations(letters: &mut Vec<Letter>, now: i64) {
    let priya = person("Priya Raman", "priya@fieldnote.example");
    let daniel = person("Daniel Okoro", "daniel@fieldnote.example");
    let mei = person("Mei Tanaka", "mei@fieldnote.example");
    let interview = |ago, from: &MailPerson, text| {
        let mut mail = Mail::new(
            "t-interview",
            ago,
            from.clone(),
            "Interview on Tuesday?",
            text,
        );
        mail.to = vec![sam()];
        mail.cc = vec![mei.clone()];
        mail
    };
    let first = interview(
        DAY + 2 * HOUR,
        &priya,
        "Hi Sam,\n\nThanks for sending your application. The team enjoyed reading it, and we would \
         like to set up a first conversation.\n\nWould next week suit you?\n\nPriya",
    );
    add(letters, now, first);
    let mut answer = interview(
        DAY,
        &sam(),
        "Hi Priya,\n\nThank you, next week works well. Mornings are a little busy.\n\nSam",
    );
    answer.to = vec![priya.clone()];
    answer.cc = vec![daniel.clone(), mei.clone()];
    answer.labels = &["SENT"];
    add(letters, now, answer);
    let mut third = interview(
        3 * HOUR,
        &daniel,
        "Hello both,\n\nI can join any afternoon except Monday.\n\nDaniel",
    );
    third.to = vec![priya.clone(), sam()];
    add(letters, now, third);
    let mut last = interview(
        38 * MINUTE,
        &priya,
        "Hi Sam,\n\nWould Tuesday at 14:00 or 16:30 suit you? It should take about 45 minutes on a \
         video call, with me and Daniel.\n\nLet me know which works and I will send the \
         invitation.\n\nPriya\n\nOn Friday Daniel wrote:\n> I can join any afternoon except Monday.",
    );
    last.to = vec![sam(), daniel.clone()];
    last.labels = &["INBOX", "UNREAD"];
    add(letters, now, last);

    let mut contract = Mail::new(
        "t-contract",
        2 * HOUR + 5 * MINUTE,
        person("Jonas Weld", "jonas@weld.example"),
        "Contract draft, second pass",
        "Morning Sam,\n\nI have been through the draft again. The notice period is now four weeks \
         on both sides, and I removed the clause about equipment.\n\nThe only open question is the \
         start date. Could you confirm it by Wednesday?\n\nJonas",
    );
    contract.labels = &["INBOX", "UNREAD"];
    contract.files = vec![attached(
        "2",
        "Contract draft.pdf",
        "application/pdf",
        "contract.pdf",
    )];
    add(letters, now, contract);

    let mut newsletter = Mail::new(
        "t-table",
        4 * HOUR,
        person("The Weekend Table", "hello@weekendtable.example"),
        "Four slow recipes for the last days of the year",
        "",
    );
    newsletter.html = Some(LIGHT.into());
    newsletter.labels = &["INBOX", "UNREAD"];
    add(letters, now, newsletter);

    let mut night = Mail::new(
        "t-night",
        DAY + 5 * HOUR,
        person("Night Sky Letter", "post@nightsky.example"),
        "What to look for in the first week of January",
        "",
    );
    night.html = Some(DARK.into());
    night.labels = &["INBOX", "UNREAD"];
    add(letters, now, night);

    let mut dentist = Mail::new(
        "t-dentist",
        2 * DAY,
        person("Harbour Dental", "desk@harbourdental.example"),
        "Your appointment on 12 January",
        "",
    );
    dentist.html = Some(PLAIN.into());
    let mut mark = attached("2", "mark.png", "image/png", "mark.png");
    mark.cid = Some("mark".into());
    mark.inline = true;
    dentist.files = vec![mark];
    add(letters, now, dentist);

    let mut photos = Mail::new(
        "t-photos",
        DAY + HOUR,
        person("Aiko Mori", "aiko@mori.example"),
        "Photos from the ridge walk",
        "Hi Sam,\n\nI finally sorted the photos from the ridge. The one of you arguing with the \
         map is my favourite.\n\nShall we do the longer route in spring?\n\nAiko",
    );
    photos.files = vec![attached("2", "ridge-walk.png", "image/png", "ridge.png")];
    add(letters, now, photos);

    add(
        letters,
        now,
        Mail::new(
            "t-statement",
            DAY + 8 * HOUR,
            person("Lumen Energy", "billing@lumen.example"),
            "Your December statement",
            "Hello,\n\nYour December statement is ready to view. Your next payment is due on 4 \
             January and will be collected automatically.\n\nLumen Energy",
        ),
    );

    let mut archived = Mail::new(
        "t-desk",
        4 * DAY,
        person("Tomas Lind", "tomas@lind.example"),
        "Desk for the spare room",
        "Hi Sam,\n\nThe desk is yours if you can collect it. Any evening after the holidays is \
         fine.\n\nTomas",
    );
    archived.labels = &[];
    add(letters, now, archived);

    let mut sent = Mail::new(
        "t-library",
        3 * DAY,
        sam(),
        "Renewing two loans",
        "Hello,\n\nCould you renew the two books on my card for another three weeks?\n\nThank \
         you,\nSam",
    );
    sent.to = vec![person("City Library", "desk@library.example")];
    sent.labels = &["SENT"];
    add(letters, now, sent);
}

const SENDERS: [(&str, &str); 10] = [
    ("Elif Kaya", "elif@kaya.example"),
    ("Riverside Allotments", "committee@riverside.example"),
    ("Northline Rail", "tickets@northline.example"),
    ("Marta Kowal", "marta@kowal.example"),
    ("Corner Market", "news@cornermarket.example"),
    ("Quiet Pages Books", "orders@quietpages.example"),
    ("Ben Ashworth", "ben@ashworth.example"),
    ("Cedar Climbing Hall", "hello@cedarclimbing.example"),
    ("Nadia Haddad", "nadia@haddad.example"),
    ("Pinecrest Studio", "people@pinecrest.example"),
];

const TOPICS: [(&str, &str); 6] = [
    (
        "Notes from Thursday",
        "My notes are below. The main decision was to move the review to January.",
    ),
    (
        "Your order is on its way",
        "It left this morning and should arrive within three days.",
    ),
    (
        "Saturday plans",
        "Are you still free on Saturday? We could meet at ten by the bridge.",
    ),
    (
        "A change to opening hours",
        "Over the holidays we open at ten and close at four.",
    ),
    (
        "Your receipt",
        "Thank you. This is your receipt for the amount of 18.50.",
    ),
    (
        "The spare key",
        "I left the spare key with the neighbour at number twelve.",
    ),
];

/// Conversation, minutes ago, sender, address, subject and words of the mail that fills the
/// folders.
const SORTED: [(&str, i64, &str, &str, &str, &str); 18] = [
    (
        "t-code",
        4 * MINUTE,
        "Globex Careers",
        "no-reply@globex.example",
        "Your sign-in code",
        "Your code is 482913. It works for ten minutes.",
    ),
    (
        "t-signin",
        5 * HOUR,
        "Northwind Cloud",
        "security@northwind.example",
        "New sign-in",
        "A desktop computer signed in to your account.",
    ),
    (
        "t-bill",
        7 * HOUR,
        "Copperleaf Bank",
        "cards@copperleaf.example",
        "Your card statement",
        "Total due ₹18,240. Minimum due ₹912.",
    ),
    (
        "t-paid",
        DAY + 3 * HOUR,
        "Copperleaf Bank",
        "alerts@copperleaf.example",
        "Payment received",
        "₹2,140 was paid for your electricity.",
    ),
    (
        "t-invest",
        2 * DAY,
        "Stonecrop Invest",
        "statements@stonecrop.example",
        "Your monthly investment",
        "₹5,000 was invested. 38.214 units were added.",
    ),
    (
        "t-loan",
        2 * DAY + HOUR,
        "Copperleaf Bank",
        "offers@copperleaf.example",
        "A loan for you",
        "Borrow at 13.5% a year.",
    ),
    (
        "t-order",
        2 * DAY,
        "Cobalt Street",
        "orders@cobaltstreet.example",
        "Order CS-20418 placed",
        "Thank you for your order of headphones.",
    ),
    (
        "t-shipped",
        6 * HOUR,
        "Cobalt Street",
        "orders@cobaltstreet.example",
        "Order CS-20418 has shipped",
        "Your headphones arrive tomorrow.",
    ),
    (
        "t-lamp",
        DAY + 4 * HOUR,
        "Lantern Lane",
        "hello@lanternlane.example",
        "Your lamp was delivered",
        "We left it with the guard.",
    ),
    (
        "t-sale",
        8 * HOUR,
        "Thistle and Thread",
        "news@thistle.example",
        "The Year-End Sale is here",
        "Up to 40% off until the end of the month.",
    ),
    (
        "t-flight",
        DAY + 6 * HOUR,
        "Skyward Air",
        "tickets@skyward.example",
        "Your flight to Goa",
        "SR 214 leaves at 07:35.",
    ),
    (
        "t-applied",
        4 * DAY,
        "Kestrel Labs",
        "careers@kestrel.example",
        "We have your application",
        "Thank you for applying as Backend Engineer.",
    ),
    (
        "t-test",
        3 * HOUR,
        "Kestrel Labs",
        "careers@kestrel.example",
        "Your coding test",
        "Please take the 90 minute test.",
    ),
    (
        "t-alerts",
        9 * HOUR,
        "Workpath",
        "alerts@workpath.example",
        "12 new jobs for your search",
        "Backend and platform roles.",
    ),
    (
        "t-junk",
        10 * HOUR,
        "Career Winner",
        "win@careerwinner.example",
        "Your application advanced",
        "Pay a small fee to continue.",
    ),
    (
        "t-forum",
        11 * HOUR,
        "Riverside Forum",
        "forum@riverside.example",
        "Two new replies",
        "About the spring planting.",
    ),
    (
        "t-unsure",
        90 * MINUTE,
        "Quill and Co",
        "desk@quill.example",
        "About your account",
        "Please see the note on your account.",
    ),
    (
        "t-reminder",
        12 * HOUR,
        "Harbour Dental",
        "desk@harbourdental.example",
        "We moved to a new floor",
        "You will find us on the second floor.",
    ),
];

/// Every invented mail.
pub(super) fn letters(now: i64) -> Vec<Letter> {
    let mut letters = Vec::new();
    conversations(&mut letters, now);
    for (thread, ago, name, address, subject, text) in SORTED {
        let mail = Mail::new(thread, ago, person(name, address), subject, text);
        add(&mut letters, now, mail);
    }
    // Enough older ones for a second page.
    for n in 0..56 {
        let (name, address) = SENDERS[n % SENDERS.len()];
        let (subject, line) = TOPICS[n % TOPICS.len()];
        let thread = format!("t-old-{n}");
        let text = format!("Hi Sam,\n\n{line}\n\n{name}");
        let ago = 3 * DAY + i64::try_from(n).unwrap_or(0) * 11 * HOUR + 17;
        add(
            &mut letters,
            now,
            Mail::new(&thread, ago, person(name, address), subject, &text),
        );
    }
    letters
}

const LIGHT: &str = r##"<html><body bgcolor="#f4efe6" style="margin:0">
<table width="100%" bgcolor="#f4efe6" cellpadding="0" cellspacing="0"><tr><td align="center">
<table width="560" bgcolor="#ffffff" cellpadding="24" cellspacing="0" style="max-width:100%;color:#2b2723;font-family:Georgia,serif">
<tr><td style="padding:0"><img src="https://images.example.com/table.png" width="560" alt="A table set for supper" style="display:block;width:100%;height:auto"></td></tr>
<tr><td><h1 style="margin:0 0 8px;color:#7a3b1d;font-size:26px">Four slow recipes</h1>
<p style="color:#2b2723;line-height:1.6">The quiet days between the holidays are made for things that take a while. Start the beans in the morning and forget about them until dusk.</p>
<p><img src="https://images.example.com/beans.png" width="512" alt="Beans in a pot" style="max-width:100%"></p>
<h2 style="color:#7a3b1d;font-size:18px">Braised beans with sage</h2>
<p style="color:#2b2723">Soak overnight, then give them three hours in a low oven with garlic and more oil than seems right.</p>
<a href="https://weekendtable.example/beans" style="background-color:#7a3b1d;color:#ffffff;padding:10px 18px;text-decoration:none">Read the recipe</a></td></tr>
<tr><td style="font-size:12px;color:#8a8178;border-top:1px solid #e8e0d3">You receive this because you signed up at weekendtable.example.</td></tr>
</table></td></tr></table>
<img src="https://images.example.com/open.gif" width="1" height="1" alt="">
</body></html>"##;

const DARK: &str = r##"<html><body bgcolor="#0d1022" text="#e7e9f5" style="margin:0;background-color:#0d1022;color:#e7e9f5">
<table width="100%" bgcolor="#0d1022" cellpadding="20"><tr><td align="center">
<table width="540" bgcolor="#171b33" cellpadding="24" style="max-width:100%;font-family:Verdana,sans-serif">
<tr><td style="padding:0"><img src="https://images.example.com/sky.png" width="540" alt="A dark sky" style="display:block;width:100%;height:auto"></td></tr>
<tr><td style="color:#e7e9f5"><h1 style="color:#ffd27a;font-size:22px">The first week of January</h1>
<p style="color:#e7e9f5;line-height:1.6">A thin moon leaves the early evenings dark. Look south after supper for three stars in a row.</p>
<p style="color:#b9bfe0">Dress warmly, give your eyes twenty minutes, and leave the torch indoors.</p>
<p><a href="https://nightsky.example/january" style="color:#8ab4ff">The full chart</a></p></td></tr>
</table></td></tr></table></body></html>"##;

const PLAIN: &str = "<div><p>Hello Sam,</p><p>This is a reminder of your check-up on \
<b>Tuesday 12 January at 08:40</b>.</p><ul><li>Please arrive five minutes early.</li>\
<li>Bring your list of medicines.</li></ul><p><img src=\"cid:mark\" alt=\"\" width=\"48\">\
<br>Harbour Dental</p></div>";

/// The content of an invented file or picture, by name.
pub(super) fn content(name: &str) -> Option<Vec<u8>> {
    match name {
        "contract.pdf" => Some(pdf(&[
            "Contract draft, second pass",
            "Invented for the Sandbox. Nobody signed anything.",
            "Notice period: four weeks on both sides.",
            "Start date: to be confirmed.",
        ])),
        "ridge.png" => Some(picture(640, 420, [150, 190, 230], [70, 110, 80])),
        "table.png" => Some(picture(560, 220, [236, 214, 178], [146, 82, 48])),
        "beans.png" => Some(picture(512, 200, [214, 164, 110], [96, 54, 34])),
        "sky.png" => Some(picture(540, 200, [8, 10, 30], [52, 60, 120])),
        "mark.png" => Some(picture(96, 64, [220, 238, 245], [30, 120, 140])),
        _ => None,
    }
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0_u32, |crc, &b| {
        (0..8).fold(crc ^ u32::from(b), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(c & 1))
        })
    })
}

fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend(u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    let from = out.len();
    out.extend(kind);
    out.extend(data);
    let sum = crc(&out[from..]);
    out.extend(sum.to_be_bytes());
}

/// A PNG of two hills under a sky, stored without compression.
fn picture(width: u32, height: u32, sky: [u8; 3], ground: [u8; 3]) -> Vec<u8> {
    let mut rows = Vec::new();
    for y in 0..height {
        rows.push(0);
        for x in 0..width {
            // Two round hills, told apart from the sky by the height of the point.
            let hill = |at: u32, wide: u32, high: u32| {
                let d = x.abs_diff(at).min(wide);
                high * (wide * wide - d * d) / (wide * wide)
            };
            let top = height
                - hill(width / 3, width / 2, height / 2).max(hill(
                    width * 3 / 4,
                    width / 3,
                    height / 3,
                ));
            rows.extend(if y >= top { ground } else { sky });
        }
    }
    let mut packed = vec![0x78, 0x01];
    let blocks = rows.chunks(0xffff);
    let count = blocks.len();
    for (at, block) in blocks.enumerate() {
        let length = u16::try_from(block.len()).unwrap_or(u16::MAX);
        packed.push(u8::from(at + 1 == count));
        packed.extend(length.to_le_bytes());
        packed.extend((!length).to_le_bytes());
        packed.extend(block);
    }
    let (a, b) = rows.iter().fold((1_u32, 0_u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    packed.extend(((b << 16) | a).to_be_bytes());
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    let mut out = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    chunk(&mut out, *b"IHDR", &header);
    chunk(&mut out, *b"IDAT", &packed);
    chunk(&mut out, *b"IEND", &[]);
    out
}

/// A one-page PDF of the given lines.
fn pdf(lines: &[&str]) -> Vec<u8> {
    let mut page = String::from("BT /F1 14 Tf 72 760 Td 20 TL ");
    for line in lines {
        // Writing to a String cannot fail.
        let _ = write!(page, "({line}) Tj T* ");
    }
    page.push_str("ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .into(),
        format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut places = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        places.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", at + 1);
    }
    let table = out.len();
    let _ = writeln!(out, "xref\n0 {}\n0000000000 65535 f ", objects.len() + 1);
    for place in places {
        let _ = writeln!(out, "{place:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}
