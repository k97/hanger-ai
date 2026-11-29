//! One agent run, end to end, against a fake `claude`: the folder it gets, the
//! scope it is given, what it is allowed to see in its environment, and what
//! is recorded. No Tauri runtime: the orchestration takes a sink.
//!
//! Every child here starts from a cleared environment (the fake is spawned by
//! `run_streaming`, which clears it), and every key is a made-up string.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs as unix_fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri_app_lib::agent::claude::{AgentEvent, Outcome};
use tauri_app_lib::agent::key::{spawn_auth, KeySource};
use tauri_app_lib::agent::run::{
    child_env, prepare, readiness, scope_for, RunConfig, RunRecord, Runs, Subject, Subscription, VersionCheck, AGENT_ENGINES, MIN_CLAUDE,
};
use tauri_app_lib::engine_status::stream::{run_streaming, CancelToken};
use tauri_app_lib::domain::RegistrationKey;
use tauri_app_lib::mcp_server::agent::filed_path;
use tauri_app_lib::mcp_server::tools::public_key;
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at, ServerPlaces};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

const KEY: &str = "sk-ant-test-0000";
const ONE_TOOL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/agent/one_tool.jsonl");

struct Bench {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    log: PathBuf,
    cfg: RunConfig,
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A `claude` that answers `--version` and `auth status`, and otherwise logs
/// how it was started into `log` and then runs `body`.
fn fake_claude(path: &Path, log: &Path, version: &str, body: &str) {
    script(
        path,
        &format!(
            r#"case "$1" in
--version) echo "{version} (Claude Code)"; exit 0;;
auth) echo '{{"loggedIn":true,"authMethod":"claude.ai"}}'; exit 0;;
esac
LOG='{log}'
echo "$@" > "$LOG/argv"
env > "$LOG/env"
pwd > "$LOG/pwd"
ls -A > "$LOG/cwdlist"
cat > "$LOG/stdin"
{body}"#,
            log = log.display()
        ),
    );
}

struct Opts<'a> {
    version: &'a str,
    engine: Option<&'a str>,
    shell_key: Option<&'a str>,
    body: String,
}

impl Default for Opts<'_> {
    fn default() -> Self {
        Opts { version: MIN_CLAUDE, engine: Some("claude-code"), shell_key: Some(KEY), body: format!("cat '{ONE_TOOL}'") }
    }
}

fn bench(o: Opts) -> Bench {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    let log = base.join("log");
    fs::create_dir_all(&log).unwrap();
    fs::create_dir_all(&home).unwrap();
    let places = server_places_at(&home, Path::new("/"));
    let store = PreferencesStore::new(&places.db_path).unwrap();
    store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    if let Some(engine) = o.engine {
        store.set_preference("agent_engine", engine).unwrap();
    }
    fake_claude(&base.join("bin/claude"), &log, o.version, &o.body);
    let shell = base.join("fakeshell");
    // The real key script runs, as a login shell would run it, over an environment that has the key
    // or not; what it printed is kept so a test can see what crossed the pipe.
    let export = o.shell_key.map(|k| format!("ANTHROPIC_API_KEY='{k}'\nexport ANTHROPIC_API_KEY\n")).unwrap_or_default();
    script(&shell, &format!("echo ran >> '{log}/shell'\n{export}eval \"$4\" | tee -a '{log}/shout'", log = log.display()));
    let cfg = RunConfig {
        places,
        app_exe: PathBuf::from("/Applications/Hanger AI.app/Contents/MacOS/tauri-app"),
        shell,
        path_env: format!("{}:/usr/bin:/bin:/opt/login-shell-marker", base.join("bin").display()),
        timeout: Duration::from_secs(60),
    };
    Bench { _tmp: tmp, home, log, cfg }
}

type Events = Arc<Mutex<Vec<AgentEvent>>>;

async fn go(b: &Bench, runs: &Runs, question: &str) -> Result<(String, RunRecord, Vec<AgentEvent>), String> {
    let prepared = match prepare(&b.cfg, runs, Subject::Machine, question).await {
        Ok(p) => p,
        Err(code) => return Err(code),
    };
    let id = prepared.run_id().to_string();
    let seen: Events = Events::default();
    let sink = seen.clone();
    let record = prepared.run(move |e| sink.lock().unwrap().push(e)).await;
    let events = seen.lock().unwrap().clone();
    Ok((id, record, events))
}

