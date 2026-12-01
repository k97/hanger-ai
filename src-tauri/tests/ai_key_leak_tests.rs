//! A provider key goes in once (`set_ai_key`) and nothing sends one back. Two
//! guards, each with a planted violation proving it can fail:
//!
//! 1. a source scan: no type that can be serialised carries a key-bearing field;
//! 2. a sentinel: a made-up key sent through the inner function of `set_ai_key`
//!    shows up in no reply, no error string and no log line.
//!
//! The run-level half (a key through a whole agent run, for each provider and
//! for a refused key, a refused listing and a cancel) is the last test in the
//! file. Nothing here touches the Keychain: the store is a `MemoryStore`, and
//! the three command wrappers in `lib.rs` are read as text.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};
use tauri_app_lib::agent::event::{AgentEvent, Outcome};
use tauri_app_lib::agent::key::{clear_key, key_status, resolve_key, save_key, AiKeyStatus};
use tauri_app_lib::agent::keystore::{KeyError, KeyStore, MemoryStore, NoKeychain, Provider, SecretKey};
use tauri_app_lib::agent::run::{prepare, Providers, RunConfig, Runs, Subject};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

mod common;
use common::{gemini_error, gemini_text, write_sse, Frame};

// ---- the source scan ----------------------------------------------------

/// The thread every leak scenario's run belongs to, so `record.json` carries a thread id and a title.
const THREAD: &str = "7a1b2c3d-0000-4000-8000-0000000000aa";

/// Words that name a secret, matched as whole words or snake_case parts (a
/// plural counts: `tokens`). Applies to every type under `src/agent/`.
const STRICT_WORDS: [&str; 6] = ["key", "secret", "password", "token", "credential", "api_key"];
/// Substrings that name a secret anywhere in `src/`. Weaker on purpose: `key`
/// alone is an ordinary word elsewhere (`engine_key`, `asset_key`).
const APP_WORDS: [&str; 6] = ["secret", "password", "credential", "api_key", "apikey", "bearer"];

/// Exact names (`field` or `Type.field`) the strict scan lets through, with the reason.
const STRICT_ALLOW: [(&str, &str); 4] = [
    ("key_source", "a KeySource (keychain, shell, none): where a key comes from, never one"),
    ("tokens", "a count of model tokens in a usage figure (RunRecord, AgentEvent::Finished), not a credential"),
    ("max_tokens", "Anthropic's output-length limit in a request body (agent/wire/anthropic.rs), a number of model tokens"),
    ("max_output_tokens", "OpenAI's output-length limit in a request body (agent/wire/openai.rs), a number of model tokens"),
];
/// Exact names the app-wide scan lets through, with the reason.
const APP_ALLOW: [(&str, &str); 0] = [];

#[derive(Debug, PartialEq)]
struct Hit {
    ty: String,
    field: String,
}

impl Hit {
    fn allowed_by(&self, allow: &[(&str, &str)]) -> Option<usize> {
        allow.iter().position(|(name, _)| *name == self.field || *name == format!("{}.{}", self.ty, self.field))
    }
}

fn strip_comments(src: &str) -> String {
    Regex::new(r"(?m)(^|\s)//[^\n]*").unwrap().replace_all(src, "$1").into_owned()
}

/// The text between the brace or paren at `open` and its match.
fn balanced(src: &str, open: usize) -> &str {
    let bytes = src.as_bytes();
    let (o, c) = if bytes[open] == b'{' { (b'{', b'}') } else { (b'(', b')') };
    let mut depth = 0;
    for (i, &b) in bytes.iter().enumerate().skip(open) {
        if b == o {
            depth += 1;
        } else if b == c {
            depth -= 1;
            if depth == 0 {
                return &src[open + 1..i];
            }
        }
    }
    &src[open + 1..]
}

fn is_key_bearing(name: &str, words: &[&str], by_part: bool) -> bool {
    let lower = name.to_lowercase();
    if by_part {
        lower.contains("api_key")
            || lower.contains("apikey")
            || lower.split('_').any(|part| words.contains(&part) || words.contains(&part.trim_end_matches('s')))
    } else {
        words.iter().any(|w| lower.contains(w))
    }
}

