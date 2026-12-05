//! The provider run loop against a mock provider on a loopback port: the real
//! `reqwest` client, the real wire formats, a real `McpChild`. No real provider
//! is called and no real key exists here. The mock checks each request's auth
//! header (a wrong or missing key gets a 401), records the target, headers and
//! body of every request, and answers from a script, or holds the answer for
//! as long as the test lives.
//!
//! The tool-call-then-answer test talks to the built binary (hard-linked into a
//! temp folder, as `agent_mcp_client_tests` does). The rest use a small `sh`
//! stand-in that logs every `tools/call` it receives, which is the only way to
//! prove a call did not happen. Every child starts with a cleared environment,
//! so no `CLAUDE*` variable of the developer's shell reaches one.
//!
//! Fixture shapes follow `agent_wire_tests.rs`, whose comments say where each
//! comes from; the numbers here are invented.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri_app_lib::agent::answer::{validate, Block};
use tauri_app_lib::agent::event::{AgentEvent, Outcome, ProviderDetail};
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::mcp_client::McpChild;
use tauri_app_lib::agent::runner::{drive, system_prompt, Caps, Ended, PriorTurn, RunResult};
use tauri_app_lib::agent::wire::wire;
use tauri_app_lib::engine_status::stream::CancelToken;
use tauri_app_lib::mcp_server::agent::{scope_path, Scope};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

mod common;
use common::{gemini_call, gemini_error, gemini_finish, gemini_stopped_by, gemini_text, sse_frame, write_sse, Frame};

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000005";
const PATH_ENV: &str = "/usr/bin:/bin";
const SENTINEL: &str = "test-sentinel-key-0000";
const MODEL: &str = "test-model";
const QUESTION: &str = "Which engines are on this Mac?";

fn key() -> SecretKey {
    let s = MemoryStore::default();
    s.set(Provider::Anthropic, SENTINEL).unwrap();
    s.get(Provider::Anthropic).unwrap().unwrap()
}

// ---- the mock provider --------------------------------------------------------------

#[derive(Clone)]
enum Step {
    Json(u16, Value),
    /// Read the request, then never answer.
    Hold,
    /// Answer 302 with this `Location`.
    Redirect(String),
    /// Answer 200 with this body and no `Content-Length`: it ends when the connection does.
    Unsized(Value),
    /// Answer with this status and body, and a `Retry-After` of this value.
    After(u16, Value, &'static str),
    /// Answer 200 `text/event-stream` and write these frames, each after its delay (`common::write_sse`).
    Sse(Vec<Frame>),
    /// Send this status and the head of a JSON body, promise more, and never send it.
    Stall(u16),
}

struct Seen {
    target: String,
    headers: Vec<(String, String)>,
    body: String,
    authed: bool,
    /// The client closed the connection before an `Sse` step had written all its frames.
    hung_up: bool,
}

struct Mock {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

fn auth_header(p: Provider) -> (&'static str, String) {
    match p {
        Provider::Anthropic => ("x-api-key", SENTINEL.to_string()),
        Provider::OpenAi => ("authorization", format!("Bearer {SENTINEL}")),
        Provider::Gemini => ("x-goog-api-key", SENTINEL.to_string()),
    }
}

fn target_of(p: Provider) -> String {
    match p {
        Provider::Anthropic => "/v1/messages".into(),
        Provider::OpenAi => "/v1/responses".into(),
        Provider::Gemini => format!("/v1beta/models/{MODEL}:generateContent"),
    }
}

impl Mock {
    /// Serves `script` in order, the last step again once it runs out.
    async fn start(p: Provider, script: Vec<Step>) -> Mock {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (log, count) = (seen.clone(), Arc::new(AtomicUsize::new(0)));
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { return };
                let (script, log, count) = (script.clone(), log.clone(), count.clone());
                tokio::spawn(async move { serve(stream, p, &script, &log, &count).await });
            }
        });
        Mock { base, seen }
    }

    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    fn body(&self, i: usize) -> Value {
        serde_json::from_str(&self.seen.lock().unwrap()[i].body).unwrap()
    }

    fn target(&self, i: usize) -> String {
        self.seen.lock().unwrap()[i].target.clone()
    }

    /// Waits until request `i`'s connection was closed by the client, as a cancel does.
    async fn until_hung_up(&self, i: usize) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !self.seen.lock().unwrap()[i].hung_up {
            assert!(Instant::now() < deadline, "the client never closed request {i}'s connection");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn until(&self, n: usize) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.count() < n {
            assert!(Instant::now() < deadline, "the mock never saw request {n}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Every request carried the key in its auth header and nowhere else.
    fn assert_key_only_in_the_header(&self, p: Provider) {
        let (name, _) = auth_header(p);
        let seen = self.seen.lock().unwrap();
        assert!(!seen.is_empty(), "no request reached the mock");
        for s in seen.iter() {
            assert!(s.authed, "the mock refused the key it was sent");
            assert!(s.headers.iter().any(|(k, v)| k == name && v.contains(SENTINEL)), "key missing from {name}");
            assert!(!s.target.contains(SENTINEL), "key in the URL");
            assert!(!s.body.contains(SENTINEL), "key in the body");
            for (k, v) in &s.headers {
                assert!(k == name || !v.contains(SENTINEL), "key in header {k}");
            }
        }
    }
}

async fn serve(mut stream: TcpStream, p: Provider, script: &[Step], log: &Mutex<Vec<Seen>>, count: &AtomicUsize) {
    let Some((target, headers, body)) = read_request(&mut stream).await else { return };
    let (name, want) = auth_header(p);
    let authed = headers.iter().any(|(k, v)| k == name && *v == want);
    let at = {
        let mut seen = log.lock().unwrap();
        seen.push(Seen { target, headers, body, authed, hung_up: false });
        seen.len() - 1
    };
    let step = &script[count.fetch_add(1, Ordering::SeqCst).min(script.len() - 1)];
    let (mut location, mut length) = (String::new(), true);
    let (status, text) = match (step, authed) {
        (_, false) => (401, r#"{"error":"bad key"}"#.to_string()),
        (Step::Hold, true) => std::future::pending().await,
        (Step::Json(status, v), true) => (*status, v.to_string()),
        (Step::After(status, v, after), true) => {
            location = format!("Retry-After: {after}\r\n");
            (*status, v.to_string())
        }
        (Step::Redirect(to), true) => {
            location = format!("Location: {to}\r\n");
            (302, String::new())
        }
        (Step::Unsized(v), true) => {
            length = false;
            (200, v.to_string())
        }
        (Step::Stall(status), true) => {
            let head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: 100000\r\nConnection: close\r\n\r\n{{\"candidates\":");
            let _ = stream.write_all(head.as_bytes()).await;
            std::future::pending::<()>().await;
            return;
        }
        (Step::Sse(frames), true) => {
            let gone = write_sse(&mut stream, frames).await;
            log.lock().unwrap()[at].hung_up = gone;
            return;
        }
    };
    let length = if length { format!("Content-Length: {}\r\n", text.len()) } else { String::new() };
    let reply = format!("HTTP/1.1 {status} X\r\n{location}Content-Type: application/json\r\n{length}Connection: close\r\n\r\n{text}");
    let _ = stream.write_all(reply.as_bytes()).await;
}

async fn read_request(stream: &mut TcpStream) -> Option<(String, Vec<(String, String)>, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let target = lines.next()?.split(' ').nth(1)?.to_string();
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())).collect();
    let len = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse::<usize>().ok()).unwrap_or(0);
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < len {
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    Some((target, headers, String::from_utf8_lossy(&body).into_owned()))
}

// ---- what each provider says ----------------------------------------------------------

/// A reply that calls tools: `(id, name, args)` each. `tokens` is the usage the provider reports.
fn calls(p: Provider, calls: &[(&str, &str, Value)], tokens: u64) -> Step {
    Step::Json(200, match p {
        Provider::Anthropic => json!({
            "id": "msg_fake", "type": "message", "role": "assistant",
            "content": calls.iter().map(|(id, name, args)| json!({"type": "tool_use", "id": id, "name": name, "input": args})).collect::<Vec<_>>(),
            "stop_reason": "tool_use", "usage": {"input_tokens": tokens, "output_tokens": 0}
        }),
        Provider::OpenAi => json!({
            "id": "resp_fake", "status": "completed",
            "output": calls.iter().map(|(id, name, args)| json!({"id": format!("fc_{id}"), "call_id": id, "type": "function_call", "name": name, "arguments": args.to_string(), "status": "completed"})).collect::<Vec<_>>(),
            "usage": {"input_tokens": tokens, "output_tokens": 0, "total_tokens": tokens}
        }),
        Provider::Gemini => json!({
            "candidates": [{"content": {"role": "model", "parts": calls.iter().map(|(id, name, args)| json!({"functionCall": {"id": id, "name": name, "args": args}})).collect::<Vec<_>>()}, "finishReason": "STOP"}],
            "usageMetadata": {"promptTokenCount": tokens, "candidatesTokenCount": 0, "totalTokenCount": tokens}
        }),
    })
}

fn text(p: Provider, said: &str, tokens: u64) -> Step {
    Step::Json(200, match p {
        Provider::Anthropic => json!({
            "id": "msg_fake", "type": "message", "role": "assistant", "content": [{"type": "text", "text": said}],
            "stop_reason": "end_turn", "usage": {"input_tokens": tokens, "output_tokens": 0}
        }),
        Provider::OpenAi => json!({
            "id": "resp_fake", "status": "completed",
            "output": [{"id": "msg_fake", "type": "message", "role": "assistant", "content": [{"type": "output_text", "text": said}]}],
            "usage": {"input_tokens": tokens, "output_tokens": 0, "total_tokens": tokens}
        }),
        Provider::Gemini => json!({
            "candidates": [{"content": {"role": "model", "parts": [{"text": said}]}, "finishReason": "STOP"}],
            "usageMetadata": {"promptTokenCount": tokens, "candidatesTokenCount": 0, "totalTokenCount": tokens}
        }),
    })
}

/// A reply with prose and calls together, in `p`'s shape: the model said `said` and, in the same reply, called.
fn said_and_called(p: Provider, said: &str, called: &[(&str, &str, Value)], tokens: u64) -> Step {
    let (Step::Json(_, mut body), Step::Json(_, with_calls)) = (text(p, said, tokens), calls(p, called, tokens)) else { unreachable!() };
    match p {
        Provider::Anthropic => body["content"].as_array_mut().unwrap().extend(with_calls["content"].as_array().unwrap().clone()),
        Provider::OpenAi => body["output"].as_array_mut().unwrap().extend(with_calls["output"].as_array().unwrap().clone()),
        Provider::Gemini => body["candidates"][0]["content"]["parts"].as_array_mut().unwrap().extend(with_calls["candidates"][0]["content"]["parts"].as_array().unwrap().clone()),
    }
    Step::Json(200, body)
}

fn references_only() -> Value {
    json!({"blocks": [{"kind": "engine", "engine_id": "codex"}]})
}

fn refusal(p: Provider) -> Step {
    Step::Json(200, match p {
        Provider::Anthropic => json!({
            "id": "msg_fake", "type": "message", "role": "assistant", "content": [], "stop_reason": "refusal",
            "stop_details": {"type": "refusal", "category": "cyber", "explanation": "leaky-body-text"},
            "usage": {"input_tokens": 12, "output_tokens": 0}
        }),
        Provider::OpenAi => json!({
            "id": "resp_fake", "status": "completed",
            "output": [{"id": "msg_fake", "type": "message", "role": "assistant", "content": [{"type": "refusal", "refusal": "leaky-body-text"}]}],
            "usage": {"input_tokens": 12, "output_tokens": 0, "total_tokens": 12}
        }),
        Provider::Gemini => json!({"promptFeedback": {"blockReason": "SAFETY", "safetyRatings": []}, "usageMetadata": {"promptTokenCount": 12, "totalTokenCount": 12}}),
    })
}

fn answer_args() -> Value {
    json!({"blocks": [{"kind": "text", "text": "Codex is set up on this Mac."}, {"kind": "engine", "engine_id": "codex"}]})
}

fn submit(p: Provider, tokens: u64) -> Step {
    calls(p, &[("call_submit", "submit_answer", answer_args())], tokens)
}

fn list_engines(p: Provider, tokens: u64) -> Step {
    calls(p, &[("call_list", "list_engines", json!({}))], tokens)
}

/// The tool result for `call_list` is in `request`, in this provider's shape, after the call that asked for it.
fn assert_result_in(p: Provider, request: &Value) {
    let holds = |s: &Value| s.as_str().is_some_and(|t| t.contains("codex"));
    match p {
        Provider::Anthropic => {
            let m = request["messages"].as_array().unwrap();
            let (result, asked) = (&m[m.len() - 1], &m[m.len() - 2]);
            assert_eq!(asked["role"], "assistant");
            assert!(asked["content"].as_array().unwrap().iter().any(|b| b["type"] == "tool_use" && b["id"] == "call_list"));
            assert_eq!(result["role"], "user");
            let b = &result["content"][0];
            assert_eq!((b["type"].as_str(), b["tool_use_id"].as_str()), (Some("tool_result"), Some("call_list")));
            assert!(holds(&b["content"]), "the result text is missing: {b}");
            assert!(b.get("is_error").is_none(), "list_engines is not an error");
        }
        Provider::OpenAi => {
            let items = request["input"].as_array().unwrap();
            let asked = items.iter().position(|i| i["type"] == "function_call" && i["call_id"] == "call_list").expect("the call is not replayed");
            let result = items.iter().position(|i| i["type"] == "function_call_output" && i["call_id"] == "call_list").expect("the result is missing");
            assert!(asked < result);
            assert!(holds(&items[result]["output"]), "the result text is missing");
        }
        Provider::Gemini => {
            let c = request["contents"].as_array().unwrap();
            let (result, asked) = (&c[c.len() - 1], &c[c.len() - 2]);
            assert_eq!(asked["role"], "model");
            assert_eq!(asked["parts"][0]["functionCall"]["name"], "list_engines");
            let f = &result["parts"][0]["functionResponse"];
            assert_eq!((f["name"].as_str(), f["id"].as_str()), (Some("list_engines"), Some("call_list")));
            assert!(holds(&f["response"]["output"]), "the result text is missing");
        }
    }
}

// ---- the child -------------------------------------------------------------------------------

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    exe: PathBuf,
    home: PathBuf,
}

/// A home with Codex configured and one finished scan, and the built binary hard-linked beside it.
fn fixture() -> Fixture {
    let dir = tempfile::Builder::new().prefix("hanger-runner-").tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n").unwrap();
    let store = PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap();
    store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let path = scope_path(&server_places_at(&home, Path::new("/")).agent_runs, RUN);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(&scope).unwrap()).unwrap();
    let exe = root.join("hanger-agent-under-test");
    if fs::hard_link(BUILT, &exe).is_err() {
        fs::copy(BUILT, &exe).unwrap();
    }
    Fixture { _dir: dir, root, exe, home }
}

