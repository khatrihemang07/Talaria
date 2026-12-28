//! Made-up answers for Resume, in the shapes it asks for and drawn from what was asked, so that
//! telling, making and changing can be tried through offline.

use serde_json::{Value, json};
use talaria_core::AiRequest;

/// Technologies a sample posting is read for.
const KNOWN: [&str; 16] = [
    "Go",
    "Python",
    "Java",
    "Rust",
    "TypeScript",
    "React",
    "PostgreSQL",
    "SQL",
    "Docker",
    "Kubernetes",
    "Kafka",
    "AWS",
    "FastAPI",
    "C++",
    "Linux",
    "GraphQL",
];

/// What a prompt holds between marks.
fn marked<'a>(request: &'a AiRequest, mark: &str) -> &'a str {
    request
        .prompt
        .split_once(&format!("<{mark}>\n"))
        .and_then(|(_, rest)| rest.split_once(&format!("\n</{mark}>")))
        .map_or("", |(held, _)| held)
}

fn read(request: &AiRequest, mark: &str) -> Vec<Value> {
    serde_json::from_str(marked(request, mark)).unwrap_or_default()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn mentions(text: &str, word: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || "+#".contains(c)))
        .any(|w| w.eq_ignore_ascii_case(word))
}

/// The technologies of the sample list that a text names, as the answers declare them.
fn named(text: &str) -> Vec<&'static str> {
    KNOWN.into_iter().filter(|k| mentions(text, k)).collect()
}

/// The answer to a request of Resume's; nothing for another module's.
pub(crate) fn answer(request: &AiRequest) -> Option<Value> {
    Some(match request.purpose {
        "tell" => tell(request),
        "repo" => repository(request),
        "wants" => wants(request),
        "write" => write(request),
        "fill" => fill(request),
        // The second reading, of changed lines, takes only what it asks for.
        "judge" => json!({"remarks": ["Say how many people used what you built."],
            "flags": [], "unsupported": []}),
        "change" => change(request),
        _ => return None,
    })
}

fn story(entry: &str, title: &str, did: &str, with: &[&str], result: &str) -> Value {
    json!({"id": null, "entry": entry, "title": title, "before": "", "did": did, "with": with,
        "result": result, "details": [], "reads_as": did, "estimate": null,
        "question": result.is_empty().then_some("What changed because of it?")})
}

fn new_project(name: &str) -> Value {
    json!({"id": "new1", "kind": "project", "name": name, "role": "", "place": "",
        "start": null, "end": null, "current": false, "link": ""})
}

