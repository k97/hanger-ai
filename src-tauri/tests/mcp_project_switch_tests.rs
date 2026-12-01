//! An engine's MCP servers as one linked repository sees them: the project
//! context, and the switch in one project for Claude Code, Codex and Gemini
//! CLI.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tauri_app_lib::mcp::switch::context::{ContextItem, EngineContext, ItemState, ReadOnlyReason};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchFailure, SwitchPlaces, Target};
use tauri_app_lib::mcp::switch::project::KnownProject;

struct Stage {
    _dir: tempfile::TempDir,
    places: SwitchPlaces,
    /// Each repo as it was created (the spelling the app is handed).
    roots: Vec<String>,
    /// The first repo's real path.
    real: PathBuf,
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// `projects` is built from the first repo's real path and its spelling.
fn stage_with(projects: impl Fn(&str, &str) -> Value) -> Stage {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path();
    for sub in ["home", "system", "repo", "repo2"] {
        fs::create_dir_all(root.join(sub)).unwrap();
    }
    let real = fs::canonicalize(root.join("repo")).unwrap();
    let places = SwitchPlaces {
        home: root.join("home"),
        system: root.join("system"),
        backups: root.join("backups"),
        stash: root.join("stash"),
        commands: root.join("commands"),
        data_dir: root.join("data"),
    };
    let body = json!({
        "mcpServers": {"alpha": {"command": "echo"}, "beta": {"command": "echo"}},
        "projects": projects(real.to_str().unwrap(), root.join("repo").to_str().unwrap()),
    });
    write(&places.home.join(".claude.json"), &body.to_string());
    Stage {
        roots: vec![
            root.join("repo").to_string_lossy().into_owned(),
            root.join("repo2").to_string_lossy().into_owned(),
        ],
        real,
        places,
        _dir: dir,
    }
}

fn stage() -> Stage {
    stage_with(|real, _| json!({ real: {"disabledMcpServers": ["beta"]} }))
}

fn project(stage: &Stage, which: usize) -> KnownProject {
    KnownProject::among(&stage.roots[which], &stage.roots).expect("a known root")
}

fn item<'a>(context: &'a EngineContext, name: &str) -> &'a ContextItem {
    context.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("no item {name}"))
}

#[tokio::test]
async fn claude_reads_a_server_off_in_one_project() {
    let s = stage();
    let here = ops::context_in(&s.places, "claude-code", &project(&s, 0), |_| None).await;
    assert_eq!(item(&here, "beta").state, ItemState::Off);
    assert_eq!(item(&here, "alpha").state, ItemState::On);
    let machine = ops::context_for(&s.places, "claude-code", |_| None);
    assert_eq!(item(&machine, "beta").state, ItemState::On);
    for name in ["alpha", "beta"] {
        assert_eq!(item(&here, name).key, item(&machine, name).key);
    }
}

#[tokio::test]
async fn another_project_is_untouched() {
    let s = stage();
    let there = ops::context_in(&s.places, "claude-code", &project(&s, 1), |_| None).await;
    assert_eq!(item(&there, "beta").state, ItemState::On);
}

#[tokio::test]
async fn a_list_keyed_by_a_path_that_is_not_real_is_not_claudes() {
    let s = stage_with(|_, spelled| json!({ spelled: {"disabledMcpServers": ["beta"]} }));
    let here = ops::context_in(&s.places, "claude-code", &project(&s, 0), |_| None).await;
    assert_eq!(item(&here, "beta").state, ItemState::On);
    assert_ne!(s.roots[0], s.real.to_str().unwrap(), "the spelling must differ for this test to mean anything");
}

#[test]
fn a_project_is_only_a_known_root() {
    let s = stage();
    assert!(KnownProject::among(&format!("{}/", s.roots[0]), &s.roots).is_none());
    assert!(KnownProject::among("/nowhere", &s.roots).is_none());
    let real = s.real.to_str().unwrap();
    assert_ne!(real, s.roots[0], "real path must differ from the spelling");
    assert!(KnownProject::among(real, &s.roots).is_none());
    assert_eq!(KnownProject::among(&s.roots[0], &s.roots).unwrap().real_path(), s.real.as_path());
}

