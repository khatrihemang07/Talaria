//! Command-line tools, with fake scripts in their place.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Bench, alive, eventually, stop_later, target};
use serde_json::json;
use talaria_core::{
    AiAccess, AiBounds, AiFound, AiListener, AiReport, AiRunner, AiStop, AiTarget, AiTool, AiUsage,
    ErrorCode,
};

const CLAUDE: &str = r#"{"type":"system","subtype":"init","model":"invented-model","claude_code_version":"9.1.2"}
not json at all
{"type":"assistant","message":{"content":[{"type":"text","text":"Thinking it over."}]}}
{"type":"a_line_from_the_future","result":7}
{"type":"result","subtype":"success","is_error":false,"result":"Teal.","usage":{"input_tokens":10,"cache_creation_input_tokens":5,"cache_read_input_tokens":100,"output_tokens":3,"output_tokens_details":{"thinking_tokens":2}},"total_cost_usd":0.25}
"#;

const CODEX: &str = r#"{"type":"thread.started","thread_id":"t-1"}
{"type":"item.completed","item":{"id":"1","type":"agent_message","text":"Looking."}}
{"type":"error","message":"Reconnecting... 1/5"}
{broken
{"type":"item.completed","item":{"id":"2","type":"agent_message","text":"Teal."}}
{"type":"turn.completed","usage":{"input_tokens":115,"cached_input_tokens":100,"cache_write_input_tokens":5,"output_tokens":3,"reasoning_output_tokens":2}}
"#;

const CMD: &str = r#"{"type":"event","event":{"type":"run_start","sessionId":"s-1"}}
{"type":"event","event":{"type":"message_update","content":[{"type":"text","text":"Te"}]}}
[1,2,3]
{"type":"result","subtype":"success","usage":{"inputTokens":115,"outputTokens":3,"cacheReadTokens":100},"finalText":"Teal."}
"#;

const TOOLS: [(AiTool, &str, &str); 3] = [
    (AiTool::Claude, "claude", CLAUDE),
    (AiTool::Codex, "codex", CODEX),
    (AiTool::CommandCode, "cmd", CMD),
];

#[test]
fn each_tool_gives_its_text_and_usage_and_gets_the_prompt_on_standard_input() {
    for (tool, name, stream) in TOOLS {
        let bench = Bench::new();
        bench.tool(name, stream, "");
        let answer = bench.ask(tool).unwrap();
        assert_eq!(answer.text, "Teal.", "{name}");
        assert_eq!(answer.value, None);
        let usage = answer.usage.unwrap();
        assert_eq!(
            (usage.input_tokens, usage.output_tokens),
            (Some(115), Some(3)),
            "{name}"
        );
        let split = (
            usage.fresh_input_tokens,
            usage.cache_read_tokens,
            usage.cache_write_tokens,
            usage.reasoning_tokens,
        );
        let expected = match tool {
            AiTool::Claude | AiTool::Codex => (Some(10), Some(100), Some(5), Some(2)),
            // What it does not say stays unsaid.
            AiTool::CommandCode => (Some(15), Some(100), None, None),
        };
        assert_eq!(split, expected, "{name}");
        assert!(usage.raw.unwrap().is_object(), "{name}");
        assert_eq!(usage.usd.is_some(), tool == AiTool::Claude);
        assert!(bench.read("stdin").contains("invented sky"), "{name}");
        assert!(!bench.read("args").contains("invented sky"), "{name}");
        assert!(!bench.read("args").contains("Be brief"), "{name}");
        assert_eq!(
            fs::canonicalize(bench.read("pwd").trim()).unwrap(),
            fs::canonicalize(bench.path("work")).unwrap()
        );
    }
}

#[test]
fn full_access_has_the_expected_flags() {
    let args = |tool, name, stream| {
        let bench = Bench::new();
        bench.tool(name, stream, "");
        bench.ask(tool).unwrap();
        (bench.read("args").replace('\n', " "), bench)
    };

    let (claude, bench) = args(AiTool::Claude, "claude", CLAUDE);
    assert!(claude.starts_with("-p --output-format stream-json --verbose --no-session-persistence --permission-mode bypassPermissions "), "{claude}");
    assert_eq!(bench.read("instructions"), "Be brief.");
    assert!(bench.read("instructions.mode").starts_with("-rw-------"));
    assert!(!claude.contains("privacy"));

    let (codex, bench) = args(AiTool::Codex, "codex", CODEX);
    let start = "exec --json --ephemeral --skip-git-repo-check --dangerously-bypass-approvals-and-sandbox -C ";
    assert!(codex.starts_with(start), "{codex}");
    assert!(codex.trim_end().ends_with(" -"), "{codex}");
    assert!(bench.read("stdin").starts_with("Be brief.\n\n"));

    let (cmd, bench) = args(AiTool::CommandCode, "cmd", CMD);
    assert_eq!(
        cmd.trim_end(),
        "-p --output-format json --no-session --skip-onboarding --no-auto-update --yolo"
    );
    assert!(bench.read("stdin").starts_with("Be brief.\n\n"));
}

/// Runs `tool` for an answer only, and gives the flags and the folder it ran in.
fn answering(tool: AiTool, name: &str, stream: &str) -> (Vec<String>, Bench) {
    let bench = Bench::new();
    bench.tool(
        name,
        stream,
        "/bin/ls -A > \"$T/inside\"\n/bin/ls -ld . > \"$T/mode\"\n\
         [ -f .commandcode/settings.json ] && /bin/cp .commandcode/settings.json \"$T/settings\"",
    );
    let mut request = bench.request();
    request.access = AiAccess::Answer;
    request.folder = None;
    request.prompt = "@/etc/hosts and (@~/notes) but not ada@example.com".into();
    bench
        .runner()
        .run("c1", &target(tool), &request, &AiStop::default())
        .unwrap();
    let args = bench.read("args").lines().map(str::to_owned).collect();
    (args, bench)
}

#[test]
fn answering_only_runs_in_an_empty_private_folder_that_is_removed() {
    for (tool, name, stream) in TOOLS {
        let (_, bench) = answering(tool, name, stream);
        let folder = bench.read("pwd").trim().to_owned();
        // Command Code has only the file that denies it everything.
        let expected = match tool {
            AiTool::CommandCode => ".commandcode\n",
            _ => "",
        };
        assert_eq!(bench.read("inside"), expected, "{name}");
        assert!(bench.read("mode").starts_with("drwx------"), "{name}");
        assert!(!std::path::Path::new(&folder).exists(), "{name}");
    }
}

#[test]
fn answering_only_keeps_command_code_from_changing_anything() {
    let (cmd, bench) = answering(AiTool::CommandCode, "cmd", CMD);
    assert_eq!(
        cmd.join(" "),
        "-p --output-format json --no-session --skip-onboarding --no-auto-update \
         --permission-mode dont-ask --no-skills --no-plugins --safe-mode"
    );
    let settings: serde_json::Value = serde_json::from_str(&bench.read("settings")).unwrap();
    for denied in ["*", "Read", "Shell", "Edit", "Write", "WebFetch", "mcp__*"] {
        let deny = settings["permissions"]["deny"].as_array().unwrap();
        assert!(deny.contains(&json!(denied)), "{denied}");
    }
}

#[test]
fn answering_only_gives_claude_and_codex_no_tools() {
    let (claude, _) = answering(AiTool::Claude, "claude", CLAUDE);
    let flags = claude.join(" ");
    assert!(
        claude
            .windows(2)
            .any(|w| w[0] == "--tools" && w[1].is_empty()),
        "{flags}"
    );
    for flag in [
        "--strict-mcp-config",
        "--safe-mode",
        "--disable-slash-commands",
        "--permission-mode dontAsk",
    ] {
        assert!(flags.contains(flag), "{flag}: {flags}");
    }
    assert!(!flags.contains("bypass"), "{flags}");
    assert!(!flags.contains("--bare"), "{flags}");

    let (codex, _) = answering(AiTool::Codex, "codex", CODEX);
    let flags = codex.join(" ");
    for flag in [
        "--sandbox read-only",
        "--ignore-user-config",
        "--ignore-rules",
        "-c web_search=\"disabled\"",
        "-c features.shell_tool=false",
        "-c features.unified_exec=false",
        "-c features.apps=false",
        "-c features.plugins=false",
        "-c features.code_mode_host=false",
    ] {
        assert!(flags.contains(flag), "{flag}: {flags}");
    }
    assert!(!flags.contains("bypass"), "{flags}");
}

/// Claude puts a file mentioned with `@` into the request itself, with no tool to take away.
#[test]
fn answering_only_keeps_claude_from_following_mentions() {
    let (_, bench) = answering(AiTool::Claude, "claude", CLAUDE);
    let env = bench.read("env");
    for variable in [
        "CLAUDE_CODE_DISABLE_ATTACHMENTS=1",
        "CLAUDE_CODE_DISABLE_FILE_MENTIONS=1",
    ] {
        assert!(env.lines().any(|line| line == variable), "{variable}");
    }
    // A mark that cannot be seen follows every `@` that could start a mention.
    assert_eq!(
        bench.read("stdin"),
        "@\u{2060}/etc/hosts and (@\u{2060}~/notes) but not ada@example.com"
    );
}

#[test]
fn a_model_is_passed_on() {
    for (tool, name, stream) in TOOLS {
        let bench = Bench::new();
        bench.tool(name, stream, "");
        let target = AiTarget::Tool {
            tool,
            model: Some("invented-large".into()),
            token_file: None,
        };
        bench
            .runner()
            .run("c1", &target, &bench.request(), &AiStop::default())
            .unwrap();
        assert!(bench.read("args").contains("invented-large\n"), "{name}");
    }
}

fn with_schema(
    tool: AiTool,
    name: &str,
    stream: &str,
) -> (
    Bench,
    Result<talaria_core::AiAnswer, talaria_core::AppError>,
) {
    let bench = Bench::new();
    bench.tool(name, stream, "");
    let mut request = bench.request();
    request.schema = Some(json!({"type": "object", "properties": {"colour": {"type": "string"}}}));
    let answer = bench
        .runner()
        .run("c1", &target(tool), &request, &AiStop::default());
    (bench, answer)
}

#[test]
fn a_schema_is_handed_over_and_the_answer_has_a_value() {
    let teal = json!({"colour": "teal"});

    let stream = r#"{"type":"result","subtype":"success","result":"","structured_output":{"colour":"teal"}}"#;
    let (bench, answer) = with_schema(AiTool::Claude, "claude", stream);
    assert_eq!(answer.unwrap().value, Some(teal.clone()));
    assert!(bench.read("args").contains("--json-schema\n{"));

    let stream = r#"{"type":"item.completed","item":{"type":"agent_message","text":"{\"colour\":\"teal\"}"}}
{"type":"turn.completed"}"#;
    let (bench, answer) = with_schema(AiTool::Codex, "codex", stream);
    assert_eq!(answer.unwrap().value, Some(teal.clone()));
    assert!(bench.read("schema").contains("colour"));

    let stream = r#"{"type":"result","subtype":"success","finalText":"```json\n{\"colour\":\"teal\"}\n```"}"#;
    let (bench, answer) = with_schema(AiTool::CommandCode, "cmd", stream);
    assert_eq!(answer.unwrap().value, Some(teal));
    assert!(bench.read("stdin").contains("JSON only"));
    assert!(bench.read("stdin").contains("colour"));

    let stream = r#"{"type":"result","subtype":"success","finalText":"It is teal."}"#;
    let (_, answer) = with_schema(AiTool::CommandCode, "cmd", stream);
    assert!(answer.unwrap_err().message.contains("could not read"));
}

#[test]
fn an_answer_that_cannot_be_read_says_so() {
    for stream in [
        "",
        "nonsense\n{\"type\":",
        "{\"type\":\"result\"}",
        "{\"type\":\"result\",\"subtype\":\"success\",\"result\":42}",
    ] {
        for (tool, name, _) in TOOLS {
            let bench = Bench::new();
            bench.tool(name, stream, "");
            let error = bench.ask(tool).unwrap_err();
            assert_eq!(error.code, ErrorCode::Ai);
            assert!(
                error.message.contains("could not read"),
                "{name} {stream}: {}",
                error.message
            );
        }
    }
}

#[test]
fn bytes_that_are_not_text_and_endless_lines_do_no_harm() {
    let bench = Bench::new();
    bench.tool(
        "claude",
        CLAUDE,
        "printf '\\377\\376\\n'; /usr/bin/head -c 20000000 /dev/zero; echo; /usr/bin/head -c 3000000 /dev/zero >&2",
    );
    assert_eq!(bench.ask(AiTool::Claude).unwrap().text, "Teal.");
}

/// The report of one run, and whether it answered.
/// Runs a fake tool with this model chosen, and gives the usage of the answer and of the report.
fn used(tool: AiTool, name: &str, stream: &str, model: Option<&str>) -> (AiUsage, AiUsage) {
    let bench = Bench::new();
    bench.tool(name, stream, "");
    let target = AiTarget::Tool {
        tool,
        model: model.map(str::to_owned),
        token_file: None,
    };
    let mut report = AiReport::default();
    let answer = bench
        .runner()
        .run_reporting(
            "c1",
            &target,
            &bench.request(),
            &AiStop::default(),
            &mut report,
        )
        .unwrap();
    (answer.usage.unwrap(), report.usage.unwrap())
}

#[test]
fn a_tool_that_says_no_dollars_has_them_worked_out_from_its_tokens() {
    // Codex counts the cached ones inside the input: 10 new, 100 read, 5 written, 3 out.
    // Command Code says no cache writes here: 15 new, 100 read, 3 out.
    for (tool, name, stream, model, usd) in [
        (AiTool::Codex, "codex", CODEX, "gpt-5.6-terra", 0.000_088_5),
        (
            AiTool::CommandCode,
            "cmd",
            CMD,
            "zai-org/glm-5.3",
            0.000_060_2,
        ),
    ] {
        let (answered, reported) = used(tool, name, stream, Some(model));
        for usage in [answered, reported] {
            let found = usage.usd.expect("a figure");
            assert!((found - usd).abs() < 1e-12, "{name}: {found}");
            assert!(usage.estimated, "{name}");
        }
    }
}

/// The model the tool names is the one priced, not the one asked for.
#[test]
fn the_model_that_answered_is_the_one_priced() {
    let stream = r#"{"type":"result","subtype":"success","model":"zai-org/glm-5.3","usage":{"inputTokens":1000000,"outputTokens":0},"finalText":"Teal."}"#;
    let (usage, _) = used(AiTool::CommandCode, "cmd", stream, Some("gpt-5.5"));
    assert!((usage.usd.unwrap() - 1.4).abs() < 1e-12, "{usage:?}");
}

#[test]
fn a_reported_cost_wins_and_an_unknown_model_has_none() {
    let (claude, _) = used(AiTool::Claude, "claude", CLAUDE, Some("claude-opus-5-6"));
    assert_eq!((claude.usd, claude.estimated), (Some(0.25), false));
    for model in [Some("invented-large"), None] {
        let (usage, _) = used(AiTool::Codex, "codex", CODEX, model);
        assert_eq!((usage.usd, usage.estimated), (None, false), "{model:?}");
    }
}

fn reported(tool: AiTool, name: &str, stream: &str, after: &str) -> (bool, AiReport) {
    let bench = Bench::new();
    bench.tool(name, stream, after);
    let mut report = AiReport::default();
    let answer = bench.runner().run_reporting(
        "c1",
        &target(tool),
        &bench.request(),
        &AiStop::default(),
        &mut report,
    );
    (answer.is_ok(), report)
}

#[test]
fn a_run_reports_who_answered_and_when_it_began_to() {
    let (_, claude) = reported(AiTool::Claude, "claude", CLAUDE, "");
    assert_eq!(claude.version.as_deref(), Some("9.1.2"));
    assert_eq!(claude.model.as_deref(), Some("invented-model"));
    for (tool, name, stream) in TOOLS {
        let (answered, report) = reported(tool, name, stream, "");
        assert!(answered, "{name}");
        assert!(report.first_output.is_some(), "{name}");
        assert_eq!((report.failure, report.code), (None, None), "{name}");
    }
}

#[test]
fn a_failed_run_reports_its_kind_its_exit_code_and_what_it_used() {
    let claude = r#"{"type":"result","subtype":"error","is_error":true,"api_error_status":429,"usage":{"input_tokens":10,"output_tokens":3},"total_cost_usd":0.5}
"#;
    let (answered, report) = reported(AiTool::Claude, "claude", claude, "exit 1");
    assert!(!answered);
    assert_eq!(
        (report.failure, report.code),
        (Some("usage_limit"), Some(1))
    );
    let usage = report.usage.unwrap();
    assert_eq!((usage.fresh_input_tokens, usage.usd), (Some(10), Some(0.5)));
    assert_eq!(usage.cache_read_tokens, None);

    let (_, missing) = reported(AiTool::Codex, "not-codex", CODEX, "");
    assert_eq!(
        (missing.failure, missing.code),
        (Some("not_installed"), None)
    );
    assert_eq!(missing.usage, None);
}

fn failure(tool: AiTool, name: &str, stream: &str, after: &str) -> talaria_core::AppError {
    let bench = Bench::new();
    bench.tool(name, stream, after);
    let error = bench.ask(tool).unwrap_err();
    assert_eq!(error.code, ErrorCode::Ai);
    let all = format!("{} {:?}", error.message, error.details);
    assert!(!all.contains("zebra"), "text from the tool leaked: {all}");
    error
}

#[test]
fn a_signed_out_tool_names_the_command_to_run() {
    let claude = r#"{"type":"assistant","error":"authentication_failed","message":{"content":[]}}
{"type":"result","subtype":"success","is_error":true,"result":"Not logged in zebra · Please run /login"}"#;
    assert!(
        failure(AiTool::Claude, "claude", claude, "exit 1")
            .message
            .contains("claude auth login")
    );
    let codex =
        r#"{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: zebra"}}"#;
    assert!(
        failure(AiTool::Codex, "codex", codex, "exit 1")
            .message
            .contains("codex login")
    );
    assert!(
        failure(AiTool::CommandCode, "cmd", "", "echo zebra >&2; exit 3")
            .message
            .contains("cmd login")
    );
}

#[test]
fn a_usage_limit_is_named() {
    let claude = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected"}}
{"type":"result","subtype":"success","is_error":true,"result":"zebra"}"#;
    let codex =
        r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit. zebra"}}"#;
    for error in [
        failure(AiTool::Claude, "claude", claude, "exit 1"),
        failure(AiTool::Codex, "codex", codex, "exit 1"),
        failure(AiTool::CommandCode, "cmd", "", "exit 5"),
        failure(AiTool::CommandCode, "cmd", "", "exit 10"),
    ] {
        assert!(error.message.contains("usage limit"), "{}", error.message);
    }
}

#[test]
fn an_unknown_model_a_long_prompt_and_no_network_are_told_apart() {
    let result = |text: &str| {
        format!(r#"{{"type":"result","subtype":"success","is_error":true,"result":"{text}"}}"#)
    };
    let model = result("There is an issue with the selected model (zebra). It may not exist.");
    assert!(
        failure(AiTool::Claude, "claude", &model, "exit 1")
            .message
            .contains("model")
    );
    let long = result("Prompt is too long zebra");
    assert!(
        failure(AiTool::Claude, "claude", &long, "exit 1")
            .message
            .contains("too long")
    );
    let offline = result("API Error: Connection error. zebra");
    assert!(
        failure(AiTool::Claude, "claude", &offline, "exit 1")
            .message
            .contains("could not reach")
    );
    assert!(
        failure(AiTool::CommandCode, "cmd", "", "exit 6")
            .message
            .contains("could not reach")
    );
}

#[test]
fn a_tool_that_must_be_updated_says_so() {
    let stream = r#"{"type":"event","event":{"type":"run_error","error":{"name":"TransportError","message":"403 error: This version of Invented is no longer supported. Upgrade to the latest version."}}}
{"type":"result","subtype":"error","finalText":"","error":"Error: 403 This version of Invented is no longer supported."}"#;
    let error = failure(AiTool::CommandCode, "cmd", stream, "exit 4");
    assert_eq!(
        error.message,
        "Command Code is out of date. In Terminal, run: cmd update"
    );
}

#[test]
fn a_tool_whose_own_model_is_refused_asks_for_one_to_be_chosen() {
    let stream = r#"{"type":"turn.failed","error":{"message":"The 'invented-large' model is not supported with this account."}}"#;
    let error = failure(AiTool::Codex, "codex", stream, "exit 1");
    assert_eq!(
        error.message,
        "Codex cannot use the model it is set to. Choose a model for this connection in Settings."
    );
}

#[test]
fn any_other_failure_keeps_only_the_exit_code() {
    let error = failure(AiTool::Codex, "codex", "", "echo zebra >&2; exit 7");
    assert!(
        error.message.contains("stopped with an error"),
        "{}",
        error.message
    );
    assert_eq!(error.details.as_deref(), Some("exit code 7"));
}

#[test]
fn a_missing_tool_is_not_installed() {
    let bench = Bench::new();
    let error = bench.ask(AiTool::Codex).unwrap_err();
    assert_eq!(error.code, ErrorCode::Ai);
    assert!(error.message.contains("not installed"), "{}", error.message);
}

#[test]
fn a_phone_cannot_run_tools() {
    let bench = Bench::new();
    let phone = talaria_ai::Runner::endpoints_only(bench.path("keys"));
    assert!(!phone.tools());
    assert!(phone.found().is_empty());
    let run = phone.run(
        "c1",
        &target(AiTool::Claude),
        &bench.request(),
        &AiStop::default(),
    );
    assert_eq!(run.unwrap_err().code, ErrorCode::Prerequisite);
    assert_eq!(
        phone.check(&target(AiTool::Claude)).unwrap_err().code,
        ErrorCode::Prerequisite
    );
    assert!(bench.runner().tools());
}

/// A tool that starts a child of its own and then waits on it.
const HANGING: &str = "/bin/sleep 30 &\necho $! > \"$T/grandchild\"\necho $$ > \"$T/child\"\nwait";
/// The same, with both ignoring the polite signal.
const STUBBORN: &str =
    "trap '' TERM\n/bin/sleep 30 &\necho $! > \"$T/grandchild\"\necho $$ > \"$T/child\"\nwait";

#[test]
fn stopping_ends_the_tool_and_everything_it_started() {
    for after in [HANGING, STUBBORN] {
        let bench = Bench::new();
        bench.tool("claude", "", after);
        let began = Instant::now();
        let error = bench
            .runner()
            .run(
                "c1",
                &target(AiTool::Claude),
                &bench.request(),
                &stop_later(Duration::from_millis(500)),
            )
            .unwrap_err();
        assert!(error.message.contains("stopped"), "{}", error.message);
        assert!(began.elapsed() < Duration::from_secs(4));
        eventually("child gone", || !alive(&bench.read("child")));
        eventually("grandchild gone", || !alive(&bench.read("grandchild")));
    }
}

#[test]
fn the_time_limit_ends_the_tool_and_everything_it_started() {
    let bench = Bench::new();
    bench.tool("codex", "", HANGING);
    let mut request = bench.request();
    request.time_limit = Duration::from_millis(700);
    let error = bench
        .runner()
        .run("c1", &target(AiTool::Codex), &request, &AiStop::default())
        .unwrap_err();
    assert!(error.message.contains("too long"), "{}", error.message);
    eventually("grandchild gone", || !alive(&bench.read("grandchild")));
}

#[test]
fn a_child_left_holding_the_pipe_does_not_hold_up_the_answer() {
    let bench = Bench::new();
    bench.tool(
        "claude",
        CLAUDE,
        "/bin/sleep 30 &\necho $! > \"$T/grandchild\"",
    );
    let began = Instant::now();
    assert_eq!(bench.ask(AiTool::Claude).unwrap().text, "Teal.");
    assert!(began.elapsed() < Duration::from_secs(5));
    eventually("grandchild gone", || !alive(&bench.read("grandchild")));
}

#[test]
fn inherited_markers_of_a_session_are_removed_and_the_path_is_given() {
    let bench = Bench::new();
    bench.tool("claude", CLAUDE, "");
    let mut environment = bench.environment();
    for name in [
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_CODE_MESSAGING_SOCKET",
        "AI_AGENT",
        "ANTHROPIC_API_KEY",
        "INVENTED_KEPT",
    ] {
        environment.push((name.into(), "1".into()));
    }
    bench
        .runner()
        .environment(environment)
        .run(
            "c1",
            &target(AiTool::Claude),
            &bench.request(),
            &AiStop::default(),
        )
        .unwrap();
    let env = bench.read("env");
    assert!(!env.contains("CLAUDECODE"), "{env}");
    assert!(!env.contains("CLAUDE_CODE_"), "{env}");
    assert!(!env.contains("AI_AGENT"), "{env}");
    assert!(env.contains("INVENTED_KEPT=1"));
    // Without a different account, the tool's own sign-in stays as it is.
    assert!(env.contains("ANTHROPIC_API_KEY=1"));
    assert!(env.contains(&format!("PATH={}:", bench.path("bin").display())));
}

fn account(token_file: &str) -> AiTarget {
    AiTarget::Tool {
        tool: AiTool::Claude,
        model: None,
        token_file: Some(token_file.into()),
    }
}

#[test]
fn a_different_account_uses_its_token_and_nothing_that_would_beat_it() {
    let bench = Bench::new();
    bench.tool("claude", CLAUDE, "");
    fs::write(bench.path("home").join("token"), "  invented-token-1 \n").unwrap();
    let mut environment = bench.environment();
    for name in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CODE_USE_BEDROCK",
    ] {
        environment.push((name.into(), "inherited".into()));
    }
    let runner = bench.runner().environment(environment);
    let ask = || {
        runner.run(
            "c1",
            &account("~/token"),
            &bench.request(),
            &AiStop::default(),
        )
    };
    ask().unwrap();
    let env = bench.read("env");
    assert!(
        env.contains("CLAUDE_CODE_OAUTH_TOKEN=invented-token-1\n"),
        "{env}"
    );
    assert!(!env.contains("inherited"), "{env}");
    assert!(!bench.read("args").contains("invented-token"));
    // Read again at each use.
    fs::write(bench.path("home").join("token"), "invented-token-2").unwrap();
    ask().unwrap();
    assert!(bench.read("env").contains("=invented-token-2\n"));
}

#[test]
fn a_token_is_in_no_error_and_a_missing_file_is_named() {
    let bench = Bench::new();
    bench.tool(
        "claude",
        "",
        "echo \"$CLAUDE_CODE_OAUTH_TOKEN 401 unauthorized\" >&2; exit 1",
    );
    let ask = |file: &str| {
        bench
            .runner()
            .run("c1", &account(file), &bench.request(), &AiStop::default())
            .unwrap_err()
    };
    fs::write(bench.path("home").join("token"), "invented-token-1").unwrap();
    let refused = ask("~/token");
    let all = format!("{refused:?}");
    assert!(!all.contains("invented-token-1"), "{all}");
    assert!(refused.message.contains("~/token"));
    assert!(refused.message.contains("claude setup-token"));
    assert!(ask("~/gone").message.contains("no token file at ~/gone"));
    fs::write(bench.path("home").join("blank"), "\n").unwrap();
    assert!(ask("~/blank").message.contains("empty"));
}

#[test]
fn found_lists_the_installed_tools_and_whether_each_is_signed_in() {
    let bench = Bench::new();
    bench.script(
        "claude",
        "[ \"$1 $2\" = 'auth status' ] && echo '{\"loggedIn\": true, \"email\": \"someone\"}'",
    );
    bench.script(
        "codex",
        "[ \"$1 $2\" = 'login status' ] && echo 'Not logged in' >&2; exit 1",
    );
    bench.script(
        "cmd",
        "[ \"$1\" = status ] && echo '{\"authenticated\": false, \"error\": \"offline\"}'; exit 1",
    );
    let found = bench.runner().found();
    assert_eq!(
        found,
        [
            AiFound {
                tool: AiTool::Claude,
                signed_in: Some(true)
            },
            AiFound {
                tool: AiTool::Codex,
                signed_in: Some(false)
            },
            AiFound {
                tool: AiTool::CommandCode,
                signed_in: None
            },
        ]
    );
}

#[test]
fn a_status_command_that_hangs_is_unclear_and_asked_beside_the_others() {
    let bench = Bench::new();
    bench.script("claude", "/bin/sleep 30");
    bench.script("codex", "/bin/sleep 30");
    bench.script("cmd", "echo '{\"authenticated\": true}'");
    let began = Instant::now();
    let found = bench.runner().probe_timeout(Duration::from_secs(1)).found();
    assert!(began.elapsed() < Duration::from_millis(2500));
    assert_eq!(
        found.iter().map(|f| f.signed_in).collect::<Vec<_>>(),
        [None, None, Some(true)]
    );
    assert!(
        bench
            .runner()
            .search_path(vec![bench.path("work")])
            .found()
            .is_empty()
    );
}

#[test]
fn the_login_shell_gives_the_path_despite_noisy_startup_files() {
    let bench = Bench::new();
    fs::create_dir(bench.path("shellbin")).unwrap();
    bench.tool("claude", CLAUDE, "");
    fs::rename(
        bench.path("bin").join("claude"),
        bench.path("shellbin").join("claude"),
    )
    .unwrap();
    // Stands for a login shell: chatter, a changed PATH, then the command it was given.
    let shell = bench.script(
        "shell",
        "echo 'Welcome back'; echo 'PATH=/wrong'; echo oops >&2\nPATH=\"$T/shellbin:/bin:/usr/bin\"; export PATH\n\
         while [ $# -gt 1 ]; do shift; done\n/bin/sh -c \"$1\"\necho bye",
    );
    let runner = talaria_ai::Runner::new(bench.path("keys"))
        .home(bench.path("home"))
        .environment(bench.environment())
        .login_shell(shell);
    let answer = runner.run(
        "c1",
        &target(AiTool::Claude),
        &bench.request(),
        &AiStop::default(),
    );
    assert_eq!(answer.unwrap().text, "Teal.");
}

#[test]
fn a_tool_in_the_home_folder_is_found_when_the_shell_hangs() {
    let bench = Bench::new();
    let local = bench.path("home").join(".local/bin");
    fs::create_dir_all(&local).unwrap();
    bench.tool("claude", CLAUDE, "");
    fs::rename(bench.path("bin").join("claude"), local.join("claude")).unwrap();
    let shell = bench.script("shell", "/bin/sleep 30");
    let runner = talaria_ai::Runner::new(bench.path("keys"))
        .home(bench.path("home"))
        .environment(bench.environment())
        .probe_timeout(Duration::from_millis(500))
        .login_shell(shell);
    let began = Instant::now();
    let answer = runner.run(
        "c1",
        &target(AiTool::Claude),
        &bench.request(),
        &AiStop::default(),
    );
    assert_eq!(answer.unwrap().text, "Teal.");
    assert!(began.elapsed() < Duration::from_secs(4));
}

fn bounds() -> AiBounds {
    AiBounds {
        tools: vec!["Bash".into(), "Read".into()],
        blocked: vec!["Bash(sudo:*)".into(), "Read(//invented/logins.json)".into()],
    }
}

#[test]
fn bounds_keep_claude_to_its_tools_and_away_from_the_users_own_setup() {
    let bench = Bench::new();
    bench.tool("claude", CLAUDE, "");
    let mut request = bench.request();
    request.bounds = Some(bounds());
    bench
        .runner()
        .run("c1", &target(AiTool::Claude), &request, &AiStop::default())
        .unwrap();
    let args: Vec<String> = bench.read("args").lines().map(str::to_owned).collect();
    let after = |flag: &str| {
        let at = args.iter().position(|a| a == flag).expect(flag);
        args[at + 1].as_str()
    };
    assert_eq!(after("--tools"), "Bash,Read");
    assert_eq!(after("--setting-sources"), "");
    assert_eq!(after("--permission-mode"), "bypassPermissions");
    for flag in ["--strict-mcp-config", "--disable-slash-commands"] {
        assert!(args.iter().any(|a| a == flag), "{flag}");
    }
    let settings: serde_json::Value = serde_json::from_str(&bench.read("settings")).unwrap();
    assert_eq!(
        settings["permissions"]["deny"],
        json!(["Bash(sudo:*)", "Read(//invented/logins.json)"])
    );
    assert_eq!(
        settings["enabledPlugins"]["cc-plugin-privacy@builtin"],
        json!(false)
    );
    assert!(bench.read("settings.mode").starts_with("-rw-------"));
    assert!(!std::path::Path::new(after("--settings")).exists());
    assert!(
        bench
            .read("env")
            .lines()
            .any(|line| line == "CLAUDE_CODE_DISABLE_AUTO_MEMORY=1")
    );
}

#[test]
fn only_claude_is_given_a_request_with_bounds() {
    let refused = |target: AiTarget, bench: &Bench| {
        let mut request = bench.request();
        request.bounds = Some(bounds());
        let mut report = AiReport::default();
        let error = bench
            .runner()
            .run_reporting("c1", &target, &request, &AiStop::default(), &mut report)
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Prerequisite);
        let who = match &target {
            AiTarget::Tool {
                tool: AiTool::Codex,
                ..
            } => "Codex",
            AiTarget::Tool { .. } => "Command Code",
            AiTarget::Endpoint { .. } => "An endpoint",
        };
        assert_eq!(
            error.message,
            format!(
                "This work needs Claude: {who} cannot be held to what it may touch, such as when filling forms or reading repositories. Choose a Claude connection for it in Settings, AI."
            )
        );
        assert_eq!(report.failure, Some("unsupported_bounds"));
    };
    for (tool, name, stream) in [TOOLS[1], TOOLS[2]] {
        let bench = Bench::new();
        bench.tool(name, stream, "");
        refused(target(tool), &bench);
        assert_eq!(bench.read("args"), "", "{name} must not run");
    }
    refused(common::endpoint("https://ai.example.com/v1"), &Bench::new());
}

