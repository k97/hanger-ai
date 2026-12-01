//! Agent mode: `<binary> mcp --agent <run-id>`, spoken to as Claude Code would
//! speak to it during one run. Every test launches the built binary with
//! `env_clear()` and `HOME` set to a fixture home, as
//! `mcp_server_protocol_tests.rs` does, so no variable of the developer's
//! shell reaches the server and a raw home in a reply is the fixture's.

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri_app_lib::domain::{Inventory, Scope as AssetScope, Skill};
use tauri_app_lib::mcp_server::agent::{filed_path, scope_path, valid_run_id, Scope, AGENT_SPECS, AGENT_TOOLS, MAX_WAITING_PER_RUN};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::mcp_server::proposals::{load, save, Ask, Proposal, Status};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};
use tauri_app_lib::search::index_inventory;

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000001";

const WAITING: &str = "That is outside what this run was asked about, so Hanger filed it as a proposal. The person using this Mac hasn't answered yet. Check it with get_proposal. Once it says applied, call this tool again and Hanger will answer. Meanwhile, answer from what you have.";
const DECLINED: &str = "The person using this Mac declined that read. Answer without it.";
const EXPIRED: &str = "That read expired before the person answered it. Answer without it, or ask again.";
const FILED: &str = "Nothing has changed yet. The change is waiting in Hanger's window for the person using this Mac to approve or decline. The proposal expires in 10 minutes.";
const WAITING_FULL: &str = "2 proposals from this run are already waiting. Wait for the person using this Mac to answer one, or answer without this one. get_proposal says where each stands.";

/// The built binary, copied into a temp folder that goes when this value
/// drops (another session's capture script finds the dev app by its path). A
/// hard link would do, but syspolicyd kills a binary whose link is removed
/// while a sibling test's server is still being scanned (T30,
/// `mcp_server_protocol_tests.rs` has the same copy).
struct Bin {
    _dir: tempfile::TempDir,
    path: PathBuf,
}

fn bin() -> Bin {
    let dir = tempfile::Builder::new().prefix("hanger-agent-mode-").tempdir().unwrap();
    let path = dir.path().join("hanger-agent-under-test");
    fs::copy(BUILT, &path).unwrap();
    Bin { _dir: dir, path }
}

struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: mpsc::Receiver<String>,
    _bin: Bin,
}

impl Session {
    /// `args` follow the binary's name: `["mcp", "--agent", RUN]` or `["mcp"]`.
    fn start(home: &Path, args: &[&str], env: &[(&str, &str)], client: &str) -> Session {
        let bin = bin();
        let mut command = Command::new(&bin.path);
        command.args(args).env_clear().env("HOME", home).env("HANGER_TEST_HOME", home);
        for (k, v) in env {
            command.env(k, v);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut s = Session { child, stdin, lines, _bin: bin };
        let init = s.request(1, "initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": client, "version": "0" } }));
        assert!(init.get("result").is_some(), "initialize failed: {init}");
        s.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        s
    }

    /// Agent mode for `RUN`, speaking as Claude Code, with the wait cut to `wait_ms`.
    fn agent(home: &Path, wait_ms: u64) -> Session {
        Session::start(home, &["mcp", "--agent", RUN], &[("HANGER_AGENT_WAIT_MS", &wait_ms.to_string())], "claude-code")
    }

    fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).unwrap_or_else(|_| panic!("no reply to {id}"));
            let message: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON on stdout: {line}"));
            if message["id"] == id {
                return message;
            }
        }
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        static NEXT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(100);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.request(id, "tools/call", json!({ "name": name, "arguments": arguments }))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn skill(home: &Path, name: &str) -> Skill {
    let path = home.join(".agents/skills").join(name);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("SKILL.md"), format!("---\nname: {name}\ndescription: {name}\n---\nbody\n")).unwrap();
    let path = path.to_string_lossy().to_string();
    Skill {
        id: path.clone(),
        name: name.to_string(),
        description: name.to_string(),
        version: "1.0.0".to_string(),
        path,
        source_origin: None,
        scope: Some(AssetScope::Global { agent: "claude".to_string() }),
        drifted: None,
        is_symlink: None,
        source_path: None,
        parse_status: Some("ok".to_string()),
        parse_error: None,
        link_state: None,
        origin: None,
        origin_blocked: None,
    }
}