fn run_dir(b: &Bench, id: &str) -> PathBuf {
    b.cfg.places.agent_runs.join(id)
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

#[tokio::test]
async fn readiness_reports_missing_old_and_ready() {
    let none = bench(Opts { engine: None, ..Opts::default() });
    let r = readiness(&none.cfg, &Runs::default()).await.unwrap();
    assert_eq!(r.engine_id, None);

    let old = bench(Opts { version: "2.1.331", ..Opts::default() });
    let r = readiness(&old.cfg, &Runs::default()).await.unwrap();
    assert_eq!(r.engine_id.as_deref(), Some("claude-code"));
    assert!(r.installed);
    assert_eq!(r.version, Some(VersionCheck::Known { version: "2.1.331".into(), ok: false }));

    let ready = bench(Opts::default());
    let r = readiness(&ready.cfg, &Runs::default()).await.unwrap();
    assert!(r.installed);
    assert_eq!(r.version, Some(VersionCheck::Known { version: MIN_CLAUDE.into(), ok: true }));
    assert_eq!(r.key, KeySource::Shell);
    assert_eq!(r.subscription, Some(Subscription::Yes));
    assert!(!r.busy);
}

#[tokio::test]
async fn there_is_no_default_engine() {
    let b = bench(Opts { engine: None, ..Opts::default() });
    assert_eq!(go(&b, &Runs::default(), "hello").await.err().as_deref(), Some("no_engine"));
    // An engine id that is not one Hanger can run is no engine either.
    let b = bench(Opts { engine: Some("not-an-engine"), ..Opts::default() });
    assert_eq!(go(&b, &Runs::default(), "hello").await.err().as_deref(), Some("no_engine"));
    assert_eq!(AGENT_ENGINES, &["claude-code"]);
}

#[tokio::test]
async fn start_refuses_what_it_cannot_run() {
    let old = bench(Opts { version: "2.1.331", ..Opts::default() });
    assert_eq!(go(&old, &Runs::default(), "hello").await.err().as_deref(), Some("needs_update"));
    let keyless = bench(Opts { shell_key: None, ..Opts::default() });
    assert_eq!(go(&keyless, &Runs::default(), "hello").await.err().as_deref(), Some("no_key"));
    let mut missing = bench(Opts::default());
    missing.cfg.path_env = "/usr/bin:/bin".into();
    assert_eq!(go(&missing, &Runs::default(), "hello").await.err().as_deref(), Some("not_installed"));
    // A refused start leaves no run folder behind.
    assert!(!keyless.cfg.places.agent_runs.exists());
}

#[tokio::test]
async fn a_run_starts_in_an_empty_cwd_under_the_data_dir() {
    let b = bench(Opts::default());
    let (id, record, events) = go(&b, &Runs::default(), "what reaches claude?").await.unwrap();
    let expected = b.cfg.places.agent_runs.join(&id).join("cwd");
    assert!(expected.starts_with(data_dir_for(&b.home)));
    assert_eq!(read(b.log.join("pwd")).trim(), expected.to_string_lossy());
    assert_eq!(read(b.log.join("cwdlist")), "", "the cwd held a file at spawn");
    assert_eq!(events.first(), Some(&AgentEvent::Started { run_id: id }));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { outcome: Outcome::Answered, .. })));
    assert_eq!(record.outcome, Some(Outcome::Answered));
    assert_eq!(record.tools_called, ["list_engines"]);
}

#[tokio::test]
async fn the_child_gets_the_key_in_env_and_nowhere_else() {
    let body = format!("[ \"$ANTHROPIC_API_KEY\" = '{KEY}' ] || exit 3\ncp \"$HOME/scope.json\" \"$HOME/mcp-config.json\" \"$LOG/\"\ncat '{ONE_TOOL}'");
    let b = bench(Opts { body, ..Opts::default() });
    let (id, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
    assert_eq!(record.outcome, Some(Outcome::Answered), "the child did not get the key");
    assert!(read(b.log.join("env")).contains(&format!("ANTHROPIC_API_KEY={KEY}")), "the fake never saw the key");
    let dir = run_dir(&b, &id);
    // scope.json and mcp-config.json are gone after the run, so the fake copied them while it was live.
    for file in ["scope.json", "mcp-config.json"] {
        let copy = read(b.log.join(file));
        assert!(!copy.is_empty() && !copy.contains(KEY), "{file} is missing or holds the key");
    }
    assert!(!read(dir.join("record.json")).contains(KEY), "record.json holds the key");
    assert!(!read(filed_path(&b.cfg.places.agent_runs, &id)).contains(KEY));
    assert!(!read(b.log.join("argv")).contains(KEY), "the key is on the command line");
    assert!(!format!("{events:?}{record:?}").contains(KEY), "the key reached an event or the record");
    let readiness = serde_json::to_string(&readiness(&b.cfg, &Runs::default()).await.unwrap()).unwrap();
    assert!(!readiness.contains(KEY));
}

#[tokio::test]
async fn the_child_gets_the_login_shell_path() {
    let b = bench(Opts::default());
    go(&b, &Runs::default(), "q").await.unwrap();
    let env = read(b.log.join("env"));
    assert!(env.lines().any(|l| l == format!("PATH={}", b.cfg.path_env)), "PATH is not the login shell's: {env}");
    // Exactly PATH, HOME and the key, plus what a shell adds for itself.
    for name in ["CLAUDE_CODE_CHILD_SESSION", "USER", "SHELL", "TMPDIR"] {
        assert!(!env.lines().any(|l| l.starts_with(&format!("{name}="))), "{name} leaked: {env}");
    }
}

fn tree(root: &Path, skip: &Path, out: &mut Vec<(PathBuf, u64, std::time::SystemTime)>) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        if path == skip {
            continue;
        }
        let meta = fs::symlink_metadata(&path).unwrap();
        out.push((path.clone(), meta.len(), meta.modified().unwrap()));
        if meta.is_dir() {
            tree(&path, skip, out);
        }
    }
}

#[tokio::test]
async fn the_child_runs_with_the_run_folder_as_home() {
    let b = bench(Opts { body: format!("cp \"$HOME/mcp-config.json\" \"$LOG/\"\ncat '{ONE_TOOL}'"), ..Opts::default() });
    let skip = data_dir_for(&b.home);
    let mut before = Vec::new();
    tree(&b.home, &skip, &mut before);
    let (id, _, _) = go(&b, &Runs::default(), "q").await.unwrap();
    let dir = run_dir(&b, &id);
    let env = read(b.log.join("env"));
    assert!(env.lines().any(|l| l == format!("HOME={}", dir.display())), "HOME is not the run folder: {env}");
    let mut after = Vec::new();
    tree(&b.home, &skip, &mut after);
    assert_eq!(before, after, "something under the real home changed");

    // The file is gone once the run ends; the fake copied it (a copy keeps the 0600 mode) while it was live.
    let config_path = dir.join("mcp-config.json");
    let copy = b.log.join("mcp-config.json");
    assert_eq!(fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600);
    let config: serde_json::Value = serde_json::from_str(&read(&copy)).unwrap();
    assert_eq!(config["mcpServers"]["hanger"]["env"]["HOME"], b.home.to_string_lossy().as_ref());
    let argv = read(b.log.join("argv"));
    assert!(argv.contains(&config_path.to_string_lossy().to_string()), "the config path is not on argv: {argv}");
    // The run folder sits under the real home, so the config path is taken out before looking for the home.
    let rest = argv.replace(&config_path.to_string_lossy().to_string(), "");
    assert!(!rest.contains(&b.home.to_string_lossy().to_string()), "the real home is on the command line: {argv}");
}

