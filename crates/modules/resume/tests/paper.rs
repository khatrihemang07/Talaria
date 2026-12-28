//! The page, through its public face. Every person and employer here is invented.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::process::Command;

use talaria_resume::paper::{Block, Choice, Contact, Drawn, Head, Line, Section, Sheet, draw, fit};

fn line(id: &str, text: &str, bullet: bool) -> Line {
    Line {
        id: id.into(),
        text: text.into(),
        bullet,
    }
}

fn head(name: &str) -> Head {
    Head {
        name: name.into(),
        about: "Software Engineer".into(),
        right: "2021 – 2024".into(),
        url: None,
    }
}

/// Summary, two jobs, two projects, skills. Blocks of the jobs and projects are empty.
fn sheet() -> Sheet {
    let plain = |id: &str, text: &str| Block {
        head: None,
        stays: false,
        project: false,
        leads: false,
        lines: vec![line(id, text, false)],
    };
    let entry = |name: &str| Block {
        head: Some(head(name)),
        stays: false,
        project: false,
        leads: true,
        lines: vec![],
    };
    let project = |name: &str| Block {
        project: true,
        leads: false,
        ..entry(name)
    };
    Sheet {
        name: "Sam Carter".into(),
        headline: "Software Engineer".into(),
        contacts: vec![
            Contact {
                text: "sam@example.com".into(),
                url: Some("mailto:sam@example.com".into()),
            },
            Contact {
                text: "github.com/samc".into(),
                url: Some("https://github.com/samc".into()),
            },
        ],
        sections: vec![
            Section {
                title: "Summary".into(),
                blocks: vec![plain("sum", "Builds **reliable** services.")],
            },
            Section {
                title: "Experience".into(),
                blocks: vec![entry("Maplewood"), entry("Birchfield")],
            },
            Section {
                title: "Projects".into(),
                blocks: vec![project("Lantern"), project("Kettle")],
            },
            Section {
                title: "Skills".into(),
                blocks: vec![plain("sk", "**Languages:** Rust, Go")],
            },
        ],
    }
}

const LONG: &str = "Rebuilt the order pipeline around an event log, so that a failed step is retried on its own and the whole order is never processed twice by any of the services downstream, or lost on the way there";
const SHORT: &str = "Rebuilt the order pipeline around an event log with safe retries";

/// `n` choices spread over the four entries, rank in order.
fn choices(n: usize) -> Vec<Choice> {
    (0..n)
        .map(|i| {
            let place = [
                (1, 0),
                (1, 1),
                (1, 0),
                (2, 0),
                (1, 0),
                (1, 1),
                (2, 1),
                (1, 0),
            ][i % 8];
            Choice {
                id: format!("c{i}"),
                place,
                wordings: vec![format!("{i}. {LONG}."), format!("{i}. {SHORT}.")],
                rank: u32::try_from(i).unwrap(),
                pinned: false,
                bullet: true,
            }
        })
        .collect()
}

fn ids(drawn: &Drawn) -> Vec<String> {
    drawn.lines().iter().map(|p| p.id.clone()).collect()
}

fn one_line(text: &str) -> Sheet {
    Sheet {
        name: "Sam Carter".into(),
        sections: vec![Section {
            title: "Summary".into(),
            blocks: vec![Block {
                head: None,
                stays: false,
                project: false,
                leads: false,
                lines: vec![line("x", text, true)],
            }],
        }],
        ..Sheet::default()
    }
}

/// The PDF's text as `pdftotext` reads it, or nothing where it is not installed.
fn extracted(pdf: &[u8]) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("p.pdf");
    std::fs::write(&file, pdf).unwrap();
    let out = Command::new("pdftotext")
        .arg(&file)
        .arg("-")
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn draws_a_page_and_says_where_lines_lie() {
    let drawn = draw(&sheet()).unwrap();
    assert_eq!(drawn.pages(), 1);
    assert_eq!(ids(&drawn), ["headline", "sum", "sk"]);
    assert!((drawn.width() - 595.0).abs() < 1.0 && (drawn.height() - 842.0).abs() < 1.0);
    for p in drawn.lines() {
        assert!(p.x >= 35.9 && p.x + p.w <= drawn.width() - 35.9, "{p:?}");
        assert!(
            p.y > 0.0 && p.h > 5.0 && p.rows == 1 && p.last_row > 0.0 && p.last_row < 1.0,
            "{p:?}"
        );
    }
    assert!(
        drawn.full() > 0.05 && drawn.full() < 0.5,
        "{}",
        drawn.full()
    );
}

