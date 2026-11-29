//! The agent's MCP client against the real server (`<binary> mcp --agent <run-id>`)
//! and against small shell servers for what the real one will not do on
//! request: exit mid-call, stay silent, name an unknown protocol version, or
//! show what environment it was given. Every child is started by the client
//! under test, which clears its environment, so no variable of the developer's
//! shell reaches it.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use tauri_app_lib::agent::mcp_client::McpChild;
use tauri_app_lib::engine_status::stream::CancelToken;
use tauri_app_lib::mcp_server::agent::{scope_path, Scope, AGENT_TOOLS};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000004";
const PATH_ENV: &str = "/usr/bin:/bin";

/// The built binary, hard-linked into a temp folder (another session's
/// capture script finds the dev app by its path).
struct Fixture {
    _dir: tempfile::TempDir,
    exe: PathBuf,
    home: PathBuf,
}

/// A home with Codex configured and one finished scan, and a run whose scope
/// is nothing at all: every read of an engine is outside it and waits for the person.
fn fixture() -> Fixture {
    let dir = tempfile::Builder::new().prefix("hanger-mcp-client-").tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n").unwrap();
    let store = PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap();
    store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    let scope = Scope { machine: false, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let path = scope_path(&server_places_at(&home, Path::new("/")).agent_runs, RUN);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(&scope).unwrap()).unwrap();
    let exe = root.join("hanger-agent-under-test");
    if fs::hard_link(BUILT, &exe).is_err() {
        fs::copy(BUILT, &exe).unwrap();
    }
    Fixture { _dir: dir, exe, home }
}

/// A `#!/bin/sh` program standing in for the app, given the handshake first.
fn fake(fx: &Fixture, name: &str, body: &str) -> PathBuf {
    let path = fx.exe.parent().unwrap().join(name);
    let reply = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"VERSION","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}"#;
    let text = format!("#!/bin/sh\n{}\n", body.replace("HANDSHAKE", &format!("read l\necho '{}'\nread l", reply.replace("VERSION", "2025-11-25"))));
    fs::write(&path, text).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

async fn start(fx: &Fixture, exe: &Path, cancel: &CancelToken) -> Result<McpChild, String> {
    McpChild::start(exe, RUN, &fx.home, PATH_ENV, cancel).await
}

fn group_alive(pgid: i32) -> bool {
    // SAFETY: signal 0 sends nothing; a negative pid asks whether the group has a member.
    unsafe { libc::kill(-pgid, 0) == 0 }
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 sends nothing.
    unsafe { libc::kill(pid, 0) == 0 }
}

async fn until_gone(alive: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    while alive() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    !alive()
}

#[tokio::test]
async fn it_lists_exactly_the_agent_tools_with_their_descriptions_and_schemas() {
    let fx = fixture();
    let mut child = start(&fx, &fx.exe, &CancelToken::new()).await.unwrap();
    let tools = child.list_tools().await.unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    let wanted: Vec<&str> = AGENT_TOOLS.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, wanted);
    for t in &tools {
        assert!(!t.description.is_empty(), "{} has no description", t.name);
        assert_eq!(t.input_schema["type"], "object", "{} has no input schema", t.name);
    }
}

#[tokio::test]
async fn list_engines_answers_with_text_that_names_the_fixtures_engine() {
    let fx = fixture();
    let mut child = start(&fx, &fx.exe, &CancelToken::new()).await.unwrap();
    let reply = child.call("list_engines", json!({})).await.unwrap();
    assert!(!reply.is_error, "{}", reply.text);
    assert!(reply.text.contains("codex"), "{}", reply.text);
}

#[tokio::test]
async fn an_unknown_tool_is_an_error_result_the_model_can_read() {
    let fx = fixture();
    let mut child = start(&fx, &fx.exe, &CancelToken::new()).await.unwrap();
    let reply = child.call("nope", json!({})).await.unwrap();
    assert!(reply.is_error);
    assert!(reply.text.contains("Unknown tool"), "{}", reply.text);
    // The child is still serving.
    assert!(!child.call("list_engines", json!({})).await.unwrap().is_error);
}

