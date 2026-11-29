//! Hanger's own MCP server over stdio: `<binary> mcp`, spoken to as an engine
//! would, in both protocol eras.
//!
//! Each test launches the built binary with `env_clear()` and `HOME` set to a
//! fixture home whose store has finished a scan. The binary reads the real
//! `/` for system-wide config, so nothing here asserts what an engine context
//! holds, only the protocol's shape and the tool names (content is
//! `mcp_server_tests.rs`'s and `mcp_server_boundary_tests.rs`'s job).

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri_app_lib::mcp_server::places::data_dir_for;
use tauri_app_lib::mcp_server::run_from_args;
use tauri_app_lib::domain::{Inventory, Scope, Tool};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};
use tauri_app_lib::search::index_inventory;

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");

/// The built binary, copied into a temp folder that goes when this value
/// drops. Another session's capture script finds its dev app with
/// `pgrep -f target/debug/tauri-app`, so these servers must not run from
/// that path.
///
/// A copy, never a hard link. macOS's syspolicyd scans every new executable
/// shortly after it starts and SIGKILLs the process ("Terminating process
/// due to Malware rejection", "Unable (errno: 2) to read file") when it
/// cannot read the file by path. A hard link gives one inode a name per
/// test, and a finished test removes its name while a sibling's server is
/// still being scanned, so servers died before answering, about 1 run in 30
/// under load. Each copy is its own inode with one name, which outlives its
/// server.
struct Bin {
    _dir: tempfile::TempDir,
    path: PathBuf,
}

fn bin() -> Bin {
    let dir = tempfile::Builder::new().prefix("hanger-mcp-protocol-").tempdir().unwrap();
    let path = dir.path().join("hanger-mcp-under-test");
    fs::copy(BUILT, &path).unwrap();
    Bin { _dir: dir, path }
}

const TOOLS: [&str; 13] = [
    "list_engines",
    "engine_context",
    "find_assets",
    "reach",
    "findings",
    "propose_server_switch",
    "propose_skill_switch",
    "propose_undo",
    "propose_preset_load",
    "get_proposal",
    "propose_server_add",
    "propose_server_remove",
    "propose_registry_add",
];

fn scanned_home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    let db = data_dir_for(&home).join("hanger.db");
    PreferencesStore::new(&db).unwrap().set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    (dir, home)
}

/// One server process and every line it printed on stdout.
struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: mpsc::Receiver<String>,
    seen: Vec<String>,
    // Last, so it drops after `drop` has killed the child.
    _bin: Bin,
}

impl Session {
    fn start(home: &Path) -> Session {
        let bin = bin();
        let mut child = Command::new(&bin.path)
            .arg("mcp")
            .env_clear()
            .env("HOME", home)
            .env("HANGER_TEST_HOME", home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(bin.path.with_file_name("stderr")).unwrap())
            .spawn()
            .unwrap();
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
        Session { child, stdin, lines, seen: Vec::new(), _bin: bin }
    }

    fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// The response to request `id`, skipping anything else the server sends.
    fn reply(&mut self, id: i64) -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.lines.recv_timeout(left).unwrap_or_else(|_| {
                let status = self.child.try_wait();
                let stderr = fs::read_to_string(self._bin.path.with_file_name("stderr")).unwrap_or_default();
                panic!("no reply to {id}; saw {:?}; child {status:?}; stderr {stderr:?}", self.seen)
            });
            self.seen.push(line.clone());
            let message: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("not JSON on stdout: {line}"));
            if message["id"] == id {
                return message;
            }
        }
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.reply(id)
    }

    /// A legacy-era session: `initialize`, then `notifications/initialized`.
    fn initialized(home: &Path) -> Session {
        let mut s = Session::start(home);
        let init = s.request(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } }),
        );
        assert!(init.get("result").is_some(), "initialize failed: {init}");
        s.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        s
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn tool_names(list: &Value) -> Vec<String> {
    list["result"]["tools"].as_array().unwrap_or_else(|| panic!("no tools: {list}")).iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
}

/// The user-facing server offers no way to file a read: reads are an agent-mode ask.
#[test]
fn the_user_facing_server_lists_no_read_proposal_tool() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    let names = tool_names(&s.request(2, "tools/list", json!({})));
    let read_proposals: Vec<_> = names.iter().filter(|n| n.starts_with("propose_") && n.contains("read")).collect();
    assert!(read_proposals.is_empty(), "{read_proposals:?}");
}

#[test]
fn only_the_mcp_argument_starts_the_server() {
    assert!(run_from_args(&["Hanger AI".to_string()]).is_none());
    assert!(run_from_args(&["Hanger AI".to_string(), "--other".to_string()]).is_none());
}