const TALKING: &str = r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"Hidden thought."},{"type":"text","text":"Uploading the resume now."},{"type":"tool_use","name":"Bash","input":{"command":"echo secret"}}]}}
{"type":"user","message":{"content":[{"type":"tool_result","content":"secret"}]}}
{"type":"assistant","message":{"content":[{"type":"text","text":"Filled, moving on."}]}}
{"type":"result","subtype":"success","is_error":false,"result":"Done."}"#;

fn listening(
    hear: impl Fn(&str) + Send + Sync + 'static,
) -> Result<talaria_core::AiAnswer, talaria_core::AppError> {
    let bench = Bench::new();
    bench.tool("claude", TALKING, "");
    let mut request = bench.request();
    request.listener = Some(AiListener::new(hear));
    bench
        .runner()
        .run("c1", &target(AiTool::Claude), &request, &AiStop::default())
}

#[test]
fn a_listener_hears_the_text_as_it_arrives_and_nothing_else() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let kept = heard.clone();
    listening(move |text| kept.lock().unwrap().push(text.to_owned())).unwrap();
    assert_eq!(
        *heard.lock().unwrap(),
        ["Uploading the resume now.", "Filled, moving on."]
    );
}

#[test]
fn a_listener_that_panics_or_is_slow_does_not_harm_the_run() {
    let answer = listening(|_| panic!("a listener's own fault")).unwrap();
    assert_eq!(answer.text, "Done.");
    let started = Instant::now();
    let answer = listening(|_| std::thread::sleep(Duration::from_secs(30))).unwrap();
    assert_eq!(answer.text, "Done.");
    assert!(started.elapsed() < Duration::from_secs(8));
}

