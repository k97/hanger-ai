//! What the webview is allowed to receive.
//!
//! A config file may declare a credential in its launch arguments. The Rust
//! process legitimately holds it — it read the file. The webview must never
//! see it: once a value is in the JS heap it is in devtools, in any render site
//! that joins it, and in any future component that reaches for the field.
//!
//! This asserts the property directly rather than grepping call sites, so
//! removing the serde attribute fails here rather than shipping.

use tauri_app_lib::domain::{Scope, Tool};
use tauri_app_lib::mcp::findings::{Check, ConfigFinding};

fn tool_with_a_credential() -> Tool {
    Tool {
        id: "/tmp/mcp.json-protected".to_string(),
        name: "protected".to_string(),
        command: "npx".to_string(),
        args: vec![
            "mcp-remote".to_string(),
            "https://example.com/sse".to_string(),
            "--header".to_string(),
            "Authorization: Bearer REDACT_ME_1".to_string(),
        ],
        launch_display: "npx mcp-remote https://example.com/sse --header Authorization: <redacted>"
            .to_string(),
        transport: "stdio".to_string(),
        // Fix round 1 (task 9): this fixture's command/args ARE an
        // mcp-remote invocation -- `bridged: false` was internally
        // inconsistent with its own shape. `true` matches what
        // `unwrap_bridge` would derive for this exact command/args pair;
        // `transport` stays "stdio" untouched because no test in this file
        // asserts on it and correcting it is outside this fix's scope.
        bridged: true,
        config_path: "/tmp/mcp.json".to_string(),
        scope: Scope::Global { agent: "claude-code".to_string() },
        owning_agent: "claude-code".to_string(),
        drifted: None,
        is_symlink: None,
        source_path: None,
        parse_status: Some("ok".to_string()),
        parse_error: None,
        link_state: None,
        origin: None,
        origin_blocked: None,
        findings: vec![ConfigFinding {
            check: Check::PlaintextSecret,
            key: "X_TOKEN".to_string(),
            pattern: "api-key-sk".to_string(),
        }],
    }
}

#[test]
fn a_serialised_tool_carries_no_launch_arguments() {
    let tool = tool_with_a_credential();
    // The fixture must actually carry the credential, or the assertion below
    // passes for the wrong reason. A guard that cannot fail is not a guard.
    assert!(
        tool.args.iter().any(|a| a.contains("REDACT_ME_1")),
        "the fixture stopped carrying a credential; this test now proves nothing"
    );
    let json = serde_json::to_string(&tool).expect("serialise");
    assert!(
        !json.contains("REDACT_ME_1"),
        "a credential from the config reached the IPC payload: {}",
        json
    );
    assert!(
        !json.contains("\"args\""),
        "the args field is serialised; the webview can read it: {}",
        json
    );
}

#[test]
fn a_serialised_tool_still_carries_its_redacted_launch() {
    // The counterpart: suppressing args must not suppress the thing that
    // replaced it, or the panel has nothing to show and the fix reads as a
    // regression rather than a redaction.
    let json = serde_json::to_string(&tool_with_a_credential()).expect("serialise");
    assert!(json.contains("launch_display"), "{}", json);
    assert!(json.contains("<redacted>"), "{}", json);
}

#[test]
fn a_tool_survives_a_json_round_trip_without_its_arguments() {
    // `default` is what keeps Deserialize working once the field stops being
    // written. Without it a round-trip fails at runtime rather than at compile
    // time.
    let json = serde_json::to_string(&tool_with_a_credential()).expect("serialise");
    let back: Tool = serde_json::from_str(&json).expect("deserialise");
    assert_eq!(back.name, "protected");
    assert!(back.args.is_empty(), "args must default to empty, not fail to parse");
}

// ---------------------------------------------------------------------------
// Switching an MCP server off and on (`mcp::switch::ops`, behind the four
// commands `get_engine_context`, `set_mcp_server_enabled`, `undo_mcp_switch`
// and `measure_engine_context`).
//
// To switch a server Hanger reads the whole of its config file, and for
// Claude Code keeps the server's entry and runs a command that prints. None
// of that may come back: a reply says which servers there are and whether
// each is on, and a refusal is one word.
// ---------------------------------------------------------------------------

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::domain::RegistrationKey;
use tauri_app_lib::mcp::dialect::McpServer;
use tauri_app_lib::mcp::discover;
use tauri_app_lib::mcp::probe::cache_key;
use tauri_app_lib::mcp::switch::context::EngineContext;
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchFailure, SwitchPlaces, SwitchReply};
use tauri_app_lib::mcp::switch::vendor;