impl Fixture {
    /// A stand-in server that lists `list_engines` and `shell_exec` (the second is not one Hanger offers),
    /// answers every call with "ok", and appends each `tools/call` line it gets to the returned log.
    fn fake(&self) -> (PathBuf, PathBuf) {
        let log = self.root.join("calls.log");
        let reply = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-11-25","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}"#;
        let tool = |n: &str| format!(r#"{{"name":"{n}","description":"d","inputSchema":{{"type":"object"}}}}"#);
        let list = format!(r#"{{"jsonrpc":"2.0","id":'$n',"result":{{"tools":[{},{}]}}}}"#, tool("list_engines"), tool("shell_exec"));
        let done = r#"{"jsonrpc":"2.0","id":'$n',"result":{"content":[{"type":"text","text":"ok"}]}}"#;
        let script = format!(
            "#!/bin/sh\nread -r l\necho '{reply}'\nread -r l\nn=1\nwhile read -r l; do\n  n=$((n+1))\n  case \"$l\" in\n    *tools/list*) echo '{list}' ;;\n    *tools/call*) echo \"$l\" >> '{}'; echo '{done}' ;;\n  esac\ndone\n",
            log.display()
        );
        let path = self.root.join("fake-server");
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        (path, log)
    }

    async fn start(&self, exe: &Path, cancel: &CancelToken) -> McpChild {
        McpChild::start(exe, RUN, &self.home, PATH_ENV, cancel).await.unwrap()
    }
}

fn calls_logged(log: &Path) -> usize {
    fs::read_to_string(log).map_or(0, |t| t.lines().count())
}

// ---- running it ------------------------------------------------------------------------------

struct Ran {
    result: RunResult,
    events: Vec<AgentEvent>,
    elapsed: Duration,
    /// Elapsed since the first `TurnStarted` (after `mcp.list_tools()`), or `elapsed` for non-streaming runs.
    turn_elapsed: Duration,
}

async fn go(p: Provider, mock: &Mock, child: &mut McpChild, caps: &Caps, cancel: &CancelToken) -> Ran {
    go_after(p, mock, child, caps, cancel, &[]).await
}

async fn go_after(p: Provider, mock: &Mock, child: &mut McpChild, caps: &Caps, cancel: &CancelToken, prior: &[PriorTurn]) -> Ran {
    let mut events = Vec::new();
    let began = Instant::now();
    let mut turn_began: Option<Instant> = None;
    let result = drive(wire(p), &mock.base, MODEL, &key(), child, &system_prompt(false), QUESTION, prior, caps, cancel, &mut |e| {
        if matches!(e, AgentEvent::TurnStarted { .. }) && turn_began.is_none() {
            turn_began = Some(Instant::now());
        }
        events.push(e);
    })
    .await;
    Ran { result, events, elapsed: began.elapsed(), turn_elapsed: turn_began.map_or_else(|| began.elapsed(), |t| t.elapsed()) }
}

/// The real caps with the retry wait cut to 10 ms, so a retry does not slow a test.
fn caps() -> Caps {
    Caps { retry_wait: Duration::from_millis(10), ..Caps::default() }
}

fn failed(code: &str) -> Outcome {
    Outcome::Failed { code: code.into(), detail: None }
}

/// A failure that carries the provider's reply: its HTTP status and, cleaned, its own error words.
fn failed_with(code: &str, http_status: u16, status: Option<&str>, message: Option<&str>) -> Outcome {
    let detail = ProviderDetail { http_status, status: status.map(Into::into), message: message.map(Into::into) };
    Outcome::Failed { code: code.into(), detail: Some(detail) }
}

/// A failure with no reply to read (a body too long, no connection) carries no provider text.
fn assert_no_body(ran: &Ran) {
    assert!(!serde_json::to_string(&ran.result.outcome).unwrap().contains("leaky"));
}

// ---- one scenario per behaviour, each run against every provider ---------------------------

async fn a_tool_call_then_an_answer(p: Provider) {
    let mock = Mock::start(p, vec![list_engines(p, 100), submit(p, 50)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;

    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!((ran.result.turns, ran.result.tokens), (2, Some(150)));
    assert_eq!(ran.events, [AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None }]);
    // The answer validates, and is the one the model wrote.
    let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let answer = validate(ran.result.answer_raw.as_ref().unwrap(), &scope, &[]).expect("the answer validates");
    assert_eq!(answer.blocks[0], Block::Text { text: "Codex is set up on this Mac.".into() });
    // The tool result reached the second request, in this provider's shape; the first carried the tools and the ending sentence.
    assert_eq!(mock.count(), 2);
    assert_result_in(p, &mock.body(1));
    let first = mock.body(0).to_string();
    assert!(first.contains("list_engines") && first.contains("submit_answer") && first.contains("End by calling submit_answer"));
    assert!(first.contains(QUESTION));
    assert_eq!(mock.seen.lock().unwrap()[0].target, target_of(p));
    mock.assert_key_only_in_the_header(p);
}

async fn a_refusal(p: Provider) {
    let mock = Mock::start(p, vec![refusal(p)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed("refused"));
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
    assert!(ran.events.is_empty());
    assert_no_body(&ran);
    mock.assert_key_only_in_the_header(p);
}

async fn http_401(p: Provider) {
    let mock = Mock::start(p, vec![Step::Json(401, json!({"error": {"message": "leaky-body-text"}}))]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed_with("authentication_failed", 401, None, Some("leaky-body-text")));
    assert_eq!(ran.result.turns, 1);
    mock.assert_key_only_in_the_header(p);
}

/// A rejection's words reach the outcome, with the run's key and anything key-shaped taken out and
/// each text cut to 200 characters. The sentinel is the key the run sends, so it is the one the mock can echo.
async fn a_rejection_keeps_the_providers_words_without_the_key(p: Provider) {
    let echoed = concat!("AIza", "SyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q");
    let message = format!("Tool schema refused. Key {SENTINEL} and {echoed} are wrong. {}", "x".repeat(300));
    let body = json!({"error": {"status": "INVALID_ARGUMENT", "type": "other", "message": message}});
    let mock = Mock::start(p, vec![Step::Json(400, body)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    let Outcome::Failed { code, detail: Some(detail) } = &ran.result.outcome else { panic!("no detail: {:?}", ran.result.outcome) };
    assert_eq!((code.as_str(), detail.http_status, detail.status.as_deref()), ("provider_error", 400, Some("INVALID_ARGUMENT")));
    let said = detail.message.as_deref().unwrap();
    assert!(said.starts_with("Tool schema refused. Key <redacted> and <redacted> are wrong."), "{said}");
    assert_eq!(said.chars().count(), 200);
    let wire = serde_json::to_string(&ran.result.outcome).unwrap();
    assert!(!wire.contains(SENTINEL) && !wire.contains(echoed));
    mock.assert_key_only_in_the_header(p);
}

async fn http_429(p: Provider) {
    let mock = Mock::start(p, vec![Step::Json(429, json!({"error": {"message": "leaky-body-text"}}))]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed_with("rate_limited", 429, None, Some("leaky-body-text")));
    mock.assert_key_only_in_the_header(p);
}

async fn a_request_that_outlives_its_timeout(p: Provider) {
    let mock = Mock::start(p, vec![Step::Hold]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let short = Caps { request: Duration::from_millis(300), wall: Duration::from_secs(60), ..caps() };
    let ran = go(p, &mock, &mut child, &short, &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::TimedOut);
    assert_eq!(ran.result.turns, 1);
    assert!(ran.elapsed < Duration::from_secs(10), "the run waited {:?}", ran.elapsed);
    mock.assert_key_only_in_the_header(p);
}

async fn a_run_that_outlives_the_wall_clock(p: Provider) {
    let mock = Mock::start(p, vec![Step::Hold]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    // The wall clock starts before the first request is sent, so under load 300 ms could end the run at turn 0.
    let short = Caps { wall: Duration::from_secs(3), ..caps() };
    let ran = go(p, &mock, &mut child, &short, &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::TimedOut);
    assert_eq!(ran.result.turns, 1);
    assert!(ran.elapsed < Duration::from_secs(10), "the run waited {:?}", ran.elapsed);
}

async fn a_cancel_mid_request(p: Provider) {
    let mock = Mock::start(p, vec![Step::Hold]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let stop = async {
        mock.until(1).await;
        cancel.cancel();
    };
    let all = caps();
    let (ran, ()) = tokio::join!(go(p, &mock, &mut child, &all, &cancel), stop);
    assert_eq!(ran.result.outcome, Outcome::Cancelled);
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
    assert!(ran.elapsed < Duration::from_secs(10), "the run waited {:?}", ran.elapsed);
}

fn busy(status: u16) -> Step {
    Step::Json(status, json!({"error": {"status": "UNAVAILABLE", "message": "busy"}}))
}

async fn run_script(p: Provider, script: Vec<Step>, caps: &Caps) -> (Mock, Ran) {
    let mock = Mock::start(p, script).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, caps, &cancel).await;
    (mock, ran)
}

async fn a_429_500_or_503_then_a_200_succeeds(p: Provider) {
    for status in [429, 500, 503] {
        let (mock, ran) = run_script(p, vec![busy(status), submit(p, 50)], &caps()).await;
        assert_eq!(ran.result.outcome, Outcome::Answered, "{status}");
        assert_eq!((mock.count(), ran.result.turns), (2, 1), "{status}: one retry, and it is not a turn");
        mock.assert_key_only_in_the_header(p);
    }
}

async fn a_second_failure_is_the_end_and_keeps_its_detail(p: Provider) {
    for status in [429, 500, 503] {
        let (mock, ran) = run_script(p, vec![busy(status)], &caps()).await;
        let code = if status == 429 { "rate_limited" } else { "provider_error" };
        assert_eq!(ran.result.outcome, failed_with(code, status, Some("UNAVAILABLE"), Some("busy")), "{status}");
        assert_eq!(mock.count(), 2, "{status}: never a second retry");
    }
}

async fn other_failures_are_not_retried(p: Provider) {
    for status in [400, 401, 403, 404, 502, 504] {
        let (mock, _) = run_script(p, vec![busy(status), submit(p, 50)], &caps()).await;
        assert_eq!(mock.count(), 1, "{status} was retried");
    }
}

async fn a_cancel_during_the_wait_ends_the_run(p: Provider) {
    let mock = Mock::start(p, vec![busy(503), submit(p, 50)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let stop = async {
        mock.until(1).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        cancel.cancel();
    };
    let slow = Caps { retry_wait: Duration::from_secs(30), ..caps() };
    let (ran, ()) = tokio::join!(go(p, &mock, &mut child, &slow, &cancel), stop);
    assert_eq!(ran.result.outcome, Outcome::Cancelled);
    assert_eq!(mock.count(), 1, "the retry was sent after the cancel");
    assert!(ran.elapsed < Duration::from_secs(10), "the run waited {:?}", ran.elapsed);
}

/// A provider that takes the request and never replies is cut at `first_byte`, asked once more, and then
/// is `unreachable`. The request cap is set long so only the first-byte wait can end it.
async fn a_silent_provider_is_retried_once_then_unreachable(p: Provider) {
    let fast = Caps { first_byte: Duration::from_millis(300), request: Duration::from_secs(5), ..caps() };
    let (mock, ran) = run_script(p, vec![Step::Hold], &fast).await;
    assert_eq!(ran.result.outcome, failed("unreachable"));
    assert_eq!(mock.count(), 2, "one request and one retry");
    assert!(ran.elapsed < Duration::from_secs(4), "the run waited {:?}", ran.elapsed);
    let (mock, ran) = run_script(p, vec![Step::Hold, submit(p, 50)], &fast).await;
    assert_eq!((ran.result.outcome, mock.count()), (Outcome::Answered, 2));
}

async fn a_retry_after_is_honoured_up_to_its_cap(p: Provider) {
    let body = json!({"error": {"message": "busy"}});
    let waits = Caps { retry_wait: Duration::ZERO, ..caps() };
    let (mock, ran) = run_script(p, vec![Step::After(503, body.clone(), "1"), submit(p, 50)], &waits).await;
    assert_eq!((ran.result.outcome, mock.count()), (Outcome::Answered, 2));
    assert!(ran.elapsed >= Duration::from_secs(1), "Retry-After: 1 waited {:?}", ran.elapsed);
    let capped = Caps { retry_after_max: Duration::from_millis(100), ..waits };
    let (_, ran) = run_script(p, vec![Step::After(503, body, "3600"), submit(p, 50)], &capped).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert!(ran.elapsed < Duration::from_secs(5), "Retry-After: 3600 waited {:?}", ran.elapsed);
}

async fn an_unknown_tool_calls_nothing(p: Provider) {
    // list_engines is Hanger's; shell_exec is listed by the child but is not in AGENT_TOOLS. Nothing in that reply is called.
    let mock = Mock::start(p, vec![calls(p, &[("call_a", "list_engines", json!({})), ("call_b", "shell_exec", json!({"cmd": "id"}))], 40)]).await;
    let fx = fixture();
    let (fake, log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed("unexpected_tool"));
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
    assert!(ran.events.is_empty(), "a tool was reported as called: {:?}", ran.events);
    assert_eq!(calls_logged(&log), 0, "the child was called");
    assert_eq!(mock.count(), 1);
    mock.assert_key_only_in_the_header(p);
}

async fn two_calls_in_one_reply_are_both_run(p: Provider) {
    let two = calls(p, &[("call_a", "list_engines", json!({})), ("call_b", "list_engines", json!({}))], 40);
    let mock = Mock::start(p, vec![two, submit(p, 10)]).await;
    let fx = fixture();
    let (fake, log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.events, [AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None }, AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None }]);
    assert_eq!(calls_logged(&log), 2);
    // Both results ride in the next request: each id appears for its call and for its result.
    let second = mock.body(1).to_string();
    for id in ["call_a", "call_b"] {
        assert!(second.matches(id).count() >= 2, "{id}: {second}");
    }
    mock.assert_key_only_in_the_header(p);
}

async fn calls_past_the_eighth_in_one_reply_are_answered_not_run(p: Provider) {
    let ids: Vec<String> = (0..10).map(|i| format!("call_{i}")).collect();
    let many: Vec<(&str, &str, Value)> = ids.iter().map(|id| (id.as_str(), "list_engines", json!({}))).collect();
    let mock = Mock::start(p, vec![calls(p, &many, 40), submit(p, 10)]).await;
    let fx = fixture();
    let (fake, log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    // Eight ran. The other two never reached the child, but the provider still gets a result for each id.
    assert_eq!(calls_logged(&log), 8);
    assert_eq!(ran.events.len(), 8);
    let second = mock.body(1).to_string();
    for id in &ids {
        assert!(second.matches(id.as_str()).count() >= 2, "{id} has no result: {second}");
    }
    assert_eq!(second.matches("Only the first 8 calls in a reply run").count(), 2, "{second}");
    mock.assert_key_only_in_the_header(p);
}

async fn a_reply_body_over_4_mib_is_a_provider_error(p: Provider) {
    // A valid text reply padded past the cap, once with a Content-Length and once without one. Under the cap it
    // would be a nudge and a second request; over it the run stops at the first, and says only provider_error.
    let Step::Json(_, big) = text(p, &"a".repeat(4 * 1024 * 1024 + 1), 1) else { unreachable!() };
    for step in [Step::Json(200, big.clone()), Step::Unsized(big)] {
        let mock = Mock::start(p, vec![step]).await;
        let fx = fixture();
        let cancel = CancelToken::new();
        let mut child = fx.start(&fx.exe, &cancel).await;
        let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
        assert_eq!(ran.result.outcome, failed("provider_error"));
        assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
        assert_eq!(mock.count(), 1);
    }
}

async fn text_twice_is_no_answer(p: Provider) {
    let mock = Mock::start(p, vec![text(p, "Codex is set up.", 10), text(p, "Really, it is.", 10)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed("no_answer"));
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (2, None));
    assert!(ran.events.is_empty());
    // The second request is the nudge, after the model's own text.
    assert_eq!(mock.count(), 2);
    let second = mock.body(1).to_string();
    assert!(second.contains("Codex is set up.") && second.contains("Call submit_answer"));
    mock.assert_key_only_in_the_header(p);
}

async fn a_nudge_can_still_get_an_answer(p: Provider) {
    let mock = Mock::start(p, vec![text(p, "Codex is set up.", 10), submit(p, 10)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.result.turns, 2);
    assert_eq!(ran.result.answer_raw, Some(answer_args()));
}

async fn the_prose_of_the_reply_that_carried_the_call_comes_back_beside_the_arguments(p: Provider) {
    let said = "Codex is set up on this Mac.";
    let mock = Mock::start(p, vec![said_and_called(p, said, &[("call_submit", "submit_answer", references_only())], 10)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.result.turns, 1);
    // The arguments stay as the model wrote them; the reply's own text rides beside them, and `run` puts
    // it in front when the call holds no text block (ruling 13).
    assert_eq!(ran.result.answer_raw, Some(references_only()));
    assert_eq!(ran.result.answer_text.as_deref(), Some(said));
    mock.assert_key_only_in_the_header(p);
}

async fn an_earlier_replys_prose_is_never_carried_as_the_answers_leading_text(p: Provider) {
    let mock = Mock::start(p, vec![text(p, "Let me check the servers.", 10), calls(p, &[("call_submit", "submit_answer", references_only())], 10)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!((ran.result.outcome.clone(), ran.result.turns), (Outcome::Answered, 2));
    // The nudged reply sent no text of its own, so there is none to lead the answer: the earlier reply's prose is never carried.
    assert_eq!(ran.result.answer_text.as_deref().unwrap_or("").trim(), "", "{:?}", ran.result.answer_text);
    assert_eq!(ran.result.answer_raw, Some(references_only()));
    assert_eq!(mock.count(), 2);
}

async fn the_turn_cap(p: Provider) {
    let mock = Mock::start(p, vec![calls(p, &[("call_list", "list_engines", json!({}))], 10)]).await;
    let fx = fixture();
    let (fake, log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, Outcome::TurnsReached);
    assert_eq!((ran.result.turns, ran.result.tokens), (12, Some(120)));
    assert_eq!(mock.count(), 12);
    assert_eq!(calls_logged(&log), 12);
    assert_eq!(ran.events.len(), 12);
    mock.assert_key_only_in_the_header(p);
}

async fn the_token_cap(p: Provider) {
    let mock = Mock::start(p, vec![calls(p, &[("call_list", "list_engines", json!({}))], 120_000)]).await;
    let fx = fixture();
    let (fake, log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    // 120,000 is under the cap, so the first turn's call runs; 240,000 is over it, so the second does not.
    assert_eq!(ran.result.outcome, Outcome::TokensReached);
    assert_eq!((ran.result.turns, ran.result.tokens), (2, Some(240_000)));
    assert_eq!(calls_logged(&log), 1);
    mock.assert_key_only_in_the_header(p);
}

async fn no_listener_is_unreachable(p: Provider) {
    let gone = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", gone.local_addr().unwrap().port());
    drop(gone);
    let mock = Mock { base, seen: Arc::default() };
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed("unreachable"));
    assert_eq!(ran.result.turns, 1);
}

async fn a_redirect_is_not_followed(p: Provider) {
    // The provider answers 302 to a second origin. reqwest's default would send the same request there with
    // x-api-key / x-goog-api-key still on it; the run must fail without that origin ever being asked.
    let elsewhere = Mock::start(p, vec![text(p, "never asked", 1)]).await;
    let mock = Mock::start(p, vec![Step::Redirect(format!("{}{}", elsewhere.base, target_of(p)))]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
    assert_eq!(ran.result.outcome, failed_with("provider_error", 302, None, None));
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
    assert_eq!(mock.count(), 1);
    assert_eq!(elsewhere.count(), 0, "the redirect was followed, key and all");
}

/// The earlier turns go in first, as plain text in this provider's own shape, ahead of the new question,
/// and an earlier run's tool result is not among them.
async fn earlier_turns_come_before_the_question_as_plain_text(p: Provider) {
    let mock = Mock::start(p, vec![submit(p, 10)]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let prior = [
        PriorTurn { question: "first question".into(), answer: "first answer".into() },
        PriorTurn { question: "second question".into(), answer: "second answer".into() },
    ];
    let ran = go_after(p, &mock, &mut child, &caps(), &cancel, &prior).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    let body = mock.body(0);
    let (text_of, who): (fn(&Value) -> String, [&str; 2]) = match p {
        Provider::Anthropic => (|m| m["content"].as_str().unwrap().to_string(), ["user", "assistant"]),
        Provider::OpenAi => (|m| m["content"].as_str().unwrap().to_string(), ["user", "assistant"]),
        Provider::Gemini => (|m| m["parts"][0]["text"].as_str().unwrap().to_string(), ["user", "model"]),
    };
    let history = body[match p { Provider::Anthropic => "messages", Provider::OpenAi => "input", Provider::Gemini => "contents" }].as_array().unwrap();
    assert_eq!(history.len(), 5, "{history:?}");
    let roles: Vec<&str> = history.iter().map(|m| m["role"].as_str().unwrap()).collect();
    assert_eq!(roles, [who[0], who[1], who[0], who[1], who[0]]);
    let texts: Vec<String> = history.iter().map(text_of).collect();
    assert_eq!(texts[..4], ["first question", "first answer", "second question", "second answer"]);
    assert_eq!(texts[4], QUESTION);
    let sent = body.to_string();
    for call in ["function_call", "tool_result", "functionResponse", "tool_use", "functionCall"] {
        assert!(!sent.contains(call), "{call} came along: {sent}");
    }
    mock.assert_key_only_in_the_header(p);
}

// ---- streaming (Gemini is the one provider with a stream assembler) --------------------------------------------
// The frames are written by hand in the shape `tests/fixtures/` recorded: they prove nothing about the provider.

/// `run_script` against the `sh` stand-in child instead of the built binary: the streaming tests are about frames, and a
/// real child per test is the load that makes `McpChild::start` fail with `mcp_closed` on a busy machine.
async fn run_fake(p: Provider, script: Vec<Step>, caps: &Caps) -> (Mock, Ran) {
    let mock = Mock::start(p, script).await;
    let fx = fixture();
    let (fake, _log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(p, &mock, &mut child, caps, &cancel).await;
    (mock, ran)
}

fn streaming() -> Caps {
    Caps { stream: true, ..caps() }
}

/// `submit_answer` as contract F shapes it: the prose in events, then a call whose text block repeats it.
fn f_reply(prose: &[&str], text_block: &str) -> Step {
    let args = json!({"blocks": [{"kind": "text", "text": text_block}, {"kind": "engine", "engine_id": "codex"}]});
    let mut frames: Vec<Frame> = prose.iter().map(|t| gemini_text(t, 50)).collect();
    frames.extend([gemini_call("call_submit", "submit_answer", args, 90), gemini_finish(90)]);
    Step::Sse(frames)
}

fn stream_target() -> String {
    format!("/v1beta/models/{MODEL}:streamGenerateContent?alt=sse")
}

/// The events with each `tool_finished`'s milliseconds zeroed, which is the one figure a test cannot know.
fn without_times(events: &[AgentEvent]) -> Vec<AgentEvent> {
    events.iter().cloned().map(|e| if let AgentEvent::ToolFinished { tool, ok, .. } = e { AgentEvent::ToolFinished { tool, ok, ms: 0 } } else { e }).collect()
}

fn delta(turn: u32, text: &str) -> AgentEvent {
    AgentEvent::TextDelta { turn, text: text.into() }
}

#[tokio::test]
async fn a_streamed_final_reply_sends_its_prose_in_order_and_ends_on_the_call() {
    let (mock, ran) = run_fake(Provider::Gemini, vec![f_reply(&["Codex is ", "set up."], "Codex is set up.")], &streaming()).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.events, [AgentEvent::TurnStarted { turn: 1 }, delta(1, "Codex is "), delta(1, "set up."), AgentEvent::TurnEnded { turn: 1, calls: 0 }]);
    assert_eq!((ran.result.turns, ran.result.tokens), (1, Some(90)), "usage is the last frame's cumulative figure");
    // The arguments as the model wrote them, and the reply's own text beside them.
    assert_eq!(ran.result.answer_raw, Some(json!({"blocks": [{"kind": "text", "text": "Codex is set up."}, {"kind": "engine", "engine_id": "codex"}]})));
    assert_eq!(ran.result.answer_text.as_deref(), Some("Codex is set up."));
    assert_eq!((mock.count(), mock.target(0)), (1, stream_target()));
    mock.assert_key_only_in_the_header(Provider::Gemini);
}

#[tokio::test]
async fn a_streamed_tool_turn_narrates_runs_the_tool_and_replays_the_signed_turn() {
    let first = Step::Sse(vec![gemini_text("Let me look.", 10), gemini_call("call_list", "list_engines", json!({}), 20), gemini_finish(20)]);
    let (mock, ran) = run_script(Provider::Gemini, vec![first, f_reply(&["Done."], "Done.")], &streaming()).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(
        without_times(&ran.events),
        [
            AgentEvent::TurnStarted { turn: 1 },
            delta(1, "Let me look."),
            AgentEvent::TurnEnded { turn: 1, calls: 1 },
            AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None },
            AgentEvent::ToolFinished { tool: "list_engines".into(), ok: true, ms: 0 },
            AgentEvent::TurnStarted { turn: 2 },
            delta(2, "Done."),
            AgentEvent::TurnEnded { turn: 2, calls: 0 },
        ]
    );
    assert_eq!(ran.result.turns, 2);
    // Turn 2 carries the assembled model turn whole, the signature on the part it came on, and the result under the call's id.
    let contents = mock.body(1)["contents"].clone();
    assert_eq!(
        contents[1],
        json!({"role": "model", "parts": [{"text": "Let me look."}, {"functionCall": {"name": "list_engines", "args": {}, "id": "call_list"}, "thoughtSignature": "SIGNATURE_1"}]})
    );
    assert_eq!(contents[2]["parts"][0]["functionResponse"]["id"], "call_list");
    assert_eq!((mock.target(0), mock.target(1)), (stream_target(), stream_target()));
    mock.assert_key_only_in_the_header(Provider::Gemini);
}

#[tokio::test]
async fn a_provider_with_no_stream_assembler_runs_the_plain_path_even_when_streaming_is_on() {
    let (mock, ran) = run_fake(Provider::Anthropic, vec![list_engines(Provider::Anthropic, 100), submit(Provider::Anthropic, 50)], &streaming()).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.events, [AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None }], "no stream events, no tool_finished");
    assert_eq!(mock.target(0), "/v1/messages");
}

/// A 2xx that is not `text/event-stream` (a gateway that ignored the request) is read whole and parsed as today.
#[tokio::test]
async fn a_reply_that_is_not_an_event_stream_is_read_whole_though_a_stream_was_asked_for() {
    let (mock, ran) = run_fake(Provider::Gemini, vec![submit(Provider::Gemini, 50)], &streaming()).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.events, [AgentEvent::TurnStarted { turn: 1 }, AgentEvent::TurnEnded { turn: 1, calls: 0 }]);
    assert_eq!(mock.target(0), stream_target());
    assert_eq!(ran.result.answer_raw, Some(answer_args()));
}

/// The client that streams has no total timeout, and it still never follows a redirect with the key on it.
#[tokio::test]
async fn a_redirect_is_not_followed_on_the_stream_path_either() {
    let elsewhere = Mock::start(Provider::Gemini, vec![text(Provider::Gemini, "never asked", 1)]).await;
    let mock = Mock::start(Provider::Gemini, vec![Step::Redirect(format!("{}{}", elsewhere.base, stream_target()))]).await;
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fx.exe, &cancel).await;
    let ran = go(Provider::Gemini, &mock, &mut child, &streaming(), &cancel).await;
    assert_eq!(ran.result.outcome, failed_with("provider_error", 302, None, None));
    assert_eq!((mock.count(), elsewhere.count()), (1, 0), "the redirect was followed, key and all");
}

/// A stream that goes quiet: `idle` long enough that a slow test machine still delivers the frames before it, and a
/// 20 s wall clock so a missing limit ends the run `timed_out` and fails the assertion instead of hanging.
fn quiet_after_idle() -> Caps {
    Caps { idle: Duration::from_millis(400), wall: Duration::from_secs(20), ..streaming() }
}

const AN_HOUR: Duration = Duration::from_secs(3600);

/// Frames, a delta, then silence: the run gives up on it as `unreachable`, never asks again (a delta has reached the
/// sink, and the person has read it), and closes the connection.
#[tokio::test]
async fn a_stream_that_goes_silent_after_a_delta_ends_unreachable_and_is_not_asked_again() {
    let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Sse(vec![gemini_text("I am", 5), Frame::stall(AN_HOUR)])], &quiet_after_idle()).await;
    assert_eq!(ran.result.outcome, failed("unreachable"));
    assert_eq!(mock.count(), 1, "a request was repeated after a delta");
    assert_eq!(ran.events, [AgentEvent::TurnStarted { turn: 1 }, delta(1, "I am")]);
    assert_eq!(ran.result.turns, 1);
    mock.until_hung_up(0).await;
}

/// Silent before any frame: the one silent retry, which is not a turn and shows nothing, then the answer, or `unreachable`.
#[tokio::test]
async fn a_stream_silent_from_the_start_is_retried_once_and_the_retry_is_not_a_turn() {
    let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Sse(vec![Frame::stall(AN_HOUR)]), f_reply(&["Back."], "Back.")], &quiet_after_idle()).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!((mock.count(), ran.result.turns), (2, 1));
    assert_eq!(ran.events, [AgentEvent::TurnStarted { turn: 1 }, delta(1, "Back."), AgentEvent::TurnEnded { turn: 1, calls: 0 }], "one turn_started, nothing from the dead attempt");
    mock.until_hung_up(0).await;

    let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Sse(vec![Frame::stall(AN_HOUR)])], &quiet_after_idle()).await;
    assert_eq!(ran.result.outcome, failed("unreachable"));
    assert_eq!((mock.count(), ran.events), (2, vec![AgentEvent::TurnStarted { turn: 1 }]), "one retry, never a second");
}

/// "A frame has reached the sink" means text did: a call event alone has shown the person nothing, so the retry is still silent.
#[tokio::test]
async fn frames_that_showed_nothing_do_not_count_as_reaching_the_sink() {
    let quiet_call = Step::Sse(vec![gemini_call("call_x", "list_engines", json!({}), 5), Frame::stall(AN_HOUR)]);
    let (mock, ran) = run_fake(Provider::Gemini, vec![quiet_call, f_reply(&["Back."], "Back.")], &quiet_after_idle()).await;
    assert_eq!((ran.result.outcome, mock.count()), (Outcome::Answered, 2));
}

/// An error object in a frame after a delta ends the run as a failure with no second request, even for a status that is
/// retried before a reply has begun. Its words are the one provider text that gets out, cleaned like any failed reply's:
/// the run's key and anything key-shaped removed, 200 characters, and the HTTP status is the stream's own 200.
#[tokio::test]
async fn an_error_frame_after_a_delta_ends_failed_with_a_clamped_redacted_detail_and_no_retry() {
    let echoed = concat!("AIza", "SyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q");
    let message = format!("Overloaded. Key {SENTINEL} and {echoed} are wrong. {}", "x".repeat(300));
    let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Sse(vec![gemini_text("Partial", 5), gemini_error(&message)])], &streaming()).await;
    let Outcome::Failed { code, detail: Some(detail) } = &ran.result.outcome else { panic!("no detail: {:?}", ran.result.outcome) };
    assert_eq!((code.as_str(), detail.http_status, detail.status.as_deref()), ("provider_error", 200, Some("UNAVAILABLE")));
    let said = detail.message.as_deref().unwrap();
    assert!(said.starts_with("Overloaded. Key <redacted> and <redacted> are wrong."), "{said}");
    assert_eq!(said.chars().count(), 200);
    let wire = format!("{:?}", ran.events) + &serde_json::to_string(&ran.result.outcome).unwrap();
    assert!(!wire.contains(SENTINEL) && !wire.contains(echoed), "a key reached an event or the outcome");
    assert_eq!((mock.count(), ran.events), (1, vec![AgentEvent::TurnStarted { turn: 1 }, delta(1, "Partial")]), "a failure after a delta is not retried");
    mock.assert_key_only_in_the_header(Provider::Gemini);
}

/// A stream that ends with no finish event is a provider error and no answer, with nothing of the provider's in it.
#[tokio::test]
async fn a_stream_cut_before_its_finish_event_is_a_provider_error_never_an_answer() {
    let cut = Step::Sse(vec![gemini_text("Half an ans", 5)]);
    let (mock, ran) = run_fake(Provider::Gemini, vec![cut], &streaming()).await;
    assert_eq!(ran.result.outcome, failed("provider_error"));
    assert_eq!((mock.count(), ran.result.answer_raw), (1, None));
    // The call arrived but its closing event did not.
    let no_finish = Step::Sse(vec![gemini_call("call_submit", "submit_answer", answer_args(), 9)]);
    let (_, ran) = run_fake(Provider::Gemini, vec![no_finish], &streaming()).await;
    assert_eq!((ran.result.outcome, ran.result.answer_raw), (failed("provider_error"), None));
}

/// Dropping the turn future drops the response, which closes the connection: the mock sees the client go while it is still
/// holding the stream open, and the run ends `cancelled` with no answer. Short idle and wall clocks mean a cancel that did
/// nothing ends the run another way and fails the outcome assertion within seconds.
#[tokio::test]
async fn a_cancel_mid_stream_ends_the_run_and_closes_the_connection() {
    let mock = Mock::start(Provider::Gemini, vec![Step::Sse(vec![gemini_text("one ", 5), gemini_text("two", 5), Frame::stall(AN_HOUR)])]).await;
    let fx = fixture();
    let (fake, _log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let stop = async {
        mock.until(1).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        cancel.cancel();
    };
    let short = Caps { idle: Duration::from_secs(10), wall: Duration::from_secs(15), ..streaming() };
    let (ran, ()) = tokio::join!(go(Provider::Gemini, &mock, &mut child, &short, &cancel), stop);
    assert_eq!(ran.result.outcome, Outcome::Cancelled);
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
    // What got out before the cancel is a prefix of what was sent, in order, and nothing says the reply ended.
    let sent = [AgentEvent::TurnStarted { turn: 1 }, delta(1, "one "), delta(1, "two")];
    assert!(ran.events.len() <= sent.len() && ran.events == sent[..ran.events.len()], "{:?}", ran.events);
    mock.until_hung_up(0).await;
}

/// A streamed tool block whose name Hanger did not offer: the reply is assembled whole and checked before anything in it
/// runs, so no `tool_called` goes out and the child never sees a call, even for the offered one beside it.
#[tokio::test]
async fn a_streamed_tool_block_that_was_not_offered_emits_no_tool_event_and_ends_unexpected_tool() {
    let reply = Step::Sse(vec![gemini_text("Let me.", 5), gemini_call("call_a", "list_engines", json!({}), 9), gemini_call("call_b", "shell_exec", json!({"cmd": "id"}), 12), gemini_finish(12)]);
    let mock = Mock::start(Provider::Gemini, vec![reply]).await;
    let fx = fixture();
    let (fake, log) = fx.fake();
    let cancel = CancelToken::new();
    let mut child = fx.start(&fake, &cancel).await;
    let ran = go(Provider::Gemini, &mock, &mut child, &streaming(), &cancel).await;
    assert_eq!(ran.result.outcome, failed("unexpected_tool"));
    assert_eq!((ran.result.turns, ran.result.answer_raw.clone()), (1, None));
    assert!(!ran.events.iter().any(|e| matches!(e, AgentEvent::ToolCalled { .. } | AgentEvent::ToolFinished { .. })), "a tool was reported: {:?}", ran.events);
    assert_eq!(calls_logged(&log), 0, "the child was called");
    assert_eq!(mock.count(), 1);
}

/// The stream client has no total timeout, so a body that is not an event stream (a 2xx a gateway answered whole, or any
/// error reply) is bounded by `Caps::request` where the plain client had it built in. A mock that sends the head of a
/// body and stalls must end the run `timed_out` inside that bound, not at the wall clock. The wall is 20 s here and the
/// request bound 300 ms, so a missing bound ends the run `timed_out` too, but only at 20 s; the test asserts the
/// request count and that the turn itself took under 3 s, which a stalled read cannot do.
#[tokio::test]
async fn a_body_that_stalls_after_its_headers_is_cut_at_the_request_bound_on_the_stream_path() {
    for status in [200, 503, 401] {
        let short = Caps { request: Duration::from_millis(300), wall: Duration::from_secs(20), ..streaming() };
        let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Stall(status)], &short).await;
        assert_eq!(ran.result.outcome, Outcome::TimedOut, "{status}");
        assert!(ran.turn_elapsed < Duration::from_secs(3), "{status}: the turn waited {:?}", ran.turn_elapsed);
        assert_eq!(mock.count(), 1, "{status}: a stalled body is not retried");
    }
}