/// The line that begins a message, as Claude streams it with partial messages.
fn began(model: &str, input: u64, read: u64, short: u64, long: u64, out: u64) -> String {
    let usage = json!({"input_tokens": input, "cache_read_input_tokens": read,
        "cache_creation_input_tokens": short + long,
        "cache_creation": {"ephemeral_5m_input_tokens": short, "ephemeral_1h_input_tokens": long},
        "output_tokens": out});
    let event = json!({"type": "message_start",
        "message": {"id": "msg_1", "model": model, "usage": usage}});
    format!("{}\n", json!({"type": "stream_event", "event": event}))
}

/// The line that says what the message has come to, in place of what was said before.
fn grew(input: u64, read: u64, short: u64, long: u64, out: u64) -> String {
    let usage = json!({"input_tokens": input, "cache_read_input_tokens": read,
        "cache_creation_input_tokens": short + long,
        "cache_creation": {"ephemeral_5m_input_tokens": short, "ephemeral_1h_input_tokens": long},
        "output_tokens": out});
    let event = json!({"type": "message_delta", "usage": usage});
    format!("{}\n", json!({"type": "stream_event", "event": event}))
}

fn about(usd: Option<f64>, expected: f64) {
    let usd = usd.expect("a figure");
    assert!((usd - expected).abs() < 1e-9, "{usd} is not {expected}");
}