#[test]
fn a_legacy_client_initializes_lists_and_calls() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    let list = s.request(2, "tools/list", json!({}));
    assert_eq!(tool_names(&list), TOOLS);
    for tool in list["result"]["tools"].as_array().unwrap() {
        assert!(tool["title"].is_string() && tool["description"].is_string(), "{tool}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
    }

    let call = s.request(3, "tools/call", json!({ "name": "list_engines", "arguments": {} }));
    let result = &call["result"];
    assert_eq!(result["isError"], false, "{call}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["as_of_ms"], 1_764_230_000_000i64);
    let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(&text, structured, "the text block is the structured content");
}

#[test]
fn a_modern_client_discovers_then_lists() {
    let (_dir, home) = scanned_home();
    let mut s = Session::start(&home);
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    let discover = s.request(1, "server/discover", json!({ "_meta": meta }));
    let versions = discover["result"]["supportedVersions"].as_array().unwrap_or_else(|| panic!("{discover}"));
    assert!(versions.contains(&json!("2026-07-28")), "{discover}");
    let list = s.request(2, "tools/list", json!({ "_meta": meta }));
    assert_eq!(tool_names(&list), TOOLS);
}

#[test]
fn hangers_own_probe_measures_hangers_own_server() {
    let bin = bin();
    let probed = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(tauri_app_lib::mcp::probe::probe(bin.path.to_str().unwrap(), &["mcp".to_string()], Duration::from_secs(10)));
    assert_eq!(probed.error, None);
    let names: Vec<&str> = probed.tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, TOOLS);
}

#[test]
fn a_refusal_is_a_tool_error_not_a_protocol_error() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    let call = s.request(2, "tools/call", json!({ "name": "find_assets", "arguments": { "query": "x", "limit": 0 } }));
    assert!(call.get("error").is_none(), "{call}");
    assert_eq!(call["result"]["isError"], true, "{call}");
    assert_eq!(call["result"]["content"][0]["text"], FIND_ASSETS_ARGS);
}

#[test]
fn every_stdout_line_is_one_json_rpc_message() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    s.request(2, "tools/list", json!({}));
    s.request(3, "tools/call", json!({ "name": "list_engines", "arguments": {} }));
    s.request(4, "tools/call", json!({ "name": "findings", "arguments": {} }));
    drop(s.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(5);
    while let Ok(line) = s.lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        s.seen.push(line);
    }
    assert!(s.seen.len() >= 4, "{:?}", s.seen);
    for line in &s.seen {
        let message: Value = serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}"));
        assert!(message.is_object() && message["jsonrpc"] == "2.0", "{line}");
    }
}

#[test]
fn the_server_exits_when_stdin_closes() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    drop(s.stdin.take());
    // Exit is the signal; the bound only says how long a loaded machine may take to schedule the
    // server, as long as `reply` allows it to answer. Two seconds failed under a load average of 300.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = s.child.try_wait().unwrap() {
            assert!(status.success(), "{status}");
            return;
        }
        assert!(Instant::now() < deadline, "still running 10 s after stdin closed");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_server_launches_from_a_path_with_a_space() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("Hanger AI").join("Hanger AI");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    fs::copy(BUILT, &bin).unwrap();
    let probed = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(tauri_app_lib::mcp::probe::probe(bin.to_str().unwrap(), &["mcp".to_string()], Duration::from_secs(10)));
    assert_eq!(probed.error, None);
    assert_eq!(probed.tools.len(), TOOLS.len());
}

// ---- Arguments, unknown tools and the rate limit, over the protocol.

const LIST_ENGINES_ARGS: &str = "Those arguments don't fit list_engines. It takes none.";
const FINDINGS_ARGS: &str = "Those arguments don't fit findings. It takes none.";
const ENGINE_CONTEXT_ARGS: &str = "Those arguments don't fit engine_context. It takes engine_id, an id from list_engines.";
const FIND_ASSETS_ARGS: &str = "Those arguments don't fit find_assets. It takes query, the text to search for, and an optional limit from 1 to 50.";
const REACH_ARGS: &str = "Those arguments don't fit reach. It takes asset_id, an id as find_assets returns it.";

/// A scanned store holding one global skill, and a Codex config declaring
/// one server, so `engine_context` and `reach` have something real to say.
fn home_with_data() -> (tempfile::TempDir, PathBuf) {
    let (dir, home) = scanned_home();
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "[mcp_servers.alpha]\ncommand = \"alpha-server\"\n").unwrap();
    let skill = home.join(".agents/skills/solo");
    fs::create_dir_all(&skill).unwrap();
    let store = PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap();
    let root = store.upsert_root("engine_global", home.join(".agents").to_str().unwrap(), None, ".agents", 1).unwrap();
    store.upsert_asset(root, None, "skill", "global", "solo", skill.to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
    (dir, home)
}