#[tokio::test]
async fn engines_with_no_project_switch_say_so() {
    let s = stage();
    write(&s.places.home.join(".cursor/mcp.json"), r#"{"mcpServers": {"c": {"command": "echo"}}}"#);
    write(&s.places.home.join(".gemini/config/mcp_config.json"), r#"{"mcpServers": {"g": {"command": "echo"}}}"#);
    let p = project(&s, 0);
    let cursor = ops::context_in(&s.places, "cursor", &p, |_| None).await;
    let agy = ops::context_in(&s.places, "antigravity", &p, |_| None).await;
    let claude = ops::context_in(&s.places, "claude-code", &p, |_| None).await;
    assert_eq!(item(&cursor, "c").read_only, Some(ReadOnlyReason::NoPerProjectSwitch));
    assert_eq!(item(&agy, "g").read_only, Some(ReadOnlyReason::NoPerProjectSwitch));
    // Claude Code has a row, and the fixture's project has an entry to edit.
    assert_eq!(item(&claude, "alpha").read_only, None);
}

#[tokio::test]
async fn a_server_off_for_the_machine_is_off_everywhere() {
    let s = stage();
    write(&s.places.home.join(".codex/config.toml"), "[mcp_servers.k]\ncommand = \"echo\"\nenabled = false\n");
    let codex = ops::context_in(&s.places, "codex", &project(&s, 0), |_| None).await;
    let k = item(&codex, "k");
    assert_eq!((k.state, k.read_only), (ItemState::Off, Some(ReadOnlyReason::OffEverywhere)));
}

#[test]
fn the_new_reasons_are_spelled_in_snake_case() {
    for (reason, spelled) in [
        (ReadOnlyReason::NoPerProjectSwitch, "no_per_project_switch"),
        (ReadOnlyReason::OffEverywhere, "off_everywhere"),
        (ReadOnlyReason::NotOpenedHereYet, "not_opened_here_yet"),
        (ReadOnlyReason::NeedsTrust, "needs_trust"),
        (ReadOnlyReason::RepoFileTracked, "repo_file_tracked"),
    ] {
        assert_eq!(serde_json::to_value(reason).unwrap(), json!(spelled));
    }
}

#[tokio::test]
async fn a_rejected_mcp_json_server_reads_off_in_its_project() {
    let s = stage_with(|real, _| {
        json!({ real: {"disabledMcpjsonServers": ["m2"], "enabledMcpjsonServers": ["m1"]} })
    });
    write(&s.real.join(".mcp.json"), r#"{"mcpServers": {"m1": {"command": "echo"}, "m2": {"command": "echo"}}}"#);
    let here = ops::context_in(&s.places, "claude-code", &project(&s, 0), |_| None).await;
    assert_eq!(item(&here, "m1").state, ItemState::On);
    assert_eq!(item(&here, "m2").state, ItemState::Off);
    // The Claude row covers the user tier only, so the machine's own reason stands.
    for name in ["m1", "m2"] {
        assert_eq!(item(&here, name).read_only, Some(ReadOnlyReason::PerProjectComesNext));
    }
}

#[tokio::test]
async fn this_repos_local_scope_servers_are_in_its_project_context() {
    let s = stage_with(|real, _| json!({ real: {"mcpServers": {"loc": {"command": "echo"}}} }));
    let here = ops::context_in(&s.places, "claude-code", &project(&s, 0), |_| None).await;
    let loc = item(&here, "loc");
    assert_eq!(loc.tier, "local");
    assert!(loc.read_only.is_some());
    let machine = ops::context_for(&s.places, "claude-code", |_| None);
    assert!(machine.items.iter().all(|i| i.name != "loc"));
    let there = ops::context_in(&s.places, "claude-code", &project(&s, 1), |_| None).await;
    assert!(there.items.iter().all(|i| i.name != "loc"));
}

#[tokio::test]
async fn an_ancestor_server_survives_a_canonical_repo_path() {
    // A symlinked spelling of the home folder: the ancestor walk runs strictly
    // between the repo and the home, so `anc` shows only if the home it is
    // given is the canonical one.
    let dir = tempfile::tempdir().expect("temp dir");
    let base = fs::canonicalize(dir.path()).unwrap();
    let h = base.join("H");
    let l = base.join("L");
    fs::create_dir_all(h.join("work/repo")).unwrap();
    std::os::unix::fs::symlink(&h, &l).unwrap();
    write(&h.join("work/.mcp.json"), r#"{"mcpServers": {"anc": {"command": "echo"}}}"#);
    let places = SwitchPlaces {
        home: l.clone(),
        system: base.join("system"),
        backups: base.join("backups"),
        stash: base.join("stash"),
        commands: base.join("commands"),
        data_dir: base.join("data"),
    };
    let roots = vec![l.join("work/repo").to_string_lossy().into_owned()];
    let p = KnownProject::among(&roots[0], &roots).expect("a known root");
    let here = ops::context_in(&places, "claude-code", &p, |_| None).await;
    item(&here, "anc");
}

#[tokio::test]
async fn a_project_context_says_nothing_about_when_a_change_applies() {
    let s = stage();
    let p = project(&s, 0);
    assert_eq!(ops::context_in(&s.places, "claude-code", &p, |_| None).await.applies, None);
    let all = ops::contexts_in(&s.places, &p, |_| None).await;
    assert!(!all.is_empty());
    assert!(all.iter().all(|c| c.applies.is_none()));
}

#[tokio::test]
async fn rejected_mcp_json_servers_read_off_with_no_claude_servers_anywhere() {
    let s = stage_with(|_, _| json!({}));
    // Claude's file holds only the project's list: no server is declared in it.
    let body = json!({"projects": {s.real.to_str().unwrap(): {"disabledMcpjsonServers": ["m2"]}}});
    write(&s.places.home.join(".claude.json"), &body.to_string());
    write(&s.real.join(".mcp.json"), r#"{"mcpServers": {"m1": {"command": "echo"}, "m2": {"command": "echo"}}}"#);
    let here = ops::context_in(&s.places, "claude-code", &project(&s, 0), |_| None).await;
    assert_eq!(item(&here, "m1").state, ItemState::On);
    assert_eq!(item(&here, "m2").state, ItemState::Off);
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

/// Every file under `dir`, by path relative to it, with its bytes.
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(entries) = fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.push((p.strip_prefix(dir).unwrap().to_string_lossy().into_owned(), fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[tokio::test]
async fn an_in_project_key_must_be_an_item_of_that_project_context() {
    let s = stage();
    write(&s.places.home.join(".cursor/mcp.json"), r#"{"mcpServers": {"c": {"command": "echo"}}}"#);
    let p = project(&s, 0);
    let at = |engine: &'static str, key: String| {
        let (s, p) = (&s, &p);
        async move {
            ops::set_enabled_at(&s.places, &no_cli(), engine, Target::InProject { project: p, key: &key }, false, |_| None).await
        }
    };
    assert_eq!(at("claude-code", "/nowhere/.claude.json:beta".into()).await.unwrap_err(), SwitchFailure::NotFound);
    let cursor_key = item(&ops::context_in(&s.places, "cursor", &p, |_| None).await, "c").key.clone();
    assert_eq!(at("claude-code", cursor_key).await.unwrap_err(), SwitchFailure::WrongEngine);
}

#[tokio::test]
async fn an_item_with_a_project_reason_is_refused_and_nothing_changes() {
    // Repo 2 was never opened by Claude Code: `beta` carries `NotOpenedHereYet` there.
    let s = stage();
    let p = project(&s, 1);
    let key = item(&ops::context_in(&s.places, "claude-code", &p, |_| None).await, "beta").key.clone();
    let before = (tree(&s.places.home), tree(&s.places.backups));
    let out = ops::set_enabled_at(&s.places, &no_cli(), "claude-code", Target::InProject { project: &p, key: &key }, false, |_| None).await;
    assert_eq!(out.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(before, (tree(&s.places.home), tree(&s.places.backups)));
}

/// A reply with its tempdir spelled out and its receipt id taken off.
fn plain(s: &Stage, reply: Result<ops::SwitchReply, SwitchFailure>) -> (Result<String, SwitchFailure>, Option<bool>) {
    let root = s._dir.path().to_string_lossy().into_owned();
    match reply {
        Ok(mut r) => {
            let had = r.receipt_id.take().map(|_| true);
            (Ok(serde_json::to_string(&r).unwrap().replace(&root, "")), had)
        }
        Err(e) => (Err(e), None),
    }
}

#[tokio::test]
async fn the_machine_entry_points_are_the_machine_target() {
    let rich = || {
        let s = stage();
        write(&s.places.home.join(".cursor/mcp.json"), r#"{"mcpServers": {"c": {"command": "echo"}}}"#);
        write(&s.places.home.join(".codex/config.toml"), "[mcp_servers.k]\ncommand = \"echo\"\n");
        write(&s.places.home.join(".gemini/config/mcp_config.json"), r#"{"mcpServers": {"g": {"command": "echo"}}}"#);
        s
    };
    let probe = rich();
    let mut cases = Vec::new();
    for context in ops::contexts_for(&probe.places, |_| None) {
        for index in 0..context.items.len() {
            cases.push((context.engine_id.clone(), index));
        }
    }
    assert!(cases.len() >= 5, "the fixture must carry several engines");
    for (engine, index) in cases {
        for enabled in [false, true] {
            let (a, b) = (rich(), rich());
            let key_a = ops::context_for(&a.places, &engine, |_| None).items[index].key.clone();
            let key_b = ops::context_for(&b.places, &engine, |_| None).items[index].key.clone();
            let old = ops::set_enabled_for(&a.places, &no_cli(), &engine, &key_a, enabled, |_| None).await;
            let new = ops::set_enabled_at(&b.places, &no_cli(), &engine, Target::Machine { key: &key_b }, enabled, |_| None).await;
            assert_eq!(plain(&a, old), plain(&b, new), "{engine} #{index} enabled={enabled}");
            // The fixture's own path sits in `.claude.json`: spell it out.
            let spelled = |s: &Stage| -> Vec<(String, String)> {
                let root = s._dir.path().to_string_lossy().into_owned();
                tree(&s.places.home).into_iter().map(|(n, b)| (n, String::from_utf8(b).unwrap().replace(&root, ""))).collect()
            };
            assert_eq!(spelled(&a), spelled(&b), "{engine} #{index} enabled={enabled}");
        }
    }
}

#[tokio::test]
async fn an_unknown_project_receipt_is_not_undoable() {
    let s = stage();
    let p = project(&s, 0);
    let out = ops::undo_at(&s.places, &no_cli(), "claude-code", Some(&p), "file:nope", |_| None).await;
    assert_eq!(out.unwrap_err(), SwitchFailure::NotUndoable);
}

// --- Claude Code's per-project switch ---------------------------------------

/// A project entry that exists, with a list of another name and a counter Claude rewrites.
fn opened() -> Stage {
    stage_with(|real, _| json!({ real: {"numStartups": 3, "disabledMcpServers": ["gamma"]} }))
}

fn claude_json(s: &Stage) -> Value {
    serde_json::from_str(&fs::read_to_string(s.places.home.join(".claude.json")).unwrap()).unwrap()
}

fn put_claude_json(s: &Stage, value: &Value) {
    write(&s.places.home.join(".claude.json"), &value.to_string());
}

fn list_of(s: &Stage, value: &Value) -> Vec<String> {
    value["projects"][s.real.to_str().unwrap()]["disabledMcpServers"]
        .as_array()
        .map(|a| a.iter().map(|n| n.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

async fn key_in(s: &Stage, p: &KnownProject, name: &str) -> String {
    item(&ops::context_in(&s.places, "claude-code", p, |_| None).await, name).key.clone()
}

async fn off_here(s: &Stage, p: &KnownProject, name: &str) -> Result<ops::SwitchReply, SwitchFailure> {
    let key = key_in(s, p, name).await;
    ops::set_enabled_at(&s.places, &no_cli(), "claude-code", Target::InProject { project: p, key: &key }, false, |_| None).await
}

#[tokio::test]
async fn claude_off_in_this_repo_writes_one_list() {
    let s = opened();
    let p = project(&s, 0);
    let before = claude_json(&s);
    assert_eq!(item(&ops::context_in(&s.places, "claude-code", &p, |_| None).await, "beta").read_only, None);
    let reply = off_here(&s, &p, "beta").await.expect("switched");
    assert!(reply.receipt_id.as_deref().unwrap().starts_with("file:"));
    assert!(reply.undoable);
    assert_eq!(item(&reply.context, "beta").state, ItemState::Off);
    let mut expected = before;
    expected["projects"][s.real.to_str().unwrap()]["disabledMcpServers"] = json!(["gamma", "beta"]);
    assert_eq!(claude_json(&s), expected);
    assert_eq!(item(&ops::context_for(&s.places, "claude-code", |_| None), "beta").state, ItemState::On);
    let whats: Vec<String> = tauri_app_lib::mcp::switch::apply::latest_receipts(&s.places.backups).into_iter().map(|r| r.what).collect();
    assert_eq!(whats, ["claude-code · beta · off · in project"]);
    // Already so: no receipt.
    let again = off_here(&s, &p, "beta").await.expect("already off");
    assert_eq!((again.receipt_id, again.undoable), (None, false));
}

#[tokio::test]
async fn claude_never_opened_here_is_refused() {
    let s = opened();
    let p = project(&s, 1);
    let ctx = ops::context_in(&s.places, "claude-code", &p, |_| None).await;
    assert_eq!(item(&ctx, "beta").read_only, Some(ReadOnlyReason::NotOpenedHereYet));
    let before = fs::read(s.places.home.join(".claude.json")).unwrap();
    assert_eq!(off_here(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read(s.places.home.join(".claude.json")).unwrap(), before);
}

#[tokio::test]
async fn claude_undo_survives_claudes_own_rewrites() {
    let s = opened();
    let p = project(&s, 0);
    let receipt = off_here(&s, &p, "beta").await.unwrap().receipt_id.unwrap();
    let mut now = claude_json(&s);
    now["numStartups"] = json!(8);
    now["projects"]["/elsewhere"] = json!({"allowedTools": []});
    now["projects"][s.real.to_str().unwrap()]["numStartups"] = json!(9);
    put_claude_json(&s, &now);
    let undone = ops::undo_at(&s.places, &no_cli(), "claude-code", Some(&p), &receipt, |_| None).await.expect("undone");
    let after = claude_json(&s);
    assert_eq!(list_of(&s, &after), ["gamma"]);
    assert_eq!((&after["numStartups"], &after["projects"]["/elsewhere"]), (&json!(8), &json!({"allowedTools": []})));
    assert_eq!(after["projects"][s.real.to_str().unwrap()]["numStartups"], json!(9));
    assert_eq!(item(&undone.context, "beta").state, ItemState::On);
    let redo = ops::undo_at(&s.places, &no_cli(), "claude-code", Some(&p), &undone.receipt_id.unwrap(), |_| None).await.expect("redone");
    assert_eq!(list_of(&s, &claude_json(&s)), ["gamma", "beta"]);
    assert_eq!(item(&redo.context, "beta").state, ItemState::Off);
}

#[tokio::test]
async fn a_claude_write_raced_by_claude_writes_nothing() {
    let s = opened();
    let p = project(&s, 0);
    let key = key_in(&s, &p, "beta").await;
    let racer = {
        let mut v = claude_json(&s);
        v["numStartups"] = json!(99);
        v.to_string()
    };
    let path = s.places.home.join(".claude.json");
    let hook = || fs::write(&path, &racer).unwrap();
    let out = ops::set_enabled_at_with(
        &s.places, &no_cli(), "claude-code", Target::InProject { project: &p, key: &key }, false, |_| None,
        ops::Seams { before_write: &hook },
    )
    .await;
    assert_eq!(out.unwrap_err(), SwitchFailure::ChangedSinceRead);
    assert_eq!(fs::read_to_string(&path).unwrap(), racer);
    assert!(tauri_app_lib::mcp::switch::apply::latest_receipts(&s.places.backups).is_empty());
}

#[tokio::test]
async fn a_claude_key_receipt_undoes_with_no_project() {
    let s = opened();
    let p = project(&s, 0);
    let receipt = off_here(&s, &p, "beta").await.unwrap().receipt_id.unwrap();
    ops::undo_for(&s.places, &no_cli(), "claude-code", &receipt, |_| None).await.expect("undone");
    assert_eq!(list_of(&s, &claude_json(&s)), ["gamma"]);
}

#[test]
fn claude_with_no_claude_json_is_not_opened_here_yet() {
    // A user-scope item is read from `.claude.json`, so none can exist without
    // it: discover with the file, then read the lists from a path that is gone.
    use tauri_app_lib::mcp::discover::discover_machine_at;
    use tauri_app_lib::mcp::switch::context::{engine_context_in, ProjectSeen};
    let s = opened();
    let machine = discover_machine_at(&s.places.home, &s.places.system);
    let none = tauri_app_lib::mcp::discover::DiscoveryResult::default();
    let real = s.real.to_str().unwrap();
    let read = |path: &str| fs::read_to_string(path).ok();
    let context_of = |claude_json: &str| {
        let project = ProjectSeen { real_path: real, discovered: &none, claude_json, trusted_by: &[], refused_files: &[] };
        engine_context_in("claude-code", &machine, &project, &[], None, read, |_| None)
    };
    let gone = s._dir.path().join("gone.json");
    let ctx = context_of(gone.to_str().unwrap());
    assert_eq!(item(&ctx, "beta").read_only, Some(ReadOnlyReason::NotOpenedHereYet));
    // A file that is there and does not parse is another finding.
    let broken = s._dir.path().join("broken.json");
    fs::write(&broken, "{not json").unwrap();
    assert_eq!(item(&context_of(broken.to_str().unwrap()), "beta").read_only, Some(ReadOnlyReason::FileUnparseable));
}

#[test]
fn claude_json_is_read_once_per_context() {
    use std::cell::Cell;
    use tauri_app_lib::mcp::discover::{discover_machine_at, DiscoveryResult};
    use tauri_app_lib::mcp::switch::context::{engine_context_in, ProjectSeen};
    // Two user items and one local item all need the file's lists.
    let s = stage_with(|real, _| json!({ real: {"mcpServers": {"loc": {"command": "echo"}}} }));
    let machine = discover_machine_at(&s.places.home, &s.places.system);
    let none = DiscoveryResult::default();
    let path = s.places.home.join(".claude.json").to_string_lossy().into_owned();
    let reads = Cell::new(0);
    let read = |p: &str| {
        if p == path {
            reads.set(reads.get() + 1);
        }
        fs::read_to_string(p).ok()
    };
    let project = ProjectSeen {
        real_path: s.real.to_str().unwrap(), discovered: &none, claude_json: &path, trusted_by: &[], refused_files: &[],
    };
    let ctx = engine_context_in("claude-code", &machine, &project, &[], None, read, |_| None);
    assert!(ctx.items.len() >= 3, "the fixture must carry several Claude items");
    assert_eq!(reads.get(), 1);
}

#[tokio::test]
async fn a_local_server_named_in_the_list_reads_off() {
    let s = stage_with(|real, _| {
        json!({ real: {"mcpServers": {"loc": {"command": "echo"}}, "disabledMcpServers": ["loc"]} })
    });
    let p = project(&s, 0);
    let here = ops::context_in(&s.places, "claude-code", &p, |_| None).await;
    let loc = item(&here, "loc");
    assert_eq!((loc.tier.as_str(), loc.state), ("local", ItemState::Off));
    assert_eq!(loc.read_only, Some(ReadOnlyReason::PerProjectComesNext));
}

#[tokio::test]
async fn a_user_and_a_local_server_of_one_name_switch_through_the_user_one() {
    let s = opened();
    let real = s.real.to_str().unwrap().to_string();
    let mut body = claude_json(&s);
    body["mcpServers"]["loc"] = json!({"command": "echo"});
    body["projects"][&real]["mcpServers"] = json!({"loc": {"command": "echo"}});
    put_claude_json(&s, &body);
    let p = project(&s, 0);
    let reply = off_here(&s, &p, "loc").await.expect("the user item switches");
    assert!(reply.receipt_id.is_some());
    assert_eq!(list_of(&s, &claude_json(&s)), ["gamma", "loc"]);
}

// --- The two pure editors: Codex and Gemini project overrides --------------

// --- Codex's per-project switch ----------------------------------------------

/// `alpha` and `beta` on the machine, and the repo trusted or not.
fn codex_stage(trusted: bool) -> Stage {
    let s = stage();
    let trust = if trusted { format!("\n[projects.\"{}\"]\ntrust_level = \"trusted\"\n", s.real.display()) } else { String::new() };
    let machine = format!("[mcp_servers.alpha]\ncommand = \"echo\"\n\n[mcp_servers.beta]\ncommand = \"echo\"\n{trust}");
    write(&s.places.home.join(".codex/config.toml"), &machine);
    s
}

fn codex_file(s: &Stage) -> PathBuf {
    s.real.join(".codex/config.toml")
}

async fn codex_ctx(s: &Stage, p: &KnownProject) -> EngineContext {
    ops::context_in(&s.places, "codex", p, |_| None).await
}

async fn codex_off(s: &Stage, p: &KnownProject, name: &str) -> Result<ops::SwitchReply, SwitchFailure> {
    let key = item(&codex_ctx(s, p).await, name).key.clone();
    ops::set_enabled_at(&s.places, &no_cli(), "codex", Target::InProject { project: p, key: &key }, false, |_| None).await
}

async fn undo_here(s: &Stage, p: &KnownProject, receipt: &str) -> Result<ops::SwitchReply, SwitchFailure> {
    ops::undo_at(&s.places, &no_cli(), "codex", Some(p), receipt, |_| None).await
}

/// `git`, found the way production finds it. A machine with none fails the
/// test: a skipped one reads green and asserts nothing.
async fn git_binary() -> PathBuf {
    let path = tauri_app_lib::engine_status::resolve::search_path().await;
    tauri_app_lib::engine_status::resolve::resolve_in("git", &path)
        .expect("these tests need git on the search path; install it rather than skip them")
}

fn git(binary: &Path, dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new(binary)
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .expect("git ran")
        .success();
    assert!(ok, "git {args:?} failed");
}

#[tokio::test]
async fn codex_off_in_this_repo_writes_a_stub() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    let before = codex_ctx(&s, &p).await;
    assert_eq!((item(&before, "beta").read_only, item(&before, "beta").state), (None, ItemState::On));
    let reply = codex_off(&s, &p, "beta").await.expect("switched");
    assert_eq!(fs::read_to_string(codex_file(&s)).unwrap(), "[mcp_servers.beta]\nenabled = false\n");
    assert_eq!(item(&reply.context, "beta").state, ItemState::Off);
    assert_eq!(item(&reply.context, "alpha").state, ItemState::On);
    assert_eq!(item(&ops::context_for(&s.places, "codex", |_| None), "beta").state, ItemState::On);
    let receipt = reply.receipt_id.unwrap();
    assert!(receipt.starts_with("file:"));
    let whats: Vec<String> = tauri_app_lib::mcp::switch::apply::latest_receipts(&s.places.backups).into_iter().map(|r| r.what).collect();
    assert_eq!(whats, ["codex · beta · off · in project"]);
    // Without its project, the receipt is not reachable.
    let blind = ops::undo_for(&s.places, &no_cli(), "codex", &receipt, |_| None).await;
    assert_eq!(blind.unwrap_err(), SwitchFailure::NotUndoable);
    let undone = undo_here(&s, &p, &receipt).await.expect("undone");
    assert!(!codex_file(&s).exists());
    assert!(s.real.join(".codex").is_dir(), "the folder is left");
    assert_eq!(item(&undone.context, "beta").state, ItemState::On);
}

#[tokio::test]
async fn codex_untrusted_needs_trust() {
    let s = codex_stage(false);
    let p = project(&s, 0);
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::NeedsTrust));
    assert_eq!(codex_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert!(!s.real.join(".codex").exists());
}

#[tokio::test]
async fn a_tracked_project_file_is_never_written() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    // No .git at all: the file is untracked and git is never asked.
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, None);
    let binary = git_binary().await;
    git(&binary, &s.real, &["init", "-q"]);
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, None, "a repo, and no file yet");
    let original = "[mcp_servers.gamma]\ncommand = \"echo\"\n";
    write(&codex_file(&s), original);
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, None, "the file is there and untracked");
    git(&binary, &s.real, &["add", ".codex/config.toml"]);
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    let before = tree(&s.places.backups);
    assert_eq!(codex_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read_to_string(codex_file(&s)).unwrap(), original);
    assert_eq!(tree(&s.places.backups), before);
}

#[tokio::test]
async fn codex_project_declared_items_switch_in_their_project() {
    let s = codex_stage(true);
    let original = "[mcp_servers.gamma]\ncommand = \"echo\"\n";
    write(&codex_file(&s), original);
    let p = project(&s, 0);
    let gamma = item(&codex_ctx(&s, &p).await, "gamma").clone();
    assert_eq!((gamma.tier.as_str(), gamma.read_only, gamma.state), ("project", None, ItemState::On));
    let reply = codex_off(&s, &p, "gamma").await.expect("switched");
    let doc: toml::Value = fs::read_to_string(codex_file(&s)).unwrap().parse().unwrap();
    assert_eq!(doc["mcp_servers"]["gamma"]["command"].as_str(), Some("echo"));
    assert_eq!(doc["mcp_servers"]["gamma"]["enabled"].as_bool(), Some(false));
    assert_eq!(item(&reply.context, "gamma").state, ItemState::Off);
    assert_eq!(item(&reply.context, "gamma").read_only, None, "off by the repo's own flag is not off everywhere");
    undo_here(&s, &p, &reply.receipt_id.unwrap()).await.expect("undone");
    assert_eq!(fs::read_to_string(codex_file(&s)).unwrap(), original);
}

#[tokio::test]
async fn a_symlinked_codex_folder_is_never_written() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    let elsewhere = s.real.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, s.real.join(".codex")).unwrap();
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    assert_eq!(codex_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert!(tree(&elsewhere).is_empty(), "nothing lands behind the link");
}

#[tokio::test]
async fn a_project_that_is_the_home_folder_never_writes_the_machine_file() {
    let s = codex_stage(true);
    let home = fs::canonicalize(&s.places.home).unwrap();
    let spelled = home.to_str().unwrap().to_string();
    let machine = home.join(".codex/config.toml");
    let trusted = format!("{}\n[projects.\"{spelled}\"]\ntrust_level = \"trusted\"\n", fs::read_to_string(&machine).unwrap());
    write(&machine, &trusted);
    let p = KnownProject::among(&spelled, &[spelled.clone()]).expect("a known root");
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    assert_eq!(codex_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read_to_string(&machine).unwrap(), trusted);
}

#[tokio::test]
async fn a_git_that_cannot_answer_refuses_the_file() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    write(&s.real.join(".git"), "gitdir: /nonexistent/hanger-test\n");
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    assert_eq!(codex_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert!(!codex_file(&s).exists());
}

#[tokio::test]
async fn a_dangling_git_link_is_not_no_git() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    std::os::unix::fs::symlink("/nonexistent/hanger-test", s.real.join(".git")).unwrap();
    assert_eq!(item(&codex_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
}

#[tokio::test]
async fn no_git_binary_refuses_every_file() {
    let s = codex_stage(true);
    std::fs::create_dir(s.real.join(".git")).unwrap();
    let files = vec![codex_file(&s)];
    let refused = tauri_app_lib::mcp::switch::project::refused_files_with(&s.real, &files, None, "").await;
    assert_eq!(refused, files);
}

#[tokio::test]
async fn a_git_that_does_not_answer_in_time_refuses_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let s = codex_stage(true);
    std::fs::create_dir(s.real.join(".git")).unwrap();
    let slow = s.real.parent().unwrap().join("slow-git");
    write(&slow, "#!/bin/sh\nexec sleep 30\n");
    fs::set_permissions(&slow, fs::Permissions::from_mode(0o755)).unwrap();
    let files = vec![codex_file(&s)];
    let path = tauri_app_lib::engine_status::resolve::search_path().await;
    let refused = tauri_app_lib::mcp::switch::project::refused_files_with(&s.real, &files, Some(&slow), &path).await;
    assert_eq!(refused, files);
}

#[tokio::test]
async fn an_inherited_git_index_does_not_hide_a_tracked_file() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    let binary = git_binary().await;
    git(&binary, &s.real, &["init", "-q"]);
    write(&codex_file(&s), "[mcp_servers.gamma]\ncommand = \"echo\"\n");
    git(&binary, &s.real, &["add", ".codex/config.toml"]);
    let empty = s.real.parent().unwrap().join("empty-index");
    std::env::set_var("GIT_INDEX_FILE", &empty);
    let seen = item(&codex_ctx(&s, &p).await, "beta").read_only;
    std::env::remove_var("GIT_INDEX_FILE");
    assert_eq!(seen, Some(ReadOnlyReason::RepoFileTracked));
}

#[tokio::test]
async fn a_project_undo_of_a_file_git_now_tracks_is_refused() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    let binary = git_binary().await;
    git(&binary, &s.real, &["init", "-q"]);
    let receipt = codex_off(&s, &p, "beta").await.expect("switched").receipt_id.unwrap();
    git(&binary, &s.real, &["add", ".codex/config.toml"]);
    let written = fs::read(codex_file(&s)).unwrap();
    assert_eq!(undo_here(&s, &p, &receipt).await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read(codex_file(&s)).unwrap(), written);
}

#[tokio::test]
async fn a_project_value_wins_over_a_machine_off() {
    let s = codex_stage(true);
    let machine = fs::read_to_string(s.places.home.join(".codex/config.toml")).unwrap();
    write(&s.places.home.join(".codex/config.toml"), &machine.replacen("[mcp_servers.beta]\n", "[mcp_servers.beta]\nenabled = false\n", 1));
    let p = project(&s, 0);
    // The machine says off, and with no project value that is final.
    let alone = item(&codex_ctx(&s, &p).await, "beta").clone();
    assert_eq!((alone.state, alone.read_only), (ItemState::Off, Some(ReadOnlyReason::OffEverywhere)));
    write(&codex_file(&s), "[mcp_servers.beta]\nenabled = true\n");
    let here = item(&codex_ctx(&s, &p).await, "beta").clone();
    assert_eq!((here.state, here.read_only), (ItemState::On, None));
    codex_off(&s, &p, "beta").await.expect("off in this repo");
    assert_eq!(fs::read_to_string(codex_file(&s)).unwrap(), "[mcp_servers.beta]\nenabled = false\n");
}

#[tokio::test]
async fn a_codex_project_undo_refuses_a_file_that_moved() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    let receipt = codex_off(&s, &p, "beta").await.unwrap().receipt_id.unwrap();
    let mut moved = fs::read_to_string(codex_file(&s)).unwrap();
    moved.push_str("model = \"x\"\n");
    write(&codex_file(&s), &moved);
    assert_eq!(undo_here(&s, &p, &receipt).await.unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(fs::read_to_string(codex_file(&s)).unwrap(), moved);
}

#[tokio::test]
async fn a_codex_project_file_with_inline_servers_is_refused_untouched() {
    let s = codex_stage(true);
    let original = "mcp_servers = { zeta = { command = \"echo\" } }\n";
    write(&codex_file(&s), original);
    let p = project(&s, 0);
    let before = tree(&s.places.backups);
    assert_eq!(codex_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read_to_string(codex_file(&s)).unwrap(), original);
    assert_eq!(tree(&s.places.backups), before);
}

#[tokio::test]
async fn an_engine_with_no_project_row_is_refused_in_a_project() {
    let s = stage();
    write(&s.places.home.join(".cursor/mcp.json"), r#"{"mcpServers": {"c": {"command": "echo"}}}"#);
    let p = project(&s, 0);
    let key = item(&ops::context_in(&s.places, "cursor", &p, |_| None).await, "c").key.clone();
    let before = (tree(&s.places.home), tree(&s.places.backups));
    let out = ops::set_enabled_at(&s.places, &no_cli(), "cursor", Target::InProject { project: &p, key: &key }, false, |_| None).await;
    assert_eq!(out.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(before, (tree(&s.places.home), tree(&s.places.backups)));
}

// --- Gemini CLI's per-project switch -----------------------------------------

/// `alpha` and `beta` declared in the user's settings, and the repo trusted or not.
fn gemini_stage(trusted: bool) -> Stage {
    let s = stage();
    write(
        &s.places.home.join(".gemini/settings.json"),
        r#"{"mcpServers": {"alpha": {"command": "echo"}, "beta": {"command": "echo"}}}"#,
    );
    if trusted {
        write(
            &s.places.home.join(".gemini/trustedFolders.json"),
            &json!({ s.real.to_str().unwrap(): "TRUST_FOLDER" }).to_string(),
        );
    }
    s
}

fn gemini_file(s: &Stage) -> PathBuf {
    s.real.join(".gemini/settings.json")
}

async fn gemini_ctx(s: &Stage, p: &KnownProject) -> EngineContext {
    ops::context_in(&s.places, "gemini", p, |_| None).await
}

async fn gemini_set(s: &Stage, p: &KnownProject, name: &str, enabled: bool) -> Result<ops::SwitchReply, SwitchFailure> {
    let key = item(&gemini_ctx(s, p).await, name).key.clone();
    ops::set_enabled_at(&s.places, &no_cli(), "gemini", Target::InProject { project: p, key: &key }, enabled, |_| None).await
}

async fn gemini_off(s: &Stage, p: &KnownProject, name: &str) -> Result<ops::SwitchReply, SwitchFailure> {
    gemini_set(s, p, name, false).await
}

fn excluded_in(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[tokio::test]
async fn gemini_off_in_this_repo_excludes_the_name() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    let before = gemini_ctx(&s, &p).await;
    assert_eq!((item(&before, "beta").read_only, item(&before, "beta").state), (None, ItemState::On));
    let machine = tree(&s.places.home);
    let reply = gemini_off(&s, &p, "beta").await.expect("switched");
    assert_eq!(excluded_in(&gemini_file(&s)), json!({"mcp": {"excluded": ["beta"]}}));
    assert_eq!(item(&reply.context, "beta").state, ItemState::Off);
    assert_eq!(item(&reply.context, "beta").read_only, None);
    assert_eq!(item(&reply.context, "alpha").state, ItemState::On);
    assert_eq!(item(&ops::context_for(&s.places, "gemini", |_| None), "beta").state, ItemState::On);
    assert_eq!(tree(&s.places.home), machine, "the machine's files, state file included, are untouched");
    assert!(!s.places.home.join(".gemini/mcp-server-enablement.json").exists());
    let receipt = reply.receipt_id.unwrap();
    assert!(receipt.starts_with("file:"));
    let whats: Vec<String> = tauri_app_lib::mcp::switch::apply::latest_receipts(&s.places.backups).into_iter().map(|r| r.what).collect();
    assert_eq!(whats, ["gemini · beta · off · in project"]);
    let blind = ops::undo_for(&s.places, &no_cli(), "gemini", &receipt, |_| None).await;
    assert_eq!(blind.unwrap_err(), SwitchFailure::NotUndoable);
    let undone = ops::undo_at(&s.places, &no_cli(), "gemini", Some(&p), &receipt, |_| None).await.expect("undone");
    assert!(!gemini_file(&s).exists());
    assert_eq!(item(&undone.context, "beta").state, ItemState::On);
}

#[test]
fn gemini_trust_follows_its_prefix_rules() {
    use tauri_app_lib::mcp::switch::project::gemini_trusts;
    let real = Path::new("/w/repo");
    let trusts = |folders: Value| gemini_trusts(Some(&folders.to_string()), real);
    assert!(trusts(json!({"/w/repo": "TRUST_FOLDER"})));
    assert!(trusts(json!({"/w": "TRUST_FOLDER"})), "a trusted folder covers what is below it");
    assert!(trusts(json!({"/w/repo/sub": "TRUST_PARENT"})), "TRUST_PARENT trusts the entry's parent");
    assert!(!trusts(json!({"/w/repo/sub": "TRUST_FOLDER"})), "a folder below does not cover this one");
    assert!(!trusts(json!({"/w/repo": "DO_NOT_TRUST"})));
    assert!(!trusts(json!({"/w": "TRUST_FOLDER", "/w/repo": "DO_NOT_TRUST"})), "the longer prefix wins");
    assert!(trusts(json!({"/w": "DO_NOT_TRUST", "/w/repo": "TRUST_FOLDER"})), "the longer prefix wins, trust too");
    assert!(!trusts(json!({"/w/rep": "TRUST_FOLDER", "/w/repo2": "TRUST_FOLDER"})), "components, not string prefixes");
    assert!(!gemini_trusts(Some(&json!({"/w/re": "TRUST_FOLDER"}).to_string()), Path::new("/w/repo")));
    assert!(!trusts(json!({"/w/repo": "TRUST_EVERYTHING"})));
    assert!(!gemini_trusts(None, real), "no file is untrusted");
    assert!(!gemini_trusts(Some("{\"/w/repo\": "), real), "an unreadable file is untrusted");
    assert!(!gemini_trusts(Some("[]"), real));
}

/// codex-cli 0.172.0 resolves the working directory physically, so a trust key spelled another way (`/tmp/..`
/// for a repository whose real path is `/private/tmp/..`) is not honoured: `live_a4_trust_codex`,
/// `repo-trusted-other-spelling`, 2026-12-02.
#[test]
fn codex_trusts_only_the_real_path_not_another_spelling() {
    use tauri_app_lib::mcp::switch::project::codex_trusts;
    let real = Path::new("/private/tmp/repo");
    let key = |path: &str| format!("[projects.\"{path}\"]\ntrust_level = \"trusted\"\n");
    assert!(codex_trusts(Some(&key("/private/tmp/repo")), real, "/tmp/repo"), "the real path is honoured");
    assert!(!codex_trusts(Some(&key("/tmp/repo")), real, "/tmp/repo"), "another spelling of the path is not");
    assert!(!codex_trusts(Some(&key("/private/tmp")), real, "/tmp/repo"), "a trusted parent is not");
    assert!(!codex_trusts(None, real, "/tmp/repo"), "no file is untrusted");
}

#[tokio::test]
async fn gemini_in_an_untrusted_folder_reads_needs_trust_not_on() {
    let s = gemini_stage(false);
    let p = project(&s, 0);
    let ctx = gemini_ctx(&s, &p).await;
    for name in ["alpha", "beta"] {
        let it = item(&ctx, name);
        assert_eq!((it.state, it.read_only), (ItemState::Off, Some(ReadOnlyReason::NeedsTrust)), "{name}");
    }
    assert_eq!(item(&ops::context_for(&s.places, "gemini", |_| None), "beta").state, ItemState::On);
    let before = tree(&s.places.backups);
    assert_eq!(gemini_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert!(!s.real.join(".gemini").exists());
    assert_eq!(tree(&s.places.backups), before);
}

#[tokio::test]
async fn gemini_off_by_state_file_is_off_everywhere() {
    let s = gemini_stage(true);
    write(&s.places.home.join(".gemini/mcp-server-enablement.json"), r#"{"beta": {"enabled": false}}"#);
    let p = project(&s, 0);
    let it = item(&gemini_ctx(&s, &p).await, "beta").clone();
    assert_eq!((it.state, it.read_only), (ItemState::Off, Some(ReadOnlyReason::OffEverywhere)));
}

#[tokio::test]
async fn gemini_tracked_settings_are_never_written() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    let binary = git_binary().await;
    git(&binary, &s.real, &["init", "-q"]);
    assert_eq!(item(&gemini_ctx(&s, &p).await, "beta").read_only, None, "a repo, and no file yet");
    let original = "{\"mcp\": {\"excluded\": [\"gamma\"]}}";
    write(&gemini_file(&s), original);
    assert_eq!(item(&gemini_ctx(&s, &p).await, "beta").read_only, None, "the file is there and untracked");
    git(&binary, &s.real, &["add", ".gemini/settings.json"]);
    assert_eq!(item(&gemini_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    let before = tree(&s.places.backups);
    assert_eq!(gemini_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read_to_string(gemini_file(&s)).unwrap(), original);
    assert_eq!(tree(&s.places.backups), before);
}

#[tokio::test]
async fn a_gemini_project_undo_of_a_file_git_now_tracks_is_refused() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    let binary = git_binary().await;
    git(&binary, &s.real, &["init", "-q"]);
    let receipt = gemini_off(&s, &p, "beta").await.expect("switched").receipt_id.unwrap();
    git(&binary, &s.real, &["add", ".gemini/settings.json"]);
    let written = fs::read(gemini_file(&s)).unwrap();
    let out = ops::undo_at(&s.places, &no_cli(), "gemini", Some(&p), &receipt, |_| None).await;
    assert_eq!(out.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read(gemini_file(&s)).unwrap(), written);
}

#[tokio::test]
async fn a_symlinked_gemini_folder_is_never_written() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    let elsewhere = s.real.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, s.real.join(".gemini")).unwrap();
    assert_eq!(item(&gemini_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    assert_eq!(gemini_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert!(tree(&elsewhere).is_empty(), "nothing lands behind the link");
}

#[tokio::test]
async fn a_project_that_is_the_home_folder_never_writes_gemini_settings() {
    let s = gemini_stage(false);
    let home = fs::canonicalize(&s.places.home).unwrap();
    let spelled = home.to_str().unwrap().to_string();
    write(&home.join(".gemini/trustedFolders.json"), &json!({ spelled.clone(): "TRUST_FOLDER" }).to_string());
    let machine = home.join(".gemini/settings.json");
    let original = fs::read_to_string(&machine).unwrap();
    let p = KnownProject::among(&spelled, &[spelled.clone()]).expect("a known root");
    assert_eq!(item(&gemini_ctx(&s, &p).await, "beta").read_only, Some(ReadOnlyReason::RepoFileTracked));
    assert_eq!(gemini_off(&s, &p, "beta").await.unwrap_err(), SwitchFailure::ReadOnly);
    assert_eq!(fs::read_to_string(&machine).unwrap(), original);
}

#[tokio::test]
async fn gemini_back_on_removes_only_hanger_s_name() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    write(&gemini_file(&s), "{\"ui\": {\"theme\": \"x\"}, \"mcp\": {\"excluded\": [\"gamma\"]}}");
    gemini_off(&s, &p, "beta").await.expect("off");
    assert_eq!(excluded_in(&gemini_file(&s))["mcp"]["excluded"], json!(["gamma", "beta"]));
    let reply = gemini_set(&s, &p, "beta", true).await.expect("back on");
    let after = excluded_in(&gemini_file(&s));
    assert_eq!(after, json!({"ui": {"theme": "x"}, "mcp": {"excluded": ["gamma"]}}));
    assert_eq!(item(&reply.context, "beta").state, ItemState::On);
    assert!(reply.receipt_id.is_some());
}

#[tokio::test]
async fn gemini_back_on_in_a_file_hanger_created_leaves_an_empty_object() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    gemini_off(&s, &p, "beta").await.expect("off");
    let reply = gemini_set(&s, &p, "beta", true).await.expect("back on");
    // A pure editor cannot tell Hanger's file from the user's `{}`, so the file stays.
    assert_eq!(fs::read_to_string(gemini_file(&s)).unwrap(), "{}");
    assert_eq!(item(&reply.context, "beta").state, ItemState::On);
}

#[tokio::test]
async fn gemini_on_with_no_project_file_writes_nothing() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    let before = (tree(&s.places.home), tree(&s.places.backups));
    let reply = gemini_set(&s, &p, "beta", true).await.expect("already so");
    assert_eq!(reply.receipt_id, None);
    assert!(!s.real.join(".gemini").exists(), "no folder, no file");
    assert_eq!(before, (tree(&s.places.home), tree(&s.places.backups)));
}

#[tokio::test]
async fn a_repeat_codex_off_in_a_project_writes_nothing() {
    let s = codex_stage(true);
    let p = project(&s, 0);
    codex_off(&s, &p, "beta").await.expect("off");
    let before = (fs::read(codex_file(&s)).unwrap(), tree(&s.places.backups));
    let reply = codex_off(&s, &p, "beta").await.expect("already so");
    assert_eq!(reply.receipt_id, None);
    assert_eq!(before, (fs::read(codex_file(&s)).unwrap(), tree(&s.places.backups)));
}

#[tokio::test]
async fn a_gemini_on_where_nothing_is_excluded_writes_nothing() {
    let s = gemini_stage(true);
    let p = project(&s, 0);
    write(&gemini_file(&s), "{\"mcp\": {\"excluded\": [\"gamma\"]}}");
    let before = (fs::read(gemini_file(&s)).unwrap(), tree(&s.places.backups));
    let reply = gemini_set(&s, &p, "beta", true).await.expect("already so");
    assert_eq!(reply.receipt_id, None);
    assert_eq!(before, (fs::read(gemini_file(&s)).unwrap(), tree(&s.places.backups)));
}

mod editors {
    use tauri_app_lib::mcp::switch::edit::{codex_project, gemini_project, EditError};

    /// Names that need quoting as a TOML key and as a JSON string.
    const AWKWARD: [&str; 3] = ["a.b", "x \"y\"", "café"];

    #[test]
    fn codex_stub_off_then_on_gives_the_bytes_back() {
        let off = codex_project::set_override(Some("# mine\n"), "beta", true).unwrap();
        assert_eq!(off, "# mine\n\n[mcp_servers.beta]\nenabled = false\n");
        assert_eq!(codex_project::set_override(Some(&off), "beta", false).unwrap(), "# mine\n");

        let created = codex_project::set_override(None, "beta", true).unwrap();
        assert_eq!(created, "[mcp_servers.beta]\nenabled = false\n");
        assert_eq!(codex_project::set_override(Some(&created), "beta", false).unwrap(), "");
    }

    #[test]
    fn codex_stub_round_trips_without_a_trailing_newline() {
        let off = codex_project::set_override(Some("x = 1"), "beta", true).unwrap();
        assert_eq!(codex_project::set_override(Some(&off), "beta", false).unwrap(), "x = 1");
    }

    #[test]
    fn codex_inline_mcp_servers_is_unsupported() {
        for body in ["mcp_servers = { zeta = { command = \"echo\" } }\n", "mcp_servers = { beta = { command = \"echo\" } }\n"] {
            assert_eq!(codex_project::set_override(Some(body), "beta", true), Err(EditError::UnsupportedDialect), "{body}");
        }
    }

    #[test]
    fn codex_override_on_a_declared_table_sets_its_flag() {
        let input = "[mcp_servers.beta]\ncommand = \"echo\"\n";
        let off = codex_project::set_override(Some(input), "beta", true).unwrap();
        let doc: toml::Value = off.parse().unwrap();
        assert_eq!(doc["mcp_servers"]["beta"]["command"].as_str(), Some("echo"));
        assert_eq!(doc["mcp_servers"]["beta"]["enabled"].as_bool(), Some(false));
        assert_eq!(codex_project::override_of(Some(&off), "beta"), Ok(Some(false)));
        // On removes only the flag, so the declaration comes back whole.
        assert_eq!(codex_project::set_override(Some(&off), "beta", false).unwrap(), input);
    }

    #[test]
    fn codex_readers_say_absent_or_refuse() {
        assert_eq!(codex_project::override_of(None, "beta"), Ok(None));
        assert_eq!(codex_project::override_of(Some("# x\n"), "beta"), Ok(None));
        assert!(matches!(
            codex_project::override_of(Some("[mcp_servers.beta\n"), "beta"),
            Err(EditError::Unparseable(_))
        ));
    }

    #[test]
    fn gemini_excluded_keeps_other_settings() {
        let input = "{\"ui\": {\"theme\": \"x\"}, // c\n \"mcp\": {\"allowed\": [\"a\"]}}";
        let off = gemini_project::set_excluded(Some(input), "beta", true).unwrap();
        let json: serde_json::Value = serde_json::from_str(&strip_comment(&off)).unwrap();
        assert_eq!(json["mcp"]["excluded"], serde_json::json!(["beta"]));
        assert_eq!(json["mcp"]["allowed"], serde_json::json!(["a"]));
        assert_eq!(json["ui"]["theme"], "x");
        assert!(off.contains("// c\n"), "the comment survives: {off}");
        assert_eq!(gemini_project::is_excluded(Some(&off), "beta"), Ok(true));
        assert_eq!(gemini_project::is_excluded(Some(&off), "alpha"), Ok(false));
        assert_eq!(gemini_project::set_excluded(Some(&off), "beta", false).unwrap(), input);
    }

    #[test]
    fn gemini_creates_the_file_and_leaves_an_empty_object_back() {
        let created = gemini_project::set_excluded(None, "beta", true).unwrap();
        let json: serde_json::Value = serde_json::from_str(&created).unwrap();
        assert_eq!(json, serde_json::json!({"mcp": {"excluded": ["beta"]}}));
        assert_eq!(gemini_project::set_excluded(Some(&created), "beta", false).unwrap(), "{}");
        assert_eq!(gemini_project::is_excluded(None, "beta"), Ok(false));
        assert!(matches!(
            gemini_project::is_excluded(Some("{\"mcp\": "), "beta"),
            Err(EditError::Unparseable(_))
        ));
    }

    #[test]
    fn gemini_a_users_empty_object_round_trips() {
        let off = gemini_project::set_excluded(Some("{}"), "beta", true).unwrap();
        assert_eq!(gemini_project::set_excluded(Some(&off), "beta", false).unwrap(), "{}");
    }

    #[test]
    fn gemini_second_name_joins_the_list_and_leaves_with_it() {
        let one = gemini_project::set_excluded(Some("{\"mcp\": {\"excluded\": [\"a\"]}}"), "beta", true).unwrap();
        assert_eq!(gemini_project::is_excluded(Some(&one), "a"), Ok(true));
        assert_eq!(gemini_project::is_excluded(Some(&one), "beta"), Ok(true));
        assert_eq!(
            gemini_project::set_excluded(Some(&one), "beta", false).unwrap(),
            "{\"mcp\": {\"excluded\": [\"a\"]}}"
        );
    }

    #[test]
    fn gemini_excluded_handles_duplicates_and_multiline_lists() {
        let multi = "{\n  \"mcp\": {\n    \"excluded\": [\n      \"a\"\n    ]\n  }\n}\n";
        let off = gemini_project::set_excluded(Some(multi), "beta", true).unwrap();
        let json: serde_json::Value = serde_json::from_str(&off).unwrap();
        assert_eq!(json["mcp"]["excluded"], serde_json::json!(["a", "beta"]));
        assert!(off.contains("\n      \"beta\""), "the list keeps its one-per-line layout: {off}");
        assert_eq!(gemini_project::set_excluded(Some(&off), "beta", false).unwrap(), multi);
        let twice = "{\"mcp\": {\"excluded\": [\"beta\", \"a\", \"beta\"]}}";
        let on = gemini_project::set_excluded(Some(twice), "beta", false).unwrap();
        assert_eq!(gemini_project::is_excluded(Some(&on), "beta"), Ok(false), "{on}");
        assert_eq!(gemini_project::is_excluded(Some(&on), "a"), Ok(true), "{on}");
    }

    #[test]
    fn names_that_need_quoting_round_trip() {
        for name in AWKWARD {
            let toml_in = "# mine\n";
            let off = codex_project::set_override(Some(toml_in), name, true).unwrap();
            let doc: toml::Value = off.parse().unwrap();
            assert_eq!(doc["mcp_servers"][name]["enabled"].as_bool(), Some(false), "{name}: {off}");
            assert_eq!(codex_project::override_of(Some(&off), name), Ok(Some(false)), "{name}");
            assert_eq!(codex_project::set_override(Some(&off), name, false).unwrap(), toml_in, "{name}");

            let json_in = "{\"ui\": {}}";
            let off = gemini_project::set_excluded(Some(json_in), name, true).unwrap();
            let json: serde_json::Value = serde_json::from_str(&off).unwrap();
            assert_eq!(json["mcp"]["excluded"], serde_json::json!([name]), "{name}: {off}");
            assert_eq!(gemini_project::is_excluded(Some(&off), name), Ok(true), "{name}");
            assert_eq!(gemini_project::set_excluded(Some(&off), name, false).unwrap(), json_in, "{name}");
        }
    }

    /// A `// ...` line comment cut out, for serde_json. The inputs here carry no `//` in a string.
    fn strip_comment(text: &str) -> String {
        text.lines().map(|l| l.split("//").next().unwrap()).collect::<Vec<_>>().join("\n")
    }
}

#[tokio::test]
async fn a_project_context_says_whether_a_project_row_lets_hanger_add_servers() {
    use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
    use tauri_app_lib::mcp::switch::context;
    let s = stage();
    let p = project(&s, 0);
    // The real table has a Project row for Codex and Gemini only; Claude Code and Antigravity
    // have none, though the machine's context for them says true.
    for (engine, row) in [("claude-code", false), ("codex", true), ("gemini", true), ("antigravity", false)] {
        assert_eq!(ops::context_in(&s.places, engine, &p, |_| None).await.can_add_servers, row, "{engine}");
    }
    // The lookup it uses: a Project row for the engine, and no other tier's.
    let row = |host_id, tier| EntryRow { host_id, tier, file: Some(".codex/config.toml"), env_refs: true, header_refs: true, urls: true, confirmed: "test" };
    let rows = [row("codex", ScopeTier::Project), row("gemini", ScopeTier::Global)];
    assert!(context::can_add_servers_in_with(&rows, "codex"));
    assert!(!context::can_add_servers_in_with(&rows, "gemini"));
    assert!(!context::can_add_servers_in_with(&rows, "claude-code"));
}

#[tokio::test]
async fn an_engine_says_whether_it_can_be_added_to_in_a_repository_whatever_the_repository_holds() {
    use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
    use tauri_app_lib::mcp::switch::context;
    let s = stage();
    let p = project(&s, 0);
    // The same answer in the machine's contexts and in a repository's, items or none: a Project row, or not.
    for (engine, row) in [("claude-code", false), ("codex", true), ("gemini", true), ("antigravity", false)] {
        assert_eq!(ops::context_for(&s.places, engine, |_| None).can_add_servers_in_project, row, "{engine} on the machine");
        assert_eq!(ops::context_in(&s.places, engine, &p, |_| None).await.can_add_servers_in_project, row, "{engine} in the repo");
    }
    // The flag is the Project-row lookup, which asks nothing of what the repository holds.
    let row = EntryRow { host_id: "codex", tier: ScopeTier::Project, file: Some(".codex/config.toml"), env_refs: true, header_refs: true, urls: true, confirmed: "test" };
    assert!(context::can_add_servers_in_with(&[row], "codex"));
    // Codex has no item in this repository, and the machine context is where the form reads it.
    assert!(ops::context_in(&s.places, "codex", &p, |_| None).await.items.is_empty());
}