/// What was told becomes one highlight, in the user's own words.
fn tell(request: &AiRequest) -> Value {
    let told = match marked(request, "told") {
        "" => marked(request, "file"),
        told => told,
    };
    let entries = read(request, "entries");
    let mut sentences = told
        .split_terminator(['.', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let did = sentences.next().unwrap_or("Worked on it");
    let result = sentences.next().unwrap_or_default();
    let title: Vec<&str> = did.split_whitespace().take(5).collect();
    let with: Vec<&str> = KNOWN.into_iter().filter(|k| mentions(told, k)).collect();

    let answered = marked(request, "answers_question_of");
    let held = entries
        .iter()
        .filter_map(|e| e["highlights"].as_array())
        .flatten()
        .find(|h| !answered.is_empty() && h["id"] == answered);
    let mut new_entries = Vec::new();
    let highlight = if let Some(h) = held {
        json!({"id": h["id"], "entry": h["entry"], "title": h["title"], "before": h["before"],
            "did": h["did"], "with": h["with"], "result": told, "details": h["details"],
            "reads_as": h["reads_as"], "question": null, "estimate": null})
    } else {
        let on = marked(request, "on_entry");
        let named = entries
            .iter()
            .find(|e| e["id"] == on)
            .or_else(|| {
                entries
                    .iter()
                    .find(|e| !text(e, "name").is_empty() && told.contains(text(e, "name")))
            })
            .or_else(|| entries.first());
        let entry = named.map_or_else(
            || {
                new_entries.push(new_project("Side project"));
                "new1".to_string()
            },
            |e| text(e, "id").to_string(),
        );
        story(&entry, &title.join(" "), did, &with, result)
    };
    json!({"entries": new_entries, "highlights": [highlight], "skills": [], "outdated": []})
}

fn repository(request: &AiRequest) -> Value {
    let mut entries = Vec::new();
    let entry = match marked(request, "on_entry") {
        "" => {
            entries.push(new_project("Repository"));
            "new1"
        }
        on => on,
    };
    let found = story(
        entry,
        "Command line",
        "Added a command line to run the main jobs by hand",
        &[],
        "",
    );
    json!({"entries": entries, "highlights": [found], "skills": [], "outdated": []})
}

fn wants(request: &AiRequest) -> Value {
    let posting = marked(request, "posting");
    let role = marked(request, "kind_of_role");
    let from = if posting.is_empty() {
        if role.contains("AI") {
            "Python FastAPI SQL Docker"
        } else {
            "Go SQL Docker Linux"
        }
    } else {
        posting
    };
    let mut wants: Vec<Value> = KNOWN
        .into_iter()
        .filter(|k| mentions(from, k))
        .map(|k| json!({"text": k, "must": true, "word": k, "named": true, "terms": [k]}))
        .collect();
    if from.to_lowercase().contains("test") {
        wants.push(
            json!({"text": "Automated tests", "must": true, "word": "tests",
            "named": false, "terms": ["tests", "testing"]}),
        );
    }
    let company = posting
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_matches(|c: char| !c.is_alphanumeric());
    let title = match marked(request, "title") {
        "" if !posting.is_empty() => "Software Engineer",
        title => title,
    };
    json!({"company": company, "title": title, "wants": wants})
}

/// A line with room gets the first thing its highlight tells that it does not; else nothing.
fn fill(request: &AiRequest) -> Value {
    let lines: Vec<Value> = read(request, "lines")
        .iter()
        .map(|line| {
            let said = text(line, "text");
            let held = &line["highlight"];
            let more = held["details"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .chain([text(held, "result")])
                .find(|more| !more.is_empty() && !said.contains(more));
            let longer = more.map(|more| format!("{}. {more}", said.trim_end_matches('.')));
            let names = longer.as_deref().map(named).unwrap_or_default();
            json!({"id": line["id"], "text": longer, "names": names})
        })
        .collect();
    json!({ "lines": lines })
}

fn write(request: &AiRequest) -> Value {
    let highlights: Vec<Value> = read(request, "entries")
        .iter()
        .filter_map(|e| e["highlights"].as_array())
        .flatten()
        .cloned()
        .collect();
    let lines: Vec<Value> = highlights
        .iter()
        .enumerate()
        .map(|(rank, h)| {
            let did = match text(h, "did") {
                "" => text(h, "title"),
                did => did,
            };
            let long = match text(h, "result") {
                "" => did.to_string(),
                result => format!("{did}. {result}"),
            };
            json!({"highlight": h["id"], "long": long, "short": did, "rank": rank,
                "names": named(&long)})
        })
        .collect();
    let skills: Vec<String> = read(request, "skills")
        .iter()
        .filter_map(|s| s.as_str().map(Into::into))
        .collect();
    let has = |name: &str| skills.iter().any(|s| s.eq_ignore_ascii_case(name));
    let wants = read(request, "wants");
    let stretch = has("C++") && !has("Java") && wants.iter().any(|w| w["word"] == "Java");
    let met: Vec<Value> = wants
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let met = if has(text(w, "word")) {
                "shown"
            } else if stretch && w["word"] == "Java" {
                "stretched"
            } else {
                "gap"
            };
            json!({"want": i, "met": met, "by": null})
        })
        .collect();
    let gaps: Vec<Value> = wants
        .iter()
        .filter(|w| !(has(text(w, "word")) || stretch && w["word"] == "Java"))
        .map(|w| {
            let name = text(w, "text");
            json!({"name": name, "question": format!("Have you worked with {name}? What for?")})
        })
        .collect();
    let mut rows = vec![json!({"label": "Skills", "label_names": [],
        "names": skills.iter().take(10).collect::<Vec<_>>()})];
    let stretched = if stretch {
        rows.push(json!({"label": "Also", "label_names": [], "names": ["Java"]}));
        json!([{"name": "Java", "from": "C++", "why": "Both are typed, object-oriented"}])
    } else {
        json!([])
    };
    let first: Vec<&str> = skills.iter().take(2).map(String::as_str).collect();
    let summary = if first.is_empty() {
        "Builds software that does its job.".to_string()
    } else {
        format!(
            "Builds software that does its job, with {}.",
            first.join(" and ")
        )
    };
    let headline = match marked(request, "they_call_themselves") {
        "" => "Software Engineer",
        headline => headline,
    };
    let headline = json!({"text": headline, "names": named(headline)});
    let summary = json!({"text": summary, "names": named(&summary)});
    json!({"headline": headline, "summary": summary, "skills": rows, "lines": lines,
        "stretched": stretched, "wants": met, "gaps": gaps})
}

/// Shortens or marks up the first line of the work, or takes the last out when asked to.
fn change(request: &AiRequest) -> Value {
    let lines = read(request, "lines");
    let asked = marked(request, "asked").to_lowercase();
    let mut work = lines.iter().filter(|l| l["highlight"].is_string());
    let remove = asked.contains("remove") || asked.contains("take out");
    let line = if remove {
        work.next_back()
    } else {
        work.next()
    };
    let Some(line) = line else {
        return json!({"edits": [], "stretched": [], "missing": []});
    };
    let said = text(line, "text");
    let new = (!remove).then(
        || match said.split_once(", ").or_else(|| said.split_once(". ")) {
            Some((first, _)) => first.to_string(),
            None => match said.split_once(' ') {
                Some((verb, rest)) if !verb.contains('*') => format!("**{verb}** {rest}"),
                _ => said.replace("**", ""),
            },
        },
    );
    let names = new.as_deref().map(named).unwrap_or_default();
    json!({"edits": [{"line": line["id"], "highlight": null, "text": new, "names": names}],
        "stretched": [], "missing": []})
}