#[test]
fn a_long_line_takes_rows() {
    let drawn = draw(&one_line(&format!("{LONG} {LONG}"))).unwrap();
    let p = drawn.lines().iter().find(|p| p.id == "x").unwrap();
    assert!(p.rows >= 3, "{p:?}");
}

#[test]
fn text_is_in_reading_order_without_markers() {
    let fitted = fit(&sheet(), &choices(2)).unwrap();
    let text = fitted.drawn.text();
    let at = |s: &str| {
        text.find(s)
            .unwrap_or_else(|| panic!("{s} missing in {text}"))
    };
    let order = [
        "Sam Carter",
        "Software Engineer",
        "sam@example.com",
        "Summary",
        "Builds reliable services.",
        "Experience",
        "Maplewood",
        "0. Rebuilt",
        "Birchfield",
        "1. Rebuilt",
        "Skills",
        "Languages: Rust, Go",
    ];
    assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])), "{text}");
    assert!(!text.contains("**"));
}

#[test]
fn what_the_user_wrote_is_drawn_as_it_is() {
    let nasty =
        r#"#panic("no") $x$ _a_ *b* @c <d> \e "f" 'g' #read("/etc/passwd") `h` // i -- j ~ = k"#;
    let drawn = draw(&one_line(nasty)).unwrap();
    assert!(drawn.text().contains(nasty));
    assert_eq!(drawn.pages(), 1);
    if let Some(pdf) = extracted(&drawn.pdf("t", "a").unwrap()) {
        let flat = pdf.split_whitespace().collect::<Vec<_>>().join(" ");
        for part in [
            r#"#panic("no")"#,
            "$x$",
            "_a_",
            "*b*",
            "@c",
            "<d>",
            r"\e",
            "\"f\"",
            "'g'",
            "-- j ~ = k",
        ] {
            assert!(flat.contains(part), "{part} missing in {flat}");
        }
    }
}

#[test]
fn odd_characters_and_long_words_stay_on_the_page() {
    let long = "a".repeat(400);
    for text in [
        "Ships 🚀 on time",
        "नमस्ते दुनिया",
        &long,
        "line\nbreak\u{0}\u{2028}end",
        "**",
        "a ** b",
        "",
    ] {
        let drawn = draw(&one_line(text)).unwrap();
        assert_eq!(drawn.pages(), 1, "{text:?}");
        drawn.pdf("t", "a").unwrap();
    }
    let drawn = draw(&one_line(&long)).unwrap();
    let p = drawn.lines().iter().find(|p| p.id == "x").unwrap();
    assert!(p.rows > 1 && p.last_row <= 1.0, "{p:?}");
}

#[test]
fn an_address_copies_as_it_was_typed() {
    let address = "example.com/in/sam-carter-example-482190731";
    assert_eq!(address.len(), 43);
    let mut sheet = one_line("x");
    sheet.contacts = vec![Contact {
        text: address.into(),
        url: None,
    }];
    let pdf = draw(&sheet).unwrap().pdf("t", "a").unwrap();
    if let Some(text) = extracted(&pdf) {
        assert!(text.contains(address), "{text:?}");
    }
    // One longer than a row still breaks, and stays on the page.
    sheet.contacts[0].text = "a".repeat(400);
    assert_eq!(draw(&sheet).unwrap().pages(), 1);
}

