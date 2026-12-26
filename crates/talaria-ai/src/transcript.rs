//! Reads what each tool prints. A line that is unknown or damaged is passed over.

use serde_json::Value;
use talaria_core::{AiTool, AiUsage};

use crate::error::Failure;
use crate::process::Lines;

/// What a run has said so far.
#[derive(Debug)]
pub(crate) struct Transcript {
    tool: AiTool,
    pub text: Option<String>,
    /// Claude's answer to a schema.
    pub value: Option<Value>,
    pub usage: Option<AiUsage>,
    /// The tool said it finished well.
    pub done: bool,
    pub failed: bool,
    /// A cause the tool named outright.
    pub cause: Option<Failure>,
    /// The words of its errors, kept only to find the cause.
    pub errors: String,
}

fn text(value: &Value) -> Option<&str> {
    value.as_str()
}

fn count(usage: &Value, name: &str) -> u64 {
    usage[name].as_u64().unwrap_or(0)
}

impl Lines for Transcript {
    fn line(&mut self, line: &str) {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if !event.is_object() {
            return;
        }
        match self.tool {
            AiTool::Claude => self.claude(&event),
            AiTool::Codex => self.codex(&event),
            AiTool::CommandCode => self.command_code(&event),
        }
    }
}

impl Transcript {
    pub(crate) fn of(tool: AiTool) -> Self {
        Self {
            tool,
            text: None,
            value: None,
            usage: None,
            done: false,
            failed: false,
            cause: None,
            errors: String::new(),
        }
    }

    fn complain(&mut self, message: &Value) {
        if let Some(message) = text(message).or_else(|| text(&message["message"]))
            && self.errors.len() < 16 * 1024
        {
            self.errors.push_str(message);
            self.errors.push('\n');
        }
    }

    fn claude(&mut self, event: &Value) {
        match text(&event["type"]) {
            Some("assistant") => self.complain(&event["error"]),
            Some("rate_limit_event") => {
                if event["rate_limit_info"]["status"] == "rejected" {
                    self.cause = Some(Failure::UsageLimit);
                }
            }
            Some("result") => {
                let subtype = text(&event["subtype"]).unwrap_or_default();
                if event["is_error"] == true || subtype.starts_with("error") {
                    self.failed = true;
                    self.complain(&event["result"]);
                    self.cause = self
                        .cause
                        .take()
                        .or(match event["api_error_status"].as_u64() {
                            Some(401) => Some(Failure::SignedOut),
                            Some(429) => Some(Failure::UsageLimit),
                            Some(404) => Some(Failure::UnknownModel),
                            _ => None,
                        });
                } else if subtype == "success" {
                    self.done = true;
                    self.text = text(&event["result"]).map(str::to_owned);
                    self.value = Some(event["structured_output"].clone()).filter(|v| !v.is_null());
                }
                let usage = &event["usage"];
                if usage.is_object() {
                    self.usage = Some(AiUsage {
                        input_tokens: count(usage, "input_tokens")
                            .saturating_add(count(usage, "cache_creation_input_tokens"))
                            .saturating_add(count(usage, "cache_read_input_tokens")),
                        output_tokens: count(usage, "output_tokens"),
                        usd: event["total_cost_usd"].as_f64(),
                    });
                }
            }
            _ => {}
        }
    }

    fn codex(&mut self, event: &Value) {
        match text(&event["type"]) {
            Some("item.completed") => match text(&event["item"]["type"]) {
                Some("agent_message") => {
                    self.text = text(&event["item"]["text"]).map(str::to_owned);
                }
                Some("error") => self.complain(&event["item"]),
                _ => {}
            },
            Some("turn.completed") => {
                self.done = true;
                let usage = &event["usage"];
                if usage.is_object() {
                    // Codex counts cached tokens inside `input_tokens`.
                    self.usage = Some(AiUsage {
                        input_tokens: count(usage, "input_tokens"),
                        output_tokens: count(usage, "output_tokens"),
                        usd: None,
                    });
                }
            }
            Some("turn.failed") => {
                self.failed = true;
                self.complain(&event["error"]);
            }
            // Also sent while it retries, so it is not the end by itself.
            Some("error") => self.complain(event),
            _ => {}
        }
    }

    fn command_code(&mut self, event: &Value) {
        match text(&event["type"]) {
            Some("event") if event["event"]["type"] == "run_error" => {
                self.complain(&event["event"]["error"]);
            }
            Some("result") => {
                if event["subtype"] == "success" {
                    self.done = true;
                    self.text = text(&event["finalText"]).map(str::to_owned);
                } else {
                    self.failed = true;
                    self.complain(&event["error"]);
                }
                let usage = &event["usage"];
                if usage.is_object() {
                    self.usage = Some(AiUsage {
                        input_tokens: count(usage, "inputTokens"),
                        output_tokens: count(usage, "outputTokens"),
                        usd: None,
                    });
                }
            }
            _ => {}
        }
    }
}

/// The JSON in an answer, which may be fenced as code.
pub(crate) fn json(answer: &str) -> Option<Value> {
    let mut answer = answer.trim();
    if let Some(inner) = answer
        .strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
    {
        answer = inner.strip_prefix("json").unwrap_or(inner).trim();
    }
    serde_json::from_str(answer).ok()
}

/// Asks for JSON in words, where a tool or server cannot be given the schema.
pub(crate) fn ask_for_json(schema: &Value) -> String {
    format!(
        "Answer with JSON only, following this JSON schema, with no other words and no code fence:\n{schema}"
    )
}
