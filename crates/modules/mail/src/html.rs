//! An HTML mail made safe to show, a port of `mailHtml.ts`.
//!
//! The mail is read once into tags and text and written out again. Only what is written here
//! reaches the document: every `<` of the mail's text is escaped, so no tag can be rebuilt from the
//! pieces of another, however the reader of the document takes it. All of it is linear in the
//! length of the mail.

use std::collections::HashSet;

/// The most characters of an HTML body that are shown.
pub const HTML_MAX: usize = 400_000;

const POLICY: &str = "default-src 'none'; base-uri 'none'; form-action 'none'; \
    style-src 'unsafe-inline'; font-src data:; img-src data: cid:";
// td[style*="%"]: a cell sized in percent inside a table that shrinks to its content has nothing to
// be a percent of, and collapses to a column a few pixels wide; its `width` attribute still sizes it.
const STYLE: &str = "img[src^=\"cid:\" i]{visibility:hidden}td[style*=\"%\" i],th[style*=\"%\" i]\
    {width:auto!important}html{background:#fff}body{margin:0;font:14px/1.5 system-ui,-apple-system,\
    Segoe UI,sans-serif;color:#1b1c1f;overflow-wrap:anywhere}img{max-width:100%;height:auto}\
    a{color:#2f6fed}img[data-blocked-src],img[data-blocked-srcset]{visibility:hidden}";

/// Tags that are dropped; what is inside them stays.
const DROPPED: [&str; 16] = [
    "meta",
    "base",
    "link",
    "html",
    "head",
    "body",
    "frame",
    "frameset",
    "iframe",
    "object",
    "embed",
    "applet",
    "plaintext",
    "xmp",
    "noscript",
    "textarea",
];

struct Attribute<'a> {
    name: String,
    /// As written, without its quotes.
    value: Option<&'a str>,
}

struct Tag<'a> {
    name: String,
    closing: bool,
    self_closing: bool,
    attributes: Vec<Attribute<'a>>,
}

impl<'a> Tag<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        self.attributes
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.value)
    }
}

enum Piece<'a> {
    Text(&'a str),
    Tag(Tag<'a>),
    /// What is inside `<style>`.
    Css(&'a str),
}

fn space(byte: u8) -> bool {
    byte.is_ascii_whitespace()
}

fn until(bytes: &[u8], mut at: usize, stop: impl Fn(u8) -> bool) -> usize {
    while at < bytes.len() && !stop(bytes[at]) {
        at += 1;
    }
    at
}

fn find(haystack: &str, from: usize, needle: &str) -> Option<usize> {
    haystack[from..].find(needle).map(|at| from + at)
}

/// Where the raw text that starts at `from` ends: at `</name` followed by a space, `/` or `>`.
fn raw_end(html: &str, from: usize, name: &str) -> usize {
    let bytes = html.as_bytes();
    let mut at = from;
    while let Some(found) = find(html, at, "</") {
        let after = found + 2 + name.len();
        if bytes
            .get(found + 2..after)
            .is_some_and(|n| n.eq_ignore_ascii_case(name.as_bytes()))
            && bytes
                .get(after)
                .is_none_or(|&b| space(b) || b == b'/' || b == b'>')
        {
            return found;
        }
        at = found + 2;
    }
    html.len()
}

/// A tag that starts at `at`, and where it ends. `None` for one that never ends.
fn tag(html: &str, at: usize) -> Option<(Tag<'_>, usize)> {
    let bytes = html.as_bytes();
    let closing = bytes.get(at + 1) == Some(&b'/');
    let start = at + 1 + usize::from(closing);
    let mut i = until(bytes, start, |b| space(b) || b == b'/' || b == b'>');
    let mut found = Tag {
        name: html[start..i].to_ascii_lowercase(),
        closing,
        self_closing: false,
        attributes: Vec::new(),
    };
    loop {
        while i < bytes.len() && (space(bytes[i]) || bytes[i] == b'/') {
            found.self_closing = bytes[i] == b'/';
            i += 1;
        }
        if *bytes.get(i)? == b'>' {
            return Some((found, i + 1));
        }
        found.self_closing = false;
        // A name may begin with `=`.
        let end = until(bytes, i + 1, |b| {
            space(b) || b == b'/' || b == b'>' || b == b'='
        });
        let name = html[i..end].to_ascii_lowercase();
        i = until(bytes, end, |b| !space(b));
        let mut value = None;
        if bytes.get(i) == Some(&b'=') {
            i = until(bytes, i + 1, |b| !space(b));
            let first = *bytes.get(i)?;
            if first == b'"' || first == b'\'' {
                let close = until(bytes, i + 1, |b| b == first);
                if close == bytes.len() {
                    return None;
                }
                value = Some(&html[i + 1..close]);
                i = close + 1;
            } else {
                let close = until(bytes, i, |b| space(b) || b == b'>');
                value = Some(&html[i..close]);
                i = close;
            }
        }
        if found.attributes.len() < 64 && !found.attributes.iter().any(|a| a.name == name) {
            found.attributes.push(Attribute { name, value });
        }
    }
}

fn pieces(html: &str) -> Vec<Piece<'_>> {
    let bytes = html.as_bytes();
    let mut out = Vec::new();
    let (mut text, mut at) = (0, 0);
    while let Some(open) = find(html, at, "<") {
        let next = bytes.get(open + 1).copied().unwrap_or_default();
        let closing_name = bytes.get(open + 2).is_some_and(u8::is_ascii_alphabetic);
        let is_tag = next.is_ascii_alphabetic() || (next == b'/' && closing_name);
        let skips = next == b'!' || next == b'?' || next == b'/';
        if !is_tag && !skips {
            at = open + 1;
            continue;
        }
        if text < open {
            out.push(Piece::Text(&html[text..open]));
        }
        if html[open..].starts_with("<!--") {
            at = find(html, open + 2, "-->").map_or(html.len(), |end| end + 3);
        } else if !is_tag {
            at = find(html, open + 1, ">").map_or(html.len(), |end| end + 1);
        } else if let Some((found, end)) = tag(html, open) {
            at = end;
            let raw = match found.name.as_str() {
                "style" | "script" | "title" if !found.closing => Some(found.name.clone()),
                _ => None,
            };
            out.push(Piece::Tag(found));
            if let Some(name) = raw {
                let close = raw_end(html, end, &name);
                if name == "style" {
                    out.push(Piece::Css(&html[end..close]));
                }
                at = close;
            }
        } else {
            at = html.len();
        }
        text = at;
    }
    if text < html.len() {
        out.push(Piece::Text(&html[text..]));
    }
    out
}

/// The characters written as `&…;`. Names it does not know are left as they are.
pub fn decoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let found = end.and_then(|end| entity(&rest[1..end]).map(|c| (c, end)));
        if let Some((c, end)) = found {
            out.push(c);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code).filter(|c| *c != '\0');
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "bull" => '•',
        "middot" => '·',
        "euro" => '€',
        "pound" => '£',
        "zwnj" => '\u{200c}',
        "zwj" => '\u{200d}',
        _ => return None,
    })
}

