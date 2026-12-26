//! Reading a message as Gmail gives it with `format=full`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use crate::service::{Arrived, Body, Fault, Head, Letter, Part};
use crate::{actions, compose, html, parse};

/// The most of a text body that is held, in characters.
const TEXT: usize = 200_000;
/// The largest part kept with its mail when it comes with it.
const WITHIN: usize = 3 * 1024 * 1024;
const DEPTH: u32 = 20;

fn header<'a>(part: &'a Value, name: &str) -> &'a str {
    part["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|h| {
            h["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .and_then(|h| h["value"].as_str())
        .unwrap_or_default()
}

/// Whether a message is the one Talaria wrote with this `Message-ID`.
pub(crate) fn marked(message: &Value, ours: &str) -> bool {
    ["Message-ID", "X-Talaria-Id", "X-Google-Original-Message-ID"]
        .iter()
        .any(|name| header(&message["payload"], name).trim() == ours)
}

/// The attachment id a part has in this reading of its message.
pub(crate) fn attachment_of(payload: &Value, part: &str) -> Option<String> {
    let mut left = vec![payload];
    while let Some(node) = left.pop() {
        if node["partId"].as_str() == Some(part) {
            return node["body"]["attachmentId"].as_str().map(Into::into);
        }
        left.extend(node["parts"].as_array().into_iter().flatten());
    }
    None
}

type Fetch<'a> = dyn Fn(&str, &str) -> Result<Vec<u8>, Fault> + 'a;

struct Reading<'a> {
    id: &'a str,
    fetch: &'a Fetch<'a>,
    text: Option<String>,
    html: Option<String>,
    files: Vec<Part>,
}

impl Reading<'_> {
    fn walk(&mut self, node: &Value, depth: u32) -> Result<(), Fault> {
        let mime = node["mimeType"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let name = node["filename"].as_str().unwrap_or_default();
        let disposition = header(node, "Content-Disposition").to_ascii_lowercase();
        let body = &node["body"];
        if let Some(parts) = node["parts"].as_array() {
            if depth < DEPTH {
                for part in parts {
                    self.walk(part, depth + 1)?;
                }
            }
            return Ok(());
        }
        let wanted = match mime.as_str() {
            "text/plain" => self.text.is_none(),
            "text/html" => self.html.is_none(),
            _ => false,
        };
        if wanted && name.is_empty() && !disposition.starts_with("attachment") {
            // A large body comes apart from its message.
            let bytes = if let Some(data) = body["data"].as_str() {
                URL_SAFE_NO_PAD.decode(data.trim_end_matches('=')).ok()
            } else if let Some(attachment) = body["attachmentId"].as_str() {
                Some((self.fetch)(self.id, attachment)?)
            } else {
                None
            };
            let Some(bytes) = bytes else {
                return Ok(());
            };
            let charset = header(node, "Content-Type")
                .split(';')
                .filter_map(|p| p.split_once('='))
                .find(|(k, _)| k.trim().eq_ignore_ascii_case("charset"))
                .map_or("utf-8", |(_, v)| v.trim().trim_matches('"'));
            let text = parse::text(&bytes, charset);
            if mime == "text/html" {
                self.html = Some(text.chars().take(html::HTML_MAX).collect());
            } else {
                self.text = Some(text.replace("\r\n", "\n").chars().take(TEXT).collect());
            }
            return Ok(());
        }
        let attachment = body["attachmentId"].as_str();
        if name.is_empty() && attachment.is_none() {
            return Ok(());
        }
        let cid = header(node, "Content-ID").trim().trim_matches(['<', '>']);
        let data = body["data"].as_str().filter(|d| d.len() <= WITHIN);
        let size = body["size"].as_u64().unwrap_or(0);
        self.files.push(Part {
            id: node["partId"].as_str().unwrap_or_default().into(),
            name: parse::words(name),
            mime,
            size: u32::try_from(size).unwrap_or(u32::MAX),
            attachment: attachment.map(Into::into),
            data: data.map(Into::into),
            cid: Some(cid.to_string()).filter(|c| !c.is_empty()),
            inline: false,
        });
        Ok(())
    }
}

