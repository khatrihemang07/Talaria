//! Made-up AI, so the interface can be tried without starting a real tool or calling a service.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use talaria_core::{
    AiAnswer, AiFound, AiRequest, AiRunner, AiStop, AiTarget, AiTool, AppError, ErrorCode,
};

/// Answers everything the same way after a moment. A model called `fail` fails.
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
        _connection: &str,
        target: &AiTarget,
        _request: &AiRequest,
        stop: &AiStop,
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
        Ok(AiAnswer {
 record: None,
            text: "Hello,\n\nThank you for your message. This reply was made up by the Sandbox.\n\nSam".into(),
            ..AiAnswer::default()
        })
    }
}
