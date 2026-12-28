//! Reads what each tool prints. A line that is unknown or damaged is passed over.

use std::sync::mpsc::Sender;
use std::time::SystemTime;

use serde_json::Value;
use talaria_core::{AiTool, AiUsage};

use crate::error::Failure;
use crate::prices;
use crate::process::Lines;

/// What a listener is told as a run goes on.
pub(crate) enum Heard {
    Words(String),
    /// Everything the run has used so far.
    Usage(AiUsage),
}

/// One of Claude's messages as it streams, with what it has used.
#[derive(Debug)]
struct Message {
    /// Tells the messages of a helper apart from the run's own.
    parent: Option<String>,
    model: String,
    usage: Value,
}

impl Message {
    fn counts(&self) -> prices::Counts {
        let of = |name| count(&self.usage, name).unwrap_or(0);
        let split = &self.usage["cache_creation"];
        let written = of("cache_creation_input_tokens");
        let long = count(split, "ephemeral_1h_input_tokens").unwrap_or(0);
        prices::Counts {
            input: of("input_tokens"),
            cache_read: of("cache_read_input_tokens"),
            // Five minutes is what a cache is written for unless more is asked.
            write_short: written.saturating_sub(long),
            write_long: long,
            output: of("output_tokens"),
        }
    }
}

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
    /// The tool's version, where it says.
    pub version: Option<String>,
    /// The model that answered, where it says.
    pub model: Option<String>,
    /// When the first of the answer arrived.
    pub first_output: Option<SystemTime>,
    /// Where its words and running total go as they arrive, if anyone listens.
    pub ear: Option<Sender<Heard>>,
    /// The messages streamed so far, to estimate a run that never says its bill.
    messages: Vec<Message>,
    /// When the run began, which some prices go by.
    pub began: SystemTime,
}

fn text(value: &Value) -> Option<&str> {
    value.as_str()
}

fn count(usage: &Value, name: &str) -> Option<u64> {
    usage[name].as_u64()
}

/// The sum of those that were said.
fn sum(counts: &[Option<u64>]) -> Option<u64> {
    counts.iter().flatten().copied().reduce(u64::saturating_add)
}