/// Hold a call open: the run's scope is nothing, so the read waits for the person, up to two minutes.
async fn waiting_call(child: &mut McpChild) -> Result<tauri_app_lib::agent::mcp_client::ToolReply, String> {
    child.call("engine_context", json!({ "engine_id": "codex" })).await
}

#[tokio::test]
async fn cancel_ends_a_call_in_flight_and_leaves_no_process() {
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = start(&fx, &fx.exe, &cancel).await.unwrap();
    let pid = child.pid().unwrap() as i32;
    let trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        trigger.cancel();
    });
    let started = Instant::now();
    let reply = waiting_call(&mut child).await;
    assert_eq!(reply.err().as_deref(), Some("mcp_cancelled"));
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    assert!(until_gone(|| group_alive(pid)).await, "the server's group outlived the cancel");
    // The group check cannot see a zombie leader; the pid can.
    assert!(until_gone(|| alive(pid)).await, "the server was killed but never reaped");
    // A dead child is an error, not a hang.
    assert_eq!(child.call("list_engines", json!({})).await.err().as_deref(), Some("mcp_closed"));
}

#[tokio::test]
async fn a_child_killed_mid_call_is_an_error_not_a_hang() {
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = start(&fx, &fx.exe, &cancel).await.unwrap();
    let killer = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert!(killer.kill_group(), "kill_group did not reach the server");
    });
    let started = Instant::now();
    let reply = waiting_call(&mut child).await;
    assert_eq!(reply.err().as_deref(), Some("mcp_closed"));
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
}

#[tokio::test]
async fn a_child_that_exits_mid_call_is_an_error() {
    let fx = fixture();
    let exe = fake(&fx, "exits", "HANDSHAKE\nread l\nexit 3");
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    assert_eq!(child.call("list_engines", json!({})).await.err().as_deref(), Some("mcp_closed"));
}

#[tokio::test]
async fn a_silent_child_times_out() {
    let fx = fixture();
    let exe = fake(&fx, "silent", "HANDSHAKE\nread l\nwhile :; do /bin/sleep 0.1; done");
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap().with_timeout(Duration::from_millis(300));
    let pid = child.pid().unwrap() as i32;
    assert_eq!(child.call("list_engines", json!({})).await.err().as_deref(), Some("mcp_timeout"));
    assert!(until_gone(|| group_alive(pid)).await, "a timed-out child was left running");
    assert!(until_gone(|| alive(pid)).await, "a timed-out child was killed but never reaped");
}

#[tokio::test]
async fn a_protocol_version_it_does_not_speak_is_refused() {
    let fx = fixture();
    let exe = fx.exe.parent().unwrap().join("odd");
    fs::write(&exe, "#!/bin/sh\nread l\necho '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"1999-01-01\",\"capabilities\":{}}}'\nwhile :; do /bin/sleep 0.1; done\n").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(start(&fx, &exe, &CancelToken::new()).await.err().as_deref(), Some("mcp_protocol"));
}

#[tokio::test]
async fn dropping_the_client_kills_the_child_and_its_group() {
    let fx = fixture();
    let gpid_file = fx.exe.parent().unwrap().join("gpid");
    let exe = fake(&fx, "group", &format!("/bin/sleep 30 &\necho $! > '{g}.tmp'\nmv '{g}.tmp' '{g}'\nHANDSHAKE\nwait", g = gpid_file.display()));
    let child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    let pid = child.pid().unwrap() as i32;
    let gpid: i32 = fs::read_to_string(&gpid_file).unwrap().trim().parse().unwrap();
    assert!(alive(gpid));
    drop(child);
    assert!(until_gone(|| alive(gpid)).await, "the grandchild outlived the client");
    assert!(until_gone(|| group_alive(pid)).await, "the group outlived the client");
}