#[test]
fn a_long_contact_copies_as_typed_and_stays_on_the_page() {
    // Over a row's worth of the old limit, and one wider than a row at the usual size.
    let long = "linkedin.com/in/sam-carter-example-with-a-very-long-profile-name-for-testing-48219";
    let longer = format!("example.com/{}-end", "invented-part-".repeat(8));
    let endless = format!("example.com/{}", "a".repeat(180));
    assert!(long.len() > 80 && longer.len() > 120);
    let mut sheet = one_line("x");
    sheet.contacts = ["sam@example.com", long, &longer, &endless, "+1 555 0100"]
        .iter()
        .map(|text| Contact {
            text: (*text).to_owned(),
            url: None,
        })
        .collect();
    let drawn = draw(&sheet).unwrap();
    assert_eq!(drawn.pages(), 1);
    let pdf = drawn.pdf("t", "a").unwrap();
    let Some(text) = extracted(&pdf) else { return };
    assert!(!text.contains('\u{200b}'), "{text:?}");
    assert!(text.contains(long), "{text:?}");
    assert!(text.contains(&longer), "{text:?}");
    // One too long for any row is cut into rows, with nothing added but the breaks.
    let joined: String = text.split_whitespace().collect();
    assert!(joined.contains(&endless), "{text:?}");
    let right = drawn.width() - 35.0;
    let boxes = boxes(&pdf);
    assert!(!boxes.is_empty());
    for (left, edge) in boxes {
        assert!(left >= 35.0 && edge <= right, "{left} {edge}");
    }
}

/// The left and right edge of every word of the PDF, as `pdftotext` finds them.
fn boxes(pdf: &[u8]) -> Vec<(f64, f64)> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("p.pdf");
    std::fs::write(&file, pdf).unwrap();
    let out = Command::new("pdftotext")
        .args(["-bbox"])
        .arg(&file)
        .arg("-")
        .output()
        .unwrap();
    let edge = |word: &str, name: &str| -> f64 {
        let from = word.split(name).nth(1).unwrap();
        from.split('"').next().unwrap().parse().unwrap()
    };
    String::from_utf8_lossy(&out.stdout)
        .split("<word ")
        .skip(1)
        .map(|w| (edge(w, "xMin=\""), edge(w, "xMax=\"")))
        .collect()
}

#[test]
fn ligatures_extract_as_letters() {
    let drawn = draw(&one_line(
        "The office workflow filters fifty affluent files",
    ))
    .unwrap();
    if let Some(text) = extracted(&drawn.pdf("t", "a").unwrap()) {
        assert!(
            text.contains("The office workflow filters fifty affluent files"),
            "{text}"
        );
    }
}

#[test]
fn the_pdf_names_itself_and_links() {
    let drawn = draw(&sheet()).unwrap();
    let pdf = drawn.pdf("Sam Carter resume", "Sam Carter").unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let has = |s: &str| pdf.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(has("mailto:sam@example.com") && has("https://github.com/samc"));
    assert!(has("Sam Carter resume"));
}

#[test]
fn only_web_mail_and_phone_links_are_followed() {
    let mut s = sheet();
    s.contacts = [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "",
        "tel:+15550100",
    ]
    .iter()
    .map(|u| Contact {
        text: "c".into(),
        url: Some((*u).into()),
    })
    .collect();
    let pdf = draw(&s).unwrap().pdf("t", "a").unwrap();
    let has = |s: &str| pdf.windows(s.len()).any(|w| w == s.as_bytes());
    assert!(!has("javascript:") && !has("file:") && has("tel:+15550100"));
}

#[test]
fn the_svg_stands_alone() {
    let svg = draw(&sheet()).unwrap().svg();
    assert!(svg.starts_with("<svg"));
    for banned in [
        "<script",
        "<a ",
        "http://github",
        "https://",
        "mailto:",
        "<image",
        "url(http",
    ] {
        assert!(!svg.contains(banned), "{banned}");
    }
    assert!(svg.len() < 300_000, "{}", svg.len());
}

#[test]
fn fits_one_full_page_by_rank() {
    let fitted = fit(&sheet(), &choices(40)).unwrap();
    assert_eq!(fitted.drawn.pages(), 1);
    assert!(fitted.drawn.full() >= 0.95, "{}", fitted.drawn.full());
    assert_eq!(fitted.used.len() + fitted.left_out.len(), 40);
    assert!(!fitted.left_out.is_empty());
    let rank = |id: &String| id[1..].parse::<u32>().unwrap();
    assert!(
        fitted.left_out.is_sorted_by_key(rank),
        "{:?}",
        fitted.left_out
    );
    // Lines of a block stay in rank order.
    for block in fitted.sheet.sections.iter().flat_map(|s| &s.blocks) {
        let ranks: Vec<u32> = block
            .lines
            .iter()
            .filter(|l| l.id.starts_with('c'))
            .map(|l| rank(&l.id))
            .collect();
        assert!(ranks.is_sorted(), "{ranks:?}");
    }
    // The sheet given back draws the same page.
    assert_eq!(draw(&fitted.sheet).unwrap().svg(), fitted.drawn.svg());
}