/// What the fixture entries hold: a command, an argument, an env variable's
/// name and its value. None may appear in anything the webview is handed.
const SWITCH_COMMAND: &str = "switch-marker-command";
const SWITCH_ARG: &str = "switch-marker-arg";
const SWITCH_ENV_NAME: &str = "SWITCH_MARKER_SETTING";
const SWITCH_ENV_VALUE: &str = "switch-marker-env-value";
const SWITCH_MARKERS: [&str; 4] = [SWITCH_COMMAND, SWITCH_ARG, SWITCH_ENV_NAME, SWITCH_ENV_VALUE];

const MARKED_CODEX: &str = "# kept\n[mcp_servers.alpha]\ncommand = \"switch-marker-command\"\nargs = [\"switch-marker-arg\"]\n\n[mcp_servers.alpha.env]\nSWITCH_MARKER_SETTING = \"switch-marker-env-value\"\n\n[mcp_servers.beta]\ncommand = \"beta-server\"\n";
const MARKED_CLAUDE: &str = r#"{
  "mcpServers": {
    "alpha": {
      "command": "switch-marker-command",
      "args": ["switch-marker-arg"],
      "env": { "SWITCH_MARKER_SETTING": "switch-marker-env-value" }
    }
  }
}
"#;

/// A home, a system root and Hanger's two folders, all in one temp folder.
struct SwitchBench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    places: SwitchPlaces,
}

fn switch_bench(home_file: &str, body: &str) -> SwitchBench {
    // Discovery resolves a relocated config folder from the process
    // environment, not from the home it is handed.
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::remove_var("CODEX_HOME");
    let dir = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(dir.path()).expect("real temp dir");
    let file = root.join("home").join(home_file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, body).unwrap();
    let switch = root.join("data").join("switch");
    let places = SwitchPlaces { home: root.join("home"), system: root.join("system"), backups: switch.join("backups"), stash: switch.join("stash"), commands: root.join("data").join("commands"), data_dir: root.join("data") };
    SwitchBench { _dir: dir, root, places }
}

impl SwitchBench {
    fn file(&self, home_file: &str) -> PathBuf {
        self.places.home.join(home_file)
    }

