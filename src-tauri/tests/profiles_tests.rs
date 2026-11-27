//! `profiles`: the machine's switchable servers, saved as a named file of
//! names and booleans.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::mcp::switch::context::{ContextItem, EngineContext, ItemState, ReadOnlyReason};
use tauri_app_lib::mcp::switch::ops::{self, SwitchPlaces};
use tauri_app_lib::profiles::{self, Profile, ProfileError, ProfileServer, ProfileSummary};

const SWITCH_COMMAND: &str = "switch-marker-command";
const SWITCH_ARG: &str = "switch-marker-arg";
const SWITCH_ENV_NAME: &str = "SWITCH_MARKER_SETTING";
const SWITCH_ENV_VALUE: &str = "switch-marker-env-value";
const SWITCH_MARKERS: [&str; 4] = [SWITCH_COMMAND, SWITCH_ARG, SWITCH_ENV_NAME, SWITCH_ENV_VALUE];

const CODEX: &str = "[mcp_servers.alpha]\ncommand = \"switch-marker-command\"\nargs = [\"switch-marker-arg\"]\n\n[mcp_servers.alpha.env]\nSWITCH_MARKER_SETTING = \"switch-marker-env-value\"\n\n[mcp_servers.beta]\ncommand = \"beta-server\"\nenabled = false\n";
const GEMINI: &str = r#"{ "mcpServers": { "gamma": { "command": "switch-marker-command", "args": ["switch-marker-arg"], "env": { "SWITCH_MARKER_SETTING": "switch-marker-env-value" } } } }"#;
const GEMINI_STATE: &str = r#"{ "gamma": { "enabled": false } }"#;
const ANTIGRAVITY: &str = r#"{ "mcpServers": { "delta": { "command": "switch-marker-command", "env": { "SWITCH_MARKER_SETTING": "switch-marker-env-value" } } } }"#;

struct Bench {
    _dir: tempfile::TempDir,
    places: SwitchPlaces,
    dir: PathBuf,
}

fn bench() -> Bench {
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::remove_var("CODEX_HOME");
    let temp = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(temp.path()).expect("real temp dir");
    let home = root.join("home");
    for (file, body) in [
        (".codex/config.toml", CODEX),
        (".gemini/settings.json", GEMINI),
        (".gemini/mcp-server-enablement.json", GEMINI_STATE),
        (".gemini/config/mcp_config.json", ANTIGRAVITY),
    ] {
        let path = home.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    let data = root.join("data");
    let places = SwitchPlaces::under(home, root.join("system"), &data);
    Bench { _dir: temp, places, dir: profiles::profiles_dir(&data) }
}

fn server(engine: &str, name: &str, on: bool) -> ProfileServer {
    ProfileServer { engine_id: engine.into(), name: name.into(), on }
}

#[test]
fn a_saved_profile_holds_every_switchable_server_and_its_state() {
    let bench = bench();
    let summary = profiles::save(&bench.places, &bench.dir, "Coding", false, 5).unwrap();
    assert_eq!(summary, ProfileSummary { name: "Coding".into(), saved_at_ms: 5, server_count: 4 });

    let file = bench.dir.join("Coding.json");
    let text = fs::read_to_string(&file).unwrap();
    let profile: Profile = serde_json::from_str(&text).unwrap();
    assert_eq!(profile.version, 1);
    assert_eq!(profile.name, "Coding");
    assert_eq!(profile.saved_at_ms, 5);
    assert_eq!(
        profile.servers,
        vec![server("codex", "alpha", true), server("codex", "beta", false), server("gemini", "gamma", false), server("antigravity", "delta", true)]
    );
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(&bench.dir).unwrap().permissions().mode() & 0o777, 0o700);
    for marker in SWITCH_MARKERS {
        assert!(!text.contains(marker), "the profile file holds {marker}");
    }
}