/// Every field of every `#[derive(..Serialize..)]` struct or enum in `src`
/// (struct-variant fields included), plus every `rename = "..."` value, which
/// is the name a serde attribute puts on the wire. Types are found by their
/// definition, so a nested or renamed type cannot hide behind a command.
fn serialize_fields(src: &str) -> Vec<Hit> {
    let src = strip_comments(src);
    let derive = Regex::new(r"(?s)#\[derive\(([^\]]*)\)\]").unwrap();
    let after = Regex::new(r"^(\s*#\[[^\]]*\])*\s*(pub(\([^)]*\))?\s+)?(struct|enum)\s+(\w+)").unwrap();
    let attr = Regex::new(r"#\[[^\]]*\]").unwrap();
    let rename = Regex::new(r#"rename(_all)?\s*=\s*"([^"]+)""#).unwrap();
    let field = Regex::new(r"(?:^|[\s{,])(?:pub(?:\([^)]*\))?\s+)?([A-Za-z_]\w*)\s*:[^:]").unwrap();
    let mut hits = Vec::new();
    for d in derive.captures_iter(&src) {
        if !d[1].contains("Serialize") {
            continue;
        }
        let rest = &src[d.get(0).unwrap().end()..];
        let Some(head) = after.captures(rest) else { continue };
        let ty = head[5].to_string();
        let from = head.get(0).unwrap().end();
        let Some(next) = rest[from..].find(['{', '(', ';']) else { continue };
        if rest.as_bytes()[from + next] == b';' {
            continue;
        }
        let body = balanced(rest, from + next);
        // `rename_all` renames every field to a case, never to a word.
        for r in rename.captures_iter(body).filter(|r| r.get(1).is_none()) {
            hits.push(Hit { ty: ty.clone(), field: r[2].to_string() });
        }
        for f in field.captures_iter(&attr.replace_all(body, "")) {
            hits.push(Hit { ty: ty.clone(), field: f[1].to_string() });
        }
    }
    hits
}

/// The keys of every `json!({ "name": .. })` in `src`. A field name built at
/// run time is invisible here; that is the limit of a text scan.
fn json_literal_keys(src: &str) -> Vec<Hit> {
    let src = strip_comments(src);
    let key = Regex::new(r#""([A-Za-z_][\w-]*)"\s*:"#).unwrap();
    let mut hits = Vec::new();
    for (at, _) in src.match_indices("json!(") {
        let body = balanced(&src, at + "json!".len());
        for k in key.captures_iter(body) {
            hits.push(Hit { ty: "json!".into(), field: k[1].to_string() });
        }
    }
    hits
}

fn key_bearing(src: &str, strict: bool) -> Vec<Hit> {
    let (words, by_part): (&[&str], bool) = if strict { (&STRICT_WORDS, true) } else { (&APP_WORDS, false) };
    serialize_fields(src)
        .into_iter()
        .chain(json_literal_keys(src))
        .filter(|h| is_key_bearing(&h.field, words, by_part))
        .collect()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn sources_under(sub: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root.join(sub), &mut files);
    files
        .into_iter()
        .map(|f| (f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read_to_string(&f).unwrap()))
        .collect()
}

/// Hits in `files` not covered by `allow`, as `file: Type.field`; marks each
/// allow entry it used.
fn unallowed(files: &[(String, String)], strict: bool, allow: &[(&str, &str)], used: &mut [bool]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, text) in files {
        for hit in key_bearing(text, strict) {
            match hit.allowed_by(allow) {
                Some(i) => used[i] = true,
                None => out.push(format!("{name}: {}.{}", hit.ty, hit.field)),
            }
        }
    }
    out
}

const PLANTED: &str = "#[derive(Debug, Serialize)]\npub struct Planted {\n    pub id: String,\n    pub api_key: String,\n}\n";

#[test]
fn no_serialisable_type_carries_a_key_bearing_field() {
    // The scanner on planted text, both strictnesses: it can fail.
    for strict in [true, false] {
        let found = key_bearing(PLANTED, strict);
        assert_eq!(found, [Hit { ty: "Planted".into(), field: "api_key".into() }], "strict={strict}");
    }
    // Shapes a lazier scanner misses: a struct variant, a restricted-visibility
    // field, a serde rename, a json! literal, a second derive line, a plural.
    let shapes = "
        #[derive(Debug)]\n#[derive(Clone, Serialize)]\n#[serde(tag = \"kind\")]\npub enum E { A { run_id: String }, B { token: String } }
        #[derive(Serialize)]\nstruct S { pub(crate) secret: String, #[serde(rename = \"password\")] value: String, credentials: u8 }
        fn f() { let _ = serde_json::json!({ \"id\": 1, \"token\": x, \"bearer\": y }); }";
    let mut got: Vec<String> = key_bearing(shapes, true).into_iter().map(|h| format!("{}.{}", h.ty, h.field)).collect();
    got.sort();
    assert_eq!(got, ["E.token", "S.credentials", "S.password", "S.secret", "json!.token"]);
    // The app-wide words are the weaker set: `bearer` is in it, `token` is not.
    let mut wide: Vec<String> = key_bearing(shapes, false).into_iter().map(|h| format!("{}.{}", h.ty, h.field)).collect();
    wide.sort();
    assert_eq!(wide, ["S.credentials", "S.password", "S.secret", "json!.bearer"]);
    // Not flagged: a derive without Serialize, a comment, a key source, a word that only contains one.
    let clean = "
        #[derive(Debug, Deserialize)]\nstruct In { api_key: String }
        // pub api_key: String
        #[derive(Serialize)]\nstruct Out { key_source: u8, monkey: u8, keyboard: u8, tokenize: u8, path: std::path::PathBuf }";
    let got: Vec<String> = key_bearing(clean, true).into_iter().map(|h| h.field).collect();
    assert_eq!(got, ["key_source"], "only the exact-name allowlist should be needed here");
    // A real source file with a planted violation appended is flagged on that
    // field alone: the scan reads real files the same way.
    let real = sources_under("agent").into_iter().find(|(n, _)| n == "agent/run.rs").unwrap().1;
    let before = key_bearing(&real, true).len();
    let after = key_bearing(&format!("{real}\n{PLANTED}"), true);
    assert_eq!(after.len(), before + 1);
    assert_eq!(after.last().unwrap(), &Hit { ty: "Planted".into(), field: "api_key".into() });

    // The real tree. Strict under src/agent/, the weaker words across src/.
    let agent = sources_under("agent");
    let mut used = [false; STRICT_ALLOW.len()];
    let strict = unallowed(&agent, true, &STRICT_ALLOW, &mut used);
    assert!(strict.is_empty(), "key-bearing fields in agent/: {strict:#?}");
    let stale: Vec<&str> = STRICT_ALLOW.iter().zip(used).filter(|((_, _), u)| !u).map(|((n, _), _)| *n).collect();
    assert!(stale.is_empty(), "a strict allowlist entry matches nothing now: {stale:?}");

    let app = sources_under("");
    let mut used = [false; APP_ALLOW.len()];
    let wide = unallowed(&app, false, &APP_ALLOW, &mut used);
    assert!(wide.is_empty(), "key-bearing fields in src/: {wide:#?}");

    // The scan must have seen the types it exists for, or an empty scan passes.
    let seen: Vec<String> = agent.iter().flat_map(|(_, t)| serialize_fields(t)).map(|h| h.ty).collect();
    for ty in ["AgentSetup", "AgentEvent", "AiKeyStatus"] {
        assert!(seen.iter().any(|t| t == ty), "the scan never saw {ty}: {seen:?}");
    }
    assert!(app.len() > 40, "the app-wide scan read {} files", app.len());
}

// ---- the sentinel -------------------------------------------------------

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        LOG.lock().unwrap().push(format!("{} {}", record.target(), record.args()));
    }
    fn flush(&self) {}
}

fn capture_logs() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        log::set_logger(&Capture).expect("no other logger in this test binary");
        log::set_max_level(log::LevelFilter::Trace);
    });
}

/// The texts among `texts` that contain `sentinel`.
fn leaks<'a>(sentinel: &str, texts: &'a [String]) -> Vec<&'a String> {
    texts.iter().filter(|t| t.contains(sentinel)).collect()
}

/// A store whose every call fails, standing in for a locked or missing Keychain.
struct Broken;

impl KeyStore for Broken {
    fn get(&self, _: Provider) -> Result<Option<SecretKey>, KeyError> {
        Err(KeyError::Unavailable)
    }
    fn set(&self, _: Provider, _: &str) -> Result<(), KeyError> {
        Err(KeyError::Refused)
    }
    fn delete(&self, _: Provider) -> Result<(), KeyError> {
        Err(KeyError::Unavailable)
    }
}

/// Both sentinel tests read and clear the one captured log, so they take turns.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn a_sentinel_key_reaches_no_reply_error_or_log_line() {
    let _turn = ONE_AT_A_TIME.lock().await;
    capture_logs();
    let sentinel = format!("sk-test-SENTINEL-{}", uuid::Uuid::new_v4().simple());

    // The logger and the check can fail: a planted line is caught, then cleared.
    log::warn!("planted {sentinel}");
    assert_eq!(leaks(&sentinel, &LOG.lock().unwrap()).len(), 1, "the capture logger saw nothing");
    LOG.lock().unwrap().clear();
    log::info!("canary");
    assert_eq!(LOG.lock().unwrap().len(), 1);
    assert_eq!(leaks(&sentinel, &["a reply carrying ".to_string() + &sentinel]).len(), 1);

    let tmp = tempfile::tempdir().unwrap();
    let shell = tmp.path().join("shell");
    std::fs::write(&shell, "#!/bin/sh\ntrue\n").unwrap();
    std::fs::set_permissions(&shell, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let quick = Duration::from_secs(5);

    // What the webview and the log could receive, gathered along every path.
    let mut seen: Vec<String> = Vec::new();
    let store = MemoryStore::default();
    assert_eq!(save_key(&store, "openai", &sentinel), Ok(()));
    // The sentinel is really in the store, or none of this proves anything.
    let (held, _) = resolve_key(&store, &shell, Provider::OpenAi, quick).await.expect("the key was saved");
    assert_eq!(held.expose(), sentinel);

    let wire = |status: Vec<(Provider, tauri_app_lib::agent::key::KeySource)>| -> Vec<AiKeyStatus> {
        status.into_iter().map(|(provider, state)| AiKeyStatus { provider, state }).collect()
    };
    let status = wire(key_status(&store, &shell, quick).await);
    assert!(status.iter().any(|s| s.provider == Provider::OpenAi && s.state == tauri_app_lib::agent::key::KeySource::Keychain));
    seen.push(serde_json::to_string(&status).unwrap());
    seen.push(format!("{status:?}"));

    // Error paths: a too-long value, an empty one, a value sent as the provider,
    // a failing store on every call, and every KeyError printed.
    let errors = [
        save_key(&store, "openai", &format!("{sentinel}{}", "a".repeat(600))),
        save_key(&store, "openai", &format!("   \n")),
        save_key(&store, &sentinel, &sentinel),
        save_key(&Broken, "anthropic", &sentinel),
        clear_key(&Broken, "anthropic"),
        clear_key(&store, &sentinel),
    ];
    for e in errors {
        seen.push(e.expect_err("every one of these is refused"));
    }
    assert!(seen.iter().any(|s| s == "key_too_long") && seen.iter().any(|s| s == "unknown_provider"));
    for e in [KeyError::Unavailable, KeyError::Refused, KeyError::Empty, KeyError::TooLong] {
        seen.push(format!("{e:?}"));
    }
    seen.push(serde_json::to_string(&wire(key_status(&Broken, &shell, quick).await)).unwrap());
    // The store a dev build swaps in to skip the Keychain: it refuses a write with a fixed code and reports nothing.
    assert_eq!(save_key(&NoKeychain, "openai", &sentinel), Err("keychain_unavailable".to_string()));
    seen.push(save_key(&NoKeychain, "openai", &sentinel).unwrap_err());
    seen.push(clear_key(&NoKeychain, "openai").unwrap_err());
    seen.push(serde_json::to_string(&wire(key_status(&NoKeychain, &shell, quick).await)).unwrap());
    assert_eq!(clear_key(&store, "openai"), Ok(()));
    seen.push(serde_json::to_string(&wire(key_status(&store, &shell, quick).await)).unwrap());

    assert!(leaks(&sentinel, &seen).is_empty(), "the sentinel reached a reply or error: {:?}", leaks(&sentinel, &seen));
    let logged = LOG.lock().unwrap().clone();
    assert!(leaks(&sentinel, &logged).is_empty(), "the sentinel reached a log line: {logged:?}");
}

