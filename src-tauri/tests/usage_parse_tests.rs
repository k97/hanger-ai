mod common;
use common::usage as fx;

use serde_json::{json, Value};
use tauri_app_lib::usage::{claude, codex, opencode, BadLine, Call, Engine, Kind, Parsed};

fn parsed(line: &str) -> Parsed {
    claude::calls_in_line(line.as_bytes(), false).expect("a readable line")
}

fn tool(name: &str, input: Value) -> Parsed {
    parsed(&fx::tool_line("assistant", "t1", name, input))
}

fn only(p: Parsed) -> Call {
    assert_eq!((p.calls.len(), p.rejected), (1, 0), "{p:?}");
    p.calls.into_iter().next().unwrap()
}

fn named(c: &Call) -> (Kind, &str, Option<&str>) {
    (c.kind, c.name.as_str(), c.tool.as_deref())
}

#[test]
fn ids_are_the_ones_the_store_keys_on() {
    assert_eq!([Engine::ClaudeCode.id(), Engine::Codex.id()], ["claude-code", "codex"]);
    assert_eq!(
        [Kind::Skill.id(), Kind::Typed.id(), Kind::Mcp.id(), Kind::Agent.id()],
        ["skill", "typed", "mcp", "agent"]
    );
}

#[test]
fn the_four_claude_kinds_are_recognised() {
    let skill = only(tool("Skill", json!({"skill": " demo-skill "})));
    assert_eq!(
        skill,
        Call {
            call_id: "t1".into(),
            ts_ms: fx::TS_MS,
            kind: Kind::Skill,
            name: "demo-skill".into(),
            tool: None,
            in_subagent: false,
            folder: Some("/work/demo".into()),
        }
    );
    assert_eq!(named(&only(tool("Skill", json!({"name": "other"})))), (Kind::Skill, "other", None));
    assert_eq!(
        named(&only(tool("mcp__demo_server__do__thing", json!({})))),
        (Kind::Mcp, "demo_server", Some("do__thing"))
    );
    for agent in ["Agent", "Task"] {
        let call = only(tool(agent, json!({"subagent_type": "explorer"})));
        assert_eq!(named(&call), (Kind::Agent, "explorer", None));
    }
    for (name, input) in [
        ("Agent", json!({})),
        ("Agent", json!({"subagent_type": "  "})),
        ("Bash", json!({})),
        ("mcp__lonely", json!({})),
        ("mcp__lonely__", json!({})),
    ] {
        assert_eq!(tool(name, input), Parsed::default(), "{name}");
    }
}

#[test]
fn only_assistant_lines_count_tool_blocks() {
    for kind in ["api-request-blob", "user"] {
        let line = fx::tool_line(kind, "t1", "Skill", json!({"skill": "demo-skill"}));
        assert_eq!(parsed(&line), Parsed::default(), "{kind}");
    }
}

#[test]
fn each_block_of_one_message_counts() {
    for id in ["t1", "t2"] {
        let line = fx::tool_line("assistant", id, "Skill", json!({"skill": "demo-skill"}));
        assert_eq!(only(parsed(&line)).call_id, id);
    }
}

#[test]
fn two_tool_blocks_in_one_content_array_are_two_calls() {
    let block = |id: &str| json!({"type":"tool_use","id":id,"name":"Skill","input":{"skill":"demo-skill"}});
    let line = json!({"type":"assistant","timestamp":fx::TS,"message":{"content":[block("t1"), block("t2")]}}).to_string();
    let ids: Vec<String> = parsed(&line).calls.into_iter().map(|c| c.call_id).collect();
    assert_eq!(ids, ["t1", "t2"]);
}

#[test]
fn subagent_flag_comes_from_the_file_or_the_line() {
    let line = fx::tool_line("assistant", "t1", "Skill", json!({"skill": "demo-skill"}));
    assert!(only(claude::calls_in_line(line.as_bytes(), true).unwrap()).in_subagent);
    let side = line.replace("\"isSidechain\":false", "\"isSidechain\":true");
    assert_ne!(side, line);
    assert!(only(parsed(&side)).in_subagent);
}