#[test]
fn pinned_lines_are_always_in() {
    let mut all = choices(40);
    all[39].pinned = true;
    let fitted = fit(&sheet(), &all).unwrap();
    assert!(ids(&fitted.drawn).contains(&"c39".to_owned()));
    assert_eq!(fitted.drawn.pages(), 1);
}

#[test]
fn every_job_keeps_a_line() {
    let mut all = choices(40);
    for c in &mut all {
        if c.place == (1, 1) {
            c.rank += 100;
        }
    }
    let fitted = fit(&sheet(), &all).unwrap();
    assert!(!fitted.sheet.sections[1].blocks[1].lines.is_empty());
}

/// Eight choices and `n` long pinned lines in the first job.
fn crowded(n: u32) -> Vec<Choice> {
    let mut all = choices(8);
    all.extend((0..n).map(|i| Choice {
        id: format!("p{i}"),
        place: (1, 0),
        wordings: vec![format!("{LONG}.")],
        rank: 100 + i,
        pinned: true,
        bullet: true,
    }));
    all
}

#[test]
fn projects_without_room_lose_their_head() {
    // As many pinned lines as still make one page.
    let fitted = (15..40)
        .map(|n| fit(&sheet(), &crowded(n)).unwrap())
        .take_while(|f| f.drawn.pages() == 1)
        .last()
        .unwrap();
    let text = fitted.drawn.text();
    assert!(text.contains("Birchfield"), "a job stays");
    assert!(!text.contains("Kettle"), "{text}");
    assert!(fitted.left_out.contains(&"c6".to_owned()));
}

#[test]
fn a_degree_stays_when_its_lines_have_no_room() {
    let mut degree = sheet();
    for section in &mut degree.sections {
        for block in &mut section.blocks {
            block.stays = block.head.as_ref().is_some_and(|h| h.name == "Kettle");
        }
    }
    let alone = (15..40)
        .map(|n| fit(&degree, &crowded(n)).unwrap())
        .filter(|f| f.drawn.pages() == 1)
        .filter(|f| {
            let mut blocks = f.sheet.sections.iter().flat_map(|s| &s.blocks);
            let degree = blocks.find(|b| b.head.as_ref().is_some_and(|h| h.name == "Kettle"));
            degree.expect("the degree is there").lines.is_empty()
        })
        .count();
    assert!(alone > 0, "it never stood without a line");
}

/// A job and three projects: the ids shown once `n` pinned lines take their room in the job.
/// `lantern` and the others are ranks, one two-row line each.
fn shown_among_projects(n: u32, lantern: &[u32], kettle: u32, harbour: u32) -> Option<Vec<String>> {
    let mut sheet = sheet();
    let mut third = sheet.sections[2].blocks[0].clone();
    third.head = Some(head("Harbour"));
    sheet.sections[2].blocks.push(third);
    let choice = |id: String, place, rank, pinned| Choice {
        id,
        place,
        wordings: vec![format!("{LONG}.")],
        rank,
        pinned,
        bullet: true,
    };
    let mut all = vec![
        choice("job".into(), (1, 0), 1, false),
        choice("kettle".into(), (2, 1), kettle, false),
        choice("harbour".into(), (2, 2), harbour, false),
    ];
    all.extend(
        lantern
            .iter()
            .enumerate()
            .map(|(i, &rank)| choice(format!("lantern{i}"), (2, 0), rank, false)),
    );
    all.extend((0..n).map(|i| choice(format!("p{i}"), (1, 0), 100 + i, true)));
    let fitted = fit(&sheet, &all).unwrap();
    (fitted.drawn.pages() == 1).then(|| ids(&fitted.drawn))
}

#[test]
fn a_third_project_competes_by_rank() {
    let mut better_line_won = false;
    for n in 10..26 {
        let Some(shown) = shown_among_projects(n, &[1, 3], 2, 4) else {
            break;
        };
        let has = |id: &str| shown.iter().any(|s| s == id);
        assert!(!has("harbour") || has("lantern1"), "{n}: {shown:?}");
        better_line_won |= has("lantern1") && !has("harbour");
    }
    assert!(better_line_won);
}

