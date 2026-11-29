//! `profiles`: the machine's switchable servers, saved as a named file of
//! names and booleans.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::mcp::switch::context::{ContextItem, EngineContext, ItemState, ReadOnlyReason};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchPlaces};
use tauri_app_lib::profiles::{self, LoadFailure, PlannedSwitch, Profile, ProfileError, ProfileServer, ProfileSummary, SkipReason};

const SWITCH_COMMAND: &str = "switch-marker-command";
const SWITCH_ARG: &str = "switch-marker-arg";
const SWITCH_ENV_NAME: &str = "SWITCH_MARKER_SETTING";
const SWITCH_ENV_VALUE: &str = "switch-marker-env-value";
const SWITCH_MARKERS: [&str; 4] = [SWITCH_COMMAND, SWITCH_ARG, SWITCH_ENV_NAME, SWITCH_ENV_VALUE];

const CODEX: &str = "[mcp_servers.alpha]\ncommand = \"switch-marker-command\"\nargs = [\"switch-marker-arg\"]\n\n[mcp_servers.alpha.env]\nSWITCH_MARKER_SETTING = \"switch-marker-env-value\"\n\n[mcp_servers.beta]\ncommand = \"beta-server\"\nenabled = false\n";
const GEMINI: &str = r#"{ "mcpServers": { "gamma": { "command": "switch-marker-command", "args": ["switch-marker-arg"], "env": { "SWITCH_MARKER_SETTING": "switch-marker-env-value" } } } }"#;
const GEMINI_STATE: &str = r#"{ "gamma": { "enabled": false } }"#;
const ANTIGRAVITY: &str = r#"{ "mcpServers": { "delta": { "command": "switch-marker-command", "env": { "SWITCH_MARKER_SETTING": "switch-marker-env-value" } } } }"#;
// OpenCode declares a server and has no confirmed switch for it.
const OPENCODE: &str = r#"{ "mcp": { "omega": { "type": "local", "command": ["omega-server"] } } }"#;