#[tokio::test]
async fn the_child_gets_home_and_path_and_nothing_else() {
    let fx = fixture();
    let dump = fx.exe.parent().unwrap().join("env.txt");
    // Dump the environment it was given, then become the real server.
    let exe = fake(&fx, "env", &format!("/usr/bin/env > '{d}'\nexec '{real}' \"$@\"", d = dump.display(), real = fx.exe.display()));
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    assert!(!child.call("list_engines", json!({})).await.unwrap().is_error);
    let seen = fs::read_to_string(&dump).unwrap();
    let keys: BTreeSet<&str> = seen.lines().filter_map(|l| l.split_once('=').map(|(k, _)| k)).collect();
    // The shell adds a few of its own.
    let allowed: BTreeSet<&str> = ["HOME", "PATH", "PWD", "OLDPWD", "SHLVL", "_"].into_iter().collect();
    assert!(keys.is_subset(&allowed), "the child saw {keys:?}");
    assert!(seen.lines().any(|l| l == format!("HOME={}", fx.home.display())));
    assert!(seen.lines().any(|l| l == format!("PATH={PATH_ENV}")));
}

#[tokio::test]
async fn an_answer_is_matched_by_id_past_notifications_and_a_server_request_that_reuses_it() {
    let fx = fixture();
    // The first call after the handshake is id 2; the server asks for a ping with that same id first.
    let ping = r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
    let note = r#"{"jsonrpc":"2.0","method":"notifications/message","params":{"level":"info","data":"x"}}"#;
    let answer = r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"found"}],"isError":false}}"#;
    let exe = fake(&fx, "noisy", &format!("HANDSHAKE\nread l\necho '{note}'\necho '{ping}'\necho 'not json'\necho '{answer}'\nwhile :; do /bin/sleep 0.1; done"));
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    let reply = child.call("list_engines", json!({})).await.unwrap();
    assert_eq!((reply.text.as_str(), reply.is_error), ("found", false));
}

#[tokio::test]
async fn tool_lists_are_followed_across_pages() {
    let fx = fixture();
    let page = |id: u32, name: &str, next: &str| format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"tools":[{{"name":"{name}","description":"d","inputSchema":{{"type":"object"}}}}]{next}}}}}"#);
    let (one, two) = (page(2, "a", r#","nextCursor":"c2""#), page(3, "b", ""));
    let exe = fake(&fx, "pages", &format!("HANDSHAKE\nread l\necho '{one}'\nread l\necho '{two}'\nwhile :; do /bin/sleep 0.1; done"));
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    let names: Vec<String> = child.list_tools().await.unwrap().into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["a", "b"]);
}

/// A server whose answer to the first call is one line of `len` bytes, newline included,
/// and the length of the text in it.
fn long_answer(fx: &Fixture, name: &str, len: usize) -> (PathBuf, usize) {
    let (head, tail) = (r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":""#, r#""}],"isError":false}}"#);
    let filler = len - head.len() - tail.len() - 1;
    let body = format!("HANDSHAKE\nread l\nprintf '%s' '{head}'\n/usr/bin/head -c {filler} /dev/zero | /usr/bin/tr '\\0' a\nprintf '%s\\n' '{tail}'\nwhile :; do /bin/sleep 0.1; done");
    (fake(fx, name, &body), filler)
}

#[tokio::test]
async fn a_reply_line_over_a_mebibyte_is_a_protocol_error_and_one_at_it_is_read() {
    let fx = fixture();
    let cap = 1024 * 1024;
    // At the cap, newline counted: read whole.
    let (exe, text_len) = long_answer(&fx, "fits", cap);
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    assert_eq!(child.call("list_engines", json!({})).await.unwrap().text.len(), text_len);
    // One byte more: refused, and the child is ended, not left holding a stream mid-line.
    let (exe, _) = long_answer(&fx, "over", cap + 1);
    let mut child = start(&fx, &exe, &CancelToken::new()).await.unwrap();
    let pid = child.pid().unwrap() as i32;
    assert_eq!(child.call("list_engines", json!({})).await.err().as_deref(), Some("mcp_protocol"));
    assert!(until_gone(|| group_alive(pid)).await, "the child that sent it was left running");
}