#[test]
fn two_projects_show_before_one_gets_a_second_line() {
    let mut told = false;
    for n in 10..26 {
        let Some(shown) = shown_among_projects(n, &[1, 2, 3], 20, 30) else {
            break;
        };
        let has = |id: &str| shown.iter().any(|s| s == id);
        assert!(!has("lantern1") || has("kettle"), "{n}: {shown:?}");
        told |= has("kettle") && !has("harbour") && has("lantern2");
    }
    assert!(told);
}

#[test]
fn projects_with_the_best_line_of_the_page_still_compete() {
    // A project's line ranks above the job's, so projects are what the reader meets as main.
    let mut better_line_won = false;
    for n in 10..26 {
        let Some(shown) = shown_among_projects(n, &[0, 3], 2, 4) else {
            break;
        };
        let has = |id: &str| shown.iter().any(|s| s == id);
        assert!(!has("harbour") || has("lantern1"), "{n}: {shown:?}");
        better_line_won |= has("kettle") && has("lantern1") && !has("harbour");
    }
    assert!(better_line_won);
}

#[test]
fn the_two_best_projects_get_two_lines_each_before_job_lines_fill_the_rest() {
    let choice = |id: String, place, rank| Choice {
        id,
        place,
        wordings: vec![format!("{LONG}.")],
        rank,
        pinned: false,
        bullet: true,
    };
    // Far more of the job than fits, all of it ranked above the projects.
    let mut all: Vec<Choice> = (0..40)
        .map(|i| choice(format!("job{i}"), (1, 0), i))
        .collect();
    for (i, (id, place)) in [
        ("lantern0", (2, 0)),
        ("lantern1", (2, 0)),
        ("kettle0", (2, 1)),
        ("kettle1", (2, 1)),
    ]
    .into_iter()
    .enumerate()
    {
        all.push(choice(id.into(), place, 100 + u32::try_from(i).unwrap()));
    }
    let fitted = fit(&sheet(), &all).unwrap();
    assert_eq!(fitted.drawn.pages(), 1);
    assert!(fitted.drawn.full() > 0.93);
    let shown = ids(&fitted.drawn);
    for id in ["lantern0", "lantern1", "kettle0", "kettle1"] {
        assert!(shown.iter().any(|s| s == id), "{id} not in {shown:?}");
    }
    assert!(!fitted.left_out.is_empty());
}

#[test]
fn a_line_put_last_is_no_projects_second_line_but_may_be_its_only_one() {
    let choice = |id: &str, place, rank| Choice {
        id: id.into(),
        place,
        wordings: vec![format!("{LONG}.")],
        rank,
        pinned: false,
        bullet: true,
    };
    // Far more of the job than fits.
    let mut all: Vec<Choice> = (0..40)
        .map(|i| choice(&format!("job{i}"), (1, 0), i))
        .collect();
    all.push(choice("lantern0", (2, 0), 100));
    all.push(choice("lantern1", (2, 0), 1101));
    all.push(choice("kettle0", (2, 1), 1102));
    let fitted = fit(&sheet(), &all).unwrap();
    let shown = ids(&fitted.drawn);
    let has = |id: &str| shown.iter().any(|s| s == id);
    assert!(has("lantern0") && has("kettle0"), "{shown:?}");
    assert!(!has("lantern1"), "{shown:?}");
}