fn safe_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.'))
}

/// Keeps a value inside its quotes.
fn quoted(value: &str) -> String {
    value
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The address of a web image, when `value` is one.
fn web(value: &str) -> Option<String> {
    let value = decoded(value);
    let value = value.trim();
    let lower = value
        .get(..8.min(value.len()))
        .unwrap_or_default()
        .to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(value.into())
    } else if value.starts_with("//") {
        Some(format!("https:{value}"))
    } else {
        None
    }
}

/// What an image address is looked up by: a web address, or `cid:` and the id.
fn image_key(value: &str) -> Option<String> {
    web(value).or_else(|| {
        let value = decoded(value);
        let value = value.trim();
        value
            .get(..4)
            .filter(|p| p.eq_ignore_ascii_case("cid:"))
            .map(|_| format!("cid:{}", &value[4..]))
    })
}

/// `css` with the address of every `url()` that names an image replaced through `swap`.
fn css_urls(css: &str, swap: &mut dyn FnMut(String) -> Option<String>) -> String {
    let lower = css.to_ascii_lowercase();
    let mut out = String::with_capacity(css.len());
    let mut done = 0;
    while let Some(open) = find(&lower, done, "url(") {
        let start = open + 4;
        let inner = css[start..].trim_start();
        let lead = css.len() - start - inner.len();
        let quote = inner.chars().next().filter(|c| matches!(c, '"' | '\''));
        let from = start + lead + usize::from(quote.is_some());
        let close = css[from..].find(quote.unwrap_or(')')).map(|at| from + at);
        let Some(close) = close else {
            break;
        };
        let end = css[close..]
            .find(')')
            .map_or(css.len(), |at| close + at + 1);
        out.push_str(&css[done..open]);
        if let Some(key) = image_key(css[from..close].trim()) {
            // Nothing remote is left to load when there is no data for it.
            let data = swap(key).unwrap_or_else(|| "data:,".into());
            out.push_str("url(");
            out.push_str(&data);
            out.push(')');
        } else {
            out.push_str(&css[open..end]);
        }
        done = end;
    }
    out.push_str(&css[done..]);
    out
}

/// An image the mail wants shown.
#[derive(Debug, PartialEq, Eq)]
pub struct Reference {
    /// A web address, or `cid:` and the id of a part of the mail.
    pub key: String,
    /// Declared 2 pixels or smaller: a tracker, never fetched.
    pub tiny: bool,
}

fn tiny(tag: &Tag) -> bool {
    let small = |value: &str| {
        let value = value.trim().trim_end_matches("px").trim();
        value.parse::<f32>().is_ok_and(|n| n <= 2.0)
    };
    if ["width", "height"]
        .iter()
        .any(|side| tag.get(side).is_some_and(small))
    {
        return true;
    }
    decoded(tag.get("style").unwrap_or_default())
        .split(';')
        .filter_map(|d| d.split_once(':'))
        .any(|(name, value)| {
            let name = name.trim().to_ascii_lowercase();
            (name == "width" || name == "height") && small(&value.replace("!important", ""))
        })
}

/// The first address of a `srcset`.
fn first_of(set: &str) -> &str {
    set.split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_end_matches(',')
}

fn cut(html: &str) -> &str {
    html.char_indices()
        .nth(HTML_MAX)
        .map_or(html, |(at, _)| &html[..at])
}