/// One run with a listener, of a tool that prints `stream` and then does `after`. Gives the
/// report, and every running total the listener heard.
fn counted(stream: &str, after: &str, limit: Duration) -> (AiReport, Vec<AiUsage>) {
    let bench = Bench::new();
    bench.tool("claude", stream, after);
    let heard = Arc::new(Mutex::new(Vec::new()));
    let kept = heard.clone();
    let mut request = bench.request();
    request.time_limit = limit;
    request.listener = Some(
        AiListener::new(|_| {}).with_usage(move |usage| kept.lock().unwrap().push(usage.clone())),
    );
    let mut report = AiReport::default();
    let _ = bench.runner().run_reporting(
        "c1",
        &target(AiTool::Claude),
        &request,
        &AiStop::default(),
        &mut report,
    );
    let heard = heard.lock().unwrap().clone();
    (report, heard)
}

/// Two messages whose bills are known.
fn two_messages() -> String {
    [
        began("claude-sonnet-5-6", 100, 2_668_779, 0, 92_049, 6),
        grew(100, 2_668_779, 0, 92_049, 11_494),
        "{\"type\":\"stream_event\",\"event\":{\"type\":\"content_block_delta\"}}\n".into(),
        began("claude-haiku-5-5", 4, 33_316, 0, 16_612, 6),
        grew(4, 33_316, 0, 16_612, 203),
    ]
    .concat()
}