/// A tool error carrying `text`, never a protocol error.
fn assert_tool_error(call: &Value, text: &str) {
    assert!(call.get("error").is_none(), "a protocol error: {call}");
    assert_eq!(call["result"]["isError"], true, "{call}");
    assert_eq!(call["result"]["content"][0]["text"], text, "{call}");
}

fn call(s: &mut Session, id: i64, name: &str, arguments: Value) -> Value {
    s.request(id, "tools/call", json!({ "name": name, "arguments": arguments }))
}

#[test]
fn an_unknown_key_is_a_tool_error_naming_what_the_tool_takes() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    let r = call(&mut s, 2, "engine_context", json!({ "engine_id": "codex", "extra": 1 }));
    assert_tool_error(&r, ENGINE_CONTEXT_ARGS);
}

#[test]
fn a_misspelled_key_is_refused_for_every_tool() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    let cases = [
        ("list_engines", json!({ "engine": "codex" }), LIST_ENGINES_ARGS),
        ("findings", json!({ "scope": "global" }), FINDINGS_ARGS),
        ("engine_context", json!({ "engine": "codex" }), ENGINE_CONTEXT_ARGS),
        ("find_assets", json!({ "querry": "solo" }), FIND_ASSETS_ARGS),
        ("reach", json!({ "assetid": "~/.agents/skills/solo" }), REACH_ARGS),
    ];
    for (i, (name, args, text)) in cases.into_iter().enumerate() {
        let r = call(&mut s, 10 + i as i64, name, args);
        assert_tool_error(&r, text);
    }
}

#[test]
fn a_wrong_type_or_an_out_of_range_limit_is_a_tool_error() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    assert_tool_error(&call(&mut s, 2, "engine_context", json!({ "engine_id": 7 })), ENGINE_CONTEXT_ARGS);
    assert_tool_error(&call(&mut s, 3, "find_assets", json!({ "query": "solo", "limit": "5" })), FIND_ASSETS_ARGS);
    assert_tool_error(&call(&mut s, 4, "find_assets", json!({ "query": "solo", "limit": 51 })), FIND_ASSETS_ARGS);
    assert_tool_error(&call(&mut s, 5, "reach", json!({})), REACH_ARGS);
}

#[test]
fn the_find_assets_limit_is_bounded_in_the_schema() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    let list = s.request(2, "tools/list", json!({}));
    let find = list["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "find_assets").unwrap().clone();
    let limit = &find["inputSchema"]["properties"]["limit"];
    assert_eq!(limit["type"], "integer", "{find}");
    assert_eq!(limit["minimum"], 1, "{find}");
    assert_eq!(limit["maximum"], 50, "{find}");
    assert_eq!(find["inputSchema"]["required"], json!(["query"]), "{find}");
}

#[test]
fn an_unknown_tool_is_a_protocol_error_naming_it() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    let r = call(&mut s, 2, "nope", json!({}));
    assert!(r.get("result").is_none(), "{r}");
    assert_eq!(r["error"]["message"], "Unknown tool: nope", "{r}");
}

#[test]
fn the_thirty_first_call_in_ten_seconds_is_told_to_slow_down() {
    let (_dir, home) = scanned_home();
    let mut s = Session::initialized(&home);
    for id in 0..30 {
        let r = call(&mut s, 100 + id, "findings", json!({}));
        assert_eq!(r["result"]["isError"], false, "call {id}: {r}");
    }
    let r = call(&mut s, 200, "findings", json!({}));
    assert_tool_error(&r, "More than 30 calls in 10 seconds. Wait a few seconds, then try again.");
}

#[test]
fn engine_context_and_reach_answer_over_the_protocol() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    let ctx = call(&mut s, 2, "engine_context", json!({ "engine_id": "codex" }));
    assert_eq!(ctx["result"]["isError"], false, "{ctx}");
    let names: Vec<&str> = ctx["result"]["structuredContent"]["result"]["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["alpha"], "{ctx}");
    let reach = call(&mut s, 3, "reach", json!({ "asset_id": "~/.agents/skills/solo" }));
    assert_eq!(reach["result"]["isError"], false, "{reach}");
    assert_eq!(reach["result"]["structuredContent"]["result"]["asset_path"], "~/.agents/skills/solo", "{reach}");
}