#[test]
fn job_lines_are_told_in_full_before_a_project_gets_a_third_line_and_never_a_fourth() {
    let short = "Built the thing that the whole team had asked for in one quarter with care and with a fair amount of time to spare";
    let choice = |id: String, place, rank, wordings| Choice {
        id,
        place,
        wordings,
        rank,
        pinned: false,
        bullet: true,
    };
    let both = || vec![format!("{LONG}."), short.to_string()];
    // From much room to none: more and more jobs lines.
    let mut thirds = 0;
    for jobs in 6..20 {
        let mut all: Vec<Choice> = (0..jobs)
            .map(|i| choice(format!("job{i}"), (1, 0), 10 + i, both()))
            .collect();
        // The projects rank above every line of the job.
        for i in 0..5 {
            all.push(choice(format!("lantern{i}"), (2, 0), i, both()));
        }
        let fitted = fit(&sheet(), &all).unwrap();
        assert_eq!(fitted.drawn.pages(), 1);
        let used = |id: &str| fitted.used.iter().find(|u| u.0 == id).map(|u| u.1);
        let projects = (0..5)
            .filter(|i| used(&format!("lantern{i}")).is_some())
            .count();
        assert!(
            (2..=3).contains(&projects),
            "{jobs}: {projects} project lines"
        );
        if projects == 3 {
            thirds += 1;
            for i in 0..jobs {
                assert_eq!(
                    used(&format!("job{i}")),
                    Some(0),
                    "{jobs}: job{i} is cut short"
                );
            }
        }
    }
    assert!(thirds > 0, "a third line never showed");
}

#[test]
fn the_best_job_line_is_told_in_full_though_its_last_row_holds_a_few_words() {
    let short = "Built the thing that the whole team had asked for in one quarter with care and with a fair amount of time to spare";
    let choice = |id: &str, place, rank, wordings| Choice {
        id: id.into(),
        place,
        wordings,
        rank,
        pinned: false,
        bullet: true,
    };
    let over = format!("{short} {short} and more");
    let mut thirds = 0;
    for jobs in 6..20 {
        let mut all = vec![choice(
            "best",
            (1, 0),
            0,
            vec![over.clone(), short.to_string()],
        )];
        all.extend((0..jobs).map(|i| {
            let both = vec![format!("{LONG}."), short.to_string()];
            choice(&format!("job{i}"), (1, 0), 10 + i, both)
        }));
        for i in 0..3 {
            let one = vec![short.to_string()];
            all.push(choice(&format!("lantern{i}"), (2, 0), 1 + i, one));
        }
        let fitted = fit(&sheet(), &all).unwrap();
        let used = |id: &str| fitted.used.iter().find(|u| u.0 == id).map(|u| u.1);
        if used("lantern2").is_some() {
            thirds += 1;
            assert_eq!(used("best"), Some(0), "{jobs}: {:?}", fitted.used);
        }
    }
    assert!(thirds > 0, "a third line never showed");
}

#[test]
fn a_project_line_is_long_only_once_the_work_is_told_in_full() {
    let short = "Built the thing that the whole team had asked for in one quarter with care and with a fair amount of time to spare";
    let over = format!("{short} {short} and more");
    let choice = |id: String, place, rank, wordings| Choice {
        id,
        place,
        wordings,
        rank,
        pinned: false,
        bullet: true,
    };
    let mut long = 0;
    for jobs in 4..20 {
        let mut all = vec![choice(
            "job".into(),
            (1, 0),
            0,
            vec![over.clone(), short.to_string()],
        )];
        all.extend((0..jobs).map(|i| {
            let both = vec![format!("{LONG}."), short.to_string()];
            choice(format!("job{i}"), (1, 0), 10 + i, both)
        }));
        for i in 0..2 {
            // Three full rows, or one.
            let both = vec![format!("{short} {short} {short}"), short.to_string()];
            all.push(choice(format!("lantern{i}"), (2, 0), 1 + i, both));
        }
        let fitted = fit(&sheet(), &all).unwrap();
        assert_eq!(fitted.drawn.pages(), 1);
        let used = |id: &str| fitted.used.iter().find(|u| u.0 == id).map(|u| u.1);
        assert!(used("lantern0").is_some() && used("lantern1").is_some());
        if used("lantern0") == Some(0) || used("lantern1") == Some(0) {
            long += 1;
            let cut: Vec<_> = fitted
                .used
                .iter()
                .filter(|u| u.0.starts_with("job") && u.1 != 0)
                .collect();
            assert!(cut.is_empty(), "{jobs}: {cut:?} cut short");
        }
    }
    assert!(long > 0, "no project line was ever long");
}

