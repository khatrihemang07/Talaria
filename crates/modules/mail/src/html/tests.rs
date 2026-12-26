//! The cases of `mailHtml.test.ts`, with invented text.

use super::*;

fn doc(html: &str) -> String {
    document(html, &|_| None)
}

fn loaded(html: &str) -> String {
    document(html, &|key| {
        Some(format!("data:image/png;base64,{}", key.len()))
    })
}

fn mode(html: &str) -> String {
    let doc = doc(html);
    let after = &doc[doc.find("data-dm=\"").unwrap_or_default() + 9..];
    after[..after.find('"').unwrap_or_default()].to_string()
}

fn body(doc: &str) -> &str {
    &doc[doc.find("<body").unwrap_or_default()..]
}

#[test]
fn the_policy_is_first_and_allows_nothing_from_outside() {
    let doc = doc(
        "<html><head><title>x</title></head><body><img src=\"https://t.example/p.gif\"><p>Hi</p></body></html>",
    );
    assert!(doc.starts_with(
        "<!doctype html><html data-dm=\"native\"><head><meta http-equiv=\"Content-Security-Policy\""
    ));
    assert!(doc.contains("img-src data: cid:\""));
    assert!(doc.contains("<p>Hi</p>"));
    assert!(doc.contains("data-blocked-src=\"https://t.example/p.gif\""));
    assert!(!doc.contains(" src=\"http"));
    assert!(!doc.contains("<title"));
}

#[test]
fn every_kind_of_image_is_found_once() {
    let html = "<img src=\"https://a.example/1.png?x=1&amp;y=2\"><img srcset='//a.example/2.png 2x'>\
        <div style=\"background:url('http://a.example/3.png')\"></div>\
        <table background=\"https://a.example/4.png\"></table><style>.x{background:url(https://a.example/5.png)}</style>\
        <img src=\"data:image/png;base64,AA\"><img src=\"cid:logo\"><a href=\"https://a.example/x.png\">link</a>\
        <img width=\"1\" height=\"1\" src=\"https://a.example/pixel.gif\"><img style=\"width:2px\" src=\"https://a.example/dot.gif\">";
    let found = references(html);
    let keys: Vec<_> = found.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "https://a.example/1.png?x=1&y=2",
            "https://a.example/2.png",
            "http://a.example/3.png",
            "https://a.example/4.png",
            "https://a.example/5.png",
            "cid:logo",
            "https://a.example/pixel.gif",
            "https://a.example/dot.gif",
        ]
    );
    assert_eq!(found.iter().filter(|r| r.tiny).count(), 2);
    let shown = loaded(html);
    let without_links = body(&shown).replace("<a href=\"https://a.example/x.png\">", "");
    assert!(!without_links.contains("a.example"), "{without_links}");
    assert!(shown.contains("<a href=\"https://a.example/x.png\">"));
    let blocked = doc(html);
    for bad in [
        "src=\"http",
        "url(http",
        "url('http",
        "background=\"http",
        "src=\"//",
    ] {
        assert!(
            !body(&blocked)
                .replace("data-blocked-", "x-")
                .replace("x-src=\"", "x=\"")
                .replace("x-srcset=\"", "x=\"")
                .replace("x-background=\"", "x=\"")
                .contains(bad),
            "{bad}"
        );
    }
}