struct Bench {
    _dir: tempfile::TempDir,
    places: SwitchPlaces,
    dir: PathBuf,
    loads: PathBuf,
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
        (".config/opencode/opencode.json", OPENCODE),
    ] {
        let path = home.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    let data = root.join("data");
    let places = SwitchPlaces::under(home, root.join("system"), &data);
    Bench { _dir: temp, places, dir: profiles::profiles_dir(&data), loads: profiles::loads_dir(&data) }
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
        with_skills: None,
        can_add_servers: false,
        can_add_servers_in_project: false,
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

// ---- preview, load and Undo of a load ----

const NO_CLAUDE: ClaudeCli = ClaudeCli { program: None, path_env: String::new() };

fn write_profile(bench: &Bench, name: &str, servers: Vec<ProfileServer>) {
    let profile = Profile { version: 1, name: name.into(), saved_at_ms: 1, servers };
    fs::create_dir_all(&bench.dir).unwrap();
    fs::write(bench.dir.join(format!("{name}.json")), serde_json::to_vec(&profile).unwrap()).unwrap();
}

/// The first test's profile: three changes, one already so, one not declared, one read-only.
fn mixed_profile() -> Vec<ProfileServer> {
    vec![
        server("antigravity", "delta", false),
        server("codex", "alpha", false),
        server("gemini", "gamma", true),
        server("codex", "ghost", false),
        server("codex", "beta", false),
        server("opencode", "omega", false),
    ]
}

fn change(engine: &str, name: &str, enabled: bool) -> (String, String, bool) {
    (engine.into(), name.into(), enabled)
}

fn changes_of(changes: &[PlannedSwitch]) -> Vec<(String, String, bool)> {
    changes.iter().map(|c| (c.engine_id.clone(), c.name.clone(), c.enabled)).collect()
}

fn state_of(places: &SwitchPlaces, engine: &str, name: &str) -> Option<ItemState> {
    ops::contexts_for(places, |_| None).into_iter().find(|c| c.engine_id == engine)?.items.into_iter().find(|i| i.name == name).map(|i| i.state)
}

fn bytes(bench: &Bench, file: &str) -> Vec<u8> {
    fs::read(bench.places.home.join(file)).unwrap()
}

fn files_under(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries.flatten().map(|e| if e.path().is_dir() { files_under(&e.path()) } else { 1 }).sum()
}

#[test]
fn a_preview_sorts_changes_and_skips_by_reason() {
    let bench = bench();
    write_profile(&bench, "Mixed", mixed_profile());
    let plan = profiles::preview(&bench.places, &bench.dir, "Mixed", false).unwrap();
    assert_eq!(changes_of(&plan.changes), vec![change("codex", "alpha", false), change("gemini", "gamma", true), change("antigravity", "delta", false)]);
    let skipped: Vec<(String, String, SkipReason)> = plan.skipped.iter().map(|s| (s.engine_id.clone(), s.name.clone(), s.reason)).collect();
    assert_eq!(
        skipped,
        vec![
            ("codex".to_string(), "ghost".to_string(), SkipReason::NotDeclared),
            ("opencode".to_string(), "omega".to_string(), SkipReason::ReadOnly { reason: ReadOnlyReason::EngineNotConfirmed }),
        ]
    );
    assert_eq!((plan.change_count, plan.already_count, plan.skipped_count), (3, 1, 2));
    assert_eq!(profiles::preview(&bench.places, &bench.dir, "Nope", false), Err(ProfileError::NotFound));
}

#[test]
fn everything_else_off_adds_the_unnamed_on_servers() {
    let bench = bench();
    // OpenCode's omega is on and read-only, so only the switchable filter keeps it out.
    let omega = ops::contexts_for(&bench.places, |_| None).into_iter().find(|c| c.engine_id == "opencode").and_then(|c| c.items.into_iter().find(|i| i.name == "omega"));
    assert_eq!(omega.map(|i| (i.state, i.read_only)), Some((ItemState::On, Some(ReadOnlyReason::EngineNotConfirmed))), "the fixture no longer makes an on, read-only item");
    write_profile(&bench, "Gamma", vec![server("gemini", "gamma", true)]);
    let all = profiles::preview(&bench.places, &bench.dir, "Gamma", true).unwrap();
    assert_eq!(changes_of(&all.changes), vec![change("codex", "alpha", false), change("gemini", "gamma", true), change("antigravity", "delta", false)]);
    assert_eq!(all.change_count, 3);
    let named = profiles::preview(&bench.places, &bench.dir, "Gamma", false).unwrap();
    assert_eq!(changes_of(&named.changes), vec![change("gemini", "gamma", true)]);
}

#[tokio::test]
async fn a_load_applies_in_order_and_one_undo_puts_every_file_back() {
    let bench = bench();
    write_profile(&bench, "Mixed", mixed_profile());
    let codex = bytes(&bench, ".codex/config.toml");
    let gemini_state = bytes(&bench, ".gemini/mcp-server-enablement.json");
    let antigravity = bytes(&bench, ".gemini/config/mcp_config.json");

    let load = profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &bench.loads, "Mixed", false, |_| None).await.unwrap();
    let engines: Vec<&str> = load.landed.iter().map(|l| l.engine_id.as_str()).collect();
    assert_eq!(engines, ["codex", "gemini", "antigravity"]);
    assert!(load.landed.iter().all(|l| l.receipt_id.starts_with("file:")), "{:?}", load.landed);
    assert_eq!(load.failed, None);
    assert_eq!((load.landed_count, load.skipped_count, load.not_attempted_count), (3, 2, 0));
    assert_eq!(load.skipped.len(), 2);
    assert!(!load.contexts.is_empty());
    let profile_states = |places: &SwitchPlaces| {
        (state_of(places, "codex", "alpha"), state_of(places, "gemini", "gamma"), state_of(places, "antigravity", "delta"))
    };
    assert_eq!(profile_states(&bench.places), (Some(ItemState::Off), Some(ItemState::On), Some(ItemState::Off)));

    let load_id = load.load_id.expect("a load that landed has an id");
    assert!(load_id.starts_with("profile-load:"));
    let file = bench.loads.join(format!("{}.json", load_id.trim_start_matches("profile-load:")));
    assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(&bench.loads).unwrap().permissions().mode() & 0o777, 0o700);
    for marker in SWITCH_MARKERS {
        assert!(!fs::read_to_string(&file).unwrap().contains(marker), "the load record holds {marker}");
    }

    let undo = profiles::undo_load(&bench.places, &NO_CLAUDE, &bench.loads, &load_id, |_| None).await.unwrap();
    assert_eq!(undo.failed, None);
    assert_eq!((undo.landed_count, undo.skipped_count, undo.not_attempted_count), (3, 0, 0));
    let undone: Vec<&str> = undo.landed.iter().map(|l| l.engine_id.as_str()).collect();
    assert_eq!(undone, ["antigravity", "gemini", "codex"], "an Undo walks the load last-first");
    assert_eq!(bytes(&bench, ".codex/config.toml"), codex);
    assert_eq!(bytes(&bench, ".gemini/config/mcp_config.json"), antigravity);
    assert_eq!(bytes(&bench, ".gemini/mcp-server-enablement.json"), gemini_state);

    let undo_id = undo.load_id.expect("an Undo that landed has an id of its own");
    assert_ne!(undo_id, load_id);
    let again = profiles::undo_load(&bench.places, &NO_CLAUDE, &bench.loads, &undo_id, |_| None).await.unwrap();
    assert_eq!(again.failed, None);
    assert_eq!(profile_states(&bench.places), (Some(ItemState::Off), Some(ItemState::On), Some(ItemState::Off)));
}