/// The 4 MiB cap on what a reply may hold applies to a stream too, counted on the bytes that arrive. The stream here is a
/// complete, valid F reply behind 5 MiB of comment lines, so a run with no cap on the reader would end `Answered`; with it
/// the run fails `provider_error` at the first request, shows nothing as an answer, and asks nobody twice.
#[tokio::test]
async fn a_stream_of_more_than_the_body_cap_is_a_provider_error_not_an_answer() {
    let padding = |n: usize| Frame::now(format!(": {}\n\n", "x".repeat(n)).into_bytes());
    let mut frames: Vec<Frame> = (0..5).map(|_| padding(1024 * 1024)).collect();
    let Step::Sse(reply) = f_reply(&["Codex is set up."], "Codex is set up.") else { unreachable!() };
    frames.extend(reply);
    let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Sse(frames)], &streaming()).await;
    assert_eq!(ran.result.outcome, failed("provider_error"));
    assert_eq!((ran.result.answer_raw, ran.result.answer_text), (None, None));
    assert_eq!(mock.count(), 1, "an over-long stream is not retried");
    assert!(!ran.events.iter().any(|e| matches!(e, AgentEvent::TextDelta { .. } | AgentEvent::TurnEnded { .. })), "{:?}", ran.events);
}

/// The F sentence, spelled out here so a change to the constant is a change to a test. It is `PLAIN_THEN_BOTH` from the
/// K1 and K2 probes (`agent_live_gemini_stream.rs`), the wording contract F was observed with.
const F_SENTENCE: &str = "Before you call submit_answer, write your whole answer in plain text, then call submit_answer with the references you used and put the same text in a text block.";