fn write(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A scanned home: Codex with `github` on and `idle` off, an Antigravity
/// server, and four store skills (`demo`, `zebra-a`, `zebra-b`, `zebra-c`)
/// in the store and the search index.
fn fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    write(home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n\n[mcp_servers.idle]\ncommand = \"x\"\nenabled = false\n");
    write(home.join(".gemini/config/mcp_config.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"x\"}}}");
    let db = data_dir_for(&home).join("hanger.db");
    let store = PreferencesStore::new(&db).unwrap();
    let root = store.upsert_root("engine_global", home.join(".agents").to_str().unwrap(), None, ".agents", 1).unwrap();
    let mut inventory = Inventory::default();
    for name in ["demo", "zebra-a", "zebra-b", "zebra-c"] {
        let s = skill(&home, name);
        store.upsert_asset(root, None, "skill", "global", name, &s.path, None, None, "ok", None, 1, 1).unwrap();
        inventory.skills.push(s);
    }
    index_inventory(&db, &inventory).unwrap();
    store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    (dir, home)
}

fn runs(home: &Path) -> PathBuf {
    server_places_at(home, Path::new("/")).agent_runs
}

fn proposals(home: &Path) -> PathBuf {
    server_places_at(home, Path::new("/")).proposals
}

fn write_scope(home: &Path, scope: &Scope) {
    let path = scope_path(&runs(home), RUN);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(scope).unwrap()).unwrap();
}

fn scope(machine: bool, engines: &[&str], assets: &[String]) -> Scope {
    Scope {
        machine,
        engine_ids: engines.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
        asset_ids: assets.iter().cloned().collect(),
    }
}

fn machine(home: &Path) {
    write_scope(home, &scope(true, &[], &[]));
}

fn proposal_files(home: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(proposals(home)).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    files
}

fn filed_ids(home: &Path) -> Vec<String> {
    fs::read_to_string(filed_path(&runs(home), RUN)).unwrap_or_default().lines().map(str::to_string).collect()
}

fn structured(reply: &Value) -> &Value {
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    &reply["result"]["structuredContent"]
}

fn error_text(reply: &Value) -> &str {
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    reply["result"]["content"][0]["text"].as_str().unwrap()
}

/// Once the call has filed its proposal, set that file's status after `after`.
fn settle_later(home: &Path, status: Status, at_ms: Option<i64>, after: Duration) -> std::thread::JoinHandle<()> {
    let dir = proposals(home);
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            let file = fs::read_dir(&dir).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json")));
            if let Some(file) = file {
                std::thread::sleep(after);
                let id = file.file_stem().unwrap().to_string_lossy().to_string();
                let mut p = load(&dir, &id, 0).unwrap();
                p.status = status;
                if let Some(at) = at_ms {
                    p.at_ms = at;
                }
                save(&dir, &p).unwrap();
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    })
}

fn applied() -> Status {
    Status::Applied { receipt_id: None, stopped_at: None }
}

/// Round 43 Q10: the verbs the child's tools (`AGENT_TOOLS`) may file.
const Q10: [&str; 8] = ["server", "skill", "undo", "read", "add", "remove", "add_from_registry", "apply_profile"];
/// Round 43 Q10 as amended 2026-12-01 by round 61 answer 5: one new verb, `install_skill`, filed as a proposal, and only by a
/// host tool (`HOST_TOOLS`, which runs in the app's process and is the only caller that pins and stages). The child's walk stays on `Q10`.
/// Skill updates, plugin installs and updates, and restoring an old copy are in neither.
const Q10_HOST: [&str; 9] = ["server", "skill", "undo", "read", "add", "remove", "add_from_registry", "apply_profile", "install_skill"];

#[test]
fn agent_mode_lists_exactly_agent_tools() {
    let (_dir, home) = fixture();
    machine(&home);
    let mut s = Session::agent(&home, 1000);
    let list = s.request(2, "tools/list", json!({}));
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    let wanted: Vec<&str> = AGENT_TOOLS.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, wanted);
    let specs: Vec<&str> = AGENT_SPECS.iter().map(|s| s.name).collect();
    assert_eq!(specs, wanted, "one dispatch entry per row, in the row's order");
}