    /// A stand-in for `claude` that removes and adds a user-scope server the
    /// way the real one does, and prints the fixture's values while it does:
    /// what a command prints must not come back either.
    fn fake_claude(&self) -> ClaudeCli {
        let quoted = |path: &Path| {
            let text = path.to_str().expect("a UTF-8 temp path");
            assert!(!text.contains('\''), "the temp path cannot be quoted: {text}");
            format!("'{text}'")
        };
        let config = quoted(&self.file(".claude.json"));
        let script = format!(
            "#!/bin/sh
printf 'Handling %s: {SWITCH_COMMAND} {SWITCH_ARG} {SWITCH_ENV_NAME}={SWITCH_ENV_VALUE}\\n' \"$3\"
case \"$CLAUDE_CONFIG_DIR\" in
  */.preflight-*)
    {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > \"$CLAUDE_CONFIG_DIR/.claude.json\"
    exit 0 ;;
esac
if [ \"$2\" = remove ]; then
  printf '{{\"mcpServers\": {{}}}}' > {config}
else
  {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > {config}
fi
"
        );
        let program = self.root.join("bin").join("claude");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        ClaudeCli { program: Some(program), path_env: "/usr/bin:/bin".to_string() }
    }

    /// What the machine pass read out of the fixture for `alpha`.
    fn alpha_as_read(&self, host_id: &str) -> McpServer {
        let found = discover::discover_machine_at(&self.places.home, &self.places.system);
        let alpha = found.registrations.iter().find(|reg| reg.host_id == host_id && reg.server.name == "alpha").expect("alpha is declared");
        alpha.server.clone()
    }
}

/// What one run handed back, as the webview would receive it. Each thing is
/// checked as it is said, before the next call is made: a value that rode
/// along in a receipt id would otherwise break the Undo that follows, and the
/// test would stop there without having named what was wrong.
#[derive(Default)]
struct Said {
    replies: usize,
    contexts: usize,
    refusals: usize,
}

impl Said {
    fn check(&self, line: &str) {
        for marker in SWITCH_MARKERS {
            assert!(!line.contains(marker), "{marker} reached the webview: {line}");
        }
    }

    /// A reply or a context describes `alpha` by name, so a check that finds
    /// no value in it has not simply been handed something empty.
    fn check_described(&self, line: &str) {
        assert!(line.contains("\"name\":\"alpha\""), "this does not describe the server at all: {line}");
        self.check(line);
    }

    fn reply(&mut self, result: Result<SwitchReply, SwitchFailure>) -> SwitchReply {
        let reply = result.unwrap_or_else(|failure| panic!("refused: {}", failure.code()));
        self.check_described(&serde_json::to_string(&reply).expect("serialise"));
        self.replies += 1;
        reply
    }

    fn context(&mut self, context: &EngineContext) {
        self.check_described(&serde_json::to_string(context).expect("serialise"));
        self.contexts += 1;
    }

    fn refusal(&mut self, result: Result<SwitchReply, SwitchFailure>, expected: SwitchFailure) {
        let failure = result.err().expect("this must be refused");
        assert_eq!(failure, expected);
        // The command's `Err`, the same thing serialised, and its Debug form.
        self.check(failure.code());
        self.check(&serde_json::to_string(&failure).expect("serialise"));
        self.check(&format!("{failure:?}"));
        self.refusals += 1;
    }
}

fn receipt(reply: &SwitchReply) -> String {
    reply.receipt_id.clone().expect("this switch changed something")
}

#[tokio::test]
async fn switch_replies_never_carry_a_config_value() {
    // --- A flag in a Codex file ---------------------------------------------
    let bench = switch_bench(".codex/config.toml", MARKED_CODEX);
    let file = bench.file(".codex/config.toml");
    let key = format!("{}:alpha", file.display());
    let db = bench.root.join("data").join("hanger.db");
    let no_cli = ClaudeCli { program: None, path_env: String::new() };
    // The fixture does hold the values, and Rust did read them.
    let alpha = bench.alpha_as_read("codex");
    assert_eq!((alpha.command.as_str(), alpha.args.as_slice(), alpha.env_keys.as_slice()), (SWITCH_COMMAND, [SWITCH_ARG.to_string()].as_slice(), [SWITCH_ENV_NAME.to_string()].as_slice()));
    for marker in SWITCH_MARKERS {
        assert!(MARKED_CODEX.contains(marker) && MARKED_CLAUDE.contains(marker), "a fixture lost {marker}");
    }

    let mut said = Said::default();
    said.context(&ops::context_for(&bench.places, "codex", |key| ops::cached_measure(&db, key)));
    let off = said.reply(ops::set_enabled_for(&bench.places, &no_cli, "codex", &key, false, |_| None).await);
    assert!(fs::read_to_string(&file).unwrap().contains("enabled = false"), "the switch did not happen");
    let on = said.reply(ops::set_enabled_for(&bench.places, &no_cli, "codex", &key, true, |_| None).await);
    let undone = said.reply(ops::undo_for(&bench.places, &no_cli, "codex", &receipt(&on), |_| None).await);
    said.reply(ops::undo_for(&bench.places, &no_cli, "codex", &receipt(&off), |_| None).await);
    assert_eq!(fs::read_to_string(&file).unwrap(), MARKED_CODEX);
    // Asking the server what it costs starts `switch-marker-command`, which
    // is not a program: the probe's own error names it, and is stored.
    said.context(&ops::measure_for(&bench.places, "codex", &db, 1_700_000_000_000).await);
    let launch = cache_key(&alpha.command, &alpha.args, &alpha.env_keys, alpha.project_root.as_deref(), &alpha.transport);
    let stored = tauri_app_lib::preferences::get_probe_result(&db, &launch).unwrap().expect("the probe's answer is in the store");
    assert!(stored.result.error.is_some_and(|error| error.contains(SWITCH_COMMAND)), "the probe error no longer names the program, so the measured context proves less");

    // Refusals, each for a file that holds the values.
    said.refusal(ops::set_enabled_for(&bench.places, &no_cli, "codex", &format!("{}:nobody", file.display()), false, |_| None).await, SwitchFailure::NotFound);
    said.refusal(ops::set_enabled_for(&bench.places, &no_cli, "gemini", &key, false, |_| None).await, SwitchFailure::WrongEngine);
    said.refusal(ops::undo_for(&bench.places, &no_cli, "codex", &receipt(&undone), |_| None).await, SwitchFailure::NotUndoable);
    said.refusal(ops::undo_for(&bench.places, &no_cli, "gemini", &receipt(&off), |_| None).await, SwitchFailure::NotUndoable);
    let resaved = format!("{MARKED_CODEX}# saved by someone else\n");
    let resave = || fs::write(&file, &resaved).unwrap();
    said.refusal(
        ops::set_enabled_with(&bench.places, &no_cli, "codex", &key, false, |_| None, ops::Seams { before_write: &resave }).await,
        SwitchFailure::ChangedSinceRead,
    );
    assert_eq!((said.replies, said.contexts, said.refusals), (4, 2, 5));

    // --- Claude Code, through its own command -------------------------------
    let bench = switch_bench(".claude.json", MARKED_CLAUDE);
    let claude = bench.fake_claude();
    let key = format!("{}:alpha", bench.file(".claude.json").display());
    let alpha = bench.alpha_as_read("claude-code");
    assert_eq!((alpha.command.as_str(), alpha.env_keys.as_slice()), (SWITCH_COMMAND, [SWITCH_ENV_NAME.to_string()].as_slice()));

    let mut said = Said::default();
    said.context(&ops::context_for(&bench.places, "claude-code", |_| None));
    let off = said.reply(ops::set_enabled_for(&bench.places, &claude, "claude-code", &key, false, |_| None).await);
    // Hanger now holds the only copy of the entry, values and all, and lists
    // the env variable's name on the Rust side.
    let kept = vendor::claude_stashed(&bench.places.stash);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].env_keys, vec![SWITCH_ENV_NAME.to_string()]);
    let kept_text = fs::read_to_string(bench.places.stash.join("claude-code").join(format!("{}.json", kept[0].id))).unwrap();
    assert!(kept_text.contains(SWITCH_ENV_VALUE), "the kept copy does not hold the entry");
    assert!(!fs::read_to_string(bench.file(".claude.json")).unwrap().contains(SWITCH_COMMAND), "the fake removed nothing");