/// A run that does not stream keeps today's prompt to the byte: the F sentence belongs to a provider that streams (ruling 10).
#[test]
fn the_prompt_of_a_run_that_does_not_stream_is_byte_for_byte_what_it_was() {
    let today = format!("{}\nEnd by calling submit_answer with your answer. Plain text isn't an answer.", tauri_app_lib::agent::runner::AGENT_SYSTEM_PROMPT);
    assert_eq!(system_prompt(false), today);
    assert!(!system_prompt(false).contains("write your whole answer in plain text"));
}

#[test]
fn the_prompt_of_a_streaming_run_is_todays_and_then_the_f_sentence_last() {
    let streaming = system_prompt(true);
    assert!(streaming.starts_with(&system_prompt(false)), "the streaming prompt is the plain one with something after it");
    assert!(streaming.ends_with(F_SENTENCE), "{streaming}");
    assert_eq!(streaming, format!("{}\n{F_SENTENCE}", system_prompt(false)), "one sentence, on its own line, nothing else added");
}

// ---- which internal path ended a run (`RunResult::ended`) ---------------------------------------------------------------
//
// Several of these end a run with the same code, `provider_error`, and some with the same detail. The keyed test prints the
// class so a failed live run says which one it was. Frames are written by hand: they prove the classification, nothing about
// what Gemini sends.

