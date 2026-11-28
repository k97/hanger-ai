//! Claude's argv and stream parser. Fixtures are the spike's stream shapes with
//! every text value replaced by "<text>"; nothing here is a real key or answer.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use std::collections::BTreeSet;

use tauri_app_lib::mcp_server::tools::public_key;
use tauri_app_lib::agent::answer::{validate, validate_in, Answer, Block, ANSWER_SCHEMA};
use tauri_app_lib::mcp_server::agent::Scope;
use tauri_app_lib::agent::claude::{claude_argv, AGENT_SYSTEM_PROMPT, parse_line, write_mcp_config, AgentEvent, Outcome, ParseState};
use tauri_app_lib::agent::key::{spawn_auth, SpawnAuth};

const ONE_TOOL: &str = include_str!("fixtures/agent/one_tool.jsonl");
const NO_KEY: &str = include_str!("fixtures/agent/no_key.jsonl");

async fn key_auth(dir: &Path) -> SpawnAuth {
    let shell = dir.join("fakeshell");
    std::fs::write(&shell, "#!/bin/sh\nprintf '__HANGER_KEY_START__sk-ant-test-0000__HANGER_KEY_END__'\n").unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
    spawn_auth(&shell, Duration::from_secs(5)).await.1.expect("fake shell gives a key")
}

fn events(stream: &str) -> (Vec<AgentEvent>, AgentEvent) {
    let mut state = ParseState::default();
    let evs = stream.lines().flat_map(|l| parse_line(l, &mut state)).collect();
    (evs, state.finish())
}

#[tokio::test]
async fn claude_argv_is_exactly_this() {
    let tmp = tempfile::tempdir().unwrap();
    let auth = key_auth(tmp.path()).await;
    let cfg = Path::new("/run/abc/mcp-config.json");
    let want: Vec<String> = [
        "--bare", "-p", "--tools", "", "--strict-mcp-config", "--mcp-config", "/run/abc/mcp-config.json",
        "--allowedTools", "mcp__hanger__*", "--append-system-prompt", AGENT_SYSTEM_PROMPT,
        "--output-format", "stream-json", "--verbose", "--no-session-persistence",
        "--max-turns", "12", "--max-budget-usd", "0.50",
        "--json-schema", ANSWER_SCHEMA,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(claude_argv(cfg, &auth), want);
}

#[tokio::test]
async fn the_mcp_config_is_a_0600_file_and_no_home_is_in_argv() {
    let tmp = tempfile::tempdir().unwrap();
    let auth = key_auth(tmp.path()).await;
    let run = tmp.path().join("run");
    std::fs::create_dir(&run).unwrap();
    let home = Path::new("/Users/someone-real");
    let cfg = write_mcp_config(&run, Path::new("/Applications/Hanger.app/exe"), "run-1", home).unwrap();
    assert_eq!(cfg, run.join("mcp-config.json"));
    assert_eq!(std::fs::metadata(&cfg).unwrap().permissions().mode() & 0o777, 0o600);
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"mcpServers":{"hanger":{"command":"/Applications/Hanger.app/exe","args":["mcp","--agent","run-1"],"env":{"HOME":"/Users/someone-real"}}}})
    );
    assert!(write_mcp_config(Path::new("relative/run"), Path::new("/x"), "r", home).is_err());
    let argv = claude_argv(&cfg, &auth).join("\u{0}");
    assert!(!argv.contains("/Users/someone-real"));
    // The one JSON on the command line is the static answer schema.
    let braced: Vec<String> = claude_argv(&cfg, &auth).into_iter().filter(|a| a.contains('{')).collect();
    assert_eq!(braced, [ANSWER_SCHEMA]);
}

#[tokio::test]
async fn the_key_never_rides_in_argv() {
    let tmp = tempfile::tempdir().unwrap();
    let auth = key_auth(tmp.path()).await;
    let argv = claude_argv(Path::new("/run/abc/mcp-config.json"), &auth);
    assert!(argv.iter().all(|a| !a.contains("sk-ant") && a != "--settings" && !a.contains("apiKeyHelper")));
}

#[test]
fn init_then_tool_then_result_parse_to_events() {
    let (evs, fin) = events(ONE_TOOL);
    assert_eq!(
        evs,
        vec![
            AgentEvent::ToolCalled { tool: "list_engines".into() },
            AgentEvent::Finished { outcome: Outcome::Answered, turns: Some(2), cost_usd_estimate: Some(0.0123) },
        ]
    );
    assert_eq!(fin, evs[1]);
}