    let on = said.reply(ops::set_enabled_for(&bench.places, &claude, "claude-code", &format!("stash:{}", kept[0].id), true, |_| None).await);
    assert!(fs::read_to_string(bench.file(".claude.json")).unwrap().contains(SWITCH_ENV_VALUE), "the fake added nothing");
    let off_again = said.reply(ops::undo_for(&bench.places, &claude, "claude-code", &receipt(&on), |_| None).await);
    said.reply(ops::undo_for(&bench.places, &claude, "claude-code", &receipt(&off_again), |_| None).await);
    said.context(&ops::measure_for(&bench.places, "claude-code", &db, 1_700_000_000_000).await);

    said.refusal(ops::undo_for(&bench.places, &claude, "claude-code", &receipt(&off), |_| None).await, SwitchFailure::NotUndoable);
    said.refusal(ops::set_enabled_for(&bench.places, &no_cli, "claude-code", &key, false, |_| None).await, SwitchFailure::CliNotFound);
    said.refusal(ops::set_enabled_for(&bench.places, &claude, "codex", &key, false, |_| None).await, SwitchFailure::WrongEngine);
    assert_eq!((said.replies, said.contexts, said.refusals), (4, 2, 3));
}

// The skill switch: what its four commands hand the webview.

use tauri_app_lib::skill_switch::ops::{self as skill_ops, SkillPlaces};

const SKILL_MARKER: &str = "SKILL_BODY_MARKER_7f3a";

#[test]
fn skill_switch_replies_carry_no_content_and_no_raw_home() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let store = home.join(".agents/skills");
    let skill = store.join("marked");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), format!("---\nname: marked\ndescription: {SKILL_MARKER}\n---\n{SKILL_MARKER}\n")).unwrap();
    // A link to it, and a folder for it that will be gone at On.
    let links = home.join(".cursor/skills");
    fs::create_dir_all(&links).unwrap();
    std::os::unix::fs::symlink(&skill, links.join("marked")).unwrap();
    let places = SkillPlaces {
        home: home.clone(),
        store: store.clone(),
        keep: home.join("Library/Application Support/com.rkarthik.hanger/kept/skills"),
        db_path: dir.path().join("hanger.db"),
    };
    let raw_homes = [home.to_str().unwrap().to_string(), fs::canonicalize(&home).unwrap().to_str().unwrap().to_string()];
    let mut seen = Vec::new();

    let info = skill_ops::switch_info_for(&places, &skill);
    seen.push(serde_json::to_string(&info).unwrap());
    let off = skill_ops::set_enabled_for(&places, &[], "skill:marked", false).unwrap();
    seen.push(serde_json::to_string(&off).unwrap());
    seen.push(serde_json::to_string(&skill_ops::kept_for(&places)).unwrap());
    fs::remove_dir(&links).unwrap();
    let on = skill_ops::undo_for(&places, &[], off.receipt_id.as_deref().unwrap()).unwrap();
    assert_eq!(on.links_not_restored.len(), 1, "the gone folder's link is named");
    seen.push(serde_json::to_string(&on).unwrap());
    let off_again = skill_ops::undo_for(&places, &[], on.receipt_id.as_deref().unwrap()).unwrap();
    seen.push(serde_json::to_string(&off_again).unwrap());
    fs::create_dir_all(&skill).unwrap();
    let refused = skill_ops::undo_for(&places, &[], off_again.receipt_id.as_deref().unwrap()).unwrap_err();
    seen.push(serde_json::to_string(&refused).unwrap());
    seen.push(refused.code().to_string());
    seen.push(skill_ops::set_enabled_for(&places, &[], "skill:../marked", false).unwrap_err().code().to_string());

    assert_eq!(seen.len(), 8);
    for text in &seen {
        assert!(!text.contains(SKILL_MARKER), "a skill's content reached the webview: {text}");
        for raw in &raw_homes {
            assert!(!text.contains(raw.as_str()), "the raw home reached the webview: {text}");
        }
    }
}

// Proposals: what `list_mcp_proposals` and `decide_mcp_proposal` hand the
// webview. `pending` and `decide` run discovery, so they run in a child of
// this binary with `env_clear()` and `HOME` set to one canonical fixture
// home (`mcp_proposal_tests.rs` → `child_propose`).

