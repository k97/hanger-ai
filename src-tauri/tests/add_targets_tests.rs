//! The add form's "Add to" list: every first-cut engine Hanger detects, whether
//! or not it declares a server yet. Its own test binary because the detection
//! test sets `HANGER_TEST_HOME`, a process-global variable.
use std::collections::HashSet;
use std::fs;

use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
use tauri_app_lib::mcp::switch::ops::{add_targets, add_targets_with};

fn detected(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

/// What the detection `add_targets` is fed with finds on a machine whose
/// engines have configs and no servers at all.
#[test]
fn an_engine_with_an_empty_config_and_no_servers_is_listed() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join(".gemini")).unwrap();
    fs::write(home.path().join(".gemini/settings.json"), r#"{"mcpServers":{}}"#).unwrap();
    fs::create_dir_all(home.path().join(".codex")).unwrap();
    fs::write(home.path().join(".codex/config.toml"), "").unwrap();
    std::env::set_var("HANGER_TEST_HOME", home.path());
    let ids: HashSet<String> = tauri_app_lib::scanner::get_global_agents().into_iter().map(|a| a.id).collect();
    std::env::remove_var("HANGER_TEST_HOME");

    let listed: Vec<String> = add_targets(&ids).into_iter().map(|t| t.engine_id).collect();
    assert_eq!(listed, ["codex", "gemini"], "claude-code and antigravity have no folder here");
}

#[test]
fn an_engine_that_is_not_detected_is_absent() {
    let ids = detected(&["gemini", "cursor"]);
    let listed: Vec<String> = add_targets(&ids).into_iter().map(|t| t.engine_id).collect();
    assert_eq!(listed, ["gemini"]);
    assert!(add_targets(&detected(&[])).is_empty());
}

#[test]
fn the_list_is_in_the_forms_order_with_names() {
    let t = add_targets(&detected(&["antigravity", "gemini", "codex", "claude-code"]));
    let ids: Vec<&str> = t.iter().map(|t| t.engine_id.as_str()).collect();
    assert_eq!(ids, ["claude-code", "codex", "gemini", "antigravity"]);
    assert!(t.iter().all(|t| !t.engine_name.is_empty()));
}

#[test]
fn can_add_and_can_add_in_project_follow_the_rows() {
    let row = |host_id, tier| EntryRow { host_id, tier, file: Some("x"), env_refs: false, header_refs: false, urls: false, confirmed: "" };
    let rows = [row("codex", ScopeTier::Global), row("gemini", ScopeTier::Project), row("gemini", ScopeTier::Global)];
    let t = add_targets_with(&rows, &detected(&["claude-code", "codex", "gemini"]));
    let flags: Vec<(&str, bool, bool)> = t.iter().map(|t| (t.engine_id.as_str(), t.can_add, t.can_add_in_project)).collect();
    assert_eq!(flags, [("claude-code", false, false), ("codex", true, false), ("gemini", true, true)]);
    // Production rows: every first-cut engine can add at the machine.
    assert!(add_targets(&detected(&["claude-code", "codex", "gemini", "antigravity"])).iter().all(|t| t.can_add));
}