#[test]
fn the_agent_server_speaks_the_agent_instructions() {
    let (_dir, home) = fixture();
    machine(&home);
    let bin = bin();
    let mut child = Command::new(&bin.path).args(["mcp", "--agent", RUN]).env_clear().env("HOME", &home).env("HANGER_TEST_HOME", &home)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "t", "version": "0" } } })).unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let _ = child.kill();
    let _ = child.wait();
    let init: Value = serde_json::from_str(&line).unwrap();
    let text = init["result"]["instructions"].as_str().unwrap();
    assert!(text.contains("engine_context and reach answer for what this run was asked about"), "{text}");
    assert!(!text.contains("Nothing here writes an engine's config"), "{text}");
}

/// A name check alone would let a differently named tool through: the verbs
/// are the contract, and each tool is called to see which it files.
#[test]
fn agent_tools_hold_only_what_q10_allows() {
    for (name, verbs) in AGENT_TOOLS {
        for verb in *verbs {
            assert!(Q10.contains(verb), "{name} may file `{verb}`, which Q10 does not allow");
        }
    }
    let (_dir, home) = fixture();
    machine(&home);
    write(
        data_dir_for(&home).join("profiles").join("Coding.json"),
        &json!({ "version": 1, "name": "Coding", "saved_at_ms": 1, "servers": [
            { "engine_id": "codex", "name": "github", "on": false },
            { "engine_id": "codex", "name": "idle", "on": true },
        ] }).to_string(),
    );
    let undone = "11111111-1111-4111-8111-111111111111";
    save(
        &proposals(&home),
        &Proposal { id: undone.into(), at_ms: i64::MAX / 2, asked_by: None, ask: Ask::Skill { key: "skill:x".into(), enabled: false }, status: Status::Applied { receipt_id: Some("r".into()), stopped_at: None } },
    )
    .unwrap();
    let args = |name: &str| -> Value {
        match name {
            "list_engines" | "findings" => json!({}),
            "engine_context" => json!({ "engine_id": "codex" }),
            "find_assets" => json!({ "query": "demo" }),
            "reach" => json!({ "asset_id": "~/.agents/skills/demo" }),
            "get_proposal" => json!({ "proposal_id": undone }),
            "propose_server_switch" => json!({ "engine_id": "codex", "key": "~/.codex/config.toml:github", "state": "off" }),
            "propose_skill_switch" => json!({ "asset_id": "~/.agents/skills/demo", "state": "off" }),
            "propose_undo" => json!({ "proposal_id": undone }),
            "propose_server_add" => json!({ "engine_id": "antigravity", "from_key": "~/.codex/config.toml:github" }),
            "propose_server_remove" => json!({ "engine_id": "codex", "key": "~/.codex/config.toml:idle" }),
            "propose_registry_add" => json!({ "engine_id": "claude-code", "registry_name": "io.github.example/weather", "version": "1.4.2" }),
            "propose_preset_load" => json!({ "preset": "Coding" }),
            other => panic!("no fixture call for {other}"),
        }
    };
    let mut s = Session::agent(&home, 1000);
    let mut checked_a_write = 0;
    for (name, verbs) in AGENT_TOOLS {
        let before = proposal_files(&home);
        let reply = s.call(name, args(name));
        let new: Vec<PathBuf> = proposal_files(&home).into_iter().filter(|f| !before.contains(f)).collect();
        if verbs.is_empty() || *verbs == ["read"] {
            // In a machine scope a read is answered, and files nothing.
            assert!(new.is_empty(), "{name} filed {new:?}: {reply}");
            continue;
        }
        assert_eq!(structured(&reply)["result"]["id"].is_string(), true, "{name}: {reply}");
        assert_eq!(new.len(), 1, "{name}: {reply}");
        let body: Value = serde_json::from_slice(&fs::read(&new[0]).unwrap()).unwrap();
        let verb = body["ask"]["verb"].as_str().unwrap();
        assert!(verbs.contains(&verb), "{name} filed `{verb}` but its row lists {verbs:?}");
        fs::remove_file(&new[0]).unwrap();
        checked_a_write += 1;
    }
    assert!(checked_a_write >= 7, "the write tools were called ({checked_a_write})");

    // The read tools file a read proposal outside the scope.
    write_scope(&home, &scope(false, &["codex"], &[]));
    let mut s = Session::agent(&home, 200);
    for (name, verbs) in AGENT_TOOLS.iter().filter(|(_, v)| *v == ["read"]) {
        let before = proposal_files(&home);
        let call = if *name == "reach" { json!({ "asset_id": "~/.agents/skills/demo" }) } else { json!({ "engine_id": "antigravity" }) };
        s.call(name, call);
        let new: Vec<PathBuf> = proposal_files(&home).into_iter().filter(|f| !before.contains(f)).collect();
        assert_eq!(new.len(), 1, "{name}");
        let body: Value = serde_json::from_slice(&fs::read(&new[0]).unwrap()).unwrap();
        assert!(verbs.contains(&body["ask"]["verb"].as_str().unwrap()), "{name}: {body}");
        fs::remove_file(&new[0]).unwrap();
    }
}

