//! An engine's MCP servers as one linked repository sees them: the project
//! context. Read-only; nothing here writes a config file.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tauri_app_lib::mcp::switch::context::{ContextItem, EngineContext, ItemState, ReadOnlyReason};
use tauri_app_lib::mcp::switch::ops::{self, SwitchPlaces};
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
    // No PROJECT_SWITCHES row yet, so Claude Code's own items say the same.
    assert_eq!(item(&claude, "alpha").read_only, Some(ReadOnlyReason::NoPerProjectSwitch));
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
    // Task 4's Claude row turns both into `PerProjectComesNext`.
    for name in ["m1", "m2"] {
        assert_eq!(item(&here, name).read_only, Some(ReadOnlyReason::NoPerProjectSwitch));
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
