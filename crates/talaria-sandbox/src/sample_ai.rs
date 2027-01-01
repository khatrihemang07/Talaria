//! Made-up AI, so the interface can be tried without starting a real tool or calling a service.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use talaria_core::{
    AiAnswer, AiFound, AiReport, AiRequest, AiRunner, AiStop, AiTarget, AiTool, AiUsage, AppError,
    ErrorCode,
};

use crate::{mail_ai, money_ai, resume_ai};

const REPLY: &str =
    "Hello,\n\nThank you for your message. This reply was made up by the Sandbox.\n\nSam";

/// Invented numbers that grow with what was asked, at about four characters to a token.
fn usage(request: &AiRequest, priced: bool) -> AiUsage {
    let tokens = |text: &str| u64::try_from(text.len().div_ceil(4)).unwrap_or(u64::MAX);
    let all = tokens(&request.instructions) + tokens(&request.prompt);
    // As if most had been read before, and a little were kept for next time.
    let cached = all * 6 / 10;
    let written = all / 10;
    let fresh = all - cached - written;
    let output = tokens(REPLY);
    // A few hundred tokens: counted as f64 exactly.
    let dollars = |count: u64, per_million: f64| {
        f64::from(u32::try_from(count).unwrap_or(u32::MAX)) * per_million / 1e6
    };
    AiUsage {
        input_tokens: Some(all),
        fresh_input_tokens: Some(fresh),
        cache_read_tokens: Some(cached),
        cache_write_tokens: Some(written),
        output_tokens: Some(output),
        reasoning_tokens: None,
        usd: priced.then(|| {
            dollars(fresh, 3.0)
                + dollars(cached, 0.3)
                + dollars(written, 3.75)
                + dollars(output, 15.0)
        }),
        estimated: false,
        raw: None,
    }
}

/// Answers after a moment: Mail, Resume and Transactions in the shapes they ask for, anything else
/// with the same reply.
/// A model called `fail` fails.
pub struct SampleAi {
    pace: Duration,
    keys: Mutex<BTreeMap<String, String>>,
}

impl SampleAi {
    /// Takes `pace` for each answer.
    pub fn new(pace: Duration) -> Self {
        Self {
            pace,
            keys: Mutex::default(),
        }
    }
}

impl AiRunner for SampleAi {
    fn tools(&self) -> bool {
        true
    }

    fn found(&self) -> Vec<AiFound> {
        [
            (AiTool::Claude, Some(true)),
            (AiTool::Codex, Some(false)),
            (AiTool::CommandCode, None),
        ]
        .map(|(tool, signed_in)| AiFound { tool, signed_in })
        .into()
    }

    fn check(&self, target: &AiTarget) -> Result<AiTarget, AppError> {
        if let AiTarget::Endpoint { address, model } = target {
            let address = address.trim().trim_end_matches('/');
            if !address.starts_with("https://") && !address.starts_with("http://127.0.0.1") {
                return Err(AppError::validation(
                    "Enter a web address such as https://example.com/v1.",
                ));
            }
            if model.trim().is_empty() {
                return Err(AppError::validation("Enter the model to ask."));
            }
            return Ok(AiTarget::Endpoint {
                address: address.into(),
                model: model.trim().into(),
            });
        }
        Ok(target.clone())
    }

    fn models(&self, _address: &str, _key: Option<&str>) -> Result<Vec<String>, AppError> {
        Ok(["sample-small", "sample-large", "fail"]
            .map(Into::into)
            .into())
    }

    fn has_key(&self, connection: &str) -> bool {
        matches!(self.key(connection), Ok(Some(_)))
    }

    fn key(&self, connection: &str) -> Result<Option<String>, AppError> {
        let keys = self.keys.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(keys.get(connection).cloned())
    }

    fn set_key(&self, connection: &str, key: Option<&str>) -> Result<(), AppError> {
        let mut keys = self.keys.lock().unwrap_or_else(PoisonError::into_inner);
        match key.map(str::trim).filter(|key| !key.is_empty()) {
            Some(key) => keys.insert(connection.into(), key.into()),
            None => keys.remove(connection),
        };
        Ok(())
    }

    fn run(
        &self,
        connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
    ) -> Result<AiAnswer, AppError> {
        self.run_reporting(connection, target, request, stop, &mut AiReport::default())
    }

    /// Also makes up what was used, and for Claude alone what it cost, so both can be seen.
    fn run_reporting(
        &self,
        _connection: &str,
        target: &AiTarget,
        request: &AiRequest,
        stop: &AiStop,
        report: &mut AiReport,
    ) -> Result<AiAnswer, AppError> {
        let until = Instant::now() + self.pace;
        while Instant::now() < until && !stop.stopped() {
            thread::sleep(Duration::from_millis(20).min(self.pace));
        }
        if stop.stopped() {
            return Err(AppError::new(ErrorCode::Ai, "The request was stopped."));
        }
        let model = match target {
            AiTarget::Endpoint { model, .. } => Some(model),
            AiTarget::Tool { model, .. } => model.as_ref(),
        };
        if model.is_some_and(|m| m == "fail") {
            return Err(AppError::new(
                ErrorCode::Ai,
                "The sample model always fails. Choose another model in Settings.",
            ));
        }
        let claude = matches!(
            target,
            AiTarget::Tool {
                tool: AiTool::Claude,
                ..
            }
        );
        report.first_output = Some(SystemTime::now());
        report.version = Some("1.0.0".into());
        report.model = Some(model.map_or_else(|| "sample-small".into(), Clone::clone));
        report.usage = Some(usage(request, claude));
        let value = money_ai::answer(request)
            .or_else(|| mail_ai::answer(request))
            .or_else(|| resume_ai::answer(request));
        Ok(AiAnswer {
            text: value
                .as_ref()
                .map_or_else(|| REPLY.into(), ToString::to_string),
            value,
            usage: report.usage.clone(),
            ..AiAnswer::default()
        })
    }
}