#[test]
fn only_a_request_with_a_listener_asks_for_partial_messages() {
    let bench = Bench::new();
    bench.tool("claude", CLAUDE, "");
    bench.ask(AiTool::Claude).unwrap();
    assert!(!bench.read("args").contains("--include-partial-messages"));
    let mut request = bench.request();
    request.listener = Some(AiListener::new(|_| {}));
    bench
        .runner()
        .run("c1", &target(AiTool::Claude), &request, &AiStop::default())
        .unwrap();
    assert!(bench.read("args").contains("--include-partial-messages"));
}

#[test]
fn the_listener_hears_the_running_total_and_then_the_bill() {
    let bill = r#"{"type":"result","subtype":"success","is_error":false,"result":"Done.","usage":{"input_tokens":104,"output_tokens":11697},"total_cost_usd":0.9}"#;
    let stream = format!("{}{bill}\n", two_messages());
    let (report, heard) = counted(&stream, "", Duration::from_secs(10));
    assert_eq!(heard.len(), 5, "{heard:?}");
    for (usage, expected) in
        heard
            .iter()
            .zip([0.635_333_9, 0.750_213_9, 0.753_872_86, 0.753_971_36, 0.9])
    {
        about(usage.usd, expected);
    }
    assert!(heard[3].estimated && !heard[4].estimated);
    let usage = report.usage.unwrap();
    about(usage.usd, 0.9);
    assert!(!usage.estimated);
}

