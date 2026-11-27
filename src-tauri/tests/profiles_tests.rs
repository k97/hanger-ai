//! `profiles`: the machine's switchable servers, saved as a named file of
//! names and booleans.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use tauri_app_lib::mcp::switch::ops::SwitchPlaces;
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
}

#[test]
fn a_name_that_differs_only_in_case_is_already_there() {
    let bench = bench();
    profiles::save(&bench.places, &bench.dir, "Coding", false, 5).unwrap();
    assert_eq!(profiles::save(&bench.places, &bench.dir, "coding", false, 6), Err(ProfileError::AlreadyThere));
    assert!(profiles::save(&bench.places, &bench.dir, "coding", true, 6).is_ok());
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