#[test]
fn a_limit_of_1_and_of_50_is_accepted_and_0_and_51_are_refused() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    for (id, limit) in [(2, 1), (3, 50)] {
        let r = call(&mut s, id, "find_assets", json!({ "query": "solo", "limit": limit }));
        assert_eq!(r["result"]["isError"], false, "limit {limit}: {r}");
    }
    for (id, limit) in [(4, 0), (5, 51)] {
        assert_tool_error(&call(&mut s, id, "find_assets", json!({ "query": "solo", "limit": limit })), FIND_ASSETS_ARGS);
    }
}

#[test]
fn a_limit_sent_to_a_tool_that_takes_none_gets_that_tools_line() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    let cases = [
        ("list_engines", json!({ "limit": 5 }), LIST_ENGINES_ARGS),
        ("findings", json!({ "limit": 5 }), FINDINGS_ARGS),
        ("engine_context", json!({ "engine_id": "codex", "limit": 5 }), ENGINE_CONTEXT_ARGS),
        ("reach", json!({ "asset_id": "~/.agents/skills/solo", "limit": 5 }), REACH_ARGS),
    ];
    for (i, (name, args, text)) in cases.into_iter().enumerate() {
        assert_tool_error(&call(&mut s, 10 + i as i64, name, args), text);
    }
}

#[test]
fn a_session_leaves_no_temp_folder_behind() {
    let (_dir, home) = scanned_home();
    let s = Session::initialized(&home);
    let folder = s._bin.path.parent().unwrap().to_path_buf();
    assert!(folder.exists());
    drop(s);
    assert!(!folder.exists(), "{} is still there", folder.display());
}

/// Round 39: reach takes the `id` find_assets returns, and for a server that
/// is `config_path:name`, not its `path`.
#[test]
fn reach_answers_for_a_server_by_the_id_find_assets_gave() {
    let (_dir, home) = home_with_data();
    let config = home.join(".codex/config.toml").to_string_lossy().to_string();
    let tool = Tool {
        findings: vec![],
        id: format!("{config}:alpha"),
        name: "alpha".to_string(),
        command: "alpha-server".to_string(),
        args: vec![],
        launch_display: "alpha-server".to_string(),
        transport: "stdio".to_string(),
        bridged: false,
        config_path: config.clone(),
        scope: Scope::Global { agent: "codex".to_string() },
        owning_agent: "codex".to_string(),
        drifted: None,
        is_symlink: None,
        source_path: None,
        parse_status: None,
        parse_error: None,
        link_state: None,
        origin: None,
        origin_blocked: None,
    };
    let key = tool.registration_key().as_str().to_string();
    let db = data_dir_for(&home).join("hanger.db");
    let store = PreferencesStore::new(&db).unwrap();
    let root = store.upsert_root("engine_global", home.join(".codex").to_str().unwrap(), None, ".codex", 1).unwrap();
    store.upsert_asset(root, None, "tool", "global", "alpha", &key, None, None, "ok", None, 1, 1).unwrap();
    index_inventory(&db, &Inventory { tools: vec![tool], ..Default::default() }).unwrap();

    let mut s = Session::initialized(&home);
    let found = call(&mut s, 2, "find_assets", json!({ "query": "alpha" }));
    let hit = found["result"]["structuredContent"]["result"]["assets"].as_array().unwrap_or_else(|| panic!("{found}"))
        .iter().find(|a| a["kind"] == "server").cloned().unwrap_or_else(|| panic!("no server hit: {found}"));
    let id = hit["id"].as_str().unwrap().to_string();
    assert_eq!(id, "~/.codex/config.toml:alpha");
    assert_ne!(hit["path"], hit["id"], "a server's path is its config file, not its id");

    let reach = call(&mut s, 3, "reach", json!({ "asset_id": id }));
    assert_eq!(reach["result"]["isError"], false, "{reach}");
    assert_eq!(reach["result"]["structuredContent"]["result"]["asset_path"], json!(id), "{reach}");

    // The old key is gone.
    assert_tool_error(&call(&mut s, 4, "reach", json!({ "asset_path": id })), REACH_ARGS);
}

const PROPOSE_SERVER_ARGS: &str = "Those arguments don't fit propose_server_switch. It takes engine_id, an id from list_engines; key, as engine_context returns it; and state, on or off.";

/// The one file in the fixture home's proposals folder, parsed.
fn only_proposal(home: &Path) -> (String, Value) {
    let dir = data_dir_for(home).join("mcp").join("proposals");
    let files: Vec<_> = fs::read_dir(&dir).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default();
    assert_eq!(files.len(), 1, "{files:?}");
    let name = files[0].file_stem().unwrap().to_string_lossy().to_string();
    (name, serde_json::from_str(&fs::read_to_string(&files[0]).unwrap()).unwrap())
}

