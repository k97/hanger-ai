//! T49 for Gemini: one real question through the provider runner against the real
//! `generativelanguage.googleapis.com`, with Hanger's own MCP child. Ignored by
//! default; run it with `GEMINI_KEY` in the environment:
//!
//!   GEMINI_KEY=... cargo test --test agent_live_gemini -- --ignored --nocapture
//!
//! Optional: GEMINI_LIST=1 prints the listed model ids and stops before the run; GEMINI_MODEL=<listed id> picks the model; GEMINI_TAP=1 relays the run through
//! loopback to the same endpoint and prints each exchange's HTTP status and error text.
//!
//! The key goes into a `MemoryStore` and from there into one request header. The
//! child's home is a tempdir (so no real store is read), the Keychain is never
//! built, and nothing here prints a header, a request or a response body: only
//! counts, tool names, the outcome code and the model's validated answer.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use tauri_app_lib::agent::answer::validate;
use tauri_app_lib::agent::event::{AgentEvent, Outcome};
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider};
use tauri_app_lib::agent::mcp_client::McpChild;
use tauri_app_lib::agent::models::{default_model, list_models};
use tauri_app_lib::agent::runner::{drive, system_prompt, Caps};
use tauri_app_lib::agent::wire::wire;
use tauri_app_lib::engine_status::stream::CancelToken;
use tauri_app_lib::mcp_server::agent::{scope_path, Scope};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000049";
const QUESTION: &str = "Which engines does Hanger know about?";

#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn gemini_answers_one_question_through_the_runner() {
    let Ok(secret) = std::env::var("GEMINI_KEY").map(|k| k.trim().to_string()).and_then(|k| if k.is_empty() { Err(std::env::VarError::NotPresent) } else { Ok(k) }) else {
        eprintln!("SKIPPED: GEMINI_KEY is not set, so no live request was made");
        return;
    };
    let store = MemoryStore::default();
    store.set(Provider::Gemini, &secret).unwrap();
    let key = store.get(Provider::Gemini).unwrap().unwrap();
    let w = wire(Provider::Gemini);
    let base = w.origin();

    // (a) the model list, by the production call.
    let listed = list_models(Provider::Gemini, base, &key).await.unwrap_or_else(|code| panic!("model list failed: {code}"));
    let default = default_model(Provider::Gemini, &listed).expect("a default model");
    println!("LIVE models: {} chat models listed; default = {default}", listed.len());
    if std::env::var("GEMINI_LIST").is_ok() {
        println!("LIVE listed ids: {}", listed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(" "));
        return;
    }
    // GEMINI_MODEL runs a listed model other than the default, e.g. a stable one when the newest hangs.
    let model = std::env::var("GEMINI_MODEL").ok().filter(|m| listed.iter().any(|l| &l.id == m)).unwrap_or(default);
    println!("LIVE run: model = {model}");

    // (b) one question, in a throwaway home with one finished scan and a machine scope.
    let dir = tempfile::Builder::new().prefix("hanger-live-gemini-").tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n").unwrap();
    PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap().set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let scope_file = scope_path(&server_places_at(&home, Path::new("/")).agent_runs, RUN);
    fs::create_dir_all(scope_file.parent().unwrap()).unwrap();
    fs::write(scope_file, serde_json::to_vec(&scope).unwrap()).unwrap();

    let cancel = CancelToken::new();
    let mut child = McpChild::start(Path::new(BUILT), RUN, &home, "/usr/bin:/bin", &cancel).await.expect("the MCP child starts");
    let caps = Caps { request: Duration::from_secs(200), wall: Duration::from_secs(300), ..Caps::default() };
    // GEMINI_TAP=1 sends the run through a loopback relay to the same real endpoint, which
    // prints each exchange's status and the provider's own error or finish text (key redacted).
    let relay = if std::env::var("GEMINI_TAP").is_ok() { Some(tap(w.origin(), &secret).await) } else { None };
    let base = relay.as_deref().unwrap_or(base);
    let mut events = Vec::new();
    let result = drive(w, base, &model, &key, &mut child, &system_prompt(false), QUESTION, &[], &caps, &cancel, &mut |e| events.push(e)).await;

    let tools: Vec<&str> = events.iter().filter_map(|e| if let AgentEvent::ToolCalled { tool } = e { Some(tool.as_str()) } else { None }).collect();
    println!("LIVE run: outcome = {:?}", result.outcome);
    println!("LIVE run: turns = {}, tokens = {:?}", result.turns, result.tokens);
    println!("LIVE run: tool calls (names) = {tools:?}");
    println!("LIVE run: submit_answer called = {}", result.answer_raw.is_some());
    // The prose of the reply that carried the call (`RunResult::answer_text`): a length and a flag, asserted on nowhere.
    // Replies before the final one that made no tool call were nudged; that count is derived, exact when no reply made two calls.
    let said = result.answer_text.as_deref().map(|t| t.chars().count());
    println!("LIVE run: answer_text present = {}, length = {} chars, empty = {}", said.is_some(), said.unwrap_or(0), said.is_none_or(|n| n == 0));
    println!("LIVE run: text-only replies before the call (derived) = {}", result.turns.saturating_sub(1).saturating_sub(tools.len() as u32));
    // The runner keeps a failure as a fixed code, not the status: 401/403/400-invalid-key is
    // authentication_failed, 429 rate_limited, any other non-2xx or a reply that was cut short provider_error.
    if let Outcome::Failed { code, detail } = &result.outcome {
        println!("LIVE run: provider/runner error code = {code}; detail = {detail:?}");
    }

    match &result.outcome {
        Outcome::Answered => {
            let answer = validate(result.answer_raw.as_ref().unwrap(), &scope, &[]).expect("the answer validates");
            println!("LIVE run: validated answer, {} blocks", answer.blocks.len());
            println!("LIVE run: answer = {}", serde_json::to_string(&answer).unwrap().chars().take(600).collect::<String>());
        }
        Outcome::Failed { .. } => {}
        other => panic!("not a validated answer or a typed failure: {other:?}"),
    }
}

