//! `OpenAI`-compatible endpoints, with a local fake server.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Bench, Reply, Server, endpoint, eventually, stop_later};
use serde_json::{Value, json};
use talaria_core::{AiAnswer, AiReport, AiRunner, AiStop, AppError, ErrorCode};

fn said(text: &str) -> Value {
    json!({
        "choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 12, "completion_tokens": 3}
    })
}

fn ask(server: &Server, schema: Option<Value>) -> Result<AiAnswer, AppError> {
    let bench = Bench::new();
    let runner = bench.runner();
    runner.set_key("c1", Some("invented-key")).unwrap();
    let mut request = bench.request();
    request.schema = schema;
    runner.run(
        "c1",
        &endpoint(&server.address),
        &request,
        &AiStop::default(),
    )
}

#[test]
fn a_question_is_posted_and_the_answer_read() {
    let server = Server::new(vec![Reply::ok(said("Teal."))]);
    let answer = ask(&server, None).unwrap();
    assert_eq!(answer.text, "Teal.");
    let usage = answer.usage.unwrap();
    assert_eq!(
        (usage.input_tokens, usage.output_tokens, usage.usd),
        (Some(12), Some(3), None)
    );
    // What the server does not say stays unsaid.
    assert_eq!(usage.fresh_input_tokens, Some(12));
    assert_eq!(
        (usage.cache_read_tokens, usage.reasoning_tokens),
        (None, None)
    );
    let seen = server.requests().remove(0);
    assert!(seen.head.starts_with("post /v1/chat/completions "));
    assert!(seen.head.contains("authorization: bearer invented-key"));
    let body: Value = serde_json::from_str(&seen.body).unwrap();
    assert_eq!(body["model"], "invented-model");
    assert_eq!(body["stream"], false);
    assert_eq!(
        body["messages"][0],
        json!({"role": "system", "content": "Be brief."})
    );
    assert_eq!(body["messages"][1]["role"], "user");
    assert!(body.get("response_format").is_none());
}