#[test]
fn the_agent_can_switch_a_skill() {
    let (_dir, home) = fixture();
    machine(&home);
    let mut s = Session::agent(&home, 1000);
    let r = s.call("propose_skill_switch", json!({ "asset_id": "~/.agents/skills/demo", "state": "off" }));
    let id = structured(&r)["result"]["id"].as_str().unwrap().to_string();
    assert_eq!(structured(&r)["result"]["note"], FILED);
    let files = proposal_files(&home);
    assert_eq!(files.len(), 1);
    let body: Value = serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(body["ask"]["verb"], "skill");
    // The asker is the mode, not the client's name: this session calls itself `claude-code`.
    assert_eq!(body["asked_by"], "hanger-agent");
    assert_eq!(filed_ids(&home), vec![id]);
}

#[test]
fn only_agent_mode_names_the_agent_as_the_asker() {
    let (_dir, home) = fixture();
    machine(&home);
    let ask = json!({ "asset_id": "~/.agents/skills/demo", "state": "off" });
    // A measured engine is recorded as itself; any other name, `hanger-agent` included, is not recorded.
    for (client, asked_by) in [("claude-code", json!("claude-code")), ("hanger-agent", Value::Null)] {
        let before = proposal_files(&home);
        let mut s = Session::start(&home, &["mcp"], &[], client);
        s.call("propose_skill_switch", ask.clone());
        let new: Vec<PathBuf> = proposal_files(&home).into_iter().filter(|f| !before.contains(f)).collect();
        assert_eq!(new.len(), 1, "{client}");
        let body: Value = serde_json::from_slice(&fs::read(&new[0]).unwrap()).unwrap();
        assert_eq!(body["asked_by"], asked_by, "{client}");
        fs::remove_file(&new[0]).unwrap();
    }
}

#[test]
fn an_in_scope_engine_context_answers() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let mut agent = Session::agent(&home, 1000);
    let mut plain = Session::start(&home, &["mcp"], &[], "test");
    let a = agent.call("engine_context", json!({ "engine_id": "codex" }));
    let u = plain.call("engine_context", json!({ "engine_id": "codex" }));
    assert_eq!(structured(&a), structured(&u));
    assert!(proposal_files(&home).is_empty());
}

#[test]
fn an_out_of_scope_engine_context_files_a_read_proposal() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let mut s = Session::agent(&home, 1000);
    let started = Instant::now();
    let r = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    assert!(started.elapsed() >= Duration::from_millis(900), "the call waits out AGENT_WAIT first");
    let files = proposal_files(&home);
    assert_eq!(files.len(), 1, "{files:?}");
    let id = files[0].file_stem().unwrap().to_string_lossy().to_string();
    let body: Value = serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(body["ask"], json!({ "verb": "read", "tool": "engine_context", "id": "antigravity" }));
    assert_eq!(body["asked_by"], "hanger-agent", "a read is the agent's too");
    assert_eq!(filed_ids(&home), vec![id.clone()]);
    assert_eq!(structured(&r)["result"]["id"], id);
    assert_eq!(structured(&r)["result"]["note"], WAITING);
}