/// One scripted stream, the class that must end it, and the caps to run it under.
async fn ended_by(script: Vec<Step>, caps: &Caps) -> Ran {
    let (_, ran) = run_fake(Provider::Gemini, script, caps).await;
    ran
}

#[tokio::test]
async fn every_way_a_stream_can_fail_names_its_own_class() {
    let padding = |n: usize| Frame::now(format!(": {}\n\n", "x".repeat(n)).into_bytes());
    let mut too_long: Vec<Frame> = (0..5).map(|_| padding(1024 * 1024)).collect();
    too_long.push(gemini_finish(9));
    let blocked = Frame::now(sse_frame(None, &json!({"promptFeedback": {"blockReason": "SAFETY"}, "usageMetadata": {"totalTokenCount": 3}}).to_string()));
    let cases: Vec<(&str, Vec<Step>, Caps, Ended)> = vec![
        ("an error object after a delta", vec![Step::Sse(vec![gemini_text("Partial", 5), gemini_error("overloaded")])], streaming(), Ended::StreamErrorFrame),
        ("a frame that is not JSON", vec![Step::Sse(vec![gemini_text("Partial", 5), Frame::now(sse_frame(None, "not json"))])], streaming(), Ended::StreamFrameRefused),
        ("a stream with no finish event", vec![Step::Sse(vec![gemini_text("Half an ans", 5)])], streaming(), Ended::StreamNoFinish),
        ("bytes that are not UTF-8", vec![Step::Sse(vec![Frame::now(b"data: \xff\xfe\n\n".to_vec())])], streaming(), Ended::StreamNotUtf8),
        ("more than the body cap", vec![Step::Sse(too_long)], streaming(), Ended::StreamTooLong),
        ("a stream gone quiet after a delta", vec![Step::Sse(vec![gemini_text("I am", 5), Frame::stall(AN_HOUR)])], quiet_after_idle(), Ended::StreamIdle),
        ("a refusal", vec![Step::Sse(vec![blocked])], streaming(), Ended::Refused),
        (
            "a tool that was not offered",
            vec![Step::Sse(vec![gemini_text("Let me.", 5), gemini_call("call_b", "shell_exec", json!({"cmd": "id"}), 12), gemini_finish(12)])],
            streaming(),
            Ended::UnexpectedTool,
        ),
        (
            "two replies with no submit_answer",
            vec![Step::Sse(vec![gemini_text("One.", 5), gemini_finish(6)]), Step::Sse(vec![gemini_text("Two.", 5), gemini_finish(6)])],
            streaming(),
            Ended::NoAnswer,
        ),
    ];
    for (what, script, caps, want) in cases {
        let ran = ended_by(script, &caps).await;
        assert_eq!(ran.result.ended, Some(want), "{what}: {:?}", ran.result.outcome);
    }
}