/// Every image of the mail that is not already in it, in order, each once.
pub fn references(html: &str) -> Vec<Reference> {
    let mut out: Vec<Reference> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |key: String, tiny: bool| {
        if seen.insert(key.clone()) {
            out.push(Reference { key, tiny });
        }
    };
    for piece in pieces(cut(html)) {
        match piece {
            Piece::Tag(tag) if !tag.closing => {
                if tag.name == "img" || tag.name == "source" {
                    let src = tag.get("src").and_then(image_key);
                    let set = || tag.get("srcset").and_then(|s| image_key(first_of(s)));
                    if let Some(key) = src.or_else(set) {
                        add(key, tiny(&tag));
                    }
                }
                if let Some(key) = tag.get("background").and_then(image_key) {
                    add(key, false);
                }
                if let Some(style) = tag.get("style") {
                    css_urls(&decoded(style), &mut |key| {
                        add(key, false);
                        None
                    });
                }
            }
            Piece::Css(css) => {
                css_urls(css, &mut |key| {
                    add(key, false);
                    None
                });
            }
            _ => {}
        }
    }
    out
}

type Swap<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// The most CSS of one mail that is kept, in characters: a reader takes a minute over far more.
const CSS_MAX: usize = 50_000;
/// The longest selector of a style sheet.
const SELECTOR_MAX: usize = 2_000;
/// The most elements one inside another.
const DEPTH_MAX: usize = 200;

/// A style sheet without its comments; `None` when a selector is too long to keep. Comments are
/// taken out so that what is measured is what the reader sees. A brace in a string does not end
/// a selector.
fn measured(css: &str) -> Option<String> {
    let mut out = String::with_capacity(css.len());
    let mut run = 0_usize;
    let mut quote = None;
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.push(c);
            out.extend(chars.next());
            run += 2;
            continue;
        }
        if let Some(open) = quote {
            if c == open {
                quote = None;
            }
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut star = false;
            for c in chars.by_ref() {
                if star && c == '/' {
                    break;
                }
                star = c == '*';
            }
            out.push(' ');
            run += 1;
            continue;
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '{' {
            if run > SELECTOR_MAX {
                return None;
            }
            run = 0;
            out.push(c);
            continue;
        } else if c == '}' || c == ';' {
            run = 0;
            out.push(c);
            continue;
        }
        run += 1;
        out.push(c);
    }
    (run <= SELECTOR_MAX).then_some(out)
}

/// Takes `text` out of the room there is for CSS; `false` when it does not fit.
fn take(room: &mut usize, text: &str) -> bool {
    let length = text.chars().count();
    let fits = length <= *room;
    if fits {
        *room -= length;
    }
    fits
}

/// What the screen drops with everything inside it; neither the document nor AI gets their words.
const UNSEEN: [&str; 21] = [
    "applet", "audio", "button", "canvas", "datalist", "iframe", "math", "noembed", "noframes",
    "noscript", "object", "optgroup", "option", "portal", "select", "slot", "svg", "template",
    "textarea", "video", "xmp",
];

/// CSS counts a carriage return and a form feed as line breaks too, and drops NUL.
fn one_kind_of_line(css: &str) -> String {
    css.replace("\r\n", "\n")
        .replace(['\r', '\u{c}'], "\n")
        .replace('\0', "")
}