/// Puts a folder's mode back when the test ends, failed assertion or not, so the temp dir can be removed.
struct ModeBack(PathBuf, u32);

impl Drop for ModeBack {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

#[tokio::test]
async fn a_load_stops_at_the_first_failure() {
    let bench = bench();
    write_profile(&bench, "Mixed", mixed_profile());
    let codex = bytes(&bench, ".codex/config.toml");
    let antigravity = bytes(&bench, ".gemini/config/mcp_config.json");
    let gemini = bench.places.home.join(".gemini");
    let _mode_back = ModeBack(gemini.clone(), 0o755);
    // The state file's temp file cannot be made beside it.
    fs::set_permissions(&gemini, fs::Permissions::from_mode(0o500)).unwrap();

    let load = profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &bench.loads, "Mixed", false, |_| None).await.unwrap();
    let landed: Vec<(&str, &str)> = load.landed.iter().map(|l| (l.engine_id.as_str(), l.name.as_str())).collect();
    assert_eq!(landed, [("codex", "alpha")]);
    assert_eq!(
        load.failed,
        Some(LoadFailure { engine_id: "gemini".into(), engine_name: load.failed.as_ref().unwrap().engine_name.clone(), name: "gamma".into(), code: "write_failed".into() })
    );
    assert_eq!((load.landed_count, load.skipped_count, load.not_attempted_count), (1, 2, 1));
    assert_eq!(bytes(&bench, ".gemini/config/mcp_config.json"), antigravity);

    let undo = profiles::undo_load(&bench.places, &NO_CLAUDE, &bench.loads, load.load_id.as_deref().unwrap(), |_| None).await.unwrap();
    assert_eq!(undo.failed, None);
    assert_eq!(bytes(&bench, ".codex/config.toml"), codex);
}

#[tokio::test]
async fn a_load_with_nothing_to_change_writes_nothing() {
    let bench = bench();
    write_profile(&bench, "Mixed", mixed_profile());
    let first = profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &bench.loads, "Mixed", false, |_| None).await.unwrap();
    assert!(first.load_id.is_some());
    let backups = files_under(&bench.places.backups);
    assert!(backups > 0, "the first load kept no copy");

    let second = profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &bench.loads, "Mixed", false, |_| None).await.unwrap();
    assert_eq!(second.load_id, None);
    assert!(second.landed.is_empty());
    assert_eq!(second.failed, None);
    assert_eq!((second.landed_count, second.skipped_count, second.not_attempted_count), (0, 2, 0));
    assert_eq!(files_under(&bench.places.backups), backups);
    assert_eq!(on_disk(&bench.loads).len(), 1);
    assert_eq!(
        profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &bench.loads, "Nope", false, |_| None).await,
        Err(ProfileError::NotFound)
    );
}