#[tokio::test]
async fn a_stale_key_in_hangers_own_environment_never_reaches_the_child() {
    let b = bench(Opts::default());
    std::env::set_var("ANTHROPIC_API_KEY", "sk-ant-stale");
    let dir = b.home.join("cwd");
    fs::create_dir_all(&dir).unwrap();
    let envs = child_env(&b.cfg.path_env, &b.home, None);
    assert_eq!(envs.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["PATH", "HOME"]);
    let claude = b.cfg.path_env.split(':').next().map(|d| Path::new(d).join("claude")).unwrap();
    run_streaming(&claude, &[], Some(b"q"), &envs, &dir, Duration::from_secs(20), CancelToken::new(), |_| {}).await;
    std::env::remove_var("ANTHROPIC_API_KEY");
    let env = read(b.log.join("env"));
    assert!(env.contains("PATH="), "the fake did not run: {env:?}");
    assert!(!env.contains("ANTHROPIC_API_KEY"), "a stale key reached the child: {env}");
    // And with a key, it is the one entry added.
    let (_, auth) = spawn_auth(&b.cfg.shell, Duration::from_secs(5)).await;
    let with = child_env(&b.cfg.path_env, &b.home, auth.as_ref());
    assert_eq!(with.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["PATH", "HOME", "ANTHROPIC_API_KEY"]);
}

fn engine_fixture() -> (tempfile::TempDir, ServerPlaces, String, String, String) {
    let tmp = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    fs::create_dir_all(&home).unwrap();
    let places = server_places_at(&home, Path::new("/"));
    // Claude Code declares one server.
    fs::write(home.join(".claude.json"), r#"{"mcpServers":{"github":{"command":"x"}}}"#).unwrap();
    let store = PreferencesStore::new(&places.db_path).unwrap();
    let agents = home.join(".agents");
    let claude = home.join(".claude");
    let gemini = home.join(".gemini");
    for d in [agents.join("skills"), claude.clone(), gemini.clone()] {
        fs::create_dir_all(d).unwrap();
    }
    // Claude's skills directory is a link into the shared store; Gemini links nothing.
    unix_fs::symlink(agents.join("skills"), claude.join("skills")).unwrap();
    let claude_id = store.upsert_engine("claude_code", "Claude Code", claude.to_str().unwrap(), 1).unwrap();
    let gemini_id = store.upsert_engine("gemini", "Gemini CLI", gemini.to_str().unwrap(), 1).unwrap();
    let store_root = store.upsert_root("engine_global", agents.to_str().unwrap(), None, ".agents", 1).unwrap();
    store.upsert_root("engine_global", claude.to_str().unwrap(), Some(claude_id), ".claude", 1).unwrap();
    store.upsert_root("engine_global", gemini.to_str().unwrap(), Some(gemini_id), ".gemini", 1).unwrap();
    let shared = agents.join("skills/alpha.md");
    let gem_only = gemini.join("only.md");
    fs::write(&shared, "# alpha").unwrap();
    fs::write(&gem_only, "# only").unwrap();
    store.upsert_asset(store_root, None, "skill", "global", "alpha", shared.to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
    let gemini_root = store.upsert_root("engine_global", gemini.to_str().unwrap(), Some(gemini_id), ".gemini", 1).unwrap();
    store.upsert_asset(gemini_root, Some(gemini_id), "skill", "global", "only", gem_only.to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
    store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    let key = RegistrationKey::new(home.join(".claude.json").to_str().unwrap(), "github").to_string();
    (tmp, places, shared.to_string_lossy().into(), gem_only.to_string_lossy().into(), key)
}

#[test]
fn scope_for_an_engine_holds_its_items_and_reaching_assets() {
    let (_tmp, places, shared, gem_only, server_key) = engine_fixture();
    let scope = scope_for(&Subject::Engine { engine_id: "claude-code".into() }, &places).unwrap();
    assert!(!scope.machine);
    assert_eq!(scope.engine_ids, BTreeSet::from(["claude-code".to_string()]));
    // Real store keys, not public ids: a server's `config_path:name` and an asset's path.
    assert!(scope.asset_ids.contains(&server_key), "{:?}", scope.asset_ids);
    assert!(scope.asset_ids.contains(&shared), "{:?}", scope.asset_ids);
    assert!(!scope.asset_ids.contains(&gem_only), "{:?}", scope.asset_ids);

    let asset = scope_for(&Subject::Asset { asset_id: shared.clone() }, &places).unwrap();
    assert_eq!(asset.asset_ids, BTreeSet::from([shared]));
    assert!(asset.engine_ids.contains("claude-code") && !asset.engine_ids.contains("gemini"), "{:?}", asset.engine_ids);

    let machine = scope_for(&Subject::Machine, &places).unwrap();
    assert!(machine.machine && machine.engine_ids.is_empty() && machine.asset_ids.is_empty());
    assert_eq!(scope_for(&Subject::Engine { engine_id: "nobody".into() }, &places).err().as_deref(), Some("unknown_engine"));
}

#[test]
fn scope_for_an_asset_resolves_the_rows_raw_path_to_its_stored_key() {
    let (_tmp, places, shared, _gem, _key) = engine_fixture();
    let skills = std::path::Path::new(&shared).parent().unwrap();
    let alias = skills.parent().unwrap().parent().unwrap().join("alias");
    std::os::unix::fs::symlink(skills, &alias).unwrap();
    let raw = alias.join("alpha.md").to_string_lossy().to_string();
    assert_ne!(raw, shared);
    let scope = scope_for(&Subject::Asset { asset_id: raw }, &places).unwrap();
    assert_eq!(scope.asset_ids, BTreeSet::from([shared]));
    assert!(scope.engine_ids.contains("claude-code"), "{:?}", scope.engine_ids);
}

#[tokio::test]
async fn the_record_holds_hashes_not_text() {
    let b = bench(Opts { body: format!("cp \"$HOME/scope.json\" \"$LOG/\"\ncat '{ONE_TOOL}'"), ..Opts::default() });
    let question = "what-is-the-zebra-quartz-skill?";
    let (id, record, _) = go(&b, &Runs::default(), question).await.unwrap();
    assert_eq!(record.question_sha256, hex::encode(Sha256::digest(question.as_bytes())));
    let text = read(run_dir(&b, &id).join("record.json"));
    assert!(!text.contains("zebra-quartz"), "the question is in the record: {text}");
    let on_disk: RunRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(on_disk.run_id, id);
    assert_eq!(on_disk.engine_id, "claude-code");
    assert_eq!(on_disk.engine_version.as_deref(), Some(MIN_CLAUDE));
    assert_eq!(on_disk.key_source, KeySource::Shell);
    assert!(on_disk.ended_ms.is_some() && on_disk.started_ms <= on_disk.ended_ms.unwrap());
    assert_eq!((on_disk.turns, on_disk.cost_usd_estimate), (Some(2), Some(0.0123)));
    // The scope file is removed with the run; the fake copied it while it was live.
    let scope: serde_json::Value = serde_json::from_str(&read(b.log.join("scope.json"))).unwrap();
    assert_eq!(scope["machine"], true);
}

#[tokio::test]
async fn filed_proposals_reach_the_sink_and_the_record() {
    // The id lands in `filed` two seconds before the stream prints anything, so
    // the watcher, not the end-of-run read, has to be what sends it.
    let b = bench(Opts { body: format!("echo 0b1c2d3e-0000-4000-8000-0000000000a1 >> \"$HOME/filed\"\nsleep 2\ncat '{ONE_TOOL}'"), ..Opts::default() });
    let (_, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
    let filed = events.iter().position(|e| *e == AgentEvent::ProposalFiled { proposal_id: "0b1c2d3e-0000-4000-8000-0000000000a1".into() }).expect("no ProposalFiled");
    let called = events.iter().position(|e| matches!(e, AgentEvent::ToolCalled { .. })).unwrap();
    assert!(filed < called, "the watcher did not run while the child ran: {events:?}");
    assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })));
    assert_eq!(record.proposal_ids, ["0b1c2d3e-0000-4000-8000-0000000000a1"]);
}

