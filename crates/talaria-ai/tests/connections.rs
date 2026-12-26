//! Checking a target as typed, and keeping keys.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs;

use common::{Bench, endpoint, mode};
use talaria_core::{AiRunner, AiTarget, AiTool, ErrorCode};

fn tool(tool: AiTool, model: Option<&str>, token_file: Option<&str>) -> AiTarget {
    AiTarget::Tool {
        tool,
        model: model.map(Into::into),
        token_file: token_file.map(Into::into),
    }
}

#[test]
fn a_target_is_trimmed_and_tidied() {
    let bench = Bench::new();
    fs::write(bench.path("home").join("token"), "invented").unwrap();
    let runner = bench.runner();
    let typed = AiTarget::Endpoint {
        address: "  https://ai.example.com/v1/ ".into(),
        model: " invented-model ".into(),
    };
    assert_eq!(
        runner.check(&typed).unwrap(),
        endpoint("https://ai.example.com/v1")
    );
    assert_eq!(
        runner
            .check(&tool(AiTool::Claude, Some("  "), Some(" ~/token ")))
            .unwrap(),
        tool(AiTool::Claude, None, Some("~/token"))
    );
    assert_eq!(
        runner
            .check(&tool(AiTool::Codex, Some(" m "), Some("")))
            .unwrap(),
        tool(AiTool::Codex, Some("m"), None)
    );
}

#[test]
fn bad_input_is_refused_with_what_to_change() {
    let bench = Bench::new();
    fs::write(bench.path("home").join("blank"), " \n").unwrap();
    let runner = bench.runner();
    let message = |target: AiTarget| {
        let error = runner.check(&target).unwrap_err();
        assert_eq!(error.code, ErrorCode::Validation);
        error.message
    };
    assert!(message(tool(AiTool::Claude, Some("--yolo"), None)).contains('-'));
    assert!(message(tool(AiTool::Claude, None, Some("token"))).contains('~'));
    assert!(message(tool(AiTool::Claude, None, Some("~/gone"))).contains("~/gone"));
    assert!(message(tool(AiTool::Claude, None, Some("~/blank"))).contains("empty"));
    assert!(message(tool(AiTool::Claude, None, Some("/"))).contains('/'));
    assert!(message(tool(AiTool::Codex, None, Some("~/blank"))).contains("Claude"));
    let model = |model: &str| AiTarget::Endpoint {
        address: "https://ai.example.com/v1".into(),
        model: model.into(),
    };
    assert!(message(model(" ")).contains("model"));
    assert!(message(model("-x")).contains('-'));
}

#[test]
fn only_safe_addresses_are_accepted() {
    let bench = Bench::new();
    let runner = bench.runner();
    for good in [
        "https://ai.example.com/v1",
        "http://127.0.0.1:8080/v1",
        "http://localhost/v1",
        "http://[::1]:8080/v1",
        "http://192.168.1.20/v1",
        "http://10.0.0.5/v1",
        "http://100.101.4.7/v1",
        "http://[fd7a:115c:a1e0::1]/v1",
        "http://invented.local:8080/v1",
        "http://invented.tail.ts.net/v1",
    ] {
        assert!(runner.check(&endpoint(good)).is_ok(), "{good}");
    }
    for bad in [
        "http://8.8.8.8/v1",
        "http://ai.example.com/v1",
        "http://100.128.0.1/v1",
        "http://[2001:db8::1]/v1",
        "ftp://127.0.0.1/v1",
        "127.0.0.1:8080/v1",
        "https://",
        "",
        "https://ai.example.com/v1?key=1",
        "https://someone:secret@ai.example.com/v1",
        "http://someone@127.0.0.1/v1",
    ] {
        let error = runner.check(&endpoint(bad)).unwrap_err();
        assert_eq!(error.code, ErrorCode::Validation, "{bad}");
        assert!(!error.message.contains("secret"));
    }
}

#[test]
fn a_key_is_saved_owner_only_replaced_and_removed() {
    let bench = Bench::new();
    let runner = bench.runner();
    assert_eq!(runner.key("c-1").unwrap(), None);
    assert!(!runner.has_key("c-1"));
    runner.set_key("c-1", Some(" first-key \n")).unwrap();
    assert_eq!(runner.key("c-1").unwrap().as_deref(), Some("first-key"));
    runner.set_key("c-1", Some("second-key")).unwrap();
    assert_eq!(runner.key("c-1").unwrap().as_deref(), Some("second-key"));
    assert!(runner.has_key("c-1"));
    assert_eq!(mode(&bench.path("keys").join("c-1")), 0o600);
    assert_eq!(mode(&bench.path("keys")), 0o700);
    assert_eq!(fs::read_dir(bench.path("keys")).unwrap().count(), 1);
    runner.set_key("c-1", None).unwrap();
    runner.set_key("c-1", None).unwrap();
    assert!(!runner.has_key("c-1"));
    runner.set_key("c-1", Some("k")).unwrap();
    runner.set_key("c-1", Some("")).unwrap();
    assert!(!runner.has_key("c-1"));
}

#[test]
fn an_id_that_could_leave_the_folder_is_refused() {
    let bench = Bench::new();
    let runner = bench.runner();
    for id in ["", "../evil", "a/b", ".", ".."] {
        assert_eq!(
            runner.set_key(id, Some("k")).unwrap_err().code,
            ErrorCode::Validation
        );
        assert!(runner.key(id).is_err());
        assert!(!runner.has_key(id));
    }
    assert!(!bench.path("evil").exists());
}

#[test]
fn a_key_that_cannot_be_a_header_is_refused_without_being_repeated() {
    let bench = Bench::new();
    let error = bench.runner().set_key("c1", Some("abc\ndef")).unwrap_err();
    assert_eq!(error.code, ErrorCode::Validation);
    assert!(!error.message.contains("abc"));
}
