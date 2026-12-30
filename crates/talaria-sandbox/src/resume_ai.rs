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
        "pitch" => pitch(request),
        "write" => write(request),
        "fill" => rewrite(request),
        // The reading by someone new is given the page; the check of the lines is not.
        "judge" if !marked(request, "page").is_empty() => json!({"call": true,
            "why": "Has built what the job needs.", "lines": [], "same": [],
            "missing": ["how many people used what you built"]}),
        "judge" => json!({"unsupported": []}),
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
    // A short sample posting still says enough to tailor to.
    for more in ["Working with a team", "Owning what you ship"] {
        if !posting.is_empty() && !wants.is_empty() && wants.len() < 3 {
            wants.push(
                json!({"text": more, "must": false, "word": more, "named": false,
                "terms": []}),
            );
        }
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
    let does = if posting.is_empty() {
        ""
    } else {
        "Makes software"
    };
    json!({"company": company, "title": title, "does": does, "problem": "", "wants": wants})
}

/// A point for each highlight, in the order of the record, but that the first entry with two
/// tells them in one.
fn pitch(request: &AiRequest) -> Value {
    let mut joined = false;
    let mut order = 0;
    let outline: Vec<Value> = read(request, "record")
        .iter()
        .map(|entry| {
            let mut held: Vec<Vec<Value>> = entry["highlights"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|h| vec![h.clone()])
                .collect();
            if !joined && held.len() > 1 {
                joined = true;
                let second = held.remove(1);
                if let Some(first) = held.first_mut() {
                    first.extend(second);
                }
            }
            let points: Vec<Value> = held
                .iter()
                .map(|highlights| {
                    order += 1;
                    let ids: Vec<&Value> = highlights.iter().map(|h| &h["id"]).collect();
                    let what = highlights.first().map_or("", |h| text(h, "title"));
                    json!({"point": what, "highlights": ids, "want": null, "order": order})
                })
                .collect();
            json!({"entry": entry["id"], "points": points})
        })
        .collect();
    json!({"reasons": ["Has built this kind of thing before."], "outline": outline,
        "left_out": "Nothing."})
}

/// What a highlight says was done.
fn done(highlight: &Value) -> &str {
    match text(highlight, "did") {
        "" => text(highlight, "title"),
        did => did,
    }
}

/// The long and short wording of a point: what was done, and with one highlight what came of it.
fn worded(point: &Value) -> (String, String) {
    let held = point["highlights"].as_array();
    let held: &[Value] = held.map_or(&[], Vec::as_slice);
    let short = held.first().map_or("", done).trim_end_matches('.');
    let long = match held {
        [one] => match text(one, "result") {
            "" => short.to_string(),
            result => format!("{short}. {result}"),
        },
        [_, second, ..] => {
            let mut letters = done(second).trim_end_matches('.').chars();
            let first = letters.next().map(|c| c.to_lowercase().to_string());
            let rest = letters.as_str();
            format!("{short}, and {}{rest}", first.unwrap_or_default())
        }
        [] => short.to_string(),
    };
    (long, short.to_string())
}

/// The page given again, with the first thing a point of one highlight tells that its line does
/// not, where there is one.
fn rewrite(request: &AiRequest) -> Value {
    let lines: Vec<Value> = read(request, "outline")
        .iter()
        .map(|point| {
            let (long, short) = worded(point);
            let more = point["highlights"][0]["details"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .find(|more| !more.is_empty() && !long.contains(more));
            let long = more.map_or_else(|| long.clone(), |more| format!("{long}. {more}"));
            json!({"id": point["id"], "text": long, "short": short, "names": named(&long)})
        })
        .collect();
    let empty = json!({"text": "", "names": []});
    json!({"headline": empty, "summary": empty, "skills": [], "tech": [], "stretched": [],
        "lines": lines})
}

fn write(request: &AiRequest) -> Value {
    let lines: Vec<Value> = read(request, "outline")
        .iter()
        .map(|point| {
            let (long, short) = worded(point);
            json!({"id": point["id"], "text": long, "short": short, "names": named(&long)})
        })
        .collect();
    let skills: Vec<String> = read(request, "skills")
        .iter()
        .filter_map(|s| s.as_str().map(Into::into))
        .collect();
    let has = |name: &str| skills.iter().any(|s| s.eq_ignore_ascii_case(name));
    let job: Value = serde_json::from_str(marked(request, "job")).unwrap_or_default();
    let wants = job["wants"].as_array().cloned().unwrap_or_default();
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
    json!({"headline": headline, "summary": summary, "skills": rows, "tech": [],
        "lines": lines, "stretched": stretched, "wants": met, "gaps": gaps})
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