const FIFTH_MARKER: &str = "PROPOSAL_ONE_LINE_MARKER";

#[test]
#[ignore = "child helper: files and decides proposals under HOME"]
fn child_proposal_replies() {
    use tauri_app_lib::mcp_server::approve;
    use tauri_app_lib::mcp_server::places::server_places_at;
    use tauri_app_lib::mcp_server::proposals::{save, Ask, Proposal, Status};
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let p = server_places_at(&home, &home.join("system"));
    let no_cli = ClaudeCli { program: None, path_env: String::new() };
    let asks = [
        (".codex/config.toml", "codex", "alpha"),
        (".gemini/config/mcp_config.json", "antigravity", "docs"),
    ];
    let mut said = Vec::new();
    for (n, (file, engine_id, name)) in asks.iter().enumerate() {
        let id = uuid::Uuid::from_u128(n as u128 + 1).to_string();
        let ask = Ask::Server { engine_id: engine_id.to_string(), key: format!("{}:{name}", home.join(file).display()), enabled: false };
        save(&p.proposals, &Proposal { id, at_ms: 1_000 + n as i64, asked_by: None, ask, status: Status::Waiting }).unwrap();
    }
    said.push(serde_json::to_string(&approve::pending(&p, 2_000)).unwrap());
    let run = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    for n in 1..=asks.len() {
        let id = uuid::Uuid::from_u128(n as u128).to_string();
        said.push(serde_json::to_string(&run.block_on(approve::decide(&p, &no_cli, &[], &id, true, &|| 2_000))).unwrap());
    }
    println!("<<<{}>>>", serde_json::to_string(&said).unwrap());
}

#[test]
fn proposal_previews_never_carry_a_config_value() {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    // The four markers beside the line the flag goes on, and a fifth in a
    // one-line entry, where the flag would share its line.
    let codex = home.join(".codex/config.toml");
    fs::create_dir_all(codex.parent().unwrap()).unwrap();
    fs::write(&codex, MARKED_CODEX).unwrap();
    let antigravity = home.join(".gemini/config/mcp_config.json");
    fs::create_dir_all(antigravity.parent().unwrap()).unwrap();
    fs::write(&antigravity, format!("{{\"mcpServers\":{{\"docs\":{{\"command\":\"x\",\"env\":{{\"T\":\"{FIFTH_MARKER}\"}}}}}}}}\n")).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_proposal_replies", "--ignored", "--nocapture", "--test-threads=1"])
        .env_clear()
        .env("HOME", &home)
        .env("HANGER_TEST_HOME", &home)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "child failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
    let start = stdout.find("<<<").unwrap_or_else(|| panic!("no reply:\n{stdout}")) + 3;
    let said: Vec<String> = serde_json::from_str(&stdout[start..stdout[start..].find(">>>").unwrap() + start]).unwrap();

    // The files hold the values; the switches happened; Rust read them.
    assert!(fs::read_to_string(&codex).unwrap().contains("enabled = false"), "the Codex approval did not switch");
    assert!(fs::read_to_string(&antigravity).unwrap().contains(FIFTH_MARKER));
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].contains("\"count\":2") && said[0].contains("\"type\":\"withheld\""), "{}", said[0]);
    let raw_homes = [home.to_str().unwrap().to_string(), dir.path().join("home").to_str().unwrap().to_string()];
    for text in &said {
        assert!(text.contains("\"Ok\"") || text.contains("\"proposals\""), "{text}");
        for marker in SWITCH_MARKERS.iter().chain([&FIFTH_MARKER]) {
            assert!(!text.contains(marker), "{marker} reached the webview: {text}");
        }
        for raw in &raw_homes {
            assert!(!text.contains(raw.as_str()), "the raw home reached the webview: {text}");
        }
    }
}

#[test]
fn a_serialised_tool_carries_findings_and_no_value() {
    let json = serde_json::to_string(&tool_with_a_credential()).expect("serialise");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["findings"][0]["key"], "X_TOKEN");
    assert_eq!(v["findings"][0]["pattern"], "api-key-sk");
    assert!(!json.contains("REDACT_ME_1"), "a credential reached the IPC payload: {json}");
}