#[tokio::test]
async fn a_second_run_while_one_is_live_is_busy() {
    let b = bench(Opts::default());
    let runs = Runs::default();
    let first = prepare(&b.cfg, &runs, Subject::Machine, "one").await.ok().unwrap();
    assert_eq!(readiness(&b.cfg, &runs).await.unwrap().busy, true);
    assert_eq!(go(&b, &runs, "two").await.err().as_deref(), Some("busy"));
    drop(first);
    assert!(go(&b, &runs, "three").await.is_ok(), "a dropped run still holds the slot");
}

async fn live_until_cancelled(b: &Bench, runs: &Runs) -> (RunRecord, Vec<AgentEvent>, i32) {
    let prepared = prepare(&b.cfg, runs, Subject::Machine, "q").await.ok().unwrap();
    let id = prepared.run_id().to_string();
    let seen: Events = Events::default();
    let sink = seen.clone();
    let task = tokio::spawn(async move { prepared.run(move |e| sink.lock().unwrap().push(e)).await });
    let pid_file = b.log.join("pid");
    for _ in 0..100 {
        if pid_file.exists() && !read(&pid_file).trim().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let pid: i32 = read(&pid_file).trim().parse().expect("the fake never started");
    assert!(runs.cancel(&id), "the live run was not found");
    let record = tokio::time::timeout(Duration::from_secs(20), task).await.expect("the run did not end").unwrap();
    let events = seen.lock().unwrap().clone();
    (record, events, pid)
}

fn gone(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists.
    unsafe { libc::kill(pid, 0) == -1 }
}

#[tokio::test]
async fn a_cancelled_run_records_cancelled_and_leaves_no_process() {
    let b = bench(Opts { body: "echo $$ > \"$LOG/pid\"\nexec sleep 30".into(), ..Opts::default() });
    let runs = Runs::default();
    let (record, events, pid) = live_until_cancelled(&b, &runs).await;
    assert_eq!(record.outcome, Some(Outcome::Cancelled));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { outcome: Outcome::Cancelled, .. })));
    assert!(gone(pid), "the child outlived its run");
    assert!(!runs.cancel("anything"), "a finished run is still cancellable");
    assert!(go(&bench(Opts::default()), &runs, "next").await.is_ok(), "the slot was not released");
}