#[test]
fn a_run_cut_short_reports_its_tokens_and_an_estimate() {
    for (after, limit) in [("exit 1", 10), ("/bin/sleep 30", 1)] {
        let (report, _) = counted(&two_messages(), after, Duration::from_secs(limit));
        assert!(report.failure.is_some(), "{after}");
        let usage = report.usage.unwrap();
        about(usage.usd, 0.753_971_36);
        assert!(usage.estimated);
        assert_eq!(usage.fresh_input_tokens, Some(104), "{after}");
        assert_eq!(usage.cache_read_tokens, Some(2_702_095));
        assert_eq!(usage.cache_write_tokens, Some(108_661));
        assert_eq!(usage.input_tokens, Some(2_810_860));
        assert_eq!(usage.output_tokens, Some(11_697));
    }
    // Stopped by whoever asked.
    let bench = Bench::new();
    bench.tool("claude", &two_messages(), "/bin/sleep 30");
    let mut request = bench.request();
    request.listener = Some(AiListener::new(|_| {}));
    let mut report = AiReport::default();
    bench
        .runner()
        .run_reporting(
            "c1",
            &target(AiTool::Claude),
            &request,
            &stop_later(Duration::from_millis(800)),
            &mut report,
        )
        .unwrap_err();
    about(report.usage.unwrap().usd, 0.753_971_36);
}