/// A loopback relay to `origin`: forwards each request as it came (the key header too, never printed)
/// and prints what the provider answered, with `secret` redacted. Returns its loopback origin.
async fn tap(origin: &'static str, secret: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let secret = secret.to_string();
    tokio::spawn(async move {
        let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(180)).build().unwrap();
        let mut n = 0;
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            n += 1;
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head, mut body) = loop {
                let got = sock.read(&mut chunk).await.unwrap_or(0);
                if got == 0 {
                    return;
                }
                buf.extend_from_slice(&chunk[..got]);
                if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break (String::from_utf8_lossy(&buf[..i]).into_owned(), buf[i + 4..].to_vec());
                }
            };
            let mut lines = head.split("\r\n");
            let mut first = lines.next().unwrap().split(' ');
            let (method, target) = (first.next().unwrap().to_string(), first.next().unwrap().to_string());
            let mut req = client.request(method.parse().unwrap(), format!("{origin}{target}"));
            let mut want = 0;
            for l in lines {
                let Some((k, v)) = l.split_once(':') else { continue };
                let k = k.trim().to_lowercase();
                if k == "content-length" {
                    want = v.trim().parse().unwrap_or(0);
                } else if !matches!(k.as_str(), "host" | "connection" | "accept-encoding") {
                    req = req.header(k, v.trim());
                }
            }
            while body.len() < want {
                let got = sock.read(&mut chunk).await.unwrap_or(0);
                if got == 0 {
                    return;
                }
                body.extend_from_slice(&chunk[..got]);
            }
            let sent: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let names: Vec<&str> = sent.pointer("/tools/0/functionDeclarations").and_then(|d| d.as_array()).into_iter().flatten().filter_map(|d| d["name"].as_str()).collect();
            println!("TAP #{n} {method} {} body={}B contents={} tools={names:?}", target.split('?').next().unwrap_or(""), body.len(), sent["contents"].as_array().map_or(0, Vec::len));
            let began = std::time::Instant::now();
            let (status, reply) = match req.body(body).send().await {
                Ok(r) => (r.status().as_u16(), r.bytes().await.map(|b| b.to_vec()).unwrap_or_default()),
                Err(e) => {
                    println!("TAP #{n} transport error: timeout={} connect={}", e.is_timeout(), e.is_connect());
                    return;
                }
            };
            let v: serde_json::Value = serde_json::from_slice(&reply).unwrap_or_default();
            let show = |x: &serde_json::Value| x.to_string().replace(&secret, "[key]").chars().take(500).collect::<String>();
            println!("TAP #{n} status={status} in {:?}, {}B", began.elapsed(), reply.len());
            if let Some(e) = v.get("error") {
                println!("TAP #{n} error.status={} message={}", e["status"], show(&e["message"]));
                println!("TAP #{n} error.details={}", show(&e["details"]));
            } else {
                let parts: Vec<String> = v.pointer("/candidates/0/content/parts").and_then(|p| p.as_array()).into_iter().flatten().map(|p| {
                    if let Some(c) = p.get("functionCall") { format!("functionCall:{}", c["name"]) } else if p["thought"] == true { "thought".into() } else { format!("text:{}ch", p["text"].as_str().map_or(0, str::len)) }
                }).collect();
                println!("TAP #{n} finishReason={} finishMessage={} blockReason={} parts={parts:?} usage(total,prompt,candidates,thoughts)={}", v.pointer("/candidates/0/finishReason").unwrap_or(&serde_json::Value::Null), show(v.pointer("/candidates/0/finishMessage").unwrap_or(&serde_json::Value::Null)), v.pointer("/promptFeedback/blockReason").unwrap_or(&serde_json::Value::Null), ["totalTokenCount", "promptTokenCount", "candidatesTokenCount", "thoughtsTokenCount"].map(|k| v["usageMetadata"][k].to_string()).join(","));
            }
            let head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reply.len());
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(&reply).await;
        }
    });
    base
}