#[test]
fn positions_and_the_like_make_no_main_section() {
    // As a section of positions would be: none of its entries is owed a line.
    let mut sheet = sheet();
    for block in &mut sheet.sections[1].blocks {
        block.leads = false;
    }
    let choice = |id: &str, place, rank| Choice {
        id: id.into(),
        place,
        wordings: vec![format!("{LONG}.")],
        rank,
        pinned: false,
        bullet: true,
    };
    let all = [
        choice("first", (1, 0), 0),
        choice("second", (1, 1), 50),
        choice("lantern", (2, 0), 1),
        choice("lantern2", (2, 0), 3),
    ];
    let mut told = false;
    for n in 10..30 {
        let mut all = all.to_vec();
        all.extend((0..n).map(|i| {
            let mut pinned = choice("", (0, 0), 100 + i);
            (pinned.id, pinned.pinned) = (format!("p{i}"), true);
            pinned
        }));
        let fitted = fit(&sheet, &all).unwrap();
        if fitted.drawn.pages() > 1 {
            break;
        }
        let shown = ids(&fitted.drawn);
        let has = |id: &str| shown.iter().any(|s| s == id);
        assert!(!has("second") || has("lantern2"), "{n}: {shown:?}");
        told |= has("lantern2") && !has("second");
    }
    assert!(told);
}

#[test]
fn too_much_that_must_stay_gives_more_pages() {
    let mut all = choices(60);
    for c in &mut all {
        c.pinned = true;
    }
    let fitted = fit(&sheet(), &all).unwrap();
    assert!(fitted.drawn.pages() > 1);
    assert_eq!(fitted.used.len(), 60);
}

#[test]
fn little_material_is_not_stretched() {
    let fitted = fit(&sheet(), &choices(3)).unwrap();
    assert!(fitted.left_out.is_empty());
    assert!(fitted.drawn.full() < 0.6);
    assert_eq!(fitted.drawn.svg(), draw(&fitted.sheet).unwrap().svg());
}

#[test]
fn a_wording_that_ends_on_a_few_words_is_only_for_a_page_with_room() {
    // Find a wording whose second row is nearly empty.
    let mut widow = String::from("Rebuilt the order pipeline");
    loop {
        widow.push_str(" and more");
        let drawn = draw(&one_line(&widow)).unwrap();
        let p = drawn.lines().iter().find(|p| p.id == "x").unwrap();
        if p.rows == 2 {
            assert!(p.last_row < 0.3, "{p:?}");
            break;
        }
    }
    let short = SHORT.to_owned();
    let w = |index| [("w".to_owned(), index)];
    assert_eq!(used_of(&[&widow, &short], true, 0), w(0));
    // As pinned lines take the room, the other one is used.
    assert!((20..70).any(|n| used_of(&[&widow, &short], true, n) == w(1)));
}

/// A bullet grown until it takes `rows` rows and its last one uses between `from` and `to`.
fn filling(rows: usize, from: f64, to: f64) -> String {
    let mut text = String::from("Rebuilt the order pipeline");
    loop {
        text.push_str(" and on");
        let drawn = draw(&one_line(&text)).unwrap();
        let p = drawn.lines().iter().find(|p| p.id == "x").unwrap();
        assert!(p.rows <= rows, "stepped over {from} to {to}");
        if p.rows == rows && p.last_row >= from && p.last_row <= to {
            return text;
        }
    }
}

fn used_of(wordings: &[&String], bullet: bool, pinned: u32) -> Vec<(String, usize)> {
    let mut all = vec![Choice {
        id: "w".into(),
        place: (1, 0),
        wordings: wordings.iter().map(|w| (*w).clone()).collect(),
        rank: 0,
        pinned: false,
        bullet,
    }];
    // Pinned lines of one row, so that the room shrinks row by row.
    all.extend((0..pinned).map(|i| Choice {
        id: format!("p{i}"),
        place: (1, 0),
        wordings: vec![format!("{SHORT}.")],
        rank: 100 + i,
        pinned: true,
        bullet: true,
    }));
    let fitted = fit(&sheet(), &all).unwrap();
    let mut used = fitted.used;
    used.retain(|u| u.0 == "w" && fitted.drawn.pages() == 1);
    used
}