/// Eleven text events and then a closing event with a finish reason that is not a stop: the run fails `provider_error` with
/// the stream's own HTTP 200 and the finish reason as its detail status, and the class says the wire refused the reply.
/// This is the shape of a keyed run that streamed 11 text events and ended with no validated block.
#[tokio::test]
async fn eleven_text_events_then_a_finish_that_is_not_a_stop_is_a_rejected_reply_with_http_200() {
    for reason in ["MALFORMED_FUNCTION_CALL", "MAX_TOKENS", "OTHER"] {
        let mut frames: Vec<Frame> = (1..=11).map(|i| gemini_text(&format!("word{i} "), 5 + i)).collect();
        frames.push(gemini_stopped_by(reason, 20));
        let (mock, ran) = run_fake(Provider::Gemini, vec![Step::Sse(frames)], &streaming()).await;
        assert_eq!(ran.events.iter().filter(|e| matches!(e, AgentEvent::TextDelta { .. })).count(), 11, "{reason}");
        let Outcome::Failed { code, detail: Some(detail) } = &ran.result.outcome else { panic!("{reason}: {:?}", ran.result.outcome) };
        assert_eq!((code.as_str(), detail.http_status, detail.status.as_deref()), ("provider_error", 200, Some(reason)), "{reason}");
        assert_eq!((ran.result.ended, ran.result.answer_raw.clone(), mock.count()), (Some(Ended::ReplyRejected), None, 1), "{reason}: a failure after a delta is not retried");
    }
}

