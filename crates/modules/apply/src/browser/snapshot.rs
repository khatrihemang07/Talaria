//! Reading what `page.snapshot` prints: one element to a line, indented under its parent, as
//! `role "name" [ref=12, loc=..]` with its words on `text ".."` lines below.

use crate::guard;

/// An element of a snapshot.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Element {
    pub role: String,
    /// Its name, or else the words inside it.
    pub label: String,
    /// The address of the frame it is in, when it is in one.
    pub frame: Option<String>,
}

fn depth(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The first quoted string of a line, before its brackets.
fn quoted(line: &str) -> Option<&str> {
    let before = line.split(" [").next()?;
    let (_, rest) = before.split_once('"')?;
    Some(rest.strip_suffix('"').unwrap_or(rest))
}

/// The address a frame's line gives.
fn address(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("url=")?;
    let rest = rest.split(", loc=").next()?;
    Some(rest.strip_suffix(']').unwrap_or(rest))
}

fn number(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("[ref=")?;
    rest.split([',', ']']).next()
}

/// How many boxes and lists a page has to fill, and the names of its buttons.
pub(super) fn controls(snapshot: &str) -> (usize, Vec<String>) {
    let mut fields = 0;
    let mut buttons = Vec::new();
    for line in snapshot.lines() {
        let role = line.split_whitespace().next().unwrap_or_default();
        match role {
            "textbox" | "searchbox" | "combobox" | "comboboxgrouping" | "comboboxmenubutton"
            | "checkbox" | "radio" | "listbox" | "spinbutton" => fields += 1,
            "button" => {
                if let Some(button) = number(line).and_then(|n| element(snapshot, n)) {
                    buttons.push(button.label);
                }
            }
            _ => {}
        }
    }
    (fields, buttons)
}

/// Whether the page has a button, or a link used as one, that signs in with Google.
pub(super) fn google_button(snapshot: &str) -> bool {
    snapshot.lines().any(|line| {
        let role = line.split_whitespace().next().unwrap_or_default();
        matches!(role, "button" | "link")
            && number(line)
                .and_then(|n| element(snapshot, n))
                .is_some_and(|e| guard::google_label(&e.label))
    })
}

/// The element a ref such as `@12` names.
pub(super) fn element(snapshot: &str, reference: &str) -> Option<Element> {
    let wanted = reference.trim_start_matches('@');
    let lines: Vec<&str> = snapshot.lines().collect();
    let at = lines.iter().position(|l| number(l) == Some(wanted))?;
    let line = lines[at].trim_start();
    let inside = lines[at + 1..]
        .iter()
        .take_while(|l| depth(l) > depth(lines[at]))
        .filter(|l| l.trim_start().starts_with("text "))
        .filter_map(|l| quoted(l))
        .collect::<Vec<_>>()
        .join(" ");
    let mut level = depth(lines[at]);
    let mut frame = None;
    for above in lines[..at].iter().rev() {
        if depth(above) < level {
            level = depth(above);
            if above.trim_start().starts_with("iframe ") {
                frame = address(above).map(str::to_owned);
                break;
            }
        }
    }
    Some(Element {
        role: line.split(' ').next().unwrap_or_default().to_owned(),
        label: quoted(line).map_or(inside, str::to_owned),
        frame,
    })
}

/// What a field is called: its own name, or the words just before it. Never what is inside it,
/// which may be what was typed.
pub(super) fn named(snapshot: &str, reference: &str) -> String {
    let wanted = reference.trim_start_matches('@');
    let lines: Vec<&str> = snapshot.lines().collect();
    let Some(at) = lines.iter().position(|l| number(l) == Some(wanted)) else {
        return String::new();
    };
    let before = at.checked_sub(1).map(|i| lines[i].trim_start());
    quoted(lines[at].trim_start())
        .or_else(|| before.filter(|l| l.starts_with("text ")).and_then(quoted))
        .unwrap_or_default()
        .to_owned()
}

/// The snapshot without what tells the agent nothing: lines that only group, and the other ways
/// to name an element.
pub(super) fn compact(snapshot: &str) -> String {
    snapshot
        .lines()
        .filter(|line| {
            let line = line.trim();
            !(line == "root" || line == "container" || line.starts_with("[p"))
        })
        .map(|line| match line.split_once(", loc=") {
            Some((kept, _)) => format!("{kept}]\n"),
            None => format!("{line}\n"),
        })
        .collect()
}

/// The words of the frames, which the page's own text does not hold when they are of another
/// origin.
pub(super) fn frame_words(snapshot: &str) -> String {
    let mut inside = None;
    let mut words = Vec::new();
    for line in snapshot.lines() {
        if inside.is_some_and(|level| depth(line) <= level) {
            inside = None;
        }
        if line.trim_start().starts_with("iframe ") {
            inside.get_or_insert(depth(line));
        } else if inside.is_some()
            && let Some(said) = quoted(line)
        {
            words.push(said);
        }
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"[p1 "Invented"]
root
  form
    container
      text "Name"
      textbox [ref=3]
    button [ref=4, loc=css:input[aria-label="Go"]]
      text "Submit"
      text "application"
    textbox "Start" [ref=5, loc=css:input[aria-label="Start"]]
  iframe [ref=6, url=http://forms.example.com/a?b=1]
    root
      textbox [ref=7]
      button "Send it" [ref=8]
  link [ref=9]
    text "Home"
"#;

    #[test]
    fn an_element_is_found_with_its_words_and_frame() {
        let button = element(PAGE, "@4").unwrap_or_default();
        assert_eq!(button.role, "button");
        assert_eq!(button.label, "Submit application");
        assert_eq!(button.frame, None);
        assert_eq!(element(PAGE, "@5").map(|e| e.label), Some("Start".into()));
        let framed = element(PAGE, "@8").unwrap_or_default();
        assert_eq!(framed.label, "Send it");
        assert_eq!(
            framed.frame.as_deref(),
            Some("http://forms.example.com/a?b=1")
        );
        assert_eq!(element(PAGE, "@9").and_then(|e| e.frame), None);
        assert_eq!(element(PAGE, "@90"), None);
    }

    #[test]
    fn grouping_lines_and_locators_are_left_out() {
        let short = compact(PAGE);
        assert!(
            !short.contains("container") && !short.contains("loc="),
            "{short}"
        );
        assert!(short.contains("button [ref=4]"), "{short}");
        assert_eq!(frame_words(PAGE), "Send it");
    }
}