#[test]
fn a_bullet_fills_three_quarters_of_its_last_row() {
    let (sixty, eighty) = (filling(1, 0.55, 0.65), filling(1, 0.78, 0.9));
    let w = |index| [("w".to_owned(), index)];
    assert_eq!(used_of(&[&sixty, &eighty], true, 0), w(1));
    // Other lines only keep from ending on a few words.
    assert_eq!(used_of(&[&sixty, &eighty], false, 0), w(0));
    // Where none reaches it, the fullest.
    let forty = filling(1, 0.35, 0.45);
    assert_eq!(used_of(&[&forty, &sixty], true, 0), w(1));
}

#[test]
fn a_shorter_wording_still_serves_where_the_full_one_has_no_room() {
    let (long, short) = (filling(2, 0.8, 0.95), filling(1, 0.35, 0.45));
    let squeezed = (20..70).any(|n| used_of(&[&long, &short], true, n) == [("w".to_owned(), 1)]);
    assert!(squeezed);
}

#[test]
fn a_page_with_room_takes_the_longer_wording_over_the_fuller_row() {
    let (long, short) = (filling(2, 0.35, 0.45), filling(1, 0.8, 0.9));
    let lines = |n: usize| -> Vec<Choice> {
        let mut all = choices(n);
        for c in &mut all {
            c.wordings = vec![long.clone(), short.clone()];
        }
        all
    };
    let fitted = fit(&sheet(), &lines(12)).unwrap();
    assert!(fitted.left_out.is_empty());
    assert!(fitted.used.iter().all(|u| u.1 == 0), "{:?}", fitted.used);
    // Short of room for every long one, it is still one page, and full.
    let fitted = fit(&sheet(), &lines(30)).unwrap();
    assert_eq!(fitted.drawn.pages(), 1);
    assert!(fitted.drawn.full() > 0.93, "{}", fitted.drawn.full());
}

#[test]
fn the_same_twice() {
    let a = fit(&sheet(), &choices(30)).unwrap();
    let b = fit(&sheet(), &choices(30)).unwrap();
    assert_eq!(a.used, b.used);
    assert_eq!(a.drawn.svg(), b.drawn.svg());
    assert_eq!(
        a.drawn.pdf("t", "a").unwrap(),
        b.drawn.pdf("t", "a").unwrap()
    );
}

#[test]
fn a_choice_for_no_block_is_refused() {
    let mut all = choices(1);
    all[0].place = (9, 9);
    assert!(fit(&sheet(), &all).is_err());
}

#[test]
fn devanagari_has_glyphs() {
    let text = "नमस्ते दुनिया **काम**";
    let drawn = draw(&one_line(text)).unwrap();
    if let Some(dir) = tempfile::tempdir()
        .ok()
        .filter(|_| extracted(b"").is_some())
    {
        let file = dir.path().join("p.pdf");
        std::fs::write(&file, drawn.pdf("t", "a").unwrap()).unwrap();
        let fonts = Command::new("pdffonts").arg(&file).output().unwrap();
        assert!(String::from_utf8_lossy(&fonts.stdout).contains("Mukta"));
    }
}

#[test]
fn every_glyph_the_svg_uses_is_in_it() {
    let svg = fit(&sheet(), &choices(20)).unwrap().drawn.svg();
    let names = |mark: &str| -> std::collections::BTreeSet<&str> {
        svg.split(mark)
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect()
    };
    let used = names("xlink:href=\"#");
    assert!(
        !used.is_empty() && used.is_subset(&names(" id=\"")),
        "{used:?}"
    );
}

#[test]
fn nothing_and_far_too_much_are_both_drawn() {
    let empty = draw(&Sheet::default()).unwrap();
    assert_eq!(empty.pages(), 1);
    assert!(empty.lines().is_empty() && empty.text().is_empty());
    let fitted = fit(&Sheet::default(), &[]).unwrap();
    assert!(fitted.used.is_empty() && fitted.left_out.is_empty());

    let much = "very long words here ".repeat(40);
    let mut s = sheet();
    s.name.clone_from(&much);
    s.headline.clone_from(&much);
    s.contacts[0].text.clone_from(&much);
    s.sections[1].title.clone_from(&much);
    s.sections[1].blocks[0].head = Some(Head {
        name: much.clone(),
        about: much.clone(),
        right: much,
        url: Some(format!("https://example.com/{}", "a".repeat(9000))),
    });
    let drawn = draw(&s).unwrap();
    drawn.pdf("t", "a").unwrap();
}