#[test]
fn hostile_mail_cannot_get_a_tag_past_the_stripping() {
    for html in [
        "<img src=\"https://t.example/a.gif\"><head><title>x</title></head><body>b</body>",
        "<!-- <head> --><p>a</p><html><body>b</body></html>",
        "<p>hi</p><!-- <head>",
        "<HTML><HEAD><META HTTP-EQUIV=\"refresh\" CONTENT=\"0;url=https://evil.example/\"><BASE HREF=\"https://evil.example/\"></HEAD><BODY></BODY></HTML>",
        "<head></head><html><head><link rel=\"stylesheet\" href=\"https://evil.example/x.css\"></head>",
        "<meta content=\"a>b\" http-equiv=\"refresh\"><p>x</p>",
        "<scr<script></script>ipt>alert(1)</scr<script></script>ipt>",
        "<<meta>meta http-equiv=refresh content=0>",
        "<me<!---->ta http-equiv=refresh content=0>",
        "<style><a title=\"</style><meta http-equiv=refresh content=0>\"></style>",
        "<style><!--</style><meta http-equiv=refresh content=0>-->",
        "<svg><style><meta http-equiv=refresh content=0></style></svg>",
        "<textarea></textarea><script src=x></SCRIPT><p onclick=\"alert(1)\"><a href=\" javascript:alert(1)\">x</a>",
    ] {
        let doc = doc(html);
        let body = body(&doc).to_ascii_lowercase();
        for bad in [
            "<meta",
            "<script",
            "<base",
            "<link",
            "<head",
            "<title",
            "onclick",
            "javascript:",
        ] {
            assert!(!body.contains(bad), "{html} gave {body}");
        }
        assert_eq!(
            doc.matches("http-equiv=\"Content-Security-Policy\"")
                .count(),
            1
        );
        assert!(doc.ends_with("</body></html>"));
    }
}

#[test]
fn a_repeated_attribute_counts_once() {
    let doc = doc("<img src=\"cid:a\" SRC=\"https://a.example/x.png\">");
    assert!(!doc.contains("a.example"), "{doc}");
}

#[test]
fn a_mails_own_styles_stay_and_a_fragment_is_wrapped() {
    let doc = doc(
        "<html><head><meta charset=latin1><style>p{color:red}</style></head><body><p>hi</p></body></html>",
    );
    assert!(body(&doc).contains("<style>p{color:red}</style><p>hi</p>"));
    assert!(!doc.contains("latin1"));
}

#[test]
fn a_huge_or_hostile_body_costs_a_bounded_amount() {
    assert!(doc(&format!("<p>{}</p>", "a".repeat(600_000))).len() < 500_000);
    let start = std::time::Instant::now();
    for nasty in [
        "<a ",
        "<!--",
        "<a b='",
        "url(",
        "color:(",
        "<style>",
        "&",
        "</",
        "<img src=\"https://a.example/1\">",
        "< ",
    ] {
        let html = nasty.repeat(HTML_MAX / nasty.len());
        let _ = (doc(&html), references(&html), text_of(&html));
        let html = format!("<div style=\"{}\">", "background:url(".repeat(20_000));
        let _ = doc(&html);
    }
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
}

#[test]
fn a_percent_cell_cannot_collapse_the_mail() {
    let doc = doc("<table><tr><td style=\"width:80%\" width=\"461\">Dear Sam</td></tr></table>");
    assert!(doc.contains("th[style*=\"%\" i]{width:auto!important}"));
    assert!(doc.contains("width=\"461\""));
}

#[test]
fn a_mail_without_colours_is_darkened_natively() {
    assert_eq!(mode("<p>Hi,</p><blockquote>quote</blockquote>"), "native");
    assert_eq!(
        mode("<p style=\"margin:0\">x</p><a href=\"https://x.example\">l</a>"),
        "native"
    );
    assert_eq!(
        mode("<p style=\"color:inherit;background:transparent\">x</p>"),
        "native"
    );
}