/// Usage whose total read includes what came from and went to a cache.
pub(crate) fn usage_of_a_total(
    total: Option<u64>,
    read: Option<u64>,
    written: Option<u64>,
) -> AiUsage {
    let cached = sum(&[read, written]).unwrap_or(0);
    AiUsage {
        input_tokens: total,
        fresh_input_tokens: total.map(|total| total.saturating_sub(cached)),
        cache_read_tokens: read,
        cache_write_tokens: written,
        ..AiUsage::default()
    }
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
            version: None,
            model: None,
            first_output: None,
            ear: None,
            messages: Vec::new(),
            began: SystemTime::now(),
        }
    }

    /// What the messages streamed so far come to. No dollars if any of their models has no
    /// price.
    pub(crate) fn estimate(&self) -> Option<AiUsage> {
        if self.messages.is_empty() {
            return None;
        }
        let mut total = prices::Counts::default();
        let mut usd = Some(0.0);
        for message in &self.messages {
            let counts = message.counts();
            usd = usd
                .zip(prices::usd(&message.model, counts, self.began))
                .map(|(so_far, more)| so_far + more);
            total.input = total.input.saturating_add(counts.input);
            total.cache_read = total.cache_read.saturating_add(counts.cache_read);
            total.write_short = total.write_short.saturating_add(counts.write_short);
            total.write_long = total.write_long.saturating_add(counts.write_long);
            total.output = total.output.saturating_add(counts.output);
        }
        let written = total.write_short.saturating_add(total.write_long);
        Some(AiUsage {
            input_tokens: sum(&[Some(total.input), Some(total.cache_read), Some(written)]),
            fresh_input_tokens: Some(total.input),
            cache_read_tokens: Some(total.cache_read),
            cache_write_tokens: Some(written),
            output_tokens: Some(total.output),
            usd,
            estimated: true,
            ..AiUsage::default()
        })
    }

    fn told(&self, heard: Heard) {
        if let Some(ear) = &self.ear {
            // Nobody listens any more: nothing to do.
            let _ = ear.send(heard);
        }
    }

    /// A part of a message as it streams. Only what it has used is of interest.
    fn streamed(&mut self, event: &Value) {
        let parent = text(&event["parent_tool_use_id"]).map(str::to_owned);
        let inner = &event["event"];
        match text(&inner["type"]) {
            Some("message_start") => self.messages.push(Message {
                parent,
                model: text(&inner["message"]["model"])
                    .unwrap_or_default()
                    .to_owned(),
                usage: inner["message"]["usage"].clone(),
            }),
            // Its numbers stand in place of the ones said before.
            Some("message_delta") => {
                let message = self.messages.iter_mut().rev().find(|m| m.parent == parent);
                let Some((message, usage)) = message.zip(inner["usage"].as_object()) else {
                    return;
                };
                if let Some(kept) = message.usage.as_object_mut() {
                    kept.extend(usage.clone());
                }
            }
            _ => return,
        }
        if let Some(estimate) = self.estimate() {
            self.told(Heard::Usage(estimate));
        }
    }

    fn output_began(&mut self) {
        self.first_output.get_or_insert_with(SystemTime::now);
    }

    fn complain(&mut self, message: &Value) {
        if let Some(message) = text(message).or_else(|| text(&message["message"]))
            && self.errors.len() < 16 * 1024
        {
            self.errors.push_str(message);
            self.errors.push('\n');
        }
    }

    /// The text blocks of one message, never its thinking or the tools it calls.
    fn tell(&self, content: &Value) {
        for block in content.as_array().into_iter().flatten() {
            if block["type"] == "text"
                && let Some(said) = text(&block["text"])
            {
                self.told(Heard::Words(said.to_owned()));
            }
        }
    }

    fn claude(&mut self, event: &Value) {
        match text(&event["type"]) {
            Some("system") if event["subtype"] == "init" => {
                self.version = text(&event["claude_code_version"]).map(str::to_owned);
                self.model = text(&event["model"]).map(str::to_owned);
            }
            Some("assistant") => {
                if event["error"].is_null() {
                    self.output_began();
                    self.tell(&event["message"]["content"]);
                }
                self.complain(&event["error"]);
            }
            Some("rate_limit_event") => {
                if event["rate_limit_info"]["status"] == "rejected" {
                    self.cause = Some(Failure::UsageLimit);
                }
            }
            Some("stream_event") => self.streamed(event),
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
                    self.output_began();
                }
                let usage = &event["usage"];
                if usage.is_object() {
                    // Claude counts cached tokens beside `input_tokens`.
                    let fresh = count(usage, "input_tokens");
                    let read = count(usage, "cache_read_input_tokens");
                    let written = count(usage, "cache_creation_input_tokens");
                    self.usage = Some(AiUsage {
                        input_tokens: sum(&[fresh, read, written]),
                        fresh_input_tokens: fresh,
                        cache_read_tokens: read,
                        cache_write_tokens: written,
                        output_tokens: count(usage, "output_tokens"),
                        reasoning_tokens: count(&usage["output_tokens_details"], "thinking_tokens"),
                        usd: event["total_cost_usd"].as_f64(),
                        estimated: false,
                        raw: Some(usage.clone()),
                    });
                    // The bill takes the place of the estimate.
                    if let Some(usage) = &self.usage {
                        self.told(Heard::Usage(usage.clone()));
                    }
                }
            }
            _ => {}
        }
    }

    fn codex(&mut self, event: &Value) {
        match text(&event["type"]) {
            Some("item.completed") => match text(&event["item"]["type"]) {
                Some("agent_message") => {
                    self.output_began();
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
                        output_tokens: count(usage, "output_tokens"),
                        reasoning_tokens: count(usage, "reasoning_output_tokens"),
                        raw: Some(usage.clone()),
                        ..usage_of_a_total(
                            count(usage, "input_tokens"),
                            count(usage, "cached_input_tokens"),
                            count(usage, "cache_write_input_tokens"),
                        )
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
        if let Some(model) = text(&event["model"]).or_else(|| text(&event["event"]["model"])) {
            self.model = Some(model.to_owned());
        }
        match text(&event["type"]) {
            Some("event") if event["event"]["type"] == "message_update" => self.output_began(),
            Some("event") if event["event"]["type"] == "run_error" => {
                self.complain(&event["event"]["error"]);
            }
            Some("result") => {
                if event["subtype"] == "success" {
                    self.done = true;
                    self.text = text(&event["finalText"]).map(str::to_owned);
                    self.output_began();
                } else {
                    self.failed = true;
                    self.complain(&event["error"]);
                }
                let usage = &event["usage"];
                if usage.is_object() {
                    self.usage = Some(AiUsage {
                        output_tokens: count(usage, "outputTokens"),
                        reasoning_tokens: count(usage, "reasoningTokens"),
                        raw: Some(usage.clone()),
                        ..usage_of_a_total(
                            count(usage, "inputTokens"),
                            count(usage, "cacheReadTokens"),
                            count(usage, "cacheWriteTokens"),
                        )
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