#[tokio::test]
async fn an_unexpected_tool_stops_the_child_and_is_recorded() {
    let line = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"t","name":"Bash","input":{}}]}}"#;
    let b = bench(Opts { body: format!("echo $$ > \"$LOG/pid\"\nprintf '%s\\n' '{line}'\nexec sleep 30"), ..Opts::default() });
    let started = std::time::Instant::now();
    let (_, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(20), "the child was left running");
    assert_eq!(record.outcome, Some(Outcome::Failed { code: "unexpected_tool".into() }));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })));
    assert_eq!(events.iter().filter(|e| matches!(e, AgentEvent::Finished { .. })).count(), 1);
    assert!(gone(read(b.log.join("pid")).trim().parse().unwrap()));
}

#[tokio::test]
async fn a_question_over_2000_characters_is_refused() {
    let b = bench(Opts::default());
    let runs = Runs::default();
    // 2001 characters, 4002 bytes: the cap counts characters.
    assert_eq!(go(&b, &runs, &"é".repeat(2001)).await.err().as_deref(), Some("question_too_long"));
    assert_eq!(go(&b, &runs, "  \n ").await.err().as_deref(), Some("empty_question"));
    assert!(go(&b, &runs, &"é".repeat(2000)).await.is_ok());
}

#[tokio::test]
async fn run_files_are_0600_in_0700_folders() {
    let body = format!("echo 0b1c2d3e-0000-4000-8000-0000000000a1 >> \"$HOME/filed\"\nls -l \"$HOME\" > \"$LOG/live\"\ncat '{ONE_TOOL}'");
    let b = bench(Opts { body, ..Opts::default() });
    let (id, _, _) = go(&b, &Runs::default(), "q").await.unwrap();
    let mode = |p: PathBuf| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let dir = run_dir(&b, &id);
    assert_eq!(mode(dir.clone()), 0o700);
    assert_eq!(mode(dir.join("cwd")), 0o700);
    assert_eq!(mode(b.cfg.places.agent_runs.clone()), 0o700);
    assert_eq!(mode(dir.join("record.json")), 0o600);
    // scope.json and mcp-config.json are removed with the run; while it was live they were 0600.
    let live = read(b.log.join("live"));
    for file in ["scope.json", "mcp-config.json"] {
        assert!(live.lines().any(|l| l.starts_with("-rw-------") && l.ends_with(file)), "{file}: {live}");
    }
    // `filed` is the server's file; the fake's `echo >>` follows the umask, so only its folder is pinned here.
    assert!(dir.join("filed").exists());
    // No temp file is left from the record's rewrite.
    assert!(!dir.join("record.json.tmp").exists());
}

#[test]
fn the_agent_code_never_reaches_telemetry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // Every file under src/agent/, subdirectories included (agent/wire/ is one).
    let mut files: Vec<PathBuf> =
        walkdir::WalkDir::new(root.join("agent")).into_iter().map(Result::unwrap).filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect();
    files.push(root.join("mcp_server/agent.rs"));
    let names: Vec<String> = files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into()).collect();
    for expected in ["run.rs", "claude.rs", "key.rs", "agent.rs"] {
        assert!(names.iter().any(|n| n == expected), "the guard no longer reads {expected}: {names:?}");
    }
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        for needle in ["crate::telemetry", "telemetry::"] {
            assert!(!text.contains(needle), "{} reaches telemetry ({needle})", file.display());
        }
    }
}