#[test]
fn a_typed_command_is_a_separate_kind() {
    let bare = "<command-name>/demo-skill</command-name><command-args></command-args>";
    let with_message = "<command-message>demo-skill</command-message>\n<command-name>/demo-skill</command-name>";
    let in_blocks = json!({"type":"user","timestamp":fx::TS,"cwd":"/work/demo",
        "message":{"role":"user","content":[{"type":"text","text":bare}]}})
    .to_string();
    for line in [fx::typed_line(bare), fx::typed_line(with_message), in_blocks] {
        let call = only(parsed(&line));
        assert_eq!(named(&call), (Kind::Typed, "demo-skill", None));
        assert_eq!(call.call_id, format!("typed:{}:demo-skill", fx::TS_MS));
        assert_eq!(call.folder.as_deref(), Some("/work/demo"));
    }
    // Must open the line.
    assert_eq!(parsed(&fx::typed_line("please run <command-name>/x</command-name>")), Parsed::default());
    // A pasted tag is not a command: `typed_ok`.
    for pasted in ["a pasted sentence", "pasted;text"] {
        let p = parsed(&fx::typed_line(&format!("<command-name>{pasted}</command-name>")));
        assert_eq!((p.calls.len(), p.rejected), (0, 1), "{pasted}");
    }
}

#[test]
fn a_typed_name_may_hold_an_underscore() {
    // A skill named with "_", and an MCP prompt, which Claude Code names `mcp__<server>__<prompt>`.
    for name in ["my_skill", "mcp__demo__pr_review"] {
        let call = only(parsed(&fx::typed_line(&format!("<command-name>/{name}</command-name>"))));
        assert_eq!(named(&call), (Kind::Typed, name, None));
    }
    for pasted in ["a pasted sentence", "pasted;text"] {
        let p = parsed(&fx::typed_line(&format!("<command-name>{pasted}</command-name>")));
        assert_eq!((p.calls.len(), p.rejected), (0, 1), "{pasted}");
    }
}

#[test]
fn names_with_spaces_are_kept_outside_typed_commands() {
    let agent = only(tool("Agent", json!({"subagent_type": " Code Reviewer "})));
    assert_eq!(named(&agent), (Kind::Agent, "Code Reviewer", None));
    let skill = only(tool("Skill", json!({"skill": "Demo Skill"})));
    assert_eq!(named(&skill), (Kind::Skill, "Demo Skill", None));
    let p = tool("Skill", json!({"skill": "Demo\nSkill"}));
    assert_eq!((p.calls.len(), p.rejected), (0, 1));
}

#[test]
fn ids_and_tools_are_checked_like_names() {
    let skill = json!({"skill": "demo-skill"});
    for line in [
        fx::tool_line("assistant", "", "Skill", skill),
        fx::tool_line("assistant", "t1", "mcp__srv__go\u{7}now", json!({})),
    ] {
        let p = parsed(&line);
        assert_eq!((p.calls.len(), p.rejected), (0, 1), "{line}");
    }
}

#[test]
fn a_folder_is_kept_whole_or_not_at_all() {
    let line = fx::tool_line("assistant", "t1", "Skill", json!({"skill": "demo-skill"}));
    for (chars, kept) in [(4096, true), (4097, false)] {
        let folder = "é".repeat(chars);
        let call = only(parsed(&line.replace("/work/demo", &folder)));
        assert_eq!(call.folder, kept.then_some(folder), "{chars}");
    }
}

#[test]
fn bad_input_yields_nothing_and_never_panics() {
    assert_eq!(claude::calls_in_line(b"{not json \"tool_use\"", false), Err(BadLine));
    assert_eq!(codex::calls_in_line(b"{not json mcp_tool_call_end", &codex::Head::default()), Err(BadLine));

    let long = "é".repeat(300);
    let p = tool("Skill", json!({"skill": long}));
    assert_eq!((p.calls.len(), p.rejected), (0, 1));
    assert_eq!(only(tool("Skill", json!({"skill": "é".repeat(200)}))).kind, Kind::Skill);

    // A countable call with no usable time is a bad line, so it is tallied as skipped.
    let line = fx::tool_line("assistant", "t1", "Skill", json!({"skill": "demo-skill"}));
    for broken in [
        line.replace("\"timestamp\"", "\"when\""),
        line.replace(fx::TS, "yesterday"),
        line.replace(fx::TS, "2026-11-01T10:00:00.ééZ"),
    ] {
        assert_eq!(claude::calls_in_line(broken.as_bytes(), false), Err(BadLine), "{broken}");
    }
    // A line with nothing to count needs no time.
    let idle = fx::tool_line("assistant", "t1", "Bash", json!({})).replace(fx::TS, "yesterday");
    assert_eq!(parsed(&idle), Parsed::default());
}