#[test]
fn the_screenshot_fixture_parses_like_one_tool() {
    let (evs, fin) = events(include_str!("fixtures/agent/screenshot_answer.jsonl"));
    assert!(matches!(fin, AgentEvent::Finished { outcome: Outcome::Answered, .. }), "{fin:?}");
    assert_eq!(evs.len(), 2, "{evs:?}");
}

#[test]
fn a_tool_outside_agent_tools_is_refused() {
    for name in ["mcp__other__x", "mcp__hanger__ping", "Bash"] {
        let line = format!(
            r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","name":"{name}","input":{{}}}}]}}}}"#
        );
        let mut state = ParseState::default();
        assert_eq!(
            parse_line(&line, &mut state),
            vec![AgentEvent::Finished { outcome: Outcome::Failed { code: "unexpected_tool".into() }, turns: None, cost_usd_estimate: None }],
            "{name}"
        );
    }
}

#[test]
fn a_result_after_an_unexpected_tool_does_not_rewrite_the_outcome() {
    let mut state = ParseState::default();
    parse_line(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{}}]}}"#, &mut state);
    assert!(parse_line(r#"{"type":"result","subtype":"success","is_error":false}"#, &mut state).is_empty());
    assert!(matches!(state.finish(), AgentEvent::Finished { outcome: Outcome::Failed { code }, .. } if code == "unexpected_tool"));
}

#[test]
fn budget_and_turn_caps_are_outcomes() {
    for (subtype, want) in [("error_max_budget_usd", Outcome::BudgetReached), ("error_max_turns", Outcome::TurnsReached)] {
        let mut state = ParseState::default();
        let line = format!(r#"{{"type":"result","subtype":"{subtype}","is_error":true,"num_turns":12,"total_cost_usd":0.5}}"#);
        assert_eq!(
            parse_line(&line, &mut state),
            vec![AgentEvent::Finished { outcome: want, turns: Some(12), cost_usd_estimate: Some(0.5) }]
        );
    }
}

#[test]
fn an_errored_result_with_subtype_success_is_failed_not_answered() {
    let (evs, fin) = events(NO_KEY);
    assert_eq!(
        evs,
        vec![AgentEvent::Finished { outcome: Outcome::Failed { code: "authentication_failed".into() }, turns: Some(1), cost_usd_estimate: Some(0.0) }]
    );
    assert_eq!(fin, evs[0]);
}

#[test]
fn a_failure_code_is_whitelisted_never_copied_from_the_stream() {
    let mut state = ParseState::default();
    let line = r#"{"type":"result","subtype":"success","is_error":true,"terminal_reason":"MODEL-SAYS-SECRET"}"#;
    assert!(matches!(&parse_line(line, &mut state)[..], [AgentEvent::Finished { outcome: Outcome::Failed { code }, .. }] if code == "failed"));
    let mut state = ParseState::default();
    let line = r#"{"type":"result","subtype":"success","is_error":true,"terminal_reason":"api_error"}"#;
    assert!(matches!(&parse_line(line, &mut state)[..], [AgentEvent::Finished { outcome: Outcome::Failed { code }, .. }] if code == "api_error"));
}

#[test]
fn unknown_events_and_noise_are_skipped() {
    let mut state = ParseState::default();
    for line in [r#"{"type":"stream_event"}"#, "not json", ""] {
        assert!(parse_line(line, &mut state).is_empty(), "{line:?}");
    }
}

#[test]
fn a_stream_without_result_is_unreadable() {
    let (evs, fin) = events(&ONE_TOOL.lines().take(4).collect::<Vec<_>>().join("\n"));
    assert_eq!(evs.len(), 1);
    assert!(matches!(fin, AgentEvent::Finished { outcome: Outcome::Failed { code }, .. } if code == "unreadable_stream"));
}

#[test]
fn no_event_carries_model_text() {
    let (evs, fin) = events(&ONE_TOOL.replace("<text>", "MODEL-SAYS-SECRET"));
    let all = serde_json::to_string(&(evs, fin)).unwrap();
    assert!(!all.contains("MODEL-SAYS-SECRET"));
    assert!(all.contains(r#""kind":"tool_called""#) && all.contains(r#""kind":"finished""#), "{all}");
}

fn assistant(blocks: &[(&str, &str)]) -> String {
    let b: Vec<String> = blocks.iter().map(|(t, n)| format!(r#"{{"type":"{t}","name":"{n}","input":{{}}}}"#)).collect();
    format!(r#"{{"type":"assistant","message":{{"content":[{}]}}}}"#, b.join(","))
}

fn unexpected() -> AgentEvent {
    AgentEvent::Finished { outcome: Outcome::Failed { code: "unexpected_tool".into() }, turns: None, cost_usd_estimate: None }
}

#[test]
fn a_bad_tool_anywhere_in_a_message_ends_the_run() {
    for blocks in [
        vec![("tool_use", "mcp__hanger__list_engines"), ("tool_use", "Bash")],
        vec![("tool_use", "Bash"), ("tool_use", "mcp__hanger__list_engines")],
        vec![("tool_use", "mcp__hanger__list_engines"), ("server_tool_use", "web_search")],
        vec![("mcp_tool_use", "x")],
    ] {
        let mut state = ParseState::default();
        assert_eq!(parse_line(&assistant(&blocks), &mut state), vec![unexpected()], "{blocks:?}");
        assert_eq!(state.finish(), unexpected());
    }
}

#[test]
fn two_valid_tool_blocks_give_two_events() {
    let mut state = ParseState::default();
    let line = assistant(&[("tool_use", "mcp__hanger__list_engines"), ("tool_use", "mcp__hanger__findings")]);
    assert_eq!(
        parse_line(&line, &mut state),
        vec![AgentEvent::ToolCalled { tool: "list_engines".into() }, AgentEvent::ToolCalled { tool: "findings".into() }]
    );
}

#[test]
fn a_result_with_an_error_terminal_reason_is_not_answered() {
    let mut state = ParseState::default();
    let line = r#"{"type":"result","subtype":"success","is_error":false,"terminal_reason":"api_error"}"#;
    assert!(matches!(&parse_line(line, &mut state)[..], [AgentEvent::Finished { outcome: Outcome::Failed { .. }, .. }]));
}

#[test]
fn a_stale_loose_temp_file_does_not_loosen_the_config() {
    let tmp = tempfile::tempdir().unwrap();
    let stale = tmp.path().join("mcp-config.json.tmp");
    std::fs::write(&stale, "old").unwrap();
    std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o644)).unwrap();
    let cfg = write_mcp_config(tmp.path(), Path::new("/x"), "r", Path::new("/h")).unwrap();
    assert_eq!(std::fs::metadata(&cfg).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn an_unseen_success_terminal_reason_is_still_answered() {
    let mut state = ParseState::default();
    let line = r#"{"type":"result","subtype":"success","is_error":false,"terminal_reason":"end_turn","num_turns":1,"total_cost_usd":0.01}"#;
    assert_eq!(
        parse_line(line, &mut state),
        vec![AgentEvent::Finished { outcome: Outcome::Answered, turns: Some(1), cost_usd_estimate: Some(0.01) }]
    );
}

fn scope(machine: bool, engines: &[&str], assets: &[&str]) -> Scope {
    Scope {
        machine,
        engine_ids: engines.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
        asset_ids: assets.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
    }
}

const FILED: &str = "0b1c2d3e-0000-4000-8000-0000000000a1";

#[test]
fn an_answer_is_validated_before_it_is_sent() {
    let raw = serde_json::json!({"blocks": [
        {"kind": "text", "text": "hello"},
        {"kind": "asset", "asset_id": "/in/scope/SKILL.md"},
        {"kind": "asset", "asset_id": "/out/of/scope/SKILL.md"},
        {"kind": "engine", "engine_id": "claude-code"},
        {"kind": "engine", "engine_id": "other-engine"},
        {"kind": "proposal", "proposal_id": FILED},
        {"kind": "proposal", "proposal_id": "0b1c2d3e-0000-4000-8000-0000000000ff"},
        {"kind": "proposal", "proposal_id": "../../etc"},
    ]});
    let answer = validate(&raw, &scope(false, &["claude-code"], &["/in/scope/SKILL.md"]), &[FILED.to_string()]).unwrap();
    assert_eq!(
        answer.blocks,
        [
            Block::Text { text: "hello".into() },
            Block::Asset { asset_id: "/in/scope/SKILL.md".into() },
            Block::Engine { engine_id: "claude-code".into() },
            Block::Proposal { proposal_id: FILED.into() },
        ]
    );
    // A machine run may name any engine or asset, as the server's reads do.
    let wide = validate(&serde_json::json!({"blocks":[{"kind":"asset","asset_id":"/x"},{"kind":"engine","engine_id":"e"}]}), &scope(true, &[], &[]), &[]).unwrap();
    assert_eq!(wide.blocks.len(), 2);
}

#[test]
fn control_characters_are_stripped_and_text_is_capped() {
    let raw = serde_json::json!({"blocks": [{"kind": "text", "text": "a\u{1b}[31mb\u{0}\nc\u{7}"}]});
    let a = validate(&raw, &scope(true, &[], &[]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Text { text: "a[31mb\nc".into() }]);
    let long = "x".repeat(5000);
    let raw = serde_json::json!({"blocks": [{"kind": "text", "text": long}]});
    let Block::Text { text } = &validate(&raw, &scope(true, &[], &[]), &[]).unwrap().blocks[0] else { panic!() };
    assert_eq!(text.chars().count(), 4000);
    // The cap is across blocks, not per block.
    let raw = serde_json::json!({"blocks": [{"kind": "text", "text": "y".repeat(3000)}, {"kind": "text", "text": "z".repeat(3000)}]});
    let total: usize = validate(&raw, &scope(true, &[], &[]), &[]).unwrap().blocks.iter().map(|b| match b { Block::Text { text } => text.chars().count(), _ => 0 }).sum();
    assert_eq!(total, 4000);
}

#[test]
fn an_answer_that_fails_the_schema_is_not_an_answer() {
    let s = scope(true, &[], &[]);
    for bad in [
        serde_json::json!("just a string"),
        serde_json::json!({"blocks": "no"}),
        serde_json::json!({"blocks": [{"kind": "html", "text": "<b>"}]}),
        serde_json::json!({"blocks": [{"kind": "asset"}]}),
        serde_json::json!({"blocks": [{"kind": "text", "text": "\u{1b}"}]}),
        serde_json::json!({"blocks": []}),
    ] {
        assert!(validate(&bad, &s, &[]).is_none(), "{bad}");
    }
}

#[test]
fn the_result_events_structured_output_is_kept_for_validation() {
    let mut state = ParseState::default();
    let line = r#"{"type":"result","subtype":"success","is_error":false,"structured_output":{"blocks":[{"kind":"text","text":"hi"}]},"num_turns":1}"#;
    let evs = parse_line(line, &mut state);
    assert!(matches!(evs.as_slice(), [AgentEvent::Finished { outcome: Outcome::Answered, .. }]));
    assert_eq!(state.take_structured(), Some(serde_json::json!({"blocks":[{"kind":"text","text":"hi"}]})));
}

#[test]
fn an_answered_event_serializes_with_validated_blocks_only() {
    let ev = AgentEvent::Answered { answer: Answer { blocks: vec![Block::Asset { asset_id: "/a".into() }] } };
    assert_eq!(serde_json::to_value(&ev).unwrap(), serde_json::json!({"kind":"answered","answer":{"blocks":[{"kind":"asset","asset_id":"/a"}]}}));
}

#[test]
fn implausible_ids_are_dropped_even_in_machine_scope() {
    let raw = serde_json::json!({"blocks": [
        {"kind": "text", "text": "keep"},
        {"kind": "asset", "asset_id": "x".repeat(1_000_000)},
        {"kind": "asset", "asset_id": "x".repeat(513)},
        {"kind": "asset", "asset_id": "line\nbreak"},
        {"kind": "engine", "engine_id": "gpt\u{202e}"},
        {"kind": "engine", "engine_id": "zero\u{200b}width"},
        {"kind": "asset", "asset_id": ""},
        {"kind": "asset", "asset_id": "y".repeat(512)},
    ]});
    let a = validate(&raw, &scope(true, &[], &[]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Text { text: "keep".into() }, Block::Asset { asset_id: "y".repeat(512) }]);
    assert!(ANSWER_SCHEMA.matches(r#""maxLength":512"#).count() >= 3);
}

#[test]
fn format_characters_are_stripped_from_text() {
    let raw = serde_json::json!({"blocks": [{"kind": "text", "text": "a\u{202e}b\u{200b}c\nd"}]});
    let a = validate(&raw, &scope(true, &[], &[]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Text { text: "abc\nd".into() }]);
}

#[test]
fn structured_output_is_the_one_tool_name_allowed_beyond_hangers() {
    let mut state = ParseState::default();
    assert!(parse_line(&assistant(&[("tool_use", "StructuredOutput")]), &mut state).is_empty());
    let mut state = ParseState::default();
    let evs = parse_line(&assistant(&[("tool_use", "StructuredOutput"), ("tool_use", "mcp__hanger__list_engines")]), &mut state);
    assert_eq!(evs, [AgentEvent::ToolCalled { tool: "list_engines".into() }]);
    for blocks in [
        vec![("tool_use", "StructuredOutputX")],
        vec![("tool_use", "structuredoutput")],
        vec![("tool_use", "Bash")],
        vec![("tool_use", "StructuredOutput"), ("tool_use", "Bash")],
    ] {
        let mut state = ParseState::default();
        assert_eq!(parse_line(&assistant(&blocks), &mut state), [unexpected()], "{blocks:?}");
    }
}

#[test]
fn a_capped_run_with_a_valid_answer_is_not_answered() {
    for sub in ["error_max_turns", "error_max_budget_usd"] {
        let line = format!(r#"{{"type":"result","subtype":"{sub}","is_error":false,"structured_output":{{"blocks":[{{"kind":"text","text":"hi"}}]}},"num_turns":12}}"#);
        let mut state = ParseState::default();
        let evs = parse_line(&line, &mut state);
        assert!(matches!(evs.as_slice(), [AgentEvent::Finished { outcome, .. }] if *outcome != Outcome::Answered), "{sub}");
    }
}

// The model is given public ids (`tools::public_key`), never real keys. Every
// fixture here builds the id the way the server does, from a real key.

fn real_in_home(rel: &str) -> String {
    format!("{}/{rel}", std::env::var("HOME").expect("HOME is set"))
}

fn one_asset(id: &str) -> serde_json::Value {
    serde_json::json!({"blocks": [{"kind": "asset", "asset_id": id}]})
}

#[test]
fn an_asset_the_model_names_by_its_public_id_is_sent_by_its_real_key() {
    let real = real_in_home(".claude/skills/review/SKILL.md");
    let public = public_key(&real);
    assert_ne!(public, real, "the fixture must differ from the real key");
    let a = validate(&one_asset(&public), &scope(false, &[], &[&real, "/opt/other/SKILL.md"]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Asset { asset_id: real }]);
}

#[test]
fn a_server_named_by_its_public_id_is_sent_by_its_real_key() {
    let real = format!("{}:docs", real_in_home(".claude.json"));
    let a = validate(&one_asset(&public_key(&real)), &scope(false, &[], &[&real]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Asset { asset_id: real }]);
}

#[test]
fn a_public_id_two_scope_keys_share_is_dropped_and_so_is_one_outside_the_scope() {
    // Outside the home a path sanitises to its basename, which these two share.
    let (a, b) = ("/opt/a/SKILL.md", "/opt/b/SKILL.md");
    assert_eq!(public_key(a), public_key(b));
    assert!(validate(&one_asset(&public_key(a)), &scope(false, &[], &[a, b]), &[]).is_none());
    let outside = public_key(&real_in_home(".claude/skills/other/SKILL.md"));
    assert!(validate(&one_asset(&outside), &scope(false, &[], &[a]), &[]).is_none());
}

#[test]
fn a_machine_run_resolves_against_the_stores_keys_and_drops_a_shared_id() {
    let real = real_in_home(".claude/skills/review/SKILL.md");
    let keys = vec![real.clone(), "/opt/a/SKILL.md".to_string(), "/opt/b/SKILL.md".to_string()];
    let machine = scope(true, &[], &[]);
    let a = validate_in(&one_asset(&public_key(&real)), &machine, &[], &keys).unwrap();
    assert_eq!(a.blocks, [Block::Asset { asset_id: real }]);
    assert!(validate_in(&one_asset(&public_key("/opt/a/SKILL.md")), &machine, &[], &keys).is_none());
}

#[test]
fn an_engine_named_by_its_engine_key_is_sent_by_the_registry_id() {
    let raw = serde_json::json!({"blocks": [{"kind": "engine", "engine_id": "claude_code"}]});
    let a = validate(&raw, &scope(false, &["claude-code"], &[]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Engine { engine_id: "claude-code".into() }]);
    assert!(validate(&raw, &scope(false, &["codex"], &[]), &[]).is_none());
    let a = validate(&raw, &scope(true, &[], &[]), &[]).unwrap();
    assert_eq!(a.blocks, [Block::Engine { engine_id: "claude-code".into() }]);
}