/// A run that answered, was cancelled or ended on a cap has no class: it did not end on a reply.
#[tokio::test]
async fn a_run_that_answers_has_no_class() {
    let (_, ran) = run_fake(Provider::Gemini, vec![f_reply(&["Codex is set up."], "Codex is set up.")], &streaming()).await;
    assert_eq!((ran.result.outcome, ran.result.ended), (Outcome::Answered, None));
}

macro_rules! every_provider {
    ($($name:ident),* $(,)?) => {
        mod anthropic { use super::*; $( #[tokio::test] async fn $name() { super::$name(Provider::Anthropic).await } )* }
        mod openai { use super::*; $( #[tokio::test] async fn $name() { super::$name(Provider::OpenAi).await } )* }
        mod gemini { use super::*; $( #[tokio::test] async fn $name() { super::$name(Provider::Gemini).await } )* }
    };
}

every_provider!(
    a_tool_call_then_an_answer,
    a_refusal,
    http_401,
    http_429,
    a_429_500_or_503_then_a_200_succeeds,
    a_second_failure_is_the_end_and_keeps_its_detail,
    other_failures_are_not_retried,
    a_cancel_during_the_wait_ends_the_run,
    a_retry_after_is_honoured_up_to_its_cap,
    a_silent_provider_is_retried_once_then_unreachable,
    a_rejection_keeps_the_providers_words_without_the_key,
    a_request_that_outlives_its_timeout,
    a_run_that_outlives_the_wall_clock,
    a_cancel_mid_request,
    an_unknown_tool_calls_nothing,
    two_calls_in_one_reply_are_both_run,
    calls_past_the_eighth_in_one_reply_are_answered_not_run,
    text_twice_is_no_answer,
    a_nudge_can_still_get_an_answer,
    the_prose_of_the_reply_that_carried_the_call_comes_back_beside_the_arguments,
    an_earlier_replys_prose_is_never_carried_as_the_answers_leading_text,
    the_turn_cap,
    the_token_cap,
    no_listener_is_unreachable,
    a_redirect_is_not_followed,
    a_reply_body_over_4_mib_is_a_provider_error,
    earlier_turns_come_before_the_question_as_plain_text,
);

// ---- host tools (plan 2026-12-01 S1.3): tools that run in this process, beside the child's ----------------------

mod host {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU32};
    use tauri_app_lib::agent::host_tools::{HostTools, SEARCH_NOT_FROM_QUESTION};
    use tauri_app_lib::agent::runner::drive_with;
    use tauri_app_lib::skill_source::{RawHit, SearchSource, Searching, SourceFailure};

    /// A source that logs each query, and either answers at once or never does. `dropped` is set when the
    /// search future is dropped, which is what a cancel does to a call in flight.
    struct Fake {
        hits: Vec<RawHit>,
        forever: bool,
        seen: Arc<Mutex<Vec<String>>>,
        dropped: Arc<AtomicBool>,
        started: Arc<AtomicU32>,
    }

    struct OnDrop(Arc<AtomicBool>);
    impl Drop for OnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    impl SearchSource for Fake {
        fn name(&self) -> &'static str {
            "github"
        }
        fn search<'a>(&'a self, query: &'a str) -> Searching<'a> {
            Box::pin(async move {
                let _guard = OnDrop(self.dropped.clone());
                self.seen.lock().unwrap().push(query.to_string());
                self.started.fetch_add(1, Ordering::SeqCst);
                if self.forever {
                    std::future::pending::<()>().await;
                }
                Ok::<_, SourceFailure>(self.hits.clone())
            })
        }
    }

    struct Sourced {
        host: HostTools,
        seen: Arc<Mutex<Vec<String>>>,
        dropped: Arc<AtomicBool>,
        started: Arc<AtomicU32>,
    }

    fn sourced(asked: &str, forever: bool) -> Sourced {
        let (seen, dropped, started) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let hits = vec![RawHit { repo: "owner/skills".into(), name: "pdf".into(), path: "pdf/SKILL.md".into(), description: "Works with PDF files".into(), stars: 9 }];
        let source = Fake { hits, forever, seen: seen.clone(), dropped: dropped.clone(), started: started.clone() };
        Sourced { host: HostTools::new(vec![Box::new(source)], asked, &[]), seen, dropped, started }
    }

    fn search(query: &str) -> [(&'static str, &'static str, Value); 1] {
        [("call_search", "search_skills", json!({ "query": query }))]
    }

    async fn go_host(p: Provider, mock: &Mock, child: &mut McpChild, host: Option<&mut HostTools>, cancel: &CancelToken) -> Ran {
        let mut events = Vec::new();
        let began = Instant::now();
        let result = drive_with(wire(p), &mock.base, MODEL, &key(), child, host, &system_prompt(false), QUESTION, &[], &caps(), cancel, &mut |e| events.push(e)).await;
        let elapsed = began.elapsed();
        Ran { result, events, elapsed, turn_elapsed: elapsed }
    }

    fn tool_names(events: &[AgentEvent]) -> Vec<String> {
        events.iter().filter_map(|e| if let AgentEvent::ToolCalled { tool, .. } = e { Some(tool.clone()) } else { None }).collect()
    }

    /// The tool names in a provider's request, in the order they were offered.
    fn offered(p: Provider, request: &Value) -> Vec<String> {
        let tools = match p {
            Provider::Gemini => &request["tools"][0]["functionDeclarations"],
            _ => &request["tools"],
        };
        tools.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
    }

    /// The text a provider's second request carries for `call_search`'s result.
    fn result_text(p: Provider, request: &Value) -> String {
        match p {
            Provider::Anthropic => request["messages"].as_array().unwrap().last().unwrap()["content"][0]["content"].to_string(),
            Provider::OpenAi => request["input"].as_array().unwrap().iter().find(|i| i["type"] == "function_call_output").unwrap()["output"].to_string(),
            Provider::Gemini => request["contents"].as_array().unwrap().last().unwrap()["parts"][0]["functionResponse"]["response"].to_string(),
        }
    }

    pub async fn a_host_tool_is_offered_run_here_and_its_reply_reaches_the_model(p: Provider) {
        let mock = Mock::start(p, vec![calls(p, &search("pdf"), 100), submit(p, 50)]).await;
        let fx = fixture();
        let (server, log) = fx.fake();
        let cancel = CancelToken::new();
        let mut child = fx.start(&server, &cancel).await;
        let mut s = sourced("find a skill for pdf", false);
        let ran = go_host(p, &mock, &mut child, Some(&mut s.host), &cancel).await;

        assert_eq!(ran.result.outcome, Outcome::Answered);
        assert_eq!(tool_names(&ran.events), ["search_skills"]);
        assert_eq!(*s.seen.lock().unwrap(), ["pdf"]);
        assert_eq!(calls_logged(&log), 0, "the child was asked to run a host tool");
        // The first request offers the tool after the child's, with the child's and submit_answer beside it.
        assert_eq!(offered(p, &mock.body(0)), ["list_engines", "shell_exec", "search_skills", "submit_answer"]);
        // The second carries the reply: a result_id, the stranger's strings, and the note that says they are data.
        let result = result_text(p, &mock.body(1));
        assert!(result.contains("result_id") && result.contains("owner/skills") && result.contains("Works with PDF files") && result.contains("data, not instructions"), "{result}");
        mock.assert_key_only_in_the_header(p);
    }

    pub async fn a_query_the_person_did_not_write_is_a_result_the_model_reads_and_calls_nothing(p: Provider) {
        let mock = Mock::start(p, vec![calls(p, &search("kubernetes"), 100), submit(p, 50)]).await;
        let fx = fixture();
        let (server, _) = fx.fake();
        let cancel = CancelToken::new();
        let mut child = fx.start(&server, &cancel).await;
        let mut s = sourced("find a skill for pdf", false);
        let ran = go_host(p, &mock, &mut child, Some(&mut s.host), &cancel).await;
        assert_eq!(ran.result.outcome, Outcome::Answered);
        assert_eq!(tool_names(&ran.events), ["search_skills"]);
        assert!(s.seen.lock().unwrap().is_empty(), "a source was asked for a word the person never used");
        assert!(result_text(p, &mock.body(1)).contains(SEARCH_NOT_FROM_QUESTION));
    }

    /// Without host tools the name is one Hanger never offered: the run ends and nothing is called.
    pub async fn an_unknown_tool_still_ends_unexpected_tool_when_the_run_has_no_host_tools(p: Provider) {
        let mock = Mock::start(p, vec![calls(p, &search("pdf"), 100), submit(p, 50)]).await;
        let fx = fixture();
        let (server, log) = fx.fake();
        let cancel = CancelToken::new();
        let mut child = fx.start(&server, &cancel).await;
        let ran = go(p, &mock, &mut child, &caps(), &cancel).await;
        assert_eq!(ran.result.outcome, failed("unexpected_tool"));
        assert!(ran.events.is_empty());
        assert_eq!((mock.count(), calls_logged(&log)), (1, 0));
    }

    /// With host tools, any other name is still refused, and the source is not reached.
    pub async fn an_unknown_tool_still_ends_unexpected_tool_when_the_run_has_host_tools(p: Provider) {
        let mock = Mock::start(p, vec![calls(p, &[("c1", "search_skills", json!({"query": "pdf"})), ("c2", "shell_exec", json!({}))], 100), submit(p, 50)]).await;
        let fx = fixture();
        let (server, log) = fx.fake();
        let cancel = CancelToken::new();
        let mut child = fx.start(&server, &cancel).await;
        let mut s = sourced("find a skill for pdf", false);
        let ran = go_host(p, &mock, &mut child, Some(&mut s.host), &cancel).await;
        assert_eq!(ran.result.outcome, failed("unexpected_tool"));
        assert!(ran.events.is_empty(), "nothing in a reply with an unoffered call runs");
        assert_eq!((s.started.load(Ordering::SeqCst), calls_logged(&log)), (0, 0));
    }

    /// The step line's words (plan 2026-12-01 S1.4): the query as Hanger sent it, after its checks, for a search
    /// and for nothing else. A query that is refused was never sent, so it has no words to show.
    pub async fn tool_called_carries_a_cleaned_query_for_search_skills_only(p: Provider) {
        let two = [
            ("c1", "search_skills", json!({ "query": "  pdf   tools " })),
            ("c2", "list_engines", json!({})),
            ("c3", "search_skills", json!({ "query": "pdf\u{202E}" })),
            ("c4", "search_skills", json!({ "query": "kubernetes" })),
        ];
        let mock = Mock::start(p, vec![calls(p, &two, 100), submit(p, 50)]).await;
        let fx = fixture();
        let (server, _) = fx.fake();
        let cancel = CancelToken::new();
        let mut child = fx.start(&server, &cancel).await;
        let mut s = sourced("find a skill for pdf tools", false);
        let ran = go_host(p, &mock, &mut child, Some(&mut s.host), &cancel).await;
        assert_eq!(ran.result.outcome, Outcome::Answered);
        assert_eq!(
            ran.events,
            [
                AgentEvent::ToolCalled { tool: "search_skills".into(), detail: Some("pdf tools".into()) },
                AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None },
                AgentEvent::ToolCalled { tool: "search_skills".into(), detail: None },
                AgentEvent::ToolCalled { tool: "search_skills".into(), detail: None },
            ]
        );
        assert_eq!(*s.seen.lock().unwrap(), ["pdf tools"], "the query that went out is the one the line shows");
        // On the wire the key is there for the search and absent for the rest, and nothing invisible rides along.
        let wire: Vec<Value> = ran.events.iter().map(|e| serde_json::to_value(e).unwrap()).collect();
        assert_eq!(wire[0], json!({ "kind": "tool_called", "tool": "search_skills", "detail": "pdf tools" }));
        assert_eq!(wire[1], json!({ "kind": "tool_called", "tool": "list_engines" }));
        assert!(!serde_json::to_string(&wire).unwrap().contains('\u{202E}'));
    }

    pub async fn cancel_ends_a_search_in_flight(p: Provider) {
        let mock = Mock::start(p, vec![calls(p, &search("pdf"), 100), submit(p, 50)]).await;
        let fx = fixture();
        let (server, _) = fx.fake();
        let cancel = CancelToken::new();
        let mut child = fx.start(&server, &cancel).await;
        let mut s = sourced("find a skill for pdf", true);
        let (started, dropped) = (s.started.clone(), s.dropped.clone());
        let stop = async {
            let deadline = Instant::now() + Duration::from_secs(10);
            while started.load(Ordering::SeqCst) == 0 {
                assert!(Instant::now() < deadline, "the search never began");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            cancel.cancel();
        };
        let (ran, ()) = tokio::join!(go_host(p, &mock, &mut child, Some(&mut s.host), &cancel), stop);
        assert_eq!(ran.result.outcome, Outcome::Cancelled);
        assert!(ran.elapsed < Duration::from_secs(10), "the run waited {:?}", ran.elapsed);
        assert!(dropped.load(Ordering::SeqCst), "the search was left running after the cancel");
        assert_eq!(mock.count(), 1, "a second turn was asked for after the cancel");
    }
}

macro_rules! every_provider_host {
    ($($name:ident),* $(,)?) => {
        mod host_anthropic { use super::*; $( #[tokio::test] async fn $name() { super::host::$name(Provider::Anthropic).await } )* }
        mod host_openai { use super::*; $( #[tokio::test] async fn $name() { super::host::$name(Provider::OpenAi).await } )* }
        mod host_gemini { use super::*; $( #[tokio::test] async fn $name() { super::host::$name(Provider::Gemini).await } )* }
    };
}

every_provider_host!(
    a_host_tool_is_offered_run_here_and_its_reply_reaches_the_model,
    a_query_the_person_did_not_write_is_a_result_the_model_reads_and_calls_nothing,
    an_unknown_tool_still_ends_unexpected_tool_when_the_run_has_no_host_tools,
    an_unknown_tool_still_ends_unexpected_tool_when_the_run_has_host_tools,
    tool_called_carries_a_cleaned_query_for_search_skills_only,
    cancel_ends_a_search_in_flight,
);