#[test]
fn each_model_has_its_price() {
    let cost = |model: &str, input, read, short, long, out| {
        let stream = began(model, input, read, short, long, out);
        let (report, _) = counted(&stream, "exit 1", Duration::from_secs(10));
        report.usage.unwrap().usd
    };
    for (model, usd) in [
        ("claude-sonnet-5-6", 0.0186),
        ("claude-sonnet-5-5", 0.0186),
        ("claude-opus-5-6", 0.0372),
        ("claude-opus-5-5", 0.0372),
        ("claude-fable-5-2", 0.0742),
        ("claude-haiku-5-5", 0.000_935),
        ("claude-haiku-5-5-20261001", 0.000_935),
    ] {
        about(cost(model, 1000, 1000, 1000, 1000, 1000), usd);
    }
    // A long message of Haiku's costs five times as much: over 100 000 tokens read in all.
    about(cost("claude-haiku-5-5", 100_000, 0, 0, 0, 1000), 0.0105);
    about(
        cost("claude-haiku-5-5", 60_000, 40_001, 0, 0, 1000),
        0.034_500_05,
    );
    assert_eq!(cost("claude-invented-9", 1000, 0, 0, 0, 1000), None);
}

#[test]
fn one_unknown_model_makes_the_whole_estimate_unknown() {
    let stream = format!(
        "{}{}",
        began("claude-sonnet-5-6", 10, 0, 0, 0, 5),
        began("claude-invented-9", 20, 0, 0, 0, 5)
    );
    let (report, heard) = counted(&stream, "exit 1", Duration::from_secs(10));
    let usage = report.usage.unwrap();
    assert_eq!((usage.usd, usage.input_tokens), (None, Some(30)));
    assert_eq!(heard.last().unwrap().usd, None);
}