#[test]
fn a_schema_is_asked_for_and_the_value_returned() {
    let server = Server::new(vec![Reply::ok(said(r#"{"colour":"teal"}"#))]);
    let answer = ask(&server, Some(json!({"type": "object"}))).unwrap();
    assert_eq!(answer.value, Some(json!({"colour": "teal"})));
    let body: Value = serde_json::from_str(&server.requests()[0].body).unwrap();
    assert_eq!(body["response_format"]["type"], "json_schema");
    assert_eq!(
        body["response_format"]["json_schema"]["schema"],
        json!({"type": "object"})
    );
}

#[test]
fn a_server_without_response_format_is_asked_once_more_without_it() {
    let refusal = Reply::status(
        400,
        r#"{"error":{"message":"response_format is not supported"}}"#,
    );
    let server = Server::new(vec![
        refusal.clone(),
        Reply::ok(said("```json\n{\"a\":1}\n```")),
    ]);
    let answer = ask(&server, Some(json!({"type": "object"}))).unwrap();
    assert_eq!(answer.value, Some(json!({"a": 1})));
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert!(!requests[1].body.contains("response_format"));
    assert!(requests[1].body.contains("JSON only"));

    let server = Server::new(vec![refusal]);
    assert!(ask(&server, Some(json!({}))).is_err());
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn an_answer_that_is_not_the_json_asked_for_cannot_be_read() {
    let server = Server::new(vec![Reply::ok(said("Teal."))]);
    let error = ask(&server, Some(json!({}))).unwrap_err();
    assert!(
        error.message.contains("could not read"),
        "{}",
        error.message
    );
}

fn refused(reply: Reply) -> AppError {
    let server = Server::new(vec![reply]);
    let error = ask(&server, None).unwrap_err();
    assert_eq!(error.code, ErrorCode::Ai);
    let all = format!("{error:?}");
    assert!(
        !all.contains("zebra"),
        "text from the service leaked: {all}"
    );
    assert!(!all.contains("invented-key"), "the key leaked: {all}");
    error
}

#[test]
fn each_failure_has_its_own_message_and_only_the_status() {
    let cases = [
        (401, "zebra", "key was refused"),
        (403, "zebra", "key was refused"),
        (404, r#"{"error":"model zebra not found"}"#, "model"),
        (404, "zebra", "nothing at that address"),
        (400, "maximum context length exceeded zebra", "too long"),
        (400, r#"{"error":"invalid model zebra"}"#, "model"),
        (413, "zebra", "too long"),
        (429, "zebra", "usage limit"),
        (402, "zebra", "usage limit"),
        (504, "zebra", "too long"),
        (500, "zebra", "had a problem"),
        (418, "zebra", "did not accept"),
    ];
    for (status, body, expected) in cases {
        let error = refused(Reply::status(status, body));
        assert!(
            error.message.contains(expected),
            "{status}: {}",
            error.message
        );
        assert_eq!(error.details, Some(format!("HTTP {status}")));
    }
}

#[test]
fn a_damaged_reply_cannot_be_read() {
    for body in [
        "",
        "zebra",
        "{\"choices\":[]}",
        "{\"choices\":[{\"message\":{\"content\":5}}]}",
        "[1]",
    ] {
        let error = refused(Reply::ok(body));
        assert!(
            error.message.contains("could not read"),
            "{body}: {}",
            error.message
        );
    }
}

#[test]
fn a_reply_that_is_too_large_is_not_read() {
    let error = refused(Reply::ok("x".repeat(17 * 1024 * 1024)));
    assert!(
        error.message.contains("could not read"),
        "{}",
        error.message
    );
}

#[test]
fn a_redirect_is_not_followed_so_the_key_goes_nowhere_else() {
    let elsewhere = Server::new(vec![Reply::ok(said("Teal."))]);
    let mut reply = Reply::status(307, "");
    reply.headers.push((
        "location".into(),
        format!("{}/chat/completions", elsewhere.address),
    ));
    let error = refused(reply);
    assert!(
        error.message.contains("somewhere else"),
        "{}",
        error.message
    );
    assert!(elsewhere.requests().is_empty());
}

#[test]
fn nothing_listening_is_unreachable() {
    let bench = Bench::new();
    let error = bench
        .runner()
        .run(
            "c1",
            &endpoint("http://127.0.0.1:1/v1"),
            &bench.request(),
            &AiStop::default(),
        )
        .unwrap_err();
    assert!(
        error.message.contains("could not be reached"),
        "{}",
        error.message
    );
}

#[test]
fn stopping_returns_at_once_and_hangs_up() {
    let server = Server::new(vec![
        Reply::ok(said("Teal.")).after(Duration::from_secs(20)),
    ]);
    let bench = Bench::new();
    let began = Instant::now();
    let error = bench
        .runner()
        .run(
            "c1",
            &endpoint(&server.address),
            &bench.request(),
            &stop_later(Duration::from_millis(300)),
        )
        .unwrap_err();
    assert!(error.message.contains("stopped"), "{}", error.message);
    assert!(began.elapsed() < Duration::from_secs(2));
    eventually("hung up", || server.hung_up.load(Ordering::SeqCst));
}

#[test]
fn the_time_limit_covers_the_whole_request() {
    let server = Server::new(vec![
        Reply::ok(said("Teal.")).after(Duration::from_secs(20)),
    ]);
    let bench = Bench::new();
    let mut request = bench.request();
    request.time_limit = Duration::from_millis(600);
    let began = Instant::now();
    let error = bench
        .runner()
        .run(
            "c1",
            &endpoint(&server.address),
            &request,
            &AiStop::default(),
        )
        .unwrap_err();
    assert!(error.message.contains("too long"), "{}", error.message);
    assert!(began.elapsed() < Duration::from_secs(2));
}

#[test]
fn models_are_listed_with_the_typed_key() {
    let list = json!({"data": [{"id": "small"}, {"name": "no id"}, {"id": "large"}]});
    let server = Server::new(vec![Reply::ok(list)]);
    let bench = Bench::new();
    let models = bench
        .runner()
        .models(&server.address, Some(" invented-key "))
        .unwrap();
    assert_eq!(models, ["small", "large"]);
    let seen = server.requests().remove(0);
    assert!(seen.head.starts_with("get /v1/models "));
    assert!(seen.head.contains("authorization: bearer invented-key"));

    let server = Server::new(vec![Reply::status(401, "")]);
    let error = bench.runner().models(&server.address, None).unwrap_err();
    assert!(
        error.message.contains("asks for a key"),
        "{}",
        error.message
    );
    let server = Server::new(vec![Reply::ok("{}")]);
    assert!(bench.runner().models(&server.address, None).is_err());
    assert_eq!(
        bench
            .runner()
            .models("http://ai.example.com/v1", None)
            .unwrap_err()
            .code,
        ErrorCode::Validation
    );
}

#[test]
fn https_works_with_trusted_certificates_only() {
    let made = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let der = made.cert.der().clone();
    let key = rustls::pki_types::PrivateKeyDer::try_from(made.signing_key.serialize_der()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![der.clone()], key)
        .unwrap();
    // The answer is late, so the client waits in several slices inside TLS.
    let reply = Reply::ok(said("Teal.")).after(Duration::from_millis(400));
    let server = Server::tls(vec![reply], Arc::new(config));
    let bench = Bench::new();
    let target = endpoint(&server.address);
    let ask = |runner: talaria_ai::Runner| {
        runner.run("c1", &target, &bench.request(), &AiStop::default())
    };
    assert_eq!(
        ask(bench.runner().trust(der.to_vec())).unwrap().text,
        "Teal."
    );
    let error = ask(bench.runner()).unwrap_err();
    assert!(
        error.message.contains("could not be reached"),
        "{}",
        error.message
    );
}

fn reported(reply: Reply) -> AiReport {
    let server = Server::new(vec![reply]);
    let bench = Bench::new();
    let mut report = AiReport::default();
    let _ = bench.runner().run_reporting(
        "c1",
        &endpoint(&server.address),
        &bench.request(),
        &AiStop::default(),
        &mut report,
    );
    report
}

#[test]
fn a_run_reports_the_model_the_split_of_tokens_and_how_it_failed() {
    let answered = reported(Reply::ok(json!({
        "model": "invented-model-2",
        "choices": [{"message": {"content": "Teal."}, "finish_reason": "stop"}],
        "usage": {
            "prompt_tokens": 115, "completion_tokens": 3,
            "prompt_tokens_details": {"cached_tokens": 100, "cache_write_tokens": 5},
            "completion_tokens_details": {"reasoning_tokens": 2},
        },
    })));
    assert_eq!(answered.model.as_deref(), Some("invented-model-2"));
    let usage = answered.usage.unwrap();
    assert_eq!(
        (
            usage.fresh_input_tokens,
            usage.cache_read_tokens,
            usage.cache_write_tokens,
            usage.reasoning_tokens,
        ),
        (Some(10), Some(100), Some(5), Some(2))
    );

    let refused = reported(Reply::status(429, "zebra"));
    assert_eq!(
        (refused.failure, refused.code),
        (Some("usage_limit"), Some(429))
    );
    assert_eq!(refused.usage, None);

    // It ran out of room, and still says what that cost.
    let long = reported(Reply::ok(json!({
        "choices": [{"message": {"content": ""}, "finish_reason": "length"}],
        "usage": {"prompt_tokens": 12, "completion_tokens": 900},
    })));
    assert_eq!(long.failure, Some("too_long"));
    assert_eq!(long.usage.unwrap().output_tokens, Some(900));
}