#[test]
fn a_light_mail_is_inverted() {
    for html in [
        "<table bgcolor=\"#ffffff\"><tr><td>Card</td></tr></table>",
        "<div style=\"background-color:#f4f4f4\"><p style=\"color:#222\">x</p></div>",
        "<style>body{background:white;color:#333}</style><p>x</p>",
        "<p><font color=\"#cc0000\">red</font></p>",
        "<td style=\"background:url(https://a.example/b.png) no-repeat #ffffff\">x</td>",
        "<div style=\"background:#101010\"><div style=\"background:#fff\">card</div></div>",
        "<table><tr><td style=\"color:#333\">Dear reader</td></tr><tr><td bgcolor=\"#b02a30\" style=\"color:#ffffff\">Foot</td></tr></table>",
        "<p style=\"color:#222\">Hello</p><div style=\"background:#101010;color:#eee\">banner</div>",
        "<table bgcolor=\"#000000\"><tr><td>No text colour</td></tr></table>",
        "<body bgcolor=\"#101010\"><p style=\"color:#333\">dim</p></body>",
        "<div style=\"background:transparent\"><font color=\"#444444\">dim</font></div>",
        "<table style=\"background-color:rgba(0,0,0,0)\"><tr><td style=\"color:#555\">dim</td></tr></table>",
    ] {
        assert_eq!(mode(html), "invert", "{html}");
    }
}

#[test]
fn a_mail_designed_dark_is_kept() {
    for html in [
        "<body style=\"background-color:#101010;color:#eeeeee\"><table bgcolor=\"#000000\"><tr><td>Night</td></tr></table></body>",
        "<body bgcolor=\"#101010\" text=\"#eeeeee\"><p>Night</p></body>",
        "<style>body{background:#0b0b0b;color:#f2f2f2}</style><p>Night</p>",
    ] {
        assert_eq!(mode(html), "keep", "{html}");
    }
}

#[test]
fn only_the_body_colours_are_taken_and_a_mail_cannot_set_our_root() {
    let doc = doc(
        "<html data-dm=\"keep\"><body data-dm=\"keep\" bgcolor=\"#101010\" style=\"color: #eee; margin: 9px; background: url(https://a.example/x)\"><p>x</p></body></html>",
    );
    assert!(
        doc.contains("<body style=\"background-color:#101010;color:#eee\">"),
        "{doc}"
    );
    assert_eq!(doc.matches("data-dm=").count(), 1);
}

#[test]
fn plain_words_come_out_of_html() {
    let html =
        "<style>p{}</style><h1>Title</h1><p>Hello&nbsp;there,\n   friend.</p><div>One<br>Two</div>";
    assert_eq!(text_of(html), "Title\n\nHello there, friend.\n\nOne\nTwo");
}

#[test]
fn css_is_bounded_so_that_a_mail_cannot_freeze_the_reader() {
    let kept = |css: &str| doc(&format!("<style>{css}</style><p>x</p>")).contains("MARK");
    assert!(kept(".MARK{color:red}"));
    let long = ".a".repeat(97_500);
    assert!(!kept(&format!("{long},.MARK{{color:red}}")));
    let selector = ".a".repeat(1100);
    assert!(
        !kept(&format!(".MARK{{x:y}}{selector}{{color:red}}")),
        "one long selector"
    );
    // Comments and strings do not split a selector.
    for split in [".a/*{*/".repeat(1100), ".a[x=\"{\"]".repeat(300)] {
        let css = format!(".MARK{{x:y}}{split}{{color:red}}");
        let out = doc(&format!("<style>{css}</style>"));
        assert!(
            !out.contains("MARK") || !out.contains("/*"),
            "{}",
            out.len()
        );
    }
    let url = format!(".MARK{{a:url(/*)}}{}{{x:y}}*/", ".a".repeat(2000));
    assert!(!doc(&format!("<style>{url}</style>")).contains(&".a".repeat(1500)));
    // All of a mail's CSS together.
    let many = "<style>p{color:red}</style>".repeat(10_000);
    assert_eq!(doc(&many).matches("p{color:red}").count(), 50_000 / 12);
}

/// How deep the elements of a document go, as its tags are written.
fn depth(doc: &str) -> usize {
    let (mut open, mut most) = (0_usize, 0);
    for piece in pieces(doc) {
        if let Piece::Tag(tag) = piece {
            if tag.closing {
                open = open.saturating_sub(1);
            } else if !["meta", "base", "br", "img"].contains(&tag.name.as_str()) {
                open += 1;
                most = most.max(open);
            }
        }
    }
    most
}