/// A stylesheet or style as its reader takes it: without comments, escapes read.
fn plain_css(css: &str) -> String {
    let css = one_kind_of_line(css);
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut star = false;
            for c in chars.by_ref() {
                if star && c == '/' {
                    break;
                }
                star = c == '*';
            }
        } else if c == '\\' {
            let mut code = 0;
            let mut digits = 0;
            while digits < 6
                && let Some(d) = chars.peek().and_then(|c| c.to_digit(16))
            {
                chars.next();
                code = code * 16 + d;
                digits += 1;
            }
            if digits > 0 {
                if chars.peek().is_some_and(char::is_ascii_whitespace) {
                    chars.next();
                }
                out.extend(char::from_u32(code));
            } else if let Some(next) = chars.next().filter(|&c| c != '\n') {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out.to_ascii_lowercase()
}

/// A mail's CSS with every `data:` address of its own taken away: only Talaria puts those in.
/// One spelled so as not to be found takes the whole of it.
fn without_data(css: &str) -> String {
    let lower = css.to_ascii_lowercase();
    let mut plain = plain_css(css);
    // An address loses these on its way.
    plain.retain(|c| !matches!(c, '\t' | '\r' | '\n'));
    if plain.matches("data:").count() != lower.matches("data:").count() {
        return String::new();
    }
    let mut out = String::with_capacity(css.len());
    let mut done = 0;
    while let Some(at) = find(&lower, done, "data:") {
        out.push_str(&css[done..at]);
        out.push_str("gone:");
        done = at + 5;
    }
    out.push_str(&css[done..]);
    out
}

/// The elements that are open, as a reader of the document would have them.
struct Open<T> {
    stack: Vec<(String, T)>,
    /// How many of each name, so that a stray end costs nothing.
    names: std::collections::HashMap<String, usize>,
}

impl<T: Copy> Open<T> {
    fn new() -> Self {
        Self {
            stack: Vec::new(),
            names: std::collections::HashMap::new(),
        }
    }

    fn top(&self) -> Option<T> {
        self.stack.last().map(|(_, value)| *value)
    }

    fn pop(&mut self) -> Option<(String, T)> {
        let gone = self.stack.pop()?;
        if let Some(count) = self.names.get_mut(&gone.0) {
            *count -= 1;
        }
        Some(gone)
    }

    /// Closes what a new `name` ends by itself, as the next item of a list does the last.
    fn implied(&mut self, name: &str, mut gone: impl FnMut(T)) {
        let ends: &[&str] = match name {
            "li" => &["li"],
            "tr" => &["td", "th", "tr"],
            "td" | "th" => &["td", "th"],
            "tbody" | "thead" | "tfoot" => &["td", "th", "tr", "tbody", "thead", "tfoot"],
            "dt" | "dd" => &["dt", "dd"],
            "option" => &["option"],
            "p" | "div" | "table" | "ul" | "ol" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
            | "blockquote" | "hr" | "pre" => &["p"],
            _ => return,
        };
        while self
            .stack
            .last()
            .is_some_and(|(n, _)| ends.contains(&n.as_str()))
        {
            if let Some((_, value)) = self.pop() {
                gone(value);
            }
        }
    }

    /// Opens an element, unless it cannot hold anything.
    fn push(&mut self, tag: &Tag, value: T) {
        const VOID: [&str; 14] = [
            "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
            "track", "wbr", "param",
        ];
        // Only drawings and formulas close an element with a slash.
        let foreign = ["svg", "math"]
            .iter()
            .any(|n| self.names.get(*n).is_some_and(|&c| c > 0));
        if VOID.contains(&tag.name.as_str()) || (tag.self_closing && foreign) {
            return;
        }
        *self.names.entry(tag.name.clone()).or_default() += 1;
        self.stack.push((tag.name.clone(), value));
    }

    /// Closes the nearest `name` and all inside it. `None` when none is open.
    fn close(&mut self, name: &str, mut gone: impl FnMut(T)) -> Option<T> {
        if self.names.get(name).is_none_or(|&c| c == 0) {
            return None;
        }
        while let Some((closed, value)) = self.pop() {
            gone(value);
            if closed == name {
                return Some(value);
            }
        }
        None
    }
}

/// The number a CSS length starts with, and its unit.
fn length(value: &str) -> Option<(f64, &str)> {
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(value.len());
    Some((value[..end].parse().ok()?, value[end..].trim()))
}

fn zero(value: &str) -> bool {
    length(value).is_some_and(|(n, _)| n <= 0.0)
}

/// A box of a pixel or less.
fn hair(value: &str) -> bool {
    length(value).is_some_and(|(n, unit)| n <= 0.0 || (n <= 1.0 && matches!(unit, "px" | "")))
}

/// Too small a type to read: under 3px.
fn unreadable(value: &str) -> bool {
    length(value).is_some_and(|(n, unit)| match unit {
        "px" | "pt" | "" => n < 3.0,
        "em" | "rem" => n < 0.2,
        "%" => n < 20.0,
        _ => n <= 0.0,
    })
}

/// The size in a `font` shorthand.
fn font_size(value: &str) -> Option<&str> {
    let mut words = value.split_whitespace();
    let sized = words.clone().find(|w| w.contains('/'));
    sized
        .or_else(|| words.find(|w| length(w).is_some_and(|(n, unit)| !unit.is_empty() || n <= 0.0)))
        .and_then(|w| w.split('/').next())
}

fn transparent(value: &str) -> bool {
    let none = |alpha: &str| alpha.trim().trim_end_matches('%').parse::<f64>() == Ok(0.0);
    let function = value
        .split_once('(')
        .map(|(name, inner)| (name.trim(), inner.trim_end().trim_end_matches(')')))
        .is_some_and(|(name, inner)| {
            // The alpha follows a slash, or is the fourth of those parted by commas.
            if let Some((_, alpha)) = inner.split_once('/') {
                return none(alpha);
            }
            let parts: Vec<_> = inner.split(',').collect();
            matches!(name, "rgb" | "rgba" | "hsl" | "hsla") && parts.len() == 4 && none(parts[3])
        });
    let hex = value
        .strip_prefix('#')
        .is_some_and(|h| (h.len() == 4 && h.ends_with('0')) || (h.len() == 8 && h.ends_with("00")));
    value == "transparent" || function || hex
}

/// Why what is inside an element is not seen.
// Independent reasons, each undone by its own property.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Default)]
struct Unseen {
    /// Not shown at all: nothing inside can bring itself back.
    gone: bool,
    /// Inside `<details>` that is closed; its summary is not.
    folded: bool,
    invisible: bool,
    /// Written at no size.
    tiny: bool,
    /// Written in no colour.
    clear: bool,
}

impl Unseen {
    fn any(self) -> bool {
        self.gone || self.folded || self.invisible || self.tiny || self.clear
    }

    /// What an element inside this one is, by its name, its own style and `classes` that hide.
    fn within(mut self, tag: &Tag, classes: &HashSet<String>) -> Self {
        self.gone |= UNSEEN.contains(&tag.name.as_str())
            || tag.attributes.iter().any(|a| a.name == "hidden")
            || tag.get("class").is_some_and(|names| {
                decoded(names)
                    .to_ascii_lowercase()
                    .split_whitespace()
                    .any(|n| classes.contains(n))
            });
        match tag.name.as_str() {
            "details" => self.folded |= !tag.attributes.iter().any(|a| a.name == "open"),
            "summary" => self.folded = false,
            _ => {}
        }
        let style = plain_css(&decoded(tag.get("style").unwrap_or_default()));
        let (mut small_box, mut cut_off) = (false, false);
        for declaration in style.split(';') {
            let Some((name, value)) = declaration.split_once(':') else {
                continue;
            };
            // Also written `! important`.
            let value = value.split('!').next().unwrap_or_default().trim();
            match name.trim() {
                "display" => self.gone |= value == "none",
                "opacity" => self.gone |= zero(value),
                "width" | "height" | "max-width" | "max-height" => small_box |= hair(value),
                "overflow" | "overflow-x" | "overflow-y" => {
                    cut_off |= value == "hidden" || value == "clip";
                }
                "visibility" => self.invisible = value == "hidden" || value == "collapse",
                "font-size" => self.tiny = unreadable(value),
                "font" => {
                    if let Some(size) = font_size(value) {
                        self.tiny = unreadable(size);
                    }
                }
                "color" => self.clear = transparent(value),
                _ => {}
            }
        }
        self.gone |= small_box && cut_off;
        self
    }
}

/// The classes a mail's style sheets hide by a plain `.name{display:none}` of their own, outside
/// any `@media`.
fn hidden_classes(pieces: &[Piece]) -> HashSet<String> {
    let mut out = HashSet::new();
    for piece in pieces {
        let Piece::Css(css) = piece else {
            continue;
        };
        let css = plain_css(css);
        let (mut depth, mut from, mut prelude) = (0_usize, 0, "");
        for (at, c) in css.char_indices() {
            match c {
                '{' => {
                    if depth == 0 {
                        prelude = css[from..at].rsplit(';').next().unwrap_or_default().trim();
                        from = at + 1;
                    }
                    depth += 1;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth > 0 {
                        continue;
                    }
                    let hides = css[from..at].split(';').any(|d| {
                        d.split_once(':').is_some_and(|(n, v)| {
                            n.trim() == "display"
                                && v.split('!').next().unwrap_or_default().trim() == "none"
                        })
                    });
                    from = at + 1;
                    if !hides {
                        continue;
                    }
                    for one in prelude.split(',') {
                        let name = one.trim().strip_prefix('.').filter(|n| {
                            !n.is_empty()
                                && n.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))
                        });
                        out.extend(name.map(String::from));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn write_tag(out: &mut String, tag: &Tag, data: &Swap) {
    if !safe_name(&tag.name) || DROPPED.contains(&tag.name.as_str()) {
        return;
    }
    out.push('<');
    if tag.closing {
        out.push('/');
        out.push_str(&tag.name);
        out.push('>');
        return;
    }
    out.push_str(&tag.name);
    let image = tag.name == "img" || tag.name == "source";
    let src = tag.get("src").and_then(image_key);
    let set = tag.get("srcset").and_then(|s| image_key(first_of(s)));
    // The data of the image this tag shows, from its `src` or else its `srcset`.
    // Asked only for a tag that will hold it: each use counts.
    let shown = src
        .as_deref()
        .or(set.as_deref())
        .filter(|_| image)
        .and_then(data);
    for Attribute { name, value } in &tag.attributes {
        if !safe_name(name) || name.starts_with("on") || name == "srcdoc" || name == "ping" {
            continue;
        }
        let Some(value) = *value else {
            out.push(' ');
            out.push_str(name);
            continue;
        };
        let (name, value) = match name.as_str() {
            "src" if image && (src.is_some() || shown.is_some()) => match &shown {
                Some(data) => ("src".to_string(), data.clone()),
                None if src.as_deref().is_some_and(|s| !s.starts_with("cid:")) => {
                    ("data-blocked-src".into(), quoted(value))
                }
                None => ("src".into(), quoted(value)),
            },
            "srcset" if image && set.is_some() => match &shown {
                Some(data) if src.is_none() => ("src".into(), data.clone()),
                Some(_) => continue,
                None => ("data-blocked-srcset".into(), quoted(value)),
            },
            "background" => match image_key(value) {
                Some(key) => match data(&key) {
                    Some(data) => ("background".into(), data),
                    None => ("data-blocked-background".into(), quoted(value)),
                },
                None => continue,
            },
            // Any other address of a picture could only be the mail's own `data:`.
            "src" | "srcset" | "poster" | "lowsrc" | "action" | "formaction" => continue,
            "style" => {
                // Bounded by the mail itself, so not counted with the style sheets.
                let css = without_data(&one_kind_of_line(&decoded(value)));
                let css = css_urls(&css, &mut |key| data(&key));
                (name.clone(), quoted(&css.replace('&', "&amp;")))
            }
            "href" | "xlink:href" if !opens(value) => continue,
            _ => (name.clone(), quoted(value)),
        };
        out.push(' ');
        out.push_str(&name);
        out.push_str("=\"");
        out.push_str(&value);
        out.push('"');
    }
    out.push_str(if tag.self_closing { " />" } else { ">" });
}

/// Whether a link goes where a link may: a page, a mail address or a place in the mail.
fn opens(value: &str) -> bool {
    let start: String = decoded(value)
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    ["http:", "https:", "mailto:", "#"]
        .iter()
        .any(|p| start.starts_with(p))
}

fn content(pieces: &[Piece], data: &Swap) -> String {
    let mut out = String::new();
    let mut room = CSS_MAX;
    // Of each open element: whether it was written, and whether the screen would drop it.
    let mut open: Open<(bool, bool)> = Open::new();
    let mut written = 0_usize;
    for piece in pieces {
        let dropped = open.top().is_some_and(|(_, dropped)| dropped);
        match piece {
            Piece::Text(text) => {
                if !dropped {
                    out.push_str(&text.replace('<', "&lt;").replace('>', "&gt;"));
                }
            }
            Piece::Css(css) => {
                // Its start tag was just written, if it was.
                let css = one_kind_of_line(css);
                let css = measured(&css).filter(|css| !dropped && take(&mut room, css));
                if let Some(css) = css {
                    let css = css_urls(&without_data(&css), &mut |key| data(&key));
                    // `<` means nothing outside a CSS string, and is written so inside one.
                    out.push_str(&css.replace('<', "\\3c "));
                }
                out.push_str("</style>");
            }
            Piece::Tag(tag) => {
                // Its end is written with its text.
                let ends_style = tag.closing && tag.name == "style";
                if tag.name == "script" || tag.name == "title" || ends_style {
                    continue;
                }
                if tag.name == "style" {
                    write_tag(&mut out, tag, data);
                } else if tag.closing {
                    let mut left = written;
                    let found = open.close(&tag.name, |(shown, _)| left -= usize::from(shown));
                    written = left;
                    // A stray end is harmless; that of an element left out is not written.
                    let stray = found.is_none() && !dropped;
                    if stray || found.is_some_and(|(shown, _)| shown) {
                        write_tag(&mut out, tag, data);
                    }
                } else if !DROPPED.contains(&tag.name.as_str())
                    || UNSEEN.contains(&tag.name.as_str())
                {
                    let mut left = written;
                    open.implied(&tag.name, |(shown, _)| left -= usize::from(shown));
                    written = left;
                    let inside = open.top().is_some_and(|(_, dropped)| dropped);
                    let unseen = inside || UNSEEN.contains(&tag.name.as_str());
                    let fits = !unseen && written < DEPTH_MAX;
                    if fits {
                        write_tag(&mut out, tag, data);
                    }
                    let before = open.stack.len();
                    open.push(tag, (fits, unseen));
                    written += usize::from(fits && open.stack.len() > before);
                }
            }
        }
    }
    out
}

fn colour(value: &str) -> bool {
    if let Some(hex) = value.strip_prefix('#') {
        return (3..=8).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let lower = value.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
    {
        return inner.strip_suffix(')').is_some_and(|i| {
            !i.is_empty() && i.chars().all(|c| c.is_ascii_digit() || " .,%/".contains(c))
        });
    }
    (3..=20).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphabetic())
}

/// The colours the mail's own body tag sets, as a style for ours: the tag itself is dropped, but a
/// page-wide ground it names is the mail's ground. Nothing else is taken.
fn body_style(pieces: &[Piece]) -> String {
    let Some(tag) = pieces.iter().find_map(|p| match p {
        Piece::Tag(tag) if tag.name == "body" && !tag.closing => Some(tag),
        _ => None,
    }) else {
        return String::new();
    };
    let attribute = |name| {
        decoded(tag.get(name).unwrap_or_default())
            .trim()
            .to_string()
    };
    let mut out = Vec::new();
    for (name, css) in [("bgcolor", "background-color"), ("text", "color")] {
        let value = attribute(name);
        if colour(&value) {
            out.push(format!("{css}:{value}"));
        }
    }
    for declaration in attribute("style").split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let value = value.replace("!important", "");
        let name = match name.trim().to_ascii_lowercase().as_str() {
            "color" => "color",
            "background" | "background-color" => "background-color",
            _ => continue,
        };
        if colour(value.trim()) {
            out.push(format!("{name}:{}", value.trim()));
        }
    }
    out.join(";")
}

const NAMED: [(&str, [u8; 3]); 23] = [
    ("white", [255, 255, 255]),
    ("snow", [255, 250, 250]),
    ("ivory", [255, 255, 240]),
    ("whitesmoke", [245, 245, 245]),
    ("ghostwhite", [248, 248, 255]),
    ("aliceblue", [240, 248, 255]),
    ("beige", [245, 245, 220]),
    ("lightgray", [211, 211, 211]),
    ("lightgrey", [211, 211, 211]),
    ("silver", [192, 192, 192]),
    ("black", [0, 0, 0]),
    ("navy", [0, 0, 128]),
    ("darkblue", [0, 0, 139]),
    ("darkgray", [100, 100, 100]),
    ("gray", [128, 128, 128]),
    ("grey", [128, 128, 128]),
    ("dimgray", [105, 105, 105]),
    ("midnightblue", [25, 25, 112]),
    ("maroon", [128, 0, 0]),
    ("darkred", [139, 0, 0]),
    ("darkgreen", [0, 100, 0]),
    ("red", [255, 0, 0]),
    ("yellow", [255, 255, 0]),
];

fn hex_colour(value: &str) -> Option<[f64; 3]> {
    let at = value.find('#')?;
    let digits: Vec<u8> = value[at + 1..]
        .bytes()
        .take(9)
        .map_while(|b| {
            char::from(b)
                .to_digit(16)
                .and_then(|d| u8::try_from(d).ok())
        })
        .collect();
    match digits.len() {
        3 | 4 => Some([0, 1, 2].map(|i| f64::from(digits[i] * 17))),
        6 | 8 => Some([0, 2, 4].map(|i| f64::from(digits[i] * 16 + digits[i + 1]))),
        _ => None,
    }
}

fn rgb_colour(value: &str) -> Option<[f64; 3]> {
    let at = value.find("rgb")?;
    let open = value[at..].find('(')? + at;
    let mut parts = value[open + 1..]
        .split([',', ' ', ')', '/'])
        .filter(|p| !p.is_empty())
        .map(str::parse::<f64>);
    Some([
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ])
}

/// How light (0 to 1) the first colour written in a CSS value or attribute is.
fn luminance(value: &str) -> Option<f64> {
    let value = value.trim().to_ascii_lowercase();
    let word = || {
        let plain = css_urls(&value, &mut |_| None);
        plain
            .split(|c: char| !c.is_ascii_alphanumeric())
            .find(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphabetic()))
            .and_then(|w| NAMED.iter().find(|(name, _)| *name == w))
            .map(|(_, rgb)| rgb.map(f64::from))
    };
    let [r, g, b] = hex_colour(&value)
        .or_else(|| rgb_colour(&value))
        .or_else(word)?;
    Some((0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0)
}

/// A value that sets no colour.
fn clear(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let transparent = value.starts_with("rgba(")
        && value
            .trim_end_matches(')')
            .rsplit([',', '/'])
            .next()
            .is_some_and(|a| a.trim().trim_end_matches('%').parse() == Ok(0.0_f64));
    transparent
        || [
            "inherit",
            "transparent",
            "none",
            "initial",
            "unset",
            "currentcolor",
            "revert",
        ]
        .contains(&value.as_str())
}

/// The colours a mail names.
#[derive(Default)]
struct Facts {
    colours: bool,
    backgrounds: Vec<f64>,
    texts: Vec<f64>,
    /// Which piece names the first background.
    first_background: Option<usize>,
}

impl Facts {
    fn background(&mut self, value: &str, at: usize) {
        self.colours = true;
        self.first_background.get_or_insert(at);
        if let Some(light) = luminance(value) {
            self.backgrounds.push(light);
        } else if value.to_ascii_lowercase().contains("url(") {
            // An image behind the text.
            self.backgrounds.push(1.0);
        }
    }

    fn text(&mut self, value: &str) {
        self.colours = true;
        self.texts.extend(luminance(value));
    }

    /// `color` and `background` declarations of a style attribute or sheet.
    fn css(&mut self, css: &str, at: usize) {
        let lower = css.to_ascii_lowercase();
        let bytes = lower.as_bytes();
        for start in 0..bytes.len() {
            let starts = start == 0 || b";{\"' \t\r\n}".contains(&bytes[start - 1]);
            if !starts || !matches!(bytes[start], b'b' | b'c') {
                continue;
            }
            let Some(name) = ["background-color", "background", "color"]
                .into_iter()
                .find(|n| bytes[start..].starts_with(n.as_bytes()))
            else {
                continue;
            };
            let colon = until(bytes, start + name.len(), |b| !space(b));
            if bytes.get(colon) != Some(&b':') {
                continue;
            }
            let mut depth = 0_u32;
            let mut end = colon + 1;
            while end < bytes.len() && end - colon < 300 {
                match bytes[end] {
                    b'(' => depth += 1,
                    b')' => depth = depth.saturating_sub(1),
                    b';' | b'}' | b'"' | b'\'' if depth == 0 => break,
                    _ => {}
                }
                end += 1;
            }
            let value = String::from_utf8_lossy(&bytes[colon + 1..end]).replace("!important", "");
            let value = value.trim();
            if value.is_empty() || clear(value) {
                continue;
            }
            if name == "color" {
                self.text(value);
            } else {
                self.background(value, at);
            }
        }
    }
}

fn facts(pieces: &[Piece]) -> Facts {
    let mut facts = Facts::default();
    for (at, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Css(css) => facts.css(css, at),
            Piece::Tag(tag) if !tag.closing => {
                for name in ["bgcolor", "background"] {
                    let value = decoded(tag.get(name).unwrap_or_default());
                    if !value.trim().is_empty() && !clear(value.trim()) {
                        facts.background(value.trim(), at);
                    }
                }
                if let Some(style) = tag.get("style") {
                    facts.css(&decoded(style), at);
                }
                if tag.name == "font"
                    && let Some(value) = tag.get("color")
                {
                    facts.text(&decoded(value));
                }
                if matches!(tag.name.as_str(), "body" | "table" | "td" | "th") {
                    if let Some(value) = tag.get("text") {
                        facts.text(&decoded(value));
                    }
                    facts.colours |= ["link", "vlink", "alink"]
                        .iter()
                        .any(|n| tag.get(n).is_some());
                }
            }
            _ => {}
        }
    }
    facts
}

/// Which piece holds the first visible text.
fn first_text(pieces: &[Piece]) -> usize {
    pieces
        .iter()
        .position(|p| match p {
            Piece::Text(text) => !decoded(text).trim().is_empty(),
            _ => false,
        })
        .unwrap_or(usize::MAX)
}

/// How a mail is darkened: `native` when it sets no colours, `keep` when it is plainly designed
/// dark, `invert` otherwise.
fn dark_mode(pieces: &[Piece]) -> &'static str {
    let facts = facts(pieces);
    if !facts.colours {
        return "native";
    }
    let designed_dark = !facts.backgrounds.is_empty()
        && facts.backgrounds.iter().all(|&l| l < 0.4)
        && facts
            .first_background
            .is_some_and(|at| at < first_text(pieces))
        && facts.texts.iter().any(|&l| l > 0.6)
        && !facts.texts.iter().any(|&l| l < 0.45);
    if designed_dark { "keep" } else { "invert" }
}

/// The mail as a whole document of our own. `data` gives the `data:` address of an image, by its
/// web address or `cid:`; images without one are not loaded.
pub fn document(html: &str, data: &Swap) -> String {
    let pieces = pieces(cut(html));
    let body = body_style(&pieces);
    let mode = dark_mode(&pieces);
    let clean = content(&pieces, data);
    let style = if body.is_empty() {
        String::new()
    } else {
        format!(" style=\"{}\"", quoted(&body))
    };
    format!(
        "<!doctype html><html data-dm=\"{mode}\"><head><meta http-equiv=\"Content-Security-Policy\" \
         content=\"{POLICY}\"><meta name=\"referrer\" content=\"no-referrer\"><base target=\"_blank\">\
         <meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, \
         initial-scale=1\"><style>{STYLE}</style></head><body{style}>{clean}</body></html>"
    )
}

/// A link of a mail: its visible words and where it goes, which is a web address.
pub struct Link {
    pub words: String,
    pub url: String,
}

/// Where a page says its icons are, as written.
pub(crate) fn icon_links(html: &str) -> Vec<String> {
    pieces(cut(html))
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Tag(tag) if tag.name == "link" && !tag.closing => {
                let rel = tag.get("rel")?.to_ascii_lowercase();
                rel.split_whitespace()
                    .any(|r| r == "icon" || r == "apple-touch-icon")
                    .then(|| tag.get("href"))?
                    .map(|href| decoded(href).trim().to_string())
            }
            _ => None,
        })
        .filter(|href: &String| !href.is_empty())
        .collect()
}