#[test]
fn profile_names_are_checked() {
    let bench = bench();
    for name in ["", ".hidden", "../x", "a/b", &"a".repeat(65)] {
        assert_eq!(profiles::save(&bench.places, &bench.dir, name, false, 1), Err(ProfileError::NameRefused), "{name:?}");
    }
    assert!(!bench.dir.exists(), "a refused name touched the disk");
    assert!(profiles::save(&bench.places, &bench.dir, "Work 2", false, 1).is_ok());
    assert!(profiles::save(&bench.places, &bench.dir, &"a".repeat(64), false, 1).is_ok());
}

#[test]
fn a_name_that_differs_only_in_case_is_already_there() {
    let bench = bench();
    profiles::save(&bench.places, &bench.dir, "Coding", false, 5).unwrap();
    assert_eq!(profiles::save(&bench.places, &bench.dir, "coding", false, 6), Err(ProfileError::AlreadyThere));
    let replaced = profiles::save(&bench.places, &bench.dir, "coding", true, 6).unwrap();
    // The saved spelling stays: a case-insensitive volume must not rename or lose the file.
    assert_eq!(replaced.name, "Coding");
    assert_eq!(on_disk(&bench.dir), vec!["Coding.json".to_string()]);
    let read = profiles::read(&bench.dir, "Coding").unwrap();
    assert_eq!((read.name.as_str(), read.saved_at_ms), ("Coding", 6));
    assert_eq!(profiles::list(&bench.dir).len(), 1);
}

#[test]
fn list_and_delete() {
    let bench = bench();
    profiles::save(&bench.places, &bench.dir, "Coding", false, 5).unwrap();
    fs::write(bench.dir.join("junk.json"), "{").unwrap();
    assert_eq!(profiles::list(&bench.dir), vec![ProfileSummary { name: "Coding".into(), saved_at_ms: 5, server_count: 4 }]);
    profiles::delete(&bench.dir, "Coding").unwrap();
    assert!(profiles::list(&bench.dir).is_empty());
    assert_eq!(profiles::delete(&bench.dir, "Nope"), Err(ProfileError::NotFound));
}