#[test]
fn elements_are_not_nested_without_end() {
    for nasty in ["<div>", "<div/>", "<font>", "<table><tr><td>", "<span></x>"] {
        let deep = doc(&format!("{}DEEP", nasty.repeat(5000)));
        assert!(depth(&deep) <= 210, "{nasty}: {}", depth(&deep));
        assert!(deep.contains("DEEP"));
    }
    // Siblings that close each other are not nesting.
    for flat in ["<p>a", "<li>a", "<tr><td>a", "<span></span>", "<div></div>"] {
        let out = doc(&flat.repeat(600));
        let first = flat.split_inclusive('>').next().unwrap_or(flat);
        assert_eq!(
            out.matches(first.trim_end_matches('a')).count(),
            600,
            "{flat}"
        );
    }
}

#[test]
fn only_what_talaria_puts_in_is_a_data_address() {
    let html = "<img src=\"data:image/png;base64,BOMB\"><img srcset=\"data:image/png;base64,BOMB 2x\">\
        <img src=\" DA\tTA:image/png;base64,BOMB\"><img src=\"data&colon;image/png;base64,BOMB\">\
        <table background=\"data:image/png;base64,BOMB\"></table><video poster=\"data:image/png;base64,BOMB\"></video>\
        <input type=image src=\"data:image/png;base64,BOMB\"><a href=\"data:text/html,BOMB\">l</a>\
        <div style=\"background:url(data:image/png;base64,BOMB)\"></div>\
        <div style=\"background:url('d\\61 ta:image/png;base64,BOMB')\"></div>\
        <div style=\"background-image:image-set('data:image/png;base64,BOMB' 1x)\"></div>\
        <style>.a{background:URL(DATA:image/png;base64,BOMB)}</style><style>.b{x:url(\\64 ata:BOMB)}</style>";
    for doc in [doc(html), loaded(html)] {
        let body = body(&doc).replace("data-blocked", "x");
        assert!(
            !body.contains("BOMB") || !body.to_ascii_lowercase().contains("data:"),
            "{body}"
        );
        for bad in [
            "data:image/png;base64,BOMB",
            "data&colon;",
            "data:text",
            "DATA:",
            "d\\61 ta",
            "\\64 ata",
        ] {
            assert!(!body.contains(bad), "{bad}: {body}");
        }
    }
    let shown =
        loaded("<img src=\"cid:a\"><div style=\"background:url(https://a.example/x.png)\"></div>");
    assert_eq!(body(&shown).matches("data:image/png").count(), 2);
}