/// The words of an HTML mail as its reader sees them: not what its inline styles hide.
pub fn text_of(html: &str) -> String {
    read(html).0
}

/// The words of an HTML mail and the links its reader can see.
pub fn read(html: &str) -> (String, Vec<Link>) {
    let mut out = String::new();
    let mut links = Vec::new();
    // The link being read.
    let mut link: Option<Link> = None;
    let mut open: Open<Unseen> = Open::new();
    let pieces = pieces(cut(html));
    let classes = hidden_classes(&pieces);
    for piece in pieces {
        match piece {
            Piece::Text(text) => {
                if open.top().is_some_and(Unseen::any) {
                    continue;
                }
                for c in decoded(text).chars() {
                    let c = if c.is_whitespace() { ' ' } else { c };
                    if let Some(link) = &mut link {
                        link.words.push(c);
                    }
                    if c != ' ' || !(out.ends_with([' ', '\n']) || out.is_empty()) {
                        out.push(c);
                    }
                }
            }
            Piece::Tag(tag) => {
                if tag.closing {
                    open.close(&tag.name, |_| {});
                } else if !matches!(tag.name.as_str(), "style" | "script" | "title") {
                    open.implied(&tag.name, |_| {});
                    let unseen = open.top().unwrap_or_default().within(&tag, &classes);
                    open.push(&tag, unseen);
                }
                let seen = !open.top().is_some_and(Unseen::any);
                match tag.name.as_str() {
                    "a" => {
                        links.extend(link.take());
                        let href = tag.get("href").filter(|_| seen && !tag.closing);
                        link = href.and_then(web).map(|url| Link {
                            words: String::new(),
                            url,
                        });
                    }
                    // A picture that is a button says what it does.
                    "img" if seen => {
                        if let (Some(link), Some(alt)) = (&mut link, tag.get("alt")) {
                            link.words.push_str(&decoded(alt));
                        }
                    }
                    // Cells stand apart, as they are seen to.
                    "td" | "th" if seen && !out.is_empty() && !out.ends_with([' ', '\n']) => {
                        out.push(' ');
                    }
                    _ => {}
                }
                let block = matches!(
                    tag.name.as_str(),
                    "p" | "div"
                        | "br"
                        | "tr"
                        | "li"
                        | "table"
                        | "blockquote"
                        | "ul"
                        | "ol"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "hr"
                );
                let paragraph = matches!(tag.name.as_str(), "p" | "h1" | "h2" | "h3");
                if block && !out.is_empty() && !open.top().is_some_and(Unseen::any) {
                    out.truncate(out.trim_end_matches(' ').len());
                    let ends = out.len() - out.trim_end_matches('\n').len();
                    if tag.name == "br" {
                        if ends < 2 {
                            out.push('\n');
                        }
                    } else {
                        let want: usize = if paragraph { 2 } else { 1 };
                        out.extend(std::iter::repeat_n('\n', want.saturating_sub(ends)));
                    }
                }
            }
            Piece::Css(_) => {}
        }
    }
    links.extend(link);
    for link in &mut links {
        link.words = link.words.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    (out.trim().to_string(), links)
}

#[cfg(test)]
mod tests;