/// A source entry holding the four switch markers, copied, added to and
/// removed from: no marker reaches a reply, and the form's `NewServer` holds
/// references only, so the env name and value of a literal are not in it.
/// (A `NewServer` does carry the launch command and arguments: the form shows
/// them, and `context` is where those stay out.)
#[tokio::test]
async fn entry_replies_never_carry_a_config_value() {
    use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
    let row = |host_id, file| EntryRow { host_id, tier: ScopeTier::Global, file: Some(file), env_refs: true, header_refs: true, urls: true, confirmed: "test" };
    let rows = [row("codex", ".codex/config.toml"), row("gemini", ".gemini/settings.json")];

    let bench = switch_bench(".claude.json", MARKED_CLAUDE);
    fs::create_dir_all(bench.file(".codex")).unwrap();
    fs::create_dir_all(bench.file(".gemini")).unwrap();
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let claude_key = RegistrationKey::new(&bench.file(".claude.json").to_string_lossy(), "alpha").to_string();

    let form = ops::entry_for_key(&bench.places, &claude_key).unwrap();
    let wire = serde_json::to_string(&form).unwrap();
    for marker in [SWITCH_ENV_NAME, SWITCH_ENV_VALUE] {
        assert!(!wire.contains(marker), "{marker} reached the form: {wire}");
    }

    let copied = ops::copy_for_with(&rows, &bench.places, &cli, "codex", &claude_key, Some("copied".to_string()), |_| None).await.unwrap();
    // The copy did carry the literal, file to file, and the reply says nothing of it.
    assert!(fs::read_to_string(bench.file(".codex/config.toml")).unwrap().contains(SWITCH_ENV_VALUE));
    let added = ops::add_for_with(&rows, &bench.places, &cli, "gemini", form, |_| None).await.unwrap();
    let copied_key = RegistrationKey::new(&bench.file(".codex/config.toml").to_string_lossy(), "copied").to_string();
    let removed = ops::remove_for_with(&rows, &bench.places, &cli, "codex", &copied_key, |_| None).await.unwrap();

    for reply in [copied, added, removed] {
        let wire = serde_json::to_string(&reply).unwrap();
        for marker in SWITCH_MARKERS {
            assert!(!wire.contains(marker), "{marker} reached a reply: {wire}");
        }
    }
}