// ---- the command wrappers, read as text ---------------------------------

/// What a wrapper's body must not contain: it formats nothing, logs nothing
/// and turns nothing into text, so no value or platform message can ride along.
fn wrapper_problems(body: &str) -> Vec<&'static str> {
    ["format!", "println!", "eprintln!", "dbg!", "log::", "info!", "warn!", "error!", "debug!", "to_string()", "to_owned()"]
        .into_iter()
        .filter(|t| body.contains(t))
        .collect()
}

#[test]
fn the_key_commands_format_nothing_log_nothing_and_are_registered() {
    let lib = include_str!("../src/lib.rs");
    let mut bodies = Vec::new();
    for name in ["set_ai_key", "clear_ai_key", "get_ai_key_status", "list_ai_models"] {
        let start = lib.find(&format!("async fn {name}(")).unwrap_or_else(|| panic!("{name} not found in lib.rs"));
        let rest = &lib[start..];
        let body: String =
            rest[..rest.find("\n}\n").expect("no end")].lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert!(wrapper_problems(&body).is_empty(), "{name}: {:?}\n{body}", wrapper_problems(&body));
        assert!(lib[lib.find("generate_handler!").unwrap()..].contains(&format!("{name},")), "{name} is not registered");
        bodies.push(body);
    }
    // The check can fail: planted bodies are refused.
    for planted in ["log::info!(\"saved {key}\");", "let msg = format!(\"{e}\");", "dbg!(&key);", "e.to_string()"] {
        assert!(!wrapper_problems(planted).is_empty(), "{planted}");
    }
    // Each wrapper calls the inner function of its name.
    assert!(bodies[0].contains("save_key") && bodies[1].contains("clear_key") && bodies[2].contains("key_status"));
}

/// Where `src` builds or borrows an HTTP client other than through `wire::http_client`.
/// reqwest's own clients follow redirects and drop only `Authorization` and `Cookie` when one
/// leaves the origin, so `x-api-key` and `x-goog-api-key` would go along. Reading `reqwest::Error`
/// or `Method` is fine; making a client is not. A client made some way this does not list (a
/// re-export, a macro) is the limit of a text scan.
fn client_outside_the_wire(src: &str) -> Vec<String> {
    let src = strip_comments(src);
    let shapes = [
        r"\breqwest\s*::\s*(Client|ClientBuilder|get|blocking)\b",
        r"\buse\s+reqwest\s*::\s*(blocking\s*::\s*)?\{[^}]*\bClient(Builder)?\b",
        r"\bClient\s*::\s*(builder|new)\b",
        r"\bClientBuilder\b",
        r"\bblocking\s*::\s*Client\b",
    ];
    shapes.iter().flat_map(|re| Regex::new(re).unwrap().find_iter(&src).map(|m| m.as_str().to_string()).collect::<Vec<_>>()).collect()
}

#[test]
fn every_provider_request_goes_through_the_one_client_that_refuses_redirects() {
    // The scan can fail: each way of making a client is flagged, and reading an error type is not.
    for planted in [
        "let c = reqwest::Client::builder().build();",
        "let c = reqwest::Client::new();",
        "use reqwest::{Client, Method};",
        "let c = Client::builder().timeout(t).build();",
        "let c = reqwest::ClientBuilder::new();",
        "let r = reqwest::get(url).await;",
        "let c = reqwest::blocking::Client::new();",
        "use reqwest::blocking::{Client};",
    ] {
        assert!(!client_outside_the_wire(planted).is_empty(), "{planted}");
    }
    for clean in ["fn t(e: &reqwest::Error) {}", "// reqwest::Client::builder()", "use reqwest::{Method, Url};", "let c = http_client(t)?;"] {
        assert_eq!(client_outside_the_wire(clean), Vec::<String>::new(), "{clean}");
    }
    // The real tree: nothing under src/agent/ but wire/mod.rs makes one.
    let agent = sources_under("agent");
    let offenders: Vec<String> = agent
        .iter()
        .filter(|(name, _)| name != "agent/wire/mod.rs")
        .flat_map(|(name, text)| client_outside_the_wire(text).into_iter().map(move |hit| format!("{name}: {hit}")))
        .collect();
    assert!(offenders.is_empty(), "a client built outside wire::http_client: {offenders:#?}");
    // And the scan saw what it exists for: the one client is in wire/mod.rs, and both senders use it.
    let text = |name: &str| agent.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name} not read")).1.clone();
    assert!(!client_outside_the_wire(&text("agent/wire/mod.rs")).is_empty(), "wire/mod.rs no longer builds the client");
    assert!(text("agent/wire/mod.rs").contains("redirect::Policy::none()"));
    for sender in ["agent/runner.rs", "agent/models.rs"] {
        assert!(strip_comments(&text(sender)).contains("http_client("), "{sender} does not use http_client");
    }
}

/// What is wrong with how `src` starts the dev automation bridge. The bridge
/// wraps `invoke` and records its arguments, so one listening on every interface
/// hands a key typed into a dev build to anyone on the network.
fn bridge_problems(src: &str) -> Vec<&'static str> {
    let src = strip_comments(src);
    let mut problems = Vec::new();
    if Regex::new(r"tauri_plugin_mcp_bridge::init\s*\(").unwrap().is_match(&src) {
        problems.push("a bare init() binds every interface");
    }
    match src.find("tauri_plugin_mcp_bridge::init_with_config(") {
        None => problems.push("the bridge is not started with a config"),
        Some(at) => {
            if !src[at..].starts_with("tauri_plugin_mcp_bridge::init_with_config(tauri_plugin_mcp_bridge::Config::localhost_only())") {
                problems.push("the config is not localhost_only()");
            }
            if !src[..at].trim_end().ends_with("#[cfg(debug_assertions)]\n    {\n        builder = builder.plugin(") {
                problems.push("the bridge is not inside a debug-only block");
            }
        }
    }
    problems
}