#[test]
fn an_approved_read_is_answered_in_the_same_call() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let helper = settle_later(&home, applied(), None, Duration::from_millis(300));
    let mut s = Session::agent(&home, 30_000);
    let r = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    helper.join().unwrap();
    assert_eq!(structured(&r)["result"]["engine_id"], "antigravity", "{r}");
    assert_eq!(proposal_files(&home).len(), 1);
}

#[test]
fn a_granted_read_is_answered_again_without_a_new_proposal() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let helper = settle_later(&home, applied(), None, Duration::from_millis(100));
    let mut s = Session::agent(&home, 30_000);
    s.call("engine_context", json!({ "engine_id": "antigravity" }));
    helper.join().unwrap();
    let again = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    assert_eq!(structured(&again)["result"]["engine_id"], "antigravity");
    assert_eq!(proposal_files(&home).len(), 1);
    assert_eq!(filed_ids(&home).len(), 1);
}

#[test]
fn a_read_approved_after_the_wait_is_answered_on_the_next_call_and_asks_once() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let mut s = Session::agent(&home, 1000);
    let first = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    assert_eq!(structured(&first)["result"]["note"], WAITING);
    let repeat = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    assert_eq!(structured(&repeat)["result"]["id"], structured(&first)["result"]["id"], "a repeat joins the waiting proposal");
    assert_eq!(proposal_files(&home).len(), 1);
    let id = filed_ids(&home).remove(0);
    let mut p = load(&proposals(&home), &id, 0).unwrap();
    p.status = applied();
    save(&proposals(&home), &p).unwrap();
    let answered = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    assert_eq!(structured(&answered)["result"]["engine_id"], "antigravity", "{answered}");
    assert_eq!(proposal_files(&home).len(), 1);
}

#[test]
fn a_declined_or_expired_read_says_so_in_the_call() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let helper = settle_later(&home, Status::Declined, None, Duration::from_millis(100));
    let mut s = Session::agent(&home, 30_000);
    let declined = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    helper.join().unwrap();
    assert_eq!(structured(&declined)["result"]["note"], DECLINED);

    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    // Backdated past P1's ten minutes, the waiting file reads Expired.
    let helper = settle_later(&home, Status::Waiting, Some(1), Duration::from_millis(100));
    let mut s = Session::agent(&home, 30_000);
    let expired = s.call("engine_context", json!({ "engine_id": "antigravity" }));
    helper.join().unwrap();
    assert_eq!(structured(&expired)["result"]["note"], EXPIRED);
}