#[test]
fn codex_counts_both_mcp_shapes_and_nothing_else() {
    let head = codex::Head::default();
    let line = |kind: &str, payload: Value| json!({"timestamp":fx::TS,"type":kind,"payload":payload}).to_string();
    let read = |line: &str| codex::calls_in_line(line.as_bytes(), &head).expect("a readable line");

    let legacy = line(
        "event_msg",
        json!({"type":"mcp_tool_call_end","call_id":"c1","invocation":{"server":"srv","tool":"go","arguments":{}}}),
    );
    let item = line(
        "event_msg",
        json!({"type":"item_completed","item":{"type":"McpToolCall","id":"c1","server":"srv","tool":"go","arguments":{}}}),
    );
    let call = only(read(&legacy));
    assert_eq!(named(&call), (Kind::Mcp, "srv", Some("go")));
    assert_eq!((call.call_id.as_str(), call.ts_ms, call.folder.as_deref()), ("c1", fx::TS_MS, None));
    assert_eq!(only(read(&item)), call);

    for other in [
        line("event_msg", json!({"type":"item_completed","item":{"type":"CommandExecution","id":"c2"}})),
        line("response_item", json!({"type":"function_call","name":"spawn_agent","call_id":"c3","arguments":"{}"})),
        // The MCP end shape counts only as an event.
        line("response_item", json!({"type":"mcp_tool_call_end","call_id":"c4","invocation":{"server":"srv","tool":"go"}})),
    ] {
        assert_eq!(read(&other), Parsed::default(), "{other}");
    }

    let meta = |payload: Value| codex::head(line("session_meta", payload).as_bytes());
    let spawned = meta(json!({"cwd":"/work/demo","parent_thread_id":"p"}));
    assert_eq!(spawned, codex::Head { folder: Some("/work/demo".into()), in_subagent: true, replay_until_ms: None });
    assert!(meta(json!({"source":{"subagent":{"thread_spawn":{}}}})).in_subagent);
    // `source` is a plain string in a session nobody spawned.
    let plain = meta(json!({"cwd":"/work/demo","source":"cli"}));
    assert_eq!(plain, codex::Head { folder: Some("/work/demo".into()), in_subagent: false, replay_until_ms: None });
    assert_eq!(codex::head(legacy.as_bytes()), codex::Head::default());
    assert_eq!(codex::head(b"not json"), codex::Head::default());

    let inside = only(codex::calls_in_line(legacy.as_bytes(), &spawned).unwrap());
    assert_eq!((inside.in_subagent, inside.folder.as_deref()), (true, Some("/work/demo")));
}