#[test]
fn the_dev_bridge_listens_on_localhost_only_and_only_in_debug() {
    let lib = include_str!("../src/lib.rs");
    assert!(bridge_problems(lib).is_empty(), "{:?}", bridge_problems(lib));
    // The check can fail: planted starts are refused.
    let gated = "#[cfg(debug_assertions)]\n    {\n        builder = builder.plugin(";
    for planted in [
        format!("{gated}tauri_plugin_mcp_bridge::init());"),
        format!("{gated}tauri_plugin_mcp_bridge::init_with_config(tauri_plugin_mcp_bridge::Config::default()));"),
        format!("builder = builder.plugin(tauri_plugin_mcp_bridge::init_with_config(tauri_plugin_mcp_bridge::Config::localhost_only()));"),
        "fn x() {}".to_string(),
    ] {
        assert!(!bridge_problems(&planted).is_empty(), "{planted}");
    }
}

/// The body of the item that starts with `head`, up to its closing brace at column 0.
fn item_body<'a>(src: &'a str, head: &str) -> &'a str {
    let at = src.find(head).unwrap_or_else(|| panic!("{head} not found in lib.rs"));
    let rest = &src[at..];
    &rest[..rest.find("\n}\n").expect("no end")]
}

#[test]
fn the_mock_override_is_loopback_only_and_a_mock_run_never_takes_a_key_from_the_shell() {
    let lib = strip_comments(include_str!("../src/lib.rs"));
    let mock = item_body(&lib, "#[cfg(debug_assertions)]\nfn mock_provider()");
    assert!(mock.contains("loopback_origin("), "mock_provider takes any origin:\n{mock}");
    let providers = item_body(&lib, "fn providers()");
    assert!(providers.contains("shell_keys = false"), "a mock run still asks the login shell:\n{providers}");
    // Every command that reads a key goes through the Providers, never the store and the shell directly.
    assert!(!lib.contains("agent::key::resolve_key") && !lib.contains("agent::key::key_status"), "a command bypasses Providers");
}

// ---- a key through a whole run ---------------------------------------------------------

/// A key-shaped string a provider might echo back in an error message.
const ECHOED: &str = concat!("AIza", "SyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q");

/// How the mock answers one request. The mock answers only when the request's
/// auth header holds the sentinel, so a run that gets an answer proves the key travelled.
#[derive(Clone)]
enum Step {
    Json(u16, Value),
    /// Read the request, then never answer.
    Hold,
    /// Answer 200 `text/event-stream` and write these frames, each after its delay (`common::write_sse`).
    Sse(Vec<Frame>),
}

struct Seen {
    target: String,
    headers: Vec<(String, String)>,
    body: String,
}

struct Mock {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

/// The header that carries the key, and the whole value the provider expects.
fn auth_header(p: Provider, sentinel: &str) -> (&'static str, String) {
    match p {
        Provider::Anthropic => ("x-api-key", sentinel.to_string()),
        Provider::OpenAi => ("authorization", format!("Bearer {sentinel}")),
        Provider::Gemini => ("x-goog-api-key", sentinel.to_string()),
    }
}

fn model_of(p: Provider) -> &'static str {
    match p {
        Provider::Anthropic => "claude-haiku-test",
        Provider::OpenAi => "gpt-5-mini",
        Provider::Gemini => "gemini-test-flash",
    }
}

fn is_listing(target: &str) -> bool {
    target.starts_with("/v1/models") || target.starts_with("/v1beta/models?")
}

fn listing(p: Provider) -> Value {
    let model = model_of(p);
    match p {
        Provider::Anthropic => json!({"data": [{"id": model, "created_at": "2026-01-01T00:00:00Z", "type": "model"}], "has_more": false}),
        Provider::OpenAi => json!({"object": "list", "data": [{"id": model, "object": "model", "created": 1_760_000_000}]}),
        Provider::Gemini => json!({"models": [{"name": format!("models/{model}"), "supportedGenerationMethods": ["generateContent"]}]}),
    }
}