#[tokio::test]
async fn engine_status_never_carries_an_email_or_key_fragment() {
    use std::os::unix::fs::PermissionsExt;
    use tauri_app_lib::engine_status::status::{gather, EngineStatusReply};
    let t = tempfile::tempdir().unwrap();
    let bin = t.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fakes = [
        ("claude", r#"case "$1" in auth) echo '{"loggedIn":true,"authMethod":"claude.ai","email":"someone@example.com","orgName":"Acme"}';; *) echo '2.1.332 (Claude Code)';; esac"#),
        ("codex", r#"case "$1" in login) echo 'Logged in using an API key - sk-proj-***ABCD';; *) echo 'codex-cli 0.171.0';; esac"#),
    ];
    for (name, body) in fakes {
        let p = bin.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:/bin:/usr/bin", bin.display());
    let engines = gather(t.path(), &path, std::time::Duration::from_secs(2), |_| None).await;
    let json = serde_json::to_string(&EngineStatusReply { engines, checks_on: true }).unwrap();
    assert!(json.contains("claude.ai") && json.contains("api_key"), "the fakes did not run: {json}");
    for leak in ["someone@example.com", "Acme", "sk-proj", "ABCD"] {
        assert!(!json.contains(leak), "{leak} leaked into {json}");
    }
}

// Guards that no raw stream text reaches the serialised reply: nothing in
// `EngineStatus` carries free text, so this fails if someone adds such a field
// and fills it from stderr. It does not prove stderr is dropped after parsing.
#[tokio::test]
async fn engine_status_never_carries_stderr_text_beyond_the_state() {
    use std::os::unix::fs::PermissionsExt;
    use tauri_app_lib::engine_status::status::{gather, EngineStatusReply};
    let t = tempfile::tempdir().unwrap();
    let bin = t.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let body = r#"case "$1" in login) echo 'Logged in using ChatGPT - someone@example.com Acme sk-proj-***ABCD' >&2;; *) echo 'codex-cli 0.172.0';; esac"#;
    let p = bin.join("codex");
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:/bin:/usr/bin", bin.display());
    let engines = gather(t.path(), &path, std::time::Duration::from_secs(2), |_| None).await;
    let json = serde_json::to_string(&EngineStatusReply { engines, checks_on: true }).unwrap();
    assert!(json.contains("chatgpt"), "the fake did not run: {json}");
    for leak in ["someone@example.com", "Acme", "sk-proj", "ABCD"] {
        assert!(!json.contains(leak), "{leak} leaked into {json}");
    }
}

/// `get_mcp_server_entry` is `ops::entry_fill_for_key`. The form it fills carries
/// the launch command and arguments (the form shows them) and the NAMES of the
/// literals a copy carries, never a value.
#[test]
fn registry_and_entry_commands_carry_no_value() {
    let bench = switch_bench(".claude.json", MARKED_CLAUDE);
    let key = RegistrationKey::new(&bench.file(".claude.json").to_string_lossy(), "alpha").to_string();
    let form = ops::entry_fill_for_key(&bench.places, &key).unwrap();
    let wire = serde_json::to_string(&form).unwrap();
    assert!(wire.contains(SWITCH_COMMAND) && wire.contains(SWITCH_ARG), "the form lost the launch: {wire}");
    // The reply names the literal a copy carries, and never holds its value.
    assert_eq!(form.literal_keys, [SWITCH_ENV_NAME]);
    assert!(!wire.contains(SWITCH_ENV_VALUE), "{SWITCH_ENV_VALUE} reached the form: {wire}");
    let server_only = serde_json::to_string(&form.server).unwrap();
    assert!(!server_only.contains(SWITCH_ENV_NAME), "the literal's name sits in the server, not beside it: {server_only}");
}

/// `known_project` is every project-taking command's lookup, so an error text
/// leaving it would leave them all: its only `to_string()` is the literal code.
/// A text guard like the one below; it panics when the function is not found.
#[test]
fn known_project_fails_with_a_code_and_nothing_else() {
    let lib = include_str!("../src/lib.rs");
    let start = lib.find("fn known_project(").expect("known_project not found in lib.rs");
    let rest = &lib[start..];
    let body: String = rest[..rest.find("\n}\n").expect("known_project has no end")]
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!body.contains("format!"), "known_project formats an error: {body}");
    assert!(body.contains("\"not_found\".to_string()"), "known_project sends no code: {body}");
    for (at, _) in body.match_indices("to_string()") {
        assert!(body[..at].ends_with("\"not_found\"."), "known_project turns something other than its code into text: {body}");
    }
}

/// The import waits up to 30 s for another writer, and a plain command waits on the main thread.
/// A text guard like the one above; it panics when the function is not found.
#[test]
fn import_preferences_runs_off_the_main_thread() {
    let lib = include_str!("../src/lib.rs");
    let start = lib.find("fn import_preferences(").expect("import_preferences not found in lib.rs");
    assert!(lib[..start].trim_end().ends_with("#[tauri::command(async)]"), "import_preferences is not `(async)`");
}

/// A text guard over `src/lib.rs`, not a call of the commands (a
/// `#[tauri::command]` cannot be called without an app). For each of the seven (the name keeps "six":
/// `check_new_server` joined the six)
/// add, remove, copy, judge and Registry commands it reads the body, up to the next
/// `#[tauri::command]` or top-level `fn`, and asserts that no error leaves it
/// as anything but `.code().to_string()`, and that the two writers call
/// `invalidate_previews()`. It cannot see an error converted in a helper a
/// body calls, nor a call that is present but dead; whole comment lines are skipped, so a commented-out call is red.
/// Its limits: a `/* ... */` block comment, a trailing `// ...` comment and a string literal holding
/// `format!`, `to_string()` or `invalidate_previews()` are all read as code; and a command declared with
/// an attribute argument (`#[tauri::command(async)]`) is not a boundary, so the body of the one before
/// it would run on into it. It panics when a command cannot be found, so a rename cannot disarm it.
#[test]
fn the_six_wrappers_send_codes_and_the_writers_invalidate() {
    let lib = include_str!("../src/lib.rs");
    let six = ["search_mcp_registry", "get_mcp_registry_entry", "get_mcp_server_entry", "check_new_server", "add_mcp_server", "remove_mcp_server"];
    for name in six {
        let start = ["async fn ", "fn "].iter().find_map(|k| lib.find(&format!("{k}{name}("))).unwrap_or_else(|| panic!("{name} not found in lib.rs"));
        let rest = &lib[start..];
        let end = rest[1..].find("#[tauri::command]").map(|n| n + 1).unwrap_or(rest.len());
        let body = &rest[..end];
        let body = body.lines().take_while(|l| !l.starts_with("fn ") || l.contains(name)).filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert!(body.contains("{"), "{name} has no body");
        assert!(!body.contains("format!"), "{name} formats an error: {body}");
        for (at, _) in body.match_indices("to_string()") {
            assert!(body[..at].ends_with(".code()."), "{name} turns something other than a code into text: {body}");
        }
        if name != "get_mcp_server_entry" {
            assert!(body.contains(".code().to_string()"), "{name} sends no code: {body}");
        }
        if name == "add_mcp_server" || name == "remove_mcp_server" {
            assert!(body.contains("invalidate_previews()"), "{name} does not invalidate previews");
        }
    }
    let handler = &lib[lib.find("generate_handler!").expect("generate_handler!")..];
    for name in six {
        assert!(handler.contains(&format!("{name},")), "{name} is not registered");
    }
}

/// `check_mcp_server_entry` was the old Add server form's check of a typed entry. The screen that replaced it asks
/// `check_new_server`, which answers the same findings and more, so the command is gone: its only caller was deleted
/// (docs/ipc.md entry 52 is retired, and the number is kept because other documents cite entries by it).
#[test]
fn the_old_entry_check_is_not_a_command_any_more() {
    let lib = include_str!("../src/lib.rs");
    assert!(!lib.contains("fn check_mcp_server_entry"), "check_mcp_server_entry is still defined");
    assert!(!lib.contains("check_mcp_server_entry,"), "check_mcp_server_entry is still registered");
}

/// What the agent's commands may put on the wire. The setup reply has a fixed
/// set of fields and `state` is a source, never a value; the events are a closed
/// enum of ids, tool names and codes. `SecretKey` has no `Serialize`, and its
/// `compile_fail` doctest keeps it that way. The text half reads `lib.rs`: the
/// wrappers format no error and send codes alone.
#[test]
fn agent_setup_and_events_never_carry_a_key_or_helper() {
    use tauri_app_lib::agent::event::{AgentEvent, Outcome};
    use tauri_app_lib::agent::key::KeySource;
    use tauri_app_lib::agent::keystore::Provider;
    use tauri_app_lib::agent::models::{AgentSetup, ProviderSetup};

    let secret = "sk-ant-test-0000";
    for state in [KeySource::Keychain, KeySource::Shell, KeySource::None] {
        let reply = AgentSetup {
            providers: Provider::ALL.map(|provider| ProviderSetup { provider, state, model: Some("a-model".into()) }).to_vec(),
            selected: Some(Provider::Anthropic),
            auto: false,
            busy: false,
        };
        let wire = serde_json::to_value(&reply).unwrap();
        let mut fields: Vec<&str> = wire.as_object().unwrap().keys().map(String::as_str).collect();
        fields.sort();
        assert_eq!(fields, ["auto", "busy", "providers", "selected"]);
        for p in wire["providers"].as_array().unwrap() {
            let mut fields: Vec<&str> = p.as_object().unwrap().keys().map(String::as_str).collect();
            fields.sort();
            assert_eq!(fields, ["model", "provider", "state"]);
            assert!(["keychain", "shell", "none"].contains(&p["state"].as_str().unwrap()), "{p}");
        }
        assert!(!wire.to_string().contains(secret));
    }
    let events = [
        AgentEvent::Started { run_id: "r".into() },
        AgentEvent::ToolCalled { tool: "reach".into(), detail: None },
        AgentEvent::ProposalFiled { proposal_id: "p".into() },
        AgentEvent::Finished { outcome: Outcome::Failed { code: "api_error".into(), detail: None }, turns: Some(1), tokens: Some(1200), ttft_ms: None, worked_ms: 7 },
        AgentEvent::Answered { answer: tauri_app_lib::agent::answer::Answer { blocks: vec![], shortened: false } },
        AgentEvent::TurnStarted { turn: 1 },
        AgentEvent::TextDelta { turn: 1, text: "t".into() },
        AgentEvent::ToolFinished { tool: "reach".into(), ok: true, ms: 3 },
        AgentEvent::TurnEnded { turn: 1, calls: 0 },
    ];
    let shapes: Vec<Vec<String>> = events
        .iter()
        .map(|e| {
            let wire = serde_json::to_value(e).unwrap();
            let mut keys: Vec<String> = wire.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        })
        .collect();
    assert_eq!(shapes[0], ["kind", "run_id"]);
    assert_eq!(shapes[1], ["kind", "tool"]);
    assert_eq!(shapes[2], ["kind", "proposal_id"]);
    // `ttft_ms` is present as null when nothing streamed, never missing.
    assert_eq!(shapes[3], ["kind", "outcome", "tokens", "ttft_ms", "turns", "worked_ms"]);
    assert_eq!(serde_json::to_value(&events[3]).unwrap()["ttft_ms"], serde_json::Value::Null);
    assert_eq!(shapes[4], ["answer", "kind"]);
    assert_eq!(shapes[5], ["kind", "turn"]);
    assert_eq!(shapes[6], ["kind", "text", "turn"]);
    assert_eq!(shapes[7], ["kind", "ms", "ok", "tool"]);
    assert_eq!(shapes[8], ["calls", "kind", "turn"]);
    let kinds: Vec<String> = events.iter().map(|e| serde_json::to_value(e).unwrap()["kind"].as_str().unwrap().to_string()).collect();
    assert_eq!(&kinds[5..], ["turn_started", "text_delta", "tool_finished", "turn_ended"]);

    let lib = include_str!("../src/lib.rs");
    for name in ["get_agent_setup", "start_agent_run", "cancel_agent_run", "list_agent_threads", "get_agent_thread"] {
        let start = ["async fn ", "fn "].iter().find_map(|k| lib.find(&format!("{k}{name}("))).unwrap_or_else(|| panic!("{name} not found in lib.rs"));
        let rest = &lib[start..];
        let body: String = rest[..rest.find("\n}\n").expect("no end")].lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert!(!body.contains("format!") && !body.contains("e.to_string()"), "{name} formats an error: {body}");
        for (at, _) in body.match_indices("to_string()") {
            assert!(body[..at].ends_with("\"not_running\".") || body[..at].ends_with(".run_id()."), "{name} turns something other than a code into text: {body}");
        }
        assert!(lib[lib.find("generate_handler!").unwrap()..].contains(&format!("{name},")), "{name} is not registered");
    }
}