#[test]
fn words_the_reader_cannot_see_are_left_out() {
    let hidden = [
        "<template>HIDDEN</template>",
        "<select><option>HIDDEN</option></select>",
        "<svg><text>HIDDEN</text></svg>",
        "<math><mi>HIDDEN</mi></math>",
        "<button>HIDDEN</button><canvas>HIDDEN</canvas><video>HIDDEN</video><audio>HIDDEN</audio>",
        "<datalist><option>HIDDEN</datalist><object data=x>HIDDEN</object><noscript>HIDDEN</noscript>",
        "<textarea>HIDDEN</textarea><iframe>HIDDEN</iframe>",
        "<details><summary>Seen</summary><p>HIDDEN</p></details>",
        "<p style=\"display:/*x*/none\">HIDDEN</p>",
        "<p style=\"\\64 isplay: n\\6f ne\">HIDDEN</p>",
        "<p style=\"display:none ! important\">HIDDEN</p>",
        "<p style=\"font-size:2px\">HIDDEN</p>",
        "<p style=\"font: 0/0 serif\">HIDDEN</p>",
        "<p style=\"font:italic 1px/2 serif\">HIDDEN</p>",
        "<p style=\"color: transparent\">HIDDEN</p>",
        "<p style=\"color:rgba(1, 2, 3, 0)\">HIDDEN</p>",
        "<div style=\"height:1px;overflow:hidden\">HIDDEN</div>",
        "<div style=\"max-width:0px; overflow : hidden\">HIDDEN</div>",
        "<style>.pre{display:none}</style><div class=\"a pre\">HIDDEN</div>",
    ];
    for html in hidden {
        let text = text_of(&format!("<p>Seen</p>{html}<p>Also seen</p>"));
        assert!(!text.contains("HIDDEN"), "{html}: {text}");
        assert!(
            text.starts_with("Seen") && text.ends_with("Also seen"),
            "{html}: {text}"
        );
    }
    for html in [
        "<details open><p>SHOWN</p></details>",
        "<div style=\"height:1px\">SHOWN</div>",
        "<p style=\"font-size:12px\">SHOWN</p>",
        "<style>@media (max-width:600px){.m{display:none}}</style><div class=\"m\">SHOWN</div>",
    ] {
        assert!(text_of(html).contains("SHOWN"), "{html}");
    }
    let shown = doc("<p>a</p><button>HIDDEN</button><noscript>HIDDEN</noscript>");
    assert!(
        !shown.contains("HIDDEN"),
        "the screen drops them too: {shown}"
    );
}

#[test]
fn an_ordinary_newsletter_keeps_all_its_styles() {
    let cell = "<td style=\"padding:12px 16px;font-family:Arial,sans-serif;font-size:14px;line-height:1.5;color:#333333;border-bottom:1px solid #eeeeee\">Story</td>";
    let html = format!(
        "<div style=\"display:none;max-height:0;overflow:hidden\">Preheader</div><table>{}</table>\
         <p style=\"display:none\">LAST</p>",
        format!("<tr>{cell}</tr>").repeat(600)
    );
    let out = doc(&html);
    assert_eq!(out.matches("border-bottom:1px solid").count(), 600);
    assert!(out.contains("<div style=\"display:none;max-height:0;overflow:hidden\">"));
    assert!(out.contains("<p style=\"display:none\">"));
}

#[test]
fn every_kind_of_line_break_is_one_in_css() {
    for gap in ["\u{c}", "\r", "\r\n", "&#12;", "&#13;"] {
        let inline =
            format!("<div style=\"background:url('da\\{gap}ta:image/png;base64,BOMB')\">x</div>");
        let block =
            format!("<style>.a{{background:url(\"da\\{gap}ta:image/png;base64,BOMB\")}}</style>");
        // A style sheet's text is taken as written: no entity is read there.
        let both = if gap.starts_with('&') {
            vec![inline]
        } else {
            vec![inline, block]
        };
        for html in both {
            let doc = doc(&html);
            assert!(!body(&doc).contains("BOMB"), "{gap:?}: {}", body(&doc));
        }
    }
    let kept = doc("<style>p {\r\n color: red;\u{c}}\0</style>");
    assert!(
        body(&kept).contains("p {\n color: red;\n}</style>"),
        "{}",
        body(&kept)
    );
}

#[test]
fn slots_clear_colours_and_clipped_boxes_are_not_read() {
    for hidden in [
        "<slot>HIDDEN</slot>",
        "<p style=\"color:rgb(0 0 0 / 0)\">HIDDEN</p>",
        "<p style=\"color: hsl(10deg 50% 50% / 0%)\">HIDDEN</p>",
        "<p style=\"color:hsla(1, 2%, 3%, 0)\">HIDDEN</p>",
        "<div style=\"height:0;overflow:clip\">HIDDEN</div>",
    ] {
        let text = text_of(&format!("<p>Seen</p>{hidden}"));
        assert_eq!(text, "Seen", "{hidden}");
    }
    assert!(text_of("<p style=\"color:rgb(0 0 0 / 0.5)\">SHOWN</p>").contains("SHOWN"));
}