#[tokio::test]
async fn a_line_that_is_not_a_uuid_or_not_finished_is_never_emitted() {
    let good = "0b1c2d3e-0000-4000-8000-0000000000a2";
    let body = format!("printf 'not-a-uuid\\n../../etc\\n%s\\n%s' '{good}' '0b1c2d3e-0000-4000-8000-0000000000a3' >> \"$HOME/filed\"\ncat '{ONE_TOOL}'");
    let b = bench(Opts { body, ..Opts::default() });
    let (_, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
    // Only the finished uuid line counts; the last line has no newline yet.
    assert_eq!(record.proposal_ids, [good]);
    let filed: Vec<_> = events.iter().filter(|e| matches!(e, AgentEvent::ProposalFiled { .. })).collect();
    assert_eq!(filed, [&AgentEvent::ProposalFiled { proposal_id: good.into() }]);
}

#[tokio::test]
async fn a_bad_subject_never_runs_the_key_shell() {
    let b = bench(Opts::default());
    let runs = Runs::default();
    let prep = |s| prepare(&b.cfg, &runs, s, "q");
    assert_eq!(prep(Subject::Engine { engine_id: "nobody".into() }).await.err().as_deref(), Some("unknown_engine"));
    assert_eq!(prep(Subject::Asset { asset_id: "/no/such/asset".into() }).await.err().as_deref(), Some("not_found"));
    assert!(!b.log.join("shell").exists(), "the key shell ran for a subject that was refused");
    assert!(!runs.is_live(), "a refused start kept the slot");
}

#[tokio::test]
async fn finished_goes_out_after_the_slot_is_free() {
    let b = bench(Opts::default());
    let runs = Runs::default();
    let prepared = prepare(&b.cfg, &runs, Subject::Machine, "q").await.ok().unwrap();
    let live_at_finished = Arc::new(Mutex::new(None));
    let (seen, probe) = (live_at_finished.clone(), runs.clone());
    prepared.run(move |e| if matches!(e, AgentEvent::Finished { .. }) { *seen.lock().unwrap() = Some(probe.is_live()) }).await;
    assert_eq!(*live_at_finished.lock().unwrap(), Some(false), "Finished went out while the slot was held");
}

const PROPOSAL: &str = "0b1c2d3e-0000-4000-8000-0000000000a1";

/// The fixture's result line with its `structured_output` swapped for `answer`.
fn with_answer(answer: &str) -> String {
    let stream = fs::read_to_string(ONE_TOOL).unwrap();
    let (head, last) = stream.trim_end().rsplit_once('\n').unwrap();
    let (before, _) = last.split_once(r#""structured_output":"#).unwrap();
    let (_, after) = last.split_once(r#","num_turns""#).unwrap();
    let path = std::env::temp_dir().join(format!("answer-{}.jsonl", uuid::Uuid::new_v4()));
    fs::write(&path, format!("{head}\n{before}\"structured_output\":{answer},\"num_turns\"{after}\n")).unwrap();
    path.to_string_lossy().into_owned()
}

#[tokio::test]
async fn the_answer_is_validated_in_the_run_and_sent_before_finished() {
    let stream = with_answer(&format!(
        r#"{{"blocks":[{{"kind":"text","text":"ok\u001b[0m"}},{{"kind":"proposal","proposal_id":"{PROPOSAL}"}},{{"kind":"proposal","proposal_id":"0b1c2d3e-0000-4000-8000-0000000000ff"}},{{"kind":"asset","asset_id":"/not/in/scope"}}]}}"#
    ));
    // Machine scope: nothing is out of scope here; the scope filter itself is pinned in agent_claude_tests.
    let b = bench(Opts { body: format!("echo {PROPOSAL} >> \"$HOME/filed\"\ncat '{stream}'"), ..Opts::default() });
    let prepared = prepare(&b.cfg, &Runs::default(), Subject::Machine, "q").await.unwrap();
    let seen: Events = Events::default();
    let sink = seen.clone();
    prepared.run(move |e| sink.lock().unwrap().push(e)).await;
    let events = seen.lock().unwrap().clone();
    let at = events.iter().position(|e| matches!(e, AgentEvent::Answered { .. })).expect("no Answered");
    assert!(matches!(events[at + 1], AgentEvent::Finished { outcome: Outcome::Answered, .. }));
    let AgentEvent::Answered { answer } = &events[at] else { unreachable!() };
    // A machine run is in scope everywhere, so only the text, the filed proposal and the asset survive.
    let wire = serde_json::to_string(answer).unwrap();
    assert!(wire.contains(PROPOSAL) && !wire.contains("0000000000ff") && !wire.contains('\u{1b}'), "{wire}");
}

#[tokio::test]
async fn an_answer_that_fails_the_schema_is_failed_not_shown() {
    for bad in [r#"{"blocks":"nope"}"#, r#"{"blocks":[{"kind":"html","text":"<b>"}]}"#, r#"{"blocks":[]}"#] {
        let stream = with_answer(bad);
        let b = bench(Opts { body: format!("cat '{stream}'"), ..Opts::default() });
        let (_, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
        assert!(!events.iter().any(|e| matches!(e, AgentEvent::Answered { .. })), "{bad}");
        let want = Outcome::Failed { code: "unreadable_answer".into() };
        assert!(matches!(events.last(), Some(AgentEvent::Finished { outcome, .. }) if *outcome == want), "{bad}");
        assert_eq!(record.outcome, Some(want));
    }
}

#[tokio::test]
async fn an_answer_missing_from_the_result_is_unreadable() {
    let stream = with_answer("null");
    let b = bench(Opts { body: format!("cat '{stream}'"), ..Opts::default() });
    let (_, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
    assert!(!events.iter().any(|e| matches!(e, AgentEvent::Answered { .. })));
    assert_eq!(record.outcome, Some(Outcome::Failed { code: "unreadable_answer".into() }));
}

#[tokio::test]
async fn a_run_that_did_not_answer_never_sends_answered() {
    // The fixture's answer is valid, but the run is cancelled before the result lands.
    let b = bench(Opts { body: format!("sleep 30\ncat '{ONE_TOOL}'"), ..Opts::default() });
    let runs = Runs::default();
    let prepared = prepare(&b.cfg, &runs, Subject::Machine, "q").await.unwrap();
    let id = prepared.run_id().to_string();
    let seen: Events = Events::default();
    let sink = seen.clone();
    let canceller = runs.clone();
    let task = tokio::spawn(async move { prepared.run(move |e| sink.lock().unwrap().push(e)).await });
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(canceller.cancel(&id));
    task.await.unwrap();
    let events = seen.lock().unwrap().clone();
    assert!(!events.iter().any(|e| matches!(e, AgentEvent::Answered { .. })));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { outcome: Outcome::Cancelled, .. })));
}

#[tokio::test]
async fn a_capped_run_with_a_valid_answer_sends_no_answered() {
    for (sub, want) in [("error_max_turns", Outcome::TurnsReached), ("error_max_budget_usd", Outcome::BudgetReached)] {
        let path = with_answer(r#"{"blocks":[{"kind":"text","text":"hi"}]}"#);
        fs::write(&path, fs::read_to_string(&path).unwrap().replace(r#""subtype":"success","is_error":false"#, &format!(r#""subtype":"{sub}","is_error":false"#))).unwrap();
        let b = bench(Opts { body: format!("cat '{path}'"), ..Opts::default() });
        let (_, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
        assert!(!events.iter().any(|e| matches!(e, AgentEvent::Answered { .. })), "{sub}");
        assert_eq!(record.outcome, Some(want), "{sub}");
    }
}

/// Gone or a zombie: with the runtime frozen nothing reaps the killed child.
fn dead(pid: i32) -> bool {
    let out = std::process::Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap();
    let stat = String::from_utf8_lossy(&out.stdout);
    stat.trim().is_empty() || stat.trim().starts_with('Z')
}

/// A real quit ends the process with `std::process::exit`: no destructor and no
/// task runs again. So the runtime that owns the run is frozen here, and the
/// kill must work from another thread without it.
#[test]
fn killing_the_live_group_ends_the_child_and_its_grandchild_with_the_run_task_frozen() {
    let b = bench(Opts { body: "sleep 300 &\necho $! > \"$LOG/gc\"\necho $$ > \"$LOG/pid\"\nwait".into(), ..Opts::default() });
    let (log, runs) = (b.log.clone(), Runs::default());
    let (up_tx, up_rx) = std::sync::mpsc::channel();
    let thread_runs = runs.clone();
    let worker = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let prepared = prepare(&b.cfg, &thread_runs, Subject::Machine, "q").await.ok().unwrap();
            let task = tokio::spawn(prepared.run(|_| {}));
            let gc = b.log.join("gc");
            loop {
                tokio::time::sleep(Duration::from_millis(50)).await;
                if !read(&gc).trim().is_empty() && !read(b.log.join("pid")).trim().is_empty() {
                    break;
                }
            }
            up_tx.send(()).unwrap();
            // The runtime's only thread is held: nothing in it can run, as after `process::exit`.
            std::thread::sleep(Duration::from_secs(4));
            let _ = task.await;
        });
    });
    up_rx.recv_timeout(Duration::from_secs(20)).expect("the fake never started");
    let (pid, gc): (i32, i32) = (read(log.join("pid")).trim().parse().unwrap(), read(log.join("gc")).trim().parse().unwrap());
    assert!(!dead(pid) && !dead(gc));
    assert!(runs.kill_live_group());
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline && !(dead(pid) && dead(gc)) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(dead(pid), "the child outlived the kill");
    assert!(dead(gc), "the grandchild outlived the kill");
    worker.join().unwrap();
}

#[test]
fn killing_with_no_live_run_signals_nothing() {
    assert!(!Runs::default().kill_live_group());
}

#[tokio::test]
async fn readiness_asks_whether_a_key_is_set_and_never_for_its_value() {
    let b = bench(Opts::default());
    let r = readiness(&b.cfg, &Runs::default()).await.unwrap();
    assert_eq!(r.key, KeySource::Shell);
    let printed = read(b.log.join("shout"));
    assert!(printed.contains("__HANGER_KEY_PRESENT__"), "{printed}");
    assert!(!printed.contains(KEY), "readiness made the shell print the key");
    let none = bench(Opts { shell_key: None, ..Opts::default() });
    assert_eq!(readiness(&none.cfg, &Runs::default()).await.unwrap().key, KeySource::None);
}

#[tokio::test]
async fn the_question_follows_one_line_naming_the_machine() {
    let b = bench(Opts::default());
    let question = "what reaches claude?";
    let (_, record, _) = go(&b, &Runs::default(), question).await.unwrap();
    let stdin = read(b.log.join("stdin"));
    assert!(stdin.starts_with("This question is about the whole machine.\n"), "{stdin}");
    assert!(stdin.ends_with(&format!("\n\n{question}")), "{stdin}");
    assert_eq!(record.question_sha256, hex::encode(Sha256::digest(question.as_bytes())), "the hash is of the question alone");
}

#[tokio::test]
async fn an_asset_question_names_the_asset_by_its_public_id_and_no_home_path() {
    let (tmp, places, shared, _, _) = engine_fixture();
    let mut b = bench(Opts::default());
    PreferencesStore::new(&places.db_path).unwrap().set_preference("agent_engine", "claude-code").unwrap();
    b.cfg.places = places;
    let prepared = prepare(&b.cfg, &Runs::default(), Subject::Asset { asset_id: shared.clone() }, "q?").await.ok().unwrap();
    prepared.run(|_| {}).await;
    let stdin = read(b.log.join("stdin"));
    assert!(stdin.starts_with("This question is about "), "{stdin}");
    assert!(stdin.contains(&public_key(&shared)), "{stdin}");
    let home = fs::canonicalize(tmp.path()).unwrap();
    assert!(!stdin.contains(home.to_str().unwrap()) && !stdin.contains(&shared), "a raw path reached the model: {stdin}");
}

fn tidy(dir: &Path) -> bool {
    !dir.join("mcp-config.json").exists() && !dir.join("scope.json").exists()
}

/// Both files are listed by the fake while the child is alive: the child and the agent-mode server read them.
const LISTS_BOTH: &str = "[ -f \"$HOME/mcp-config.json\" ] && [ -f \"$HOME/scope.json\" ] && echo both > \"$LOG/live\"";

#[tokio::test]
async fn an_answered_run_keeps_its_record_and_drops_the_config_and_scope() {
    let b = bench(Opts { body: format!("{LISTS_BOTH}\ncat '{ONE_TOOL}'"), ..Opts::default() });
    let (id, record, _) = go(&b, &Runs::default(), "q").await.unwrap();
    let dir = run_dir(&b, &id);
    assert_eq!(record.outcome, Some(Outcome::Answered));
    assert_eq!(read(b.log.join("live")).trim(), "both", "a live run lost a file its child reads");
    let kept: RunRecord = serde_json::from_str(&read(dir.join("record.json"))).unwrap();
    assert_eq!(kept.outcome, Some(Outcome::Answered));
    assert!(tidy(&dir), "the config or scope file outlived the run");
    assert!(dir.join("cwd").exists());
}

#[tokio::test]
async fn a_cancelled_run_keeps_its_record_and_drops_the_config_and_scope() {
    let b = bench(Opts { body: format!("{LISTS_BOTH}\necho $$ > \"$LOG/pid\"\nexec sleep 30"), ..Opts::default() });
    let runs = Runs::default();
    let (record, _, _) = live_until_cancelled(&b, &runs).await;
    assert_eq!(record.outcome, Some(Outcome::Cancelled));
    assert_eq!(read(b.log.join("live")).trim(), "both");
    let dir = fs::read_dir(&b.cfg.places.agent_runs).unwrap().next().unwrap().unwrap().path();
    let kept: RunRecord = serde_json::from_str(&read(dir.join("record.json"))).unwrap();
    assert_eq!(kept.outcome, Some(Outcome::Cancelled));
    assert!(tidy(&dir));
}

#[tokio::test]
async fn a_failed_run_keeps_its_record_and_drops_the_config_and_scope() {
    let b = bench(Opts { body: "exit 1".into(), ..Opts::default() });
    let (id, record, _) = go(&b, &Runs::default(), "q").await.unwrap();
    let dir = run_dir(&b, &id);
    assert!(matches!(record.outcome, Some(Outcome::Failed { .. })), "{:?}", record.outcome);
    let kept: RunRecord = serde_json::from_str(&read(dir.join("record.json"))).unwrap();
    assert_eq!(kept.outcome, record.outcome);
    assert!(tidy(&dir));
}

#[tokio::test]
async fn a_cleanup_that_cannot_remove_a_file_changes_nothing_about_the_outcome() {
    // The fake swaps scope.json for a non-empty folder, which remove_file cannot delete.
    let body = format!("rm \"$HOME/scope.json\"\nmkdir -p \"$HOME/scope.json\"\ntouch \"$HOME/scope.json/x\"\ncat '{ONE_TOOL}'");
    let b = bench(Opts { body, ..Opts::default() });
    let (id, record, events) = go(&b, &Runs::default(), "q").await.unwrap();
    let dir = run_dir(&b, &id);
    assert_eq!(record.outcome, Some(Outcome::Answered));
    assert!(matches!(events.last(), Some(AgentEvent::Finished { outcome: Outcome::Answered, .. })));
    assert!(dir.join("scope.json/x").exists(), "the plant was not undeletable");
    assert!(!dir.join("mcp-config.json").exists(), "one stuck file stopped the other's removal");
    assert!(dir.join("record.json").exists());
}

// ---- Readiness says what it could not check (0.9.1 Part 2) ----

/// A `claude` that sleeps past `COMMAND_TIMEOUT` when asked `slow` (`--version` or
/// `auth`) and answers the other as `fake_claude` does. `exec` so the kill reaches the sleeper.
fn slow_claude(b: &Bench, slow: &str) {
    let bin = b.log.parent().unwrap().join("bin/claude");
    script(
        &bin,
        &format!(
            r#"case "$1" in
--version) if [ "{slow}" = "--version" ]; then exec sleep 60; fi; echo "{MIN_CLAUDE} (Claude Code)"; exit 0;;
auth) if [ "{slow}" = "auth" ]; then exec sleep 60; fi; echo '{{"loggedIn":true,"authMethod":"claude.ai"}}'; exit 0;;
esac"#
        ),
    );
}