fn on_disk(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn item(name: &str, tier: &str, state: ItemState, read_only: Option<ReadOnlyReason>) -> ContextItem {
    ContextItem { key: format!("k:{name}"), name: name.into(), tier: tier.into(), config_path: String::new(), state, read_only, estimated_tokens: None, tool_count: None }
}

fn context(engine: &str, items: Vec<ContextItem>) -> EngineContext {
    EngineContext {
        engine_id: engine.into(),
        engine_key: None,
        engine_name: engine.into(),
        applies: None,
        switches_by_name: false,
        items,
        on_count: 0,
        off_count: 0,
        measured_on_count: 0,
        on_tokens_measured: 0,
    }
}

#[test]
fn a_kept_server_is_saved_as_off_and_a_read_only_one_is_left_out() {
    let bench = bench();
    // OpenCode declares a server and has no confirmed switch for it.
    let opencode = bench.places.home.join(".config/opencode/opencode.json");
    fs::create_dir_all(opencode.parent().unwrap()).unwrap();
    fs::write(&opencode, r#"{ "mcp": { "omega": { "type": "local", "command": ["omega-server"] } } }"#).unwrap();
    // Claude Code's server that Hanger is keeping: a stash record, no `claude` run.
    let folder = bench.places.stash.join("claude-code");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("0b0f0f3e-3a52-4c6e-9d41-6f3a7c1b2d10.json"), r#"{ "id": "0b0f0f3e-3a52-4c6e-9d41-6f3a7c1b2d10", "name": "stored", "scope": "user", "at_ms": 1, "entry": { "command": "stored-server" } }"#).unwrap();

    let contexts = ops::contexts_for(&bench.places, |_| None);
    let seen = |engine: &str, name: &str| contexts.iter().find(|c| c.engine_id == engine).and_then(|c| c.items.iter().find(|i| i.name == name));
    assert_eq!(seen("opencode", "omega").map(|i| i.read_only.is_some()), Some(true), "the fixture no longer makes a read-only item");
    assert_eq!(seen("claude-code", "stored").map(|i| i.state), Some(ItemState::Off), "the fixture no longer makes a kept server");

    let servers = profiles::servers_of(&contexts);
    assert!(servers.contains(&server("claude-code", "stored", false)));
    assert!(!servers.iter().any(|s| s.engine_id == "opencode"));
    assert_eq!(servers.len(), 5);
}

// `contexts_for` reads the machine only, so it returns no project-tier item
// today; the filter is tested on the contexts it takes.
#[test]
fn project_servers_are_left_out_and_the_first_duplicate_wins() {
    let contexts = vec![context(
        "codex",
        vec![
            item("dup", "global", ItemState::On, None),
            item("dup", "global", ItemState::Off, None),
            item("local-only", "project", ItemState::On, None),
        ],
    )];
    assert_eq!(profiles::servers_of(&contexts), vec![server("codex", "dup", true)]);
}

#[test]
fn servers_are_ordered_by_switch_row_then_engine_id_then_name() {
    let on = |name: &str| item(name, "global", ItemState::On, None);
    let contexts = vec![
        context("zeta", vec![on("a")]),
        context("antigravity", vec![on("b")]),
        context("aardvark", vec![on("a")]),
        context("codex", vec![on("b"), on("B"), on("a")]),
        context("gemini", vec![on("m")]),
        context("claude-code", vec![on("n")]),
    ];
    let order: Vec<(String, String)> = profiles::servers_of(&contexts).into_iter().map(|s| (s.engine_id, s.name)).collect();
    let expected = [("codex", "B"), ("codex", "a"), ("codex", "b"), ("claude-code", "n"), ("gemini", "m"), ("antigravity", "b"), ("aardvark", "a"), ("zeta", "a")];
    assert_eq!(order, expected.map(|(e, n)| (e.to_string(), n.to_string())).to_vec());
}

#[test]
fn a_relative_folder_is_refused_everywhere() {
    let bench = bench();
    // A folder that exists, with a valid profile in it, so only the check can refuse it.
    let relative = Path::new("target/profiles_relative_folder_test");
    fs::create_dir_all(relative).unwrap();
    fs::write(relative.join("Coding.json"), r#"{ "version": 1, "name": "Coding", "saved_at_ms": 1, "servers": [] }"#).unwrap();
    let saved = profiles::save(&bench.places, relative, "Other", false, 1);
    let listed = profiles::list(relative);
    let deleted = profiles::delete(relative, "Coding");
    let still_there = relative.join("Coding.json").exists();
    let written = relative.join("Other.json").exists();
    fs::remove_dir_all(relative).unwrap();
    assert_eq!(saved, Err(ProfileError::WriteFailed));
    assert!(listed.is_empty());
    assert_eq!(deleted, Err(ProfileError::WriteFailed));
    assert!(still_there && !written);
}

#[test]
fn a_failed_rename_leaves_no_temp_file() {
    let bench = bench();
    // A folder where the file belongs makes the rename fail after the temp file is written.
    fs::create_dir_all(bench.dir.join("Coding.json")).unwrap();
    assert_eq!(profiles::save(&bench.places, &bench.dir, "Coding", false, 1), Err(ProfileError::WriteFailed));
    assert_eq!(on_disk(&bench.dir), vec!["Coding.json".to_string()]);
}

#[test]
fn a_profile_of_another_version_is_unreadable() {
    let bench = bench();
    fs::create_dir_all(&bench.dir).unwrap();
    fs::write(bench.dir.join("Future.json"), r#"{ "version": 2, "name": "Future", "saved_at_ms": 1, "servers": [] }"#).unwrap();
    assert_eq!(profiles::read(&bench.dir, "Future"), Err(ProfileError::Unreadable));
    assert!(profiles::list(&bench.dir).is_empty());
}