#[test]
fn a_forked_codex_rollout_skips_the_history_it_replays() {
    let meta = |payload: Value| codex::head(json!({"timestamp":fx::TS,"type":"session_meta","payload":payload}).to_string().as_bytes());
    let end = |at: &str, server: &str| {
        json!({"timestamp":at,"type":"event_msg",
               "payload":{"type":"mcp_tool_call_end","call_id":"c1","invocation":{"server":server,"tool":"go"}}})
        .to_string()
    };
    let read = |head: &codex::Head, line: &str| codex::calls_in_line(line.as_bytes(), head).expect("a readable line");
    // fx::TS is the fork's own time: 10:00:00.000.
    let (before, inside, after) = ("2026-11-01T09:59:00.000Z", "2026-11-01T10:00:04.999Z", "2026-11-01T10:00:05.000Z");

    let fork = meta(json!({"forked_from_id":"p"}));
    for at in [before, fx::TS, inside] {
        assert_eq!(read(&fork, &end(at, "srv")), Parsed::default(), "{at}");
    }
    // A replayed call is not read at all, so a name that would fail its check is not tallied either.
    assert_eq!(read(&fork, &end(fx::TS, "bad\nname")), Parsed::default());
    assert_eq!(only(read(&fork, &end(after, "srv"))).ts_ms, fx::TS_MS + 5_000);
    // A time that cannot be read is still a bad line.
    assert_eq!(codex::calls_in_line(end("yesterday", "srv").as_bytes(), &fork), Err(BadLine));

    // A spawned sub-agent names its parent another way, and an empty id names nobody.
    for payload in [
        json!({"parent_thread_id":"p"}),
        json!({"source":{"subagent":{"thread_spawn":{"parent_thread_id":"p"}}}}),
        json!({"forked_from_id":""}),
    ] {
        assert_eq!(read(&meta(payload.clone()), &end(fx::TS, "srv")).calls.len(), 1, "{payload}");
    }

    // A fork whose first line gives no readable time has no bound.
    let untimed = codex::head(br#"{"type":"session_meta","payload":{"cwd":"/work/demo","forked_from_id":"p"}}"#);
    assert_eq!(untimed.folder.as_deref(), Some("/work/demo"));
    assert_eq!(read(&untimed, &end(fx::TS, "srv")).calls.len(), 1);
}

// OpenCode: one `session_part.data` JSON. Fixtures copy the real shape, whose `state` keys are status, input, content
// and metadata.

const OC_SKILL: &str = r#"{"type":"tool","id":"toolu_1","name":"skill","state":{"status":"completed","input":{"id":"grilling"},"content":"SECRET","metadata":{"note":"SECRET"}}}"#;
const OC_SUBAGENT: &str = r#"{"type":"tool","id":"toolu_2","name":"subagent","state":{"status":"completed","input":{"agent":"general","prompt":"SECRET"}}}"#;

fn part(data: &str) -> Parsed {
    opencode::calls_in_part(data.as_bytes(), fx::TS_MS, false, Some("/work/oc")).expect("a readable part")
}

#[test]
fn an_opencode_skill_part_is_one_skill_call() {
    assert_eq!(
        only(part(OC_SKILL)),
        Call {
            call_id: "toolu_1".into(),
            ts_ms: fx::TS_MS,
            kind: Kind::Skill,
            name: "grilling".into(),
            tool: None,
            in_subagent: false,
            folder: Some("/work/oc".into()),
        }
    );
}

#[test]
fn an_opencode_subagent_part_is_an_agent_call_by_its_agent() {
    let call = only(part(OC_SUBAGENT));
    assert_eq!((named(&call), call.call_id.as_str()), ((Kind::Agent, "general", None), "toolu_2"));
}

#[test]
fn an_errored_opencode_skill_part_still_counts() {
    let errored = OC_SKILL.replace(r#""status":"completed""#, r#""status":"error""#);
    assert_eq!(named(&only(part(&errored))), (Kind::Skill, "grilling", None));
}

#[test]
fn an_opencode_part_keeps_no_content_metadata_or_prompt() {
    for data in [OC_SKILL, OC_SUBAGENT] {
        let parsed = part(data);
        assert_eq!(parsed.calls.len(), 1, "{data}");
        assert!(!format!("{parsed:?}").contains("SECRET"), "{parsed:?}");
    }
}

#[test]
fn other_opencode_tools_and_text_parts_are_no_call() {
    let read = r#"{"type":"tool","id":"toolu_3","name":"read","state":{"status":"completed","input":{"id":"grilling","agent":"general"}}}"#;
    let text = r#"{"type":"text","id":"prt_1","name":"skill","state":{"input":{"id":"grilling"}},"text":"hello"}"#;
    for data in [read, text] {
        assert_eq!(part(data), Parsed::default(), "{data}");
    }
}

#[test]
fn an_opencode_name_over_200_chars_is_rejected() {
    let long = OC_SKILL.replace("grilling", &"g".repeat(201));
    let parsed = part(&long);
    assert_eq!((parsed.calls.len(), parsed.rejected), (0, 1));
}

#[test]
fn bad_opencode_json_is_a_bad_line() {
    assert_eq!(opencode::calls_in_part(b"{\"type\":\"tool\",", fx::TS_MS, false, None), Err(BadLine));
}