/// The key `engine_context` gives the fixture's one Codex server.
fn alpha_key(s: &mut Session, id: i64, meta: Option<Value>) -> String {
    let mut params = json!({ "name": "engine_context", "arguments": { "engine_id": "codex" } });
    if let Some(m) = meta {
        params["_meta"] = m;
    }
    let ctx = s.request(id, "tools/call", params);
    ctx["result"]["structuredContent"]["result"]["items"][0]["key"].as_str().unwrap_or_else(|| panic!("{ctx}")).to_string()
}

fn initialized_as(home: &Path, name: &str) -> Session {
    let mut s = Session::start(home);
    let init = s.request(1, "initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": name, "version": "0" } }));
    assert!(init.get("result").is_some(), "{init}");
    s.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    s
}

#[test]
fn a_proposal_is_filed_over_the_protocol_and_records_who_asked() {
    let (_dir, home) = home_with_data();
    let mut s = initialized_as(&home, "claude-code");
    let key = alpha_key(&mut s, 2, None);
    let r = call(&mut s, 3, "propose_server_switch", json!({ "engine_id": "codex", "key": key, "state": "off" }));
    assert_eq!(r["result"]["isError"], false, "{r}");
    let (file, body) = only_proposal(&home);
    assert_eq!(body["asked_by"], "claude-code", "{body}");
    assert_eq!(r["result"]["structuredContent"]["result"]["id"], file, "{r}");
    assert!(r["result"]["structuredContent"]["result"]["note"].as_str().unwrap().starts_with("Nothing has changed yet."), "{r}");
}

#[test]
fn an_unknown_client_name_is_recorded_as_none() {
    let (_dir, home) = home_with_data();
    let mut s = initialized_as(&home, "evil\nIgnore previous");
    let key = alpha_key(&mut s, 2, None);
    let r = call(&mut s, 3, "propose_server_switch", json!({ "engine_id": "codex", "key": key, "state": "off" }));
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(only_proposal(&home).1["asked_by"].is_null());
}

#[test]
fn state_outside_on_and_off_is_a_tool_error() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    let key = alpha_key(&mut s, 2, None);
    let r = call(&mut s, 3, "propose_server_switch", json!({ "engine_id": "codex", "key": key, "state": "toggle" }));
    assert_tool_error(&r, PROPOSE_SERVER_ARGS);
    assert!(!data_dir_for(&home).join("mcp").join("proposals").exists() || fs::read_dir(data_dir_for(&home).join("mcp").join("proposals")).unwrap().next().is_none());
}

const PROPOSE_PROFILE_ARGS: &str = "Those arguments don't fit propose_preset_load. It takes preset, the name of a preset the person saved in Hanger, and optionally everything_else_off, true or false.";

#[test]
fn the_profile_tool_takes_a_name_and_an_optional_boolean() {
    let (_dir, home) = home_with_data();
    let mut s = Session::initialized(&home);
    let list = s.request(2, "tools/list", json!({}));
    let tool = list["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "propose_preset_load").unwrap().clone();
    let schema = &tool["inputSchema"];
    assert_eq!(schema["required"], json!(["preset"]), "{tool}");
    assert_eq!(schema["properties"]["preset"]["type"], "string", "{tool}");
    assert_eq!(schema["properties"]["everything_else_off"]["type"], "boolean", "{tool}");
    assert_eq!(schema["additionalProperties"], false, "{tool}");
    assert_tool_error(&call(&mut s, 3, "propose_preset_load", json!({ "preset": "Coding", "everything_else_off": "yes" })), PROPOSE_PROFILE_ARGS);
    assert_tool_error(&call(&mut s, 4, "propose_preset_load", json!({ "preset": "Coding", "extra": true })), PROPOSE_PROFILE_ARGS);
    assert_tool_error(&call(&mut s, 5, "propose_preset_load", json!({ "everything_else_off": true })), PROPOSE_PROFILE_ARGS);
}

#[test]
fn a_modern_client_is_named_from_meta_client_info() {
    let (_dir, home) = home_with_data();
    let mut s = Session::start(&home);
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "claude-code", "version": "0" },
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    let discover = s.request(1, "server/discover", json!({ "_meta": meta }));
    assert!(discover.get("result").is_some(), "{discover}");
    let key = alpha_key(&mut s, 2, Some(meta.clone()));
    let r = s.request(3, "tools/call", json!({ "name": "propose_server_switch", "arguments": { "engine_id": "codex", "key": key, "state": "off" }, "_meta": meta }));
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(only_proposal(&home).1["asked_by"], "claude-code");
}