#[tokio::test]
async fn a_version_that_times_out_is_not_too_old() {
    let b = bench(Opts::default());
    slow_claude(&b, "--version");
    let t = std::time::Instant::now();
    let r = readiness(&b.cfg, &Runs::default()).await.unwrap();
    // It waited out the timeout rather than failing at once.
    assert!(t.elapsed() >= tauri_app_lib::engine_status::version::COMMAND_TIMEOUT);
    assert!(r.installed);
    assert_eq!(r.version, Some(VersionCheck::Unknown));
    // The other probes still answered.
    assert_eq!(r.subscription, Some(Subscription::Yes));
    assert_eq!(r.key, KeySource::Shell);
    // And a start does not call it too old either.
    assert_eq!(go(&b, &Runs::default(), "hello").await.err().as_deref(), Some("version_unknown"));
}

#[tokio::test]
async fn a_sign_in_check_that_times_out_is_not_no_key() {
    let b = bench(Opts { shell_key: None, ..Opts::default() });
    slow_claude(&b, "auth");
    let t = std::time::Instant::now();
    let r = readiness(&b.cfg, &Runs::default()).await.unwrap();
    assert!(t.elapsed() >= tauri_app_lib::engine_status::version::COMMAND_TIMEOUT);
    assert_eq!(r.version, Some(VersionCheck::Known { version: MIN_CLAUDE.into(), ok: true }));
    // `key` is not asserted: `a_stale_key_in_hangers_own_environment...` sets the process's own key for a while,
    // and this test runs long enough to overlap it.
    assert_eq!(r.subscription, Some(Subscription::Unknown));
}