#[test]
fn find_assets_drops_out_of_scope_hits_and_counts_them() {
    let (_dir, home) = fixture();
    let in_scope = home.join(".agents/skills/zebra-a").to_string_lossy().to_string();
    write_scope(&home, &scope(false, &["codex"], &[in_scope]));
    let mut s = Session::agent(&home, 1000);
    let r = s.call("find_assets", json!({ "query": "zebra" }));
    let result = &structured(&r)["result"];
    assert_eq!(result["assets"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(result["assets"][0]["id"], "~/.agents/skills/zebra-a");
    assert_eq!(result["total"], 1, "the total counts what stays");
    assert_eq!(result["outside_scope_count"], 2);
    assert!(!r.to_string().contains("zebra-b"), "{r}");
}

/// Three skills each way a finding arises, one of each pair in scope.
#[test]
fn findings_are_filtered_to_scope() {
    let (_dir, home) = fixture();
    let db = data_dir_for(&home).join("hanger.db");
    let store = PreferencesStore::new(&db).unwrap();
    let skills = home.join(".agents/skills");
    let proj = home.join("proj");
    fs::create_dir_all(&proj).unwrap();
    let store_root = store.upsert_root("engine_global", home.join(".agents").to_str().unwrap(), None, ".agents", 1).unwrap();
    let project_root = store.upsert_root("project", proj.to_str().unwrap(), None, "proj", 1).unwrap();
    let asset = |name: &str, status: &str, error: Option<&str>| -> String {
        let file = skills.join(format!("{name}.md"));
        fs::write(&file, format!("# {name}")).unwrap();
        let abs = file.to_string_lossy().to_string();
        store.upsert_asset(store_root, None, "skill", "global", name, &abs, None, None, status, error, 1, 1).unwrap();
        abs
    };
    let id_of = |name: &str| -> i64 { store.connect().unwrap().query_row("SELECT id FROM assets WHERE name = ?1", [name], |r| r.get(0)).unwrap() };
    let mut in_scope = Vec::new();
    for side in ["in", "out"] {
        let unparsed = asset(&format!("u-{side}"), "failed", Some("parser words"));
        let broken = asset(&format!("b-{side}"), "ok", None);
        let drift = asset(&format!("d-{side}"), "ok", None);
        // Broken: a recorded symlink deploy whose link is then gone.
        let link = proj.join(format!("b-{side}.md"));
        std::os::unix::fs::symlink(&broken, &link).unwrap();
        store.record_walk_symlink(project_root, link.to_str().unwrap(), &broken, 1).unwrap();
        fs::remove_file(&link).unwrap();
        // Drift: a tracked copy whose source has moved on.
        let copy = proj.join(format!("d-{side}-copy.md"));
        fs::write(&copy, "# copy").unwrap();
        let hash = blake3::hash(b"# copy").to_hex().to_string();
        store.upsert_link(id_of(&format!("d-{side}")), project_root, copy.to_str().unwrap(), "tracked_copy", &hash, Some(&hash), 1, None).unwrap();
        fs::write(&drift, "# moved on").unwrap();
        if side == "in" {
            in_scope.extend([unparsed, broken, drift]);
        }
    }
    write_scope(&home, &scope(false, &["codex"], &in_scope));
    let mut s = Session::agent(&home, 1000);
    let r = s.call("findings", json!({}));
    let result = &structured(&r)["result"];
    for (list, count, kept) in [("broken_global", "broken_global_count", "b-in"), ("drifted_global", "drifted_global_count", "d-in"), ("unparsed", "unparsed_count", "u-in")] {
        let names: Vec<&str> = result[list].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(names, [kept], "{list}: {r}");
        assert_eq!(result[count], 1, "{count} is the filtered list's length");
    }
    assert_eq!(result["outside_scope_count"], 3);
}

#[test]
fn a_machine_scope_answers_every_read() {
    let (_dir, home) = fixture();
    machine(&home);
    let mut s = Session::agent(&home, 1000);
    for (tool, args) in [
        ("list_engines", json!({})),
        ("engine_context", json!({ "engine_id": "antigravity" })),
        ("find_assets", json!({ "query": "zebra" })),
        ("reach", json!({ "asset_id": "~/.agents/skills/demo" })),
        ("findings", json!({})),
    ] {
        let r = s.call(tool, args);
        assert_eq!(r["result"]["isError"], false, "{tool}: {r}");
    }
    assert!(proposal_files(&home).is_empty());
    assert!(filed_ids(&home).is_empty());
    let r = s.call("find_assets", json!({ "query": "zebra" }));
    assert_eq!(structured(&r)["result"]["outside_scope_count"], 0);
    assert_eq!(structured(&r)["result"]["assets"].as_array().unwrap().len(), 3);
}

#[test]
fn a_third_waiting_proposal_in_one_run_is_waiting_full() {
    let (_dir, home) = fixture();
    write_scope(&home, &scope(false, &["codex"], &[]));
    let mut s = Session::agent(&home, 200);
    for (tool, args) in [("engine_context", json!({ "engine_id": "antigravity" })), ("reach", json!({ "asset_id": "~/.agents/skills/demo" }))] {
        let r = s.call(tool, args);
        assert_eq!(structured(&r)["result"]["note"], WAITING, "{r}");
    }
    assert_eq!(proposal_files(&home).len(), MAX_WAITING_PER_RUN);
    let third = s.call("reach", json!({ "asset_id": "~/.agents/skills/zebra-a" }));
    assert_eq!(error_text(&third), WAITING_FULL);
    assert_eq!(proposal_files(&home).len(), MAX_WAITING_PER_RUN, "the refusal filed nothing");
    // A write counts the same way.
    let write = s.call("propose_server_switch", json!({ "engine_id": "codex", "key": "~/.codex/config.toml:github", "state": "off" }));
    assert_eq!(error_text(&write), WAITING_FULL);

    // The user's own engine keeps the other slots of P1's five.
    let mut own = Session::start(&home, &["mcp"], &[], "claude-code");
    let r = own.call("propose_server_switch", json!({ "engine_id": "codex", "key": "~/.codex/config.toml:github", "state": "off" }));
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(proposal_files(&home).len(), 3);
}

/// Two servers whose names share their first 127 characters share one public
/// id; one is in scope. The id is never answered from scope.
#[test]
fn an_out_of_scope_id_sharing_a_public_id_is_not_answered() {
    let (_dir, home) = fixture();
    let (long_a, long_b) = (format!("{}A", "x".repeat(130)), format!("{}B", "x".repeat(130)));
    let config = home.join(".codex/config.toml");
    fs::write(&config, format!("[mcp_servers.{long_a}]\ncommand = \"x\"\n\n[mcp_servers.{long_b}]\ncommand = \"x\"\n")).unwrap();
    let store = PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap();
    let root = store.upsert_root("engine_global", home.join(".codex").to_str().unwrap(), None, ".codex", 1).unwrap();
    let key = |n: &str| format!("{}:{n}", config.display());
    for n in [&long_a, &long_b] {
        store.upsert_asset(root, None, "tool", "global", n, &key(n), None, None, "ok", None, 1, 1).unwrap();
    }
    write_scope(&home, &scope(false, &["codex"], &[key(&long_a)]));
    let mut s = Session::agent(&home, 300);
    let public = format!("~/.codex/config.toml:{}…", "x".repeat(127));
    let r = s.call("reach", json!({ "asset_id": public }));
    assert_eq!(error_text(&r), "That id matches more than one item, so Hanger won't guess. Ask the person to make this change in Hanger.");
    assert!(proposal_files(&home).is_empty());
}

#[test]
fn agent_mode_refuses_a_bad_run_id_or_missing_scope() {
    let (_dir, home) = fixture();
    let bin = bin();
    assert!(valid_run_id(RUN) && !valid_run_id("../x") && !valid_run_id("ABC") && !valid_run_id("") && !valid_run_id(&"a".repeat(65)));
    for id in ["../x", "ABC", RUN] {
        let out = Command::new(&bin.path)
            .args(["mcp", "--agent", id])
            .env_clear()
            .env("HOME", &home)
            .env("HANGER_TEST_HOME", &home)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(!out.status.success(), "{id}: {:?}", out.status);
        assert!(out.stdout.is_empty(), "{id} wrote to stdout: {:?}", String::from_utf8_lossy(&out.stdout));
    }
    let none = Command::new(&bin.path).args(["mcp", "--agent"]).env_clear().env("HOME", &home).env("HANGER_TEST_HOME", &home).stdin(Stdio::null()).output().unwrap();
    assert!(!none.status.success() && none.stdout.is_empty());
}

#[test]
fn agent_mode_replies_pass_the_same_boundary() {
    let (_dir, home) = fixture();
    const MARKERS: [&str; 3] = ["switch-marker-command", "switch-marker-arg", "SWITCH_MARKER_SETTING"];
    write(
        home.join(".codex/config.toml"),
        "[mcp_servers.alpha]\ncommand = \"switch-marker-command\"\nargs = [\"switch-marker-arg\"]\n\n[mcp_servers.alpha.env]\nSWITCH_MARKER_SETTING = \"switch-marker-env-value\"\n",
    );
    machine(&home);
    let mut s = Session::agent(&home, 1000);
    let mut texts = Vec::new();
    for (tool, args) in [
        ("list_engines", json!({})),
        ("engine_context", json!({ "engine_id": "codex" })),
        ("find_assets", json!({ "query": "zebra" })),
        ("reach", json!({ "asset_id": "~/.agents/skills/demo" })),
        ("findings", json!({})),
        ("propose_server_switch", json!({ "engine_id": "codex", "key": "~/.codex/config.toml:alpha", "state": "off" })),
    ] {
        let r = s.call(tool, args);
        assert_eq!(r["result"]["isError"], false, "{tool}: {r}");
        texts.push(r.to_string());
    }
    assert!(fs::read_to_string(home.join(".codex/config.toml")).unwrap().contains(MARKERS[0]), "the fixture carries the marker");
    let home_text = home.to_string_lossy().to_string();
    for text in &texts {
        for m in MARKERS.iter().chain(&["switch-marker-env-value"]) {
            assert!(!text.contains(m), "{m} left the server: {text}");
        }
        assert!(!text.contains(&home_text), "the raw home left the server: {text}");
    }
}

#[test]
fn a_failed_filed_append_leaves_no_proposal_behind() {
    let (_dir, home) = fixture();
    machine(&home);
    // A folder where the list should be makes the append fail.
    fs::create_dir_all(filed_path(&runs(&home), RUN)).unwrap();
    let mut s = Session::agent(&home, 1000);
    let r = s.call("propose_skill_switch", json!({ "asset_id": "~/.agents/skills/demo", "state": "off" }));
    assert_eq!(error_text(&r), "Hanger couldn't save the proposal, so nothing was filed. Try again in a moment.");
    assert!(proposal_files(&home).is_empty(), "{:?}", proposal_files(&home));
}

#[test]
fn a_machine_scope_does_not_answer_an_id_two_assets_share() {
    let (_dir, home) = fixture();
    let (long_a, long_b) = (format!("{}A", "x".repeat(130)), format!("{}B", "x".repeat(130)));
    let config = home.join(".codex/config.toml");
    fs::write(&config, format!("[mcp_servers.{long_a}]\ncommand = \"x\"\n\n[mcp_servers.{long_b}]\ncommand = \"x\"\n")).unwrap();
    let store = PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap();
    let root = store.upsert_root("engine_global", home.join(".codex").to_str().unwrap(), None, ".codex", 1).unwrap();
    for n in [&long_a, &long_b] {
        store.upsert_asset(root, None, "tool", "global", n, &format!("{}:{n}", config.display()), None, None, "ok", None, 1, 1).unwrap();
    }
    machine(&home);
    let mut s = Session::agent(&home, 300);
    let r = s.call("reach", json!({ "asset_id": format!("~/.codex/config.toml:{}…", "x".repeat(127)) }));
    assert_eq!(error_text(&r), "That id matches more than one item, so Hanger won't guess. Ask the person to make this change in Hanger.");
    let none = s.call("reach", json!({ "asset_id": "~/.agents/skills/nope" }));
    assert_eq!(none["result"]["isError"], true, "{none}");
}

// ---- the host tools (plan 2026-12-01 S1.3) ----

/// The tools the Agent runs in the app process hold to the child's verbs and `install_skill`: the second walk of Q10.
fn outside_q10(table: &[(&str, &[&str])], allowed: &[&str]) -> Vec<String> {
    table.iter().flat_map(|(name, verbs)| verbs.iter().filter(|v| !allowed.contains(v)).map(move |v| format!("{name} may file `{v}`"))).collect()
}

#[test]
fn host_tools_hold_only_what_q10_allows() {
    let found = outside_q10(tauri_app_lib::agent::host_tools::HOST_TOOLS, &Q10_HOST);
    assert!(found.is_empty(), "{found:?}");
    assert!(!tauri_app_lib::agent::host_tools::HOST_TOOLS.is_empty(), "the walk saw no host tool");
}

/// A walk that cannot fail is decoration: a table with a verb outside Q10 must be named by it.
#[test]
fn a_planted_verb_outside_q10_in_a_host_tool_table_fails_the_walk() {
    let planted: &[(&str, &[&str])] = &[("search_skills", &[]), ("update_a_skill", &["update_skill"]), ("install", &["install_plugin", "skill"])];
    assert_eq!(outside_q10(planted, &Q10_HOST), ["update_a_skill may file `update_skill`", "install may file `install_plugin`"]);
    // The child's walk is on the old list: a row of the child's table that files `install_skill` is named by it.
    let child: &[(&str, &[&str])] = &[("find_assets", &[]), ("propose_skill_switch", &["skill", "install_skill"])];
    assert_eq!(outside_q10(child, &Q10), ["propose_skill_switch may file `install_skill`"]);
    assert!(outside_q10(child, &Q10_HOST).is_empty(), "and only the host's list lets it through");
}

/// The runner offers the child's tools and the host's in one list, so no name may be both.
#[test]
fn no_host_tool_shares_a_name_with_one_the_child_offers() {
    for (name, _) in tauri_app_lib::agent::host_tools::HOST_TOOLS {
        assert!(!AGENT_TOOLS.iter().any(|(n, _)| n == name), "{name} is in both tables");
    }
}