#[tokio::test]
async fn a_load_id_that_is_not_one_touches_no_file() {
    let bench = bench();
    for id in ["profile-load:../x", "file:abc"] {
        assert_eq!(profiles::undo_load(&bench.places, &NO_CLAUDE, &bench.loads, id, |_| None).await, Err(ProfileError::NotFound), "{id}");
    }
    assert!(!bench.loads.exists(), "a refused id touched the disk");

    // A real record's id in any spelling but the canonical one is refused too:
    // a case-insensitive volume would otherwise open the record.
    write_profile(&bench, "Mixed", mixed_profile());
    let load = profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &bench.loads, "Mixed", false, |_| None).await.unwrap();
    let id = load.load_id.unwrap();
    let uuid = id.trim_start_matches("profile-load:");
    let codex = bytes(&bench, ".codex/config.toml");
    for other in [format!("profile-load:{}", uuid.to_uppercase()), format!("profile-load:{}", uuid.replace('-', ""))] {
        assert_eq!(profiles::undo_load(&bench.places, &NO_CLAUDE, &bench.loads, &other, |_| None).await, Err(ProfileError::NotFound), "{other}");
    }
    assert_eq!(bytes(&bench, ".codex/config.toml"), codex);
    assert_eq!(on_disk(&bench.loads).len(), 1);
}

#[tokio::test]
async fn a_load_whose_record_cannot_be_written_still_reports_what_landed() {
    let bench = bench();
    write_profile(&bench, "Mixed", mixed_profile());
    // A loads folder whose parent is a file: the switches can land, the record cannot be written.
    let blocker = bench.places.home.parent().unwrap().join("not-a-folder");
    fs::write(&blocker, "").unwrap();
    let loads = blocker.join("profile-loads");

    let load = profiles::load(&bench.places, &NO_CLAUDE, &bench.dir, &loads, "Mixed", false, |_| None).await.unwrap();
    assert_eq!(load.load_id, None);
    let engines: Vec<&str> = load.landed.iter().map(|l| l.engine_id.as_str()).collect();
    assert_eq!(engines, ["codex", "gemini", "antigravity"]);
    assert_eq!(load.failed, None);
    assert_eq!(
        (state_of(&bench.places, "codex", "alpha"), state_of(&bench.places, "gemini", "gamma"), state_of(&bench.places, "antigravity", "delta")),
        (Some(ItemState::Off), Some(ItemState::On), Some(ItemState::Off))
    );
}

fn profile_of(servers: Vec<ProfileServer>) -> Profile {
    Profile { version: 1, name: "P".into(), saved_at_ms: 1, servers }
}

// `contexts_for` returns no project-tier item today, so `plan` is tested on contexts built here.
#[test]
fn a_plan_ignores_project_servers() {
    let contexts = vec![context("codex", vec![item("alpha", "global", ItemState::On, None), item("local", "project", ItemState::On, None)])];
    let named = profiles::plan(&profile_of(vec![server("codex", "local", false)]), &contexts, false);
    assert_eq!(changes_of(&named.changes), vec![]);
    assert_eq!(named.skipped.iter().map(|s| (s.name.as_str(), s.reason)).collect::<Vec<_>>(), vec![("local", SkipReason::NotDeclared)]);
    let rest = profiles::plan(&profile_of(vec![]), &contexts, true);
    assert_eq!(changes_of(&rest.changes), vec![change("codex", "alpha", false)]);
}

#[test]
fn a_repeated_profile_entry_counts_once_and_the_first_wins() {
    let contexts = vec![context("codex", vec![item("alpha", "global", ItemState::On, None)])];
    let plan = profiles::plan(
        &profile_of(vec![server("codex", "alpha", false), server("codex", "alpha", true), server("codex", "ghost", true), server("codex", "ghost", false)]),
        &contexts,
        false,
    );
    assert_eq!(changes_of(&plan.changes), vec![change("codex", "alpha", false)]);
    assert_eq!((plan.change_count, plan.already_count, plan.skipped_count), (1, 0, 1));
}