#[tokio::test]
async fn a_store_that_will_not_open_is_not_no_engine() {
    let b = bench(Opts::default());
    // A directory where the database should be: the open fails, the way a locked or damaged file does.
    fs::remove_file(&b.cfg.places.db_path).unwrap();
    fs::create_dir(&b.cfg.places.db_path).unwrap();
    assert_eq!(readiness(&b.cfg, &Runs::default()).await.err().as_deref(), Some("settings_unreadable"));
    assert_eq!(go(&b, &Runs::default(), "hello").await.err().as_deref(), Some("settings_unreadable"));
}

#[tokio::test]
async fn the_readiness_reply_names_what_was_checked() {
    let b = bench(Opts { version: "2.1.331", shell_key: None, ..Opts::default() });
    let wire = serde_json::to_value(readiness(&b.cfg, &Runs::default()).await.unwrap()).unwrap();
    assert_eq!(wire["version"], serde_json::json!({ "kind": "known", "version": "2.1.331", "ok": false }));
    assert_eq!(wire["subscription"], "yes");
    let none = bench(Opts { engine: None, ..Opts::default() });
    let wire = serde_json::to_value(readiness(&none.cfg, &Runs::default()).await.unwrap()).unwrap();
    assert!(wire["version"].is_null() && wire["subscription"].is_null(), "{wire}");
}