/// One message as it arrived; `None` for what was not received: a draft, a sent mail or what is
/// in the trash.
pub(crate) fn arrived(message: &Value, fetch: &Fetch) -> Result<Option<Arrived>, Fault> {
    let labelled = |label: &str| {
        message["labelIds"]
            .as_array()
            .is_some_and(|all| all.iter().any(|l| l == label))
    };
    let (Some(id), Some(at)) = (
        message["id"].as_str().filter(|id| !id.is_empty()),
        message["internalDate"]
            .as_str()
            .and_then(|d| d.parse().ok()),
    ) else {
        return Ok(None);
    };
    if ["DRAFT", "SENT", "TRASH"].into_iter().any(labelled) {
        return Ok(None);
    }
    let payload = &message["payload"];
    let mut reading = Reading {
        id,
        fetch,
        text: None,
        html: None,
        files: Vec::new(),
    };
    reading.walk(payload, 0)?;
    let all = |name: &str| {
        payload["headers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|h| {
                h["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .filter_map(|h| h["value"].as_str().map(String::from))
            .collect::<Vec<_>>()
    };
    Ok(Some(Arrived {
        id: id.into(),
        at,
        from: all("From"),
        auth: all("Authentication-Results").into_iter().next(),
        subject: compose::one_line(&parse::words(header(payload, "Subject"))),
        text: reading.text.unwrap_or_default(),
        html: reading.html,
    }))
}

/// One message as held; `None` for a draft, spam or what is in the trash.
pub(crate) fn letter(message: &Value, fetch: &Fetch) -> Result<Option<Letter>, Fault> {
    let labels: Vec<String> = message["labelIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.as_str().map(Into::into))
        .collect();
    if labels
        .iter()
        .any(|l| l == "DRAFT" || l == "SPAM" || l == "TRASH")
    {
        return Ok(None);
    }
    let named = |name: &str| message[name].as_str().filter(|id| !id.is_empty());
    let (Some(id), Some(thread)) = (named("id"), named("threadId")) else {
        return Ok(None);
    };
    // Ids of ours start like this; Gmail's are hexadecimal.
    if id.starts_with("local-") {
        return Ok(None);
    }
    let payload = &message["payload"];
    let mut reading = Reading {
        id,
        fetch,
        text: None,
        html: None,
        files: Vec::new(),
    };
    reading.walk(payload, 0)?;
    let text = match (&reading.text, &reading.html) {
        (Some(text), _) if !text.trim().is_empty() => text.clone(),
        (_, Some(source)) => html::text_of(source),
        _ => String::new(),
    };
    // Shown within the text, so not a file to list.
    for part in &mut reading.files {
        part.inline = part.mime.starts_with("image/")
            && part.cid.as_ref().is_some_and(|cid| {
                reading
                    .html
                    .as_ref()
                    .is_some_and(|h| h.contains(&format!("cid:{cid}")))
            });
    }
    let people = |name| {
        let mut people = compose::people(header(payload, name));
        for person in &mut people {
            let name = compose::one_line(&parse::words(&person.name));
            person.name = parse::display_name(&name, &person.address);
        }
        people
    };
    let line = |name| compose::one_line(header(payload, name));
    let ours = ["X-Talaria-Id", "X-Google-Original-Message-ID"]
        .into_iter()
        .map(line)
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let mut letter = Letter {
        id: id.into(),
        thread: thread.into(),
        at: message["internalDate"]
            .as_str()
            .and_then(|d| d.parse().ok())
            .unwrap_or(0),
        labels,
        head: Head {
            from: people("From").into_iter().next().unwrap_or_default(),
            to: people("To"),
            cc: people("Cc"),
            reply_to: people("Reply-To"),
            subject: compose::one_line(&parse::words(header(payload, "Subject"))),
            snippet: html::decoded(message["snippet"].as_str().unwrap_or_default()),
            message_id: line("Message-ID"),
            ours,
            references: line("References"),
            files: reading.files,
        },
        body: Body {
            text,
            html: reading.html,
        },
    };
    if letter.body.html.is_some() {
        letter.head.snippet = actions::snippet(&letter.said());
    }
    Ok(Some(letter))
}