impl Mock {
    /// `list` answers the model listing; `script` answers the run's requests in order, the last step again once it runs out.
    async fn start(p: Provider, sentinel: &str, list: Step, script: Vec<Step>) -> Mock {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (log, count, sentinel) = (seen.clone(), Arc::new(AtomicUsize::new(0)), sentinel.to_string());
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { return };
                let (list, script, log, count, sentinel) = (list.clone(), script.clone(), log.clone(), count.clone(), sentinel.clone());
                tokio::spawn(async move { serve(stream, p, &sentinel, &list, &script, &log, &count).await });
            }
        });
        Mock { base, seen }
    }

    async fn until_a_run_request(&self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.seen.lock().unwrap().iter().any(|s| !is_listing(&s.target)) {
            assert!(Instant::now() < deadline, "the mock never saw a run request");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

async fn serve(mut stream: TcpStream, p: Provider, sentinel: &str, list: &Step, script: &[Step], log: &Mutex<Vec<Seen>>, count: &AtomicUsize) {
    let Some((target, headers, body)) = read_request(&mut stream).await else { return };
    let (name, want) = auth_header(p, sentinel);
    let authed = headers.iter().any(|(k, v)| *k == name && *v == want);
    let step = if is_listing(&target) { list.clone() } else { script[count.fetch_add(1, Ordering::SeqCst).min(script.len() - 1)].clone() };
    log.lock().unwrap().push(Seen { target, headers, body });
    let (status, text) = match (step, authed) {
        (_, false) => (401, r#"{"error":"bad key"}"#.to_string()),
        (Step::Hold, true) => std::future::pending().await,
        (Step::Json(status, v), true) => (status, v.to_string()),
        (Step::Sse(frames), true) => {
            write_sse(&mut stream, &frames).await;
            return;
        }
    };
    let reply = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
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

/// A reply that calls tools, in `p`'s shape.
fn calls(p: Provider, calls: &[(&str, &str, Value)]) -> Step {
    Step::Json(200, match p {
        Provider::Anthropic => json!({
            "id": "msg_fake", "type": "message", "role": "assistant",
            "content": calls.iter().map(|(id, name, args)| json!({"type": "tool_use", "id": id, "name": name, "input": args})).collect::<Vec<_>>(),
            "stop_reason": "tool_use", "usage": {"input_tokens": 40, "output_tokens": 0}
        }),
        Provider::OpenAi => json!({
            "id": "resp_fake", "status": "completed",
            "output": calls.iter().map(|(id, name, args)| json!({"id": format!("fc_{id}"), "call_id": id, "type": "function_call", "name": name, "arguments": args.to_string(), "status": "completed"})).collect::<Vec<_>>(),
            "usage": {"input_tokens": 40, "output_tokens": 0, "total_tokens": 40}
        }),
        Provider::Gemini => json!({
            "candidates": [{"content": {"role": "model", "parts": calls.iter().map(|(id, name, args)| json!({"functionCall": {"id": id, "name": name, "args": args}})).collect::<Vec<_>>()}, "finishReason": "STOP"}],
            "usageMetadata": {"promptTokenCount": 40, "candidatesTokenCount": 0, "totalTokenCount": 40}
        }),
    })
}

/// A stand-in for `<app> mcp --agent <run-id>`: it answers the handshake and
/// `tools/list`, answers every call "ok", and dumps its environment and
/// arguments into `log` so the test can look for the key there too.
fn fake_server(path: &Path, log: &Path) {
    let template = r#"#!/bin/sh
env > '@LOG@/mcp-env'
echo "$@" > '@LOG@/mcp-argv'
read -r l
echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-11-25","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}'
read -r l
n=1
while read -r l; do
  n=$((n+1))
  case "$l" in
    *tools/list*) echo '{"jsonrpc":"2.0","id":'$n',"result":{"tools":[{"name":"list_engines","description":"d","inputSchema":{"type":"object"}}]}}' ;;
    *tools/call*) echo '{"jsonrpc":"2.0","id":'$n',"result":{"content":[{"type":"text","text":"ok"}]}}' ;;
  esac
done
"#;
    fs::write(path, template.replace("@LOG@", &log.to_string_lossy())).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scenario {
    /// A tool call, then the answer.
    Answered,
    /// The run's own request is refused with 401.
    KeyRefusedInTheRun,
    /// The model listing before the run is refused with 401, so no run starts.
    KeyRefusedWhenListing,
    /// The provider holds its answer and the person cancels.
    Cancelled,
    /// A streamed run (Gemini): some text, then an error object in a frame whose message names the key.
    StreamedErrorFrame,
}

/// Everything a run left or sent, as named texts that could carry a key.
struct Evidence {
    texts: Vec<(String, String)>,
    outcome: Option<Outcome>,
    start_error: Option<String>,
    requests: usize,
    /// Requests whose auth header held the key.
    with_the_key: usize,
}

fn walk_files(dir: &Path, out: &mut Vec<(String, String)>) {
    for e in walkdir::WalkDir::new(dir).into_iter().flatten() {
        out.push((format!("name {}", e.path().display()), e.path().display().to_string()));
        if e.file_type().is_file() {
            out.push((format!("file {}", e.path().display()), String::from_utf8_lossy(&fs::read(e.path()).unwrap()).into_owned()));
        }
    }
}

async fn one_run(p: Provider, scenario: Scenario, sentinel: &str) -> Evidence {
    let tmp = tempfile::Builder::new().prefix("hanger-leak-").tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let (home, log) = (base.join("home"), base.join("log"));
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&log).unwrap();
    let places = server_places_at(&home, Path::new("/"));
    let prefs = PreferencesStore::new(&places.db_path).unwrap();
    prefs.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    // The person's pick is this provider.
    prefs.set_preference("agent_provider", p.id()).unwrap();
    let keys = Arc::new(MemoryStore::default());
    keys.set(p, sentinel).unwrap();
    // The other providers have keys too, so a run that ignored the pick would send a decoy to the mock and be refused.
    for q in Provider::ALL.into_iter().filter(|q| *q != p) {
        keys.set(q, &format!("decoy-key-{}", q.id())).unwrap();
    }
    let server = base.join("hanger-mcp");
    fake_server(&server, &log);
    let shell = base.join("shell");
    fs::write(&shell, "#!/bin/sh\ntrue\n").unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();

    let call = calls(p, &[("call_list", "list_engines", json!({}))]);
    let answer = calls(p, &[("call_submit", "submit_answer", json!({"blocks": [{"kind": "text", "text": "Codex is set up on this Mac."}]}))]);
    let refused = || Step::Json(401, json!({"error": {"message": format!("leaky-body-text: the key {sentinel} is wrong")}}));
    let (list, script) = match scenario {
        Scenario::Answered => (Step::Json(200, listing(p)), vec![call, answer]),
        Scenario::KeyRefusedInTheRun => (Step::Json(200, listing(p)), vec![refused()]),
        Scenario::KeyRefusedWhenListing => (refused(), vec![call]),
        Scenario::Cancelled => (Step::Json(200, listing(p)), vec![Step::Hold]),
        Scenario::StreamedErrorFrame => {
            let message = format!("leaky-body-text: the key {sentinel} is wrong, and so is {ECHOED}");
            (Step::Json(200, listing(p)), vec![Step::Sse(vec![gemini_text("Looking at it now.", 5), gemini_error(&message)])])
        }
    };
    let mock = Mock::start(p, sentinel, list, script).await;
    let cfg = RunConfig {
        places: places.clone(),
        app_exe: server,
        shell,
        path_env: "/usr/bin:/bin".into(),
        timeout: Duration::from_secs(60),
        providers: Providers::all_at(&mock.base, keys),
    };
    let runs = Runs::default();
    let events: Arc<Mutex<Vec<AgentEvent>>> = Arc::default();
    let mut texts: Vec<(String, String)> = Vec::new();
    let (mut outcome, mut start_error) = (None, None);
    match prepare(&cfg, &runs, Subject::Machine, "Which engines are on this Mac?", Some(THREAD)).await {
        Err(code) => {
            texts.push(("start error".into(), code.clone()));
            start_error = Some(code);
        }
        Ok(prepared) => {
            let id = prepared.run_id().to_string();
            let sink = events.clone();
            let streams = scenario == Scenario::StreamedErrorFrame;
            let task = tokio::spawn(async move { prepared.run_flushing(move |e| sink.lock().unwrap().push(e), streams, Duration::from_millis(5)).await });
            if scenario == Scenario::Cancelled {
                mock.until_a_run_request().await;
                assert!(runs.cancel(&id), "the live run was not found");
            }
            let record = tokio::time::timeout(Duration::from_secs(30), task).await.expect("the run did not end").unwrap();
            outcome = record.outcome.clone();
            texts.push(("record (debug)".into(), format!("{record:?}")));
        }
    }
    for e in events.lock().unwrap().iter() {
        texts.push(("event (json)".into(), serde_json::to_string(e).unwrap()));
        texts.push(("event (debug)".into(), format!("{e:?}")));
        if let AgentEvent::Finished { outcome: Outcome::Failed { code, .. }, .. } = e {
            texts.push(("error code".into(), code.clone()));
        }
    }
    // Every file Hanger's data folder holds (the store, each run's folder, its record), and what the MCP child logged.
    walk_files(&data_dir_for(&home), &mut texts);
    walk_files(&log, &mut texts);
    if outcome.is_some() {
        assert!(places.agent_runs.read_dir().unwrap().next().is_some(), "the run left no folder to look in");
    }
    // The preferences the run read and wrote, as text.
    for key in ["agent_provider", "agent_model_anthropic", "agent_model_openai", "agent_model_gemini"] {
        texts.push((format!("preference {key}"), prefs.get_preference(key).unwrap().unwrap_or_default()));
    }

    // What the provider saw: every part of every request except the auth header.
    let (name, _) = auth_header(p, sentinel);
    let seen = mock.seen.lock().unwrap();
    let mut with_the_key = 0;
    for (i, s) in seen.iter().enumerate() {
        texts.push((format!("request {i} target"), s.target.clone()));
        texts.push((format!("request {i} body"), s.body.clone()));
        for (k, v) in s.headers.iter().filter(|(k, _)| k != name) {
            texts.push((format!("request {i} header {k}"), v.clone()));
        }
        if s.headers.iter().any(|(k, v)| k == name && v.contains(sentinel)) {
            with_the_key += 1;
        }
    }
    Evidence { texts, outcome, start_error, requests: seen.len(), with_the_key }
}

#[tokio::test]
async fn a_sentinel_key_in_a_whole_run_is_in_the_auth_header_and_nowhere_else() {
    let _turn = ONE_AT_A_TIME.lock().await;
    capture_logs();
    let mut runs_seen = 0;
    for p in Provider::ALL {
        for scenario in [Scenario::Answered, Scenario::KeyRefusedInTheRun, Scenario::KeyRefusedWhenListing, Scenario::Cancelled] {
            let sentinel = format!("sk-test-SENTINEL-{}-{}", p.id(), uuid::Uuid::new_v4().simple());
            LOG.lock().unwrap().clear();
            let ev = one_run(p, scenario, &sentinel).await;
            let label = format!("{} / {scenario:?}", p.id());

            // The scenario happened, or the absence below proves nothing.
            match scenario {
                Scenario::Answered => assert_eq!(ev.outcome, Some(Outcome::Answered), "{label}"),
                Scenario::KeyRefusedInTheRun => {
                    assert!(matches!(&ev.outcome, Some(Outcome::Failed { code, .. }) if code == "authentication_failed"), "{label}")
                }
                Scenario::KeyRefusedWhenListing => assert_eq!(ev.start_error.as_deref(), Some("authentication_failed"), "{label}"),
                Scenario::Cancelled => assert_eq!(ev.outcome, Some(Outcome::Cancelled), "{label}"),
                Scenario::StreamedErrorFrame => unreachable!("{label}: the streamed case has its own test, below"),
            }
            // Positive control: the key really travelled, in the auth header of every request the provider saw.
            assert!(ev.requests >= 1, "{label}: the provider saw nothing");
            assert_eq!(ev.with_the_key, ev.requests, "{label}: a request went out without the key");
            // And it is in none of the things a person or a log could read.
            assert!(ev.texts.iter().any(|(n, _)| n.starts_with("file ")), "{label}: no file was captured");
            let found: Vec<&str> = ev.texts.iter().filter(|(_, t)| t.contains(&sentinel)).map(|(n, _)| n.as_str()).collect();
            assert!(found.is_empty(), "{label}: the sentinel reached {found:?}");
            // The two files that now hold a question: both were captured (or the absence above says nothing about them),
            // and neither names an auth header or carries a key's text.
            if ev.outcome.is_some() {
                for name in ["turn.json", "record.json"] {
                    let body: Vec<&str> = ev.texts.iter().filter(|(n, _)| n.starts_with("file ") && n.ends_with(&format!("/{name}"))).map(|(_, t)| t.as_str()).collect();
                    assert_eq!(body.len(), 1, "{label}: {name} was not captured exactly once");
                    let lower = body[0].to_lowercase();
                    for header in ["x-api-key", "x-goog-api-key", "authorization", "bearer"] {
                        assert!(!lower.contains(header), "{label}: {name} names {header}");
                    }
                    // The positive controls: turn.json holds the question, record.json the thread (and a short title).
                    let marker = if name == "turn.json" { "Which engines are on this Mac?" } else { THREAD };
                    assert!(body[0].contains(marker), "{label}: {name} lacks {marker}");
                }
            }
            let logged = LOG.lock().unwrap().clone();
            assert!(leaks(&sentinel, &logged).is_empty(), "{label}: the sentinel reached a log line: {logged:?}");
            runs_seen += 1;
        }
    }
    assert_eq!(runs_seen, 12);
}

// ---- search_skills: the key, outbound (plan 2026-12-01 5.6, S1.6) -----------------------------------------------
//
// A search is the one thing a run sends to a third party. Its request is a `gh` process: an argv, and an
// environment. A fake `gh` records both (the environment as variable NAMES only, so the developer's own values are
// never written down) and prints the recorded `gh skill search pdf`. The first block asserts the run's sentinel key
// is in none of what a search sends or leaves; the second pastes the key into the question, the case where the word
// rule alone would let it out, and asserts the search is refused before `gh` is asked.

mod search {
    use super::*;
    use tauri_app_lib::skill_source::sources::Github;
    use tauri_app_lib::vendor_cli::Cli;

    struct Searched {
        texts: Vec<(String, String)>,
        gh_argv: String,
        gh_env_names: String,
        events: Vec<AgentEvent>,
        outcome: Option<Outcome>,
        requests: usize,
        with_the_key: usize,
        /// The body of the provider request that followed the search, which carries its result.
        after: String,
    }

    /// The tool-call events of a run: the ones a search could put its words on.
    fn tool_calls(events: &[AgentEvent]) -> Vec<AgentEvent> {
        events.iter().filter(|e| matches!(e, AgentEvent::ToolCalled { .. })).cloned().collect()
    }

    fn fake_gh(path: &Path, log: &Path) {
        let recording = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/skill_sources/gh_search_pdf.json");
        let body = format!(
            "#!/bin/sh\necho \"$*\" >> '{log}/gh-argv'\nenv | cut -d= -f1 | sort >> '{log}/gh-env-names'\ncase \"$1 $2\" in\n\"skill --help\") exit 0;;\n\"auth status\") exit 0;;\n\"skill search\") cat '{rec}';;\nesac\n",
            log = log.display(),
            rec = recording.display(),
        );
        fs::write(path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// One run whose model searches for `query` after `question`, then answers.
    async fn run(p: Provider, sentinel: &str, question: &str, query: &str) -> Searched {
        let tmp = tempfile::Builder::new().prefix("hanger-leak-search-").tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, log) = (base.join("home"), base.join("log"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&log).unwrap();
        let places = server_places_at(&home, Path::new("/"));
        let prefs = PreferencesStore::new(&places.db_path).unwrap();
        prefs.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
        prefs.set_preference("agent_provider", p.id()).unwrap();
        let keys = Arc::new(MemoryStore::default());
        keys.set(p, sentinel).unwrap();
        let server = base.join("hanger-mcp");
        fake_server(&server, &log);
        let gh = base.join("gh");
        fake_gh(&gh, &log);
        let shell = base.join("shell");
        fs::write(&shell, "#!/bin/sh\ntrue\n").unwrap();
        fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();

        let search = calls(p, &[("call_search", "search_skills", json!({ "query": query }))]);
        let answer = calls(p, &[("call_submit", "submit_answer", json!({"blocks": [{"kind": "text", "text": "Here is what I found."}]}))]);
        let mock = Mock::start(p, sentinel, Step::Json(200, listing(p)), vec![search, answer]).await;
        let cfg = RunConfig {
            places: places.clone(),
            app_exe: server,
            shell,
            path_env: "/usr/bin:/bin".into(),
            timeout: Duration::from_secs(60),
            providers: Providers::all_at(&mock.base, keys),
        };
        let sources: Vec<Box<dyn tauri_app_lib::skill_source::SearchSource>> = vec![Box::new(Github::new(Cli { program: Some(gh), path_env: "/usr/bin:/bin".into() }))];
        let prepared = tauri_app_lib::agent::run::prepare_with(&cfg, &Runs::default(), Subject::Machine, question, Some(THREAD), sources).await.unwrap();
        let events: Arc<Mutex<Vec<AgentEvent>>> = Arc::default();
        let sink = events.clone();
        let record = tokio::time::timeout(Duration::from_secs(30), tokio::spawn(async move { prepared.run(move |e| sink.lock().unwrap().push(e)).await })).await.expect("the run did not end").unwrap();

        let events = events.lock().unwrap().clone();
        let mut texts: Vec<(String, String)> = vec![("record (debug)".into(), format!("{record:?}"))];
        for e in &events {
            texts.push(("event (json)".into(), serde_json::to_string(e).unwrap()));
            texts.push(("event (debug)".into(), format!("{e:?}")));
        }
        walk_files(&data_dir_for(&home), &mut texts);
        walk_files(&log, &mut texts);
        let (name, _) = auth_header(p, sentinel);
        let seen = mock.seen.lock().unwrap();
        let mut with_the_key = 0;
        for (i, s) in seen.iter().enumerate() {
            texts.push((format!("request {i} target"), s.target.clone()));
            texts.push((format!("request {i} body"), s.body.clone()));
            for (k, v) in s.headers.iter().filter(|(k, _)| k != name) {
                texts.push((format!("request {i} header {k}"), v.clone()));
            }
            if s.headers.iter().any(|(k, v)| k == name && v.contains(sentinel)) {
                with_the_key += 1;
            }
        }
        let after = seen.iter().filter(|s| !is_listing(&s.target)).nth(1).map(|s| s.body.clone()).unwrap_or_default();
        Searched {
            gh_argv: fs::read_to_string(log.join("gh-argv")).unwrap_or_default(),
            gh_env_names: fs::read_to_string(log.join("gh-env-names")).unwrap_or_default(),
            texts,
            events,
            outcome: record.outcome.clone(),
            requests: seen.len(),
            with_the_key,
            after,
        }
    }

    #[tokio::test]
    async fn a_sentinel_key_is_in_nothing_a_search_sends_or_leaves() {
        let _turn = ONE_AT_A_TIME.lock().await;
        capture_logs();
        for p in Provider::ALL {
            let sentinel = format!("sk-test-SENTINEL-{}-{}", p.id(), uuid::Uuid::new_v4().simple());
            LOG.lock().unwrap().clear();
            let ev = run(p, &sentinel, "Find a skill for pdf", "pdf").await;
            let label = p.id();
            // The search happened, so its absence below means something: gh was asked the person's word, with the argv plan 4.2 gives.
            assert_eq!(ev.outcome, Some(Outcome::Answered), "{label}");
            assert!(ev.gh_argv.contains("skill search --json skillName,repo,description,stars,path --limit 8 pdf\n"), "{label}: {}", ev.gh_argv);
            assert_eq!(tool_calls(&ev.events), [AgentEvent::ToolCalled { tool: "search_skills".into(), detail: Some("pdf".into()) }], "{label}");
            assert!(ev.after.contains("result_id") && ev.after.contains("SpaceZephyr/myskill"), "{label}: the result did not reach the model");
            // gh's environment was recorded (names only) and holds what Hanger sets for it.
            for name in ["PATH", "GH_PROMPT_DISABLED", "NO_COLOR"] {
                assert!(ev.gh_env_names.lines().any(|l| l == name), "{label}: gh's environment lacks {name}");
            }
            // The key travelled, in the auth header of every provider request, and is in nothing else.
            assert!(ev.requests >= 2 && ev.with_the_key == ev.requests, "{label}");
            let found: Vec<&str> = ev.texts.iter().filter(|(_, t)| t.contains(&sentinel)).map(|(n, _)| n.as_str()).collect();
            assert!(found.is_empty(), "{label}: the sentinel reached {found:?}");
            let logged = LOG.lock().unwrap().clone();
            assert!(leaks(&sentinel, &logged).is_empty(), "{label}: the sentinel reached a log line: {logged:?}");
        }
    }

    /// The person pasted their key into the question, so the word rule alone would let the model search for it.
    /// `gh` is never asked, no event carries it, and the model is told the arguments did not fit.
    #[tokio::test]
    async fn a_key_pasted_into_the_question_is_refused_before_gh_is_asked() {
        let _turn = ONE_AT_A_TIME.lock().await;
        capture_logs();
        for p in Provider::ALL {
            let sentinel = format!("sk-test-SENTINEL-{}-{}", p.id(), uuid::Uuid::new_v4().simple());
            let ev = run(p, &sentinel, &format!("My key is {sentinel}. Find a skill for pdf"), &sentinel).await;
            let label = p.id();
            assert_eq!(ev.outcome, Some(Outcome::Answered), "{label}");
            // Refused: the call is an event with no words, gh was not asked to search, and the model read why.
            assert_eq!(tool_calls(&ev.events), [AgentEvent::ToolCalled { tool: "search_skills".into(), detail: None }], "{label}");
            assert!(!ev.gh_argv.contains("skill search"), "{label}: gh was asked to search: {}", ev.gh_argv);
            assert!(ev.after.contains("Those arguments don't fit search_skills"), "{label}: the model was not told");
            // Nothing outbound or shown holds it: gh's argv and environment names, and every event.
            for (what, text) in [("gh argv", &ev.gh_argv), ("gh env", &ev.gh_env_names)] {
                assert!(!text.contains(&sentinel), "{label}: the key reached {what}");
            }
            for (name, text) in ev.texts.iter().filter(|(n, _)| n.starts_with("event")) {
                assert!(!text.contains(&sentinel), "{label}: the key reached {name}");
            }
        }
    }
}

/// An error frame inside a stream is provider text that reaches an outcome, so it is the leak path streaming adds. Its message
/// names the run's key and a key-shaped string; neither is in any event, error string, file, request or log line, and the
/// message that does get out was read and cleaned (it says `<redacted>`), so the absence is not the frame being ignored.
#[tokio::test]
async fn a_sentinel_key_in_a_streamed_error_frame_reaches_no_event_error_file_or_log_line() {
    let _turn = ONE_AT_A_TIME.lock().await;
    capture_logs();
    let p = Provider::Gemini;
    let sentinel = format!("sk-test-SENTINEL-{}-{}", p.id(), uuid::Uuid::new_v4().simple());
    LOG.lock().unwrap().clear();
    let ev = one_run(p, Scenario::StreamedErrorFrame, &sentinel).await;
    // The scenario happened: the stream failed after a delta, on the provider's own words, with the stream's own 200.
    let Some(Outcome::Failed { code, detail: Some(detail) }) = &ev.outcome else { panic!("{:?}", ev.outcome) };
    assert_eq!((code.as_str(), detail.http_status, detail.status.as_deref()), ("provider_error", 200, Some("UNAVAILABLE")));
    let said = detail.message.as_deref().unwrap();
    assert!(said.contains("<redacted>") && said.starts_with("leaky-body-text: the key"), "the frame's words were not read: {said}");
    // Positive control: the key travelled in the auth header, and in no other part of any request.
    assert!(ev.requests >= 1 && ev.with_the_key == ev.requests, "a request went out without the key");
    assert!(ev.texts.iter().any(|(n, _)| n.starts_with("file ")), "no file was captured");
    for secret in [sentinel.as_str(), ECHOED] {
        let found: Vec<&str> = ev.texts.iter().filter(|(_, t)| t.contains(secret)).map(|(n, _)| n.as_str()).collect();
        assert!(found.is_empty(), "{secret:.8}... reached {found:?}");
    }
    let logged = LOG.lock().unwrap().clone();
    assert!(leaks(&sentinel, &logged).is_empty() && !logged.iter().any(|l| l.contains(ECHOED)), "a key reached a log line: {logged:?}");
}

// ---- propose_install_skill: the key, outbound (plan 2026-12-01 5.6, S2.2) ---------------------------------------
//
// An install is the one thing a run sends to GitHub's API and raw host, from Hanger's own client, in the app's process,
// while the run's key is held by that process. A GitHub stub on 127.0.0.1 records every request line and header; the
// provider's mock answers the model's turns itself, because the second needs the `result_id` the first one minted. The
// run searches, asks to install what it found, and answers. The sentinel must be in no request the stub saw, no request
// of the provider's except the auth header that must carry it, no event, no file Hanger left (the proposal, the staging
// folder, the run's records) and no log line. The positive controls are asserted too: a proposal was filed and its files
// staged, so an absence means the install path ran.

mod github_stub;

mod install {
    use super::*;
    use crate::github_stub::{folder, found, plain, Fake, Stub, REPO};

    struct Installed {
        texts: Vec<(String, String)>,
        events: Vec<AgentEvent>,
        outcome: Option<Outcome>,
        with_the_key: usize,
        provider_requests: usize,
        github_requests: usize,
        github_heads: Vec<String>,
        proposals: usize,
        staged_files: usize,
    }

    /// The first uuid after `result_id` in a request body: the id the search minted, as the tool result carried it back.
    fn minted(body: &str) -> String {
        let after = &body[body.find("result_id").expect("the search result reached the model")..];
        Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap().find(after).expect("a minted id").as_str().to_string()
    }

    async fn serve_turns(mut stream: TcpStream, p: Provider, sentinel: &str, log: &Mutex<Vec<Seen>>, count: &AtomicUsize) {
        let Some((target, headers, body)) = read_request(&mut stream).await else { return };
        let (name, want) = auth_header(p, sentinel);
        let authed = headers.iter().any(|(k, v)| *k == name && *v == want);
        let step = if is_listing(&target) {
            Step::Json(200, listing(p))
        } else {
            match count.fetch_add(1, Ordering::SeqCst) {
                0 => calls(p, &[("call_search", "search_skills", json!({ "query": "pdf" }))]),
                1 => calls(p, &[("call_install", "propose_install_skill", json!({ "result_id": minted(&body) }))]),
                _ => calls(p, &[("call_submit", "submit_answer", json!({"blocks": [{"kind": "text", "text": "I asked to install it."}]}))]),
            }
        };
        log.lock().unwrap().push(Seen { target, headers, body });
        let (status, text) = match (step, authed) {
            (_, false) => (401, r#"{"error":"bad key"}"#.to_string()),
            (Step::Json(status, v), true) => (status, v.to_string()),
            _ => unreachable!("this mock only answers with JSON"),
        };
        let reply = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
        let _ = stream.write_all(reply.as_bytes()).await;
    }

    async fn run(p: Provider, sentinel: &str) -> Installed {
        let tmp = tempfile::Builder::new().prefix("hanger-leak-install-").tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let (home, log) = (base.join("home"), base.join("log"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&log).unwrap();
        let places = server_places_at(&home, Path::new("/"));
        let prefs = PreferencesStore::new(&places.db_path).unwrap();
        prefs.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
        prefs.set_preference("agent_provider", p.id()).unwrap();
        let keys = Arc::new(MemoryStore::default());
        keys.set(p, sentinel).unwrap();
        let server = base.join("hanger-mcp");
        fake_server(&server, &log);
        let shell = base.join("shell");
        fs::write(&shell, "#!/bin/sh\ntrue\n").unwrap();
        fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();

        // The provider's mock.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let provider_base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let (logged, count, key) = (seen.clone(), Arc::new(AtomicUsize::new(0)), sentinel.to_string());
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { return };
                let (logged, count, key) = (logged.clone(), count.clone(), key.clone());
                tokio::spawn(async move { serve_turns(stream, p, &key, &logged, &count).await });
            }
        });
        let github = Stub::start(plain(folder())).await;
        let cfg = RunConfig { places: places.clone(), app_exe: server, shell, path_env: "/usr/bin:/bin".into(), timeout: Duration::from_secs(60), providers: Providers::all_at(&provider_base, keys) };
        let sources: Vec<Box<dyn tauri_app_lib::skill_source::SearchSource>> = vec![Box::new(Fake(vec![found()]))];
        let question = "Find a skill for pdf files and install it";
        let prepared = tauri_app_lib::agent::run::prepare_with_installer(&cfg, &Runs::default(), Subject::Machine, question, Some(THREAD), sources, Some(github.fetcher())).await.unwrap();
        let events: Arc<Mutex<Vec<AgentEvent>>> = Arc::default();
        let sink = events.clone();
        let record = tokio::time::timeout(Duration::from_secs(30), tokio::spawn(async move { prepared.run(move |e| sink.lock().unwrap().push(e)).await })).await.expect("the run did not end").unwrap();

        let events = events.lock().unwrap().clone();
        let mut texts: Vec<(String, String)> = vec![("record (debug)".into(), format!("{record:?}"))];
        for e in &events {
            texts.push(("event (json)".into(), serde_json::to_string(e).unwrap()));
            texts.push(("event (debug)".into(), format!("{e:?}")));
        }
        let data = data_dir_for(&home);
        walk_files(&data, &mut texts);
        walk_files(&log, &mut texts);
        let github_heads = github.heads.lock().unwrap().clone();
        for (i, head) in github_heads.iter().enumerate() {
            texts.push((format!("github request {i}"), head.clone()));
        }
        let (name, _) = auth_header(p, sentinel);
        let seen = seen.lock().unwrap();
        let mut with_the_key = 0;
        for (i, s) in seen.iter().enumerate() {
            texts.push((format!("provider request {i} target"), s.target.clone()));
            texts.push((format!("provider request {i} body"), s.body.clone()));
            for (k, v) in s.headers.iter().filter(|(k, _)| k != name) {
                texts.push((format!("provider request {i} header {k}"), v.clone()));
            }
            if s.headers.iter().any(|(k, v)| k == name && v.contains(sentinel)) {
                with_the_key += 1;
            }
        }
        let count_files = |dir: PathBuf| walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).count();
        Installed {
            texts,
            events,
            outcome: record.outcome.clone(),
            with_the_key,
            provider_requests: seen.len(),
            github_requests: github.requests(),
            github_heads,
            proposals: count_files(places.proposals.clone()),
            staged_files: count_files(data.join("staging")),
        }
    }

    #[tokio::test]
    async fn a_sentinel_key_is_in_nothing_an_install_sends_or_leaves() {
        let _turn = ONE_AT_A_TIME.lock().await;
        capture_logs();
        for p in Provider::ALL {
            let sentinel = format!("sk-test-SENTINEL-{}-{}", p.id(), uuid::Uuid::new_v4().simple());
            LOG.lock().unwrap().clear();
            let ev = run(p, &sentinel).await;
            let label = p.id();
            // The install happened, so its absence below means something: three API calls, two raw files, one proposal, staged bytes.
            assert_eq!(ev.outcome, Some(Outcome::Answered), "{label}");
            assert_eq!(ev.github_requests, 5, "{label}: {:?}", ev.github_heads);
            assert!(ev.github_heads.iter().all(|h| h.contains("hanger/") || h.contains("Hanger/")), "{label}: a fixed user agent");
            assert_eq!((ev.proposals, ev.staged_files), (1, 2), "{label}");
            let tools: Vec<&str> = ev.events.iter().filter_map(|e| if let AgentEvent::ToolCalled { tool, .. } = e { Some(tool.as_str()) } else { None }).collect();
            assert_eq!(tools, ["search_skills", "propose_install_skill"], "{label}");
            assert!(ev.events.iter().any(|e| matches!(e, AgentEvent::ProposalFiled { .. })), "{label}: no proposal event");
            // The key travelled to the provider, in its auth header on every request, and to GitHub nowhere.
            assert!(ev.provider_requests >= 3 && ev.with_the_key == ev.provider_requests, "{label}");
            assert!(ev.github_heads.iter().all(|h| !h.to_lowercase().contains("authorization") && !h.contains(&sentinel)), "{label}");
            let found: Vec<&str> = ev.texts.iter().filter(|(_, t)| t.contains(&sentinel)).map(|(n, _)| n.as_str()).collect();
            assert!(found.is_empty(), "{label}: the sentinel reached {found:?}");
            let logged = LOG.lock().unwrap().clone();
            assert!(leaks(&sentinel, &logged).is_empty(), "{label}: the sentinel reached a log line: {logged:?}");
            assert!(REPO.contains('/'));
        }
    }
}
