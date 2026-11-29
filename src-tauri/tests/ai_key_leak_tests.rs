//! A provider key goes in once (`set_ai_key`) and nothing sends one back. Two
//! guards, each with a planted violation proving it can fail:
//!
//! 1. a source scan: no type that can be serialised carries a key-bearing field;
//! 2. a sentinel: a made-up key sent through the inner function of `set_ai_key`
//!    shows up in no reply, no error string and no log line.
//!
//! The run-level half of the sentinel test (a key through a whole agent run)
//! lands with the runner. Nothing here touches the Keychain: the store is a
//! `MemoryStore`, and the three command wrappers in `lib.rs` are read as text.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use std::time::Duration;

use regex::Regex;
use tauri_app_lib::agent::key::{clear_key, key_status, resolve_key, save_key, AiKeyStatus};
use tauri_app_lib::agent::keystore::{KeyError, KeyStore, MemoryStore, Provider, SecretKey};

// ---- the source scan ----------------------------------------------------

/// Words that name a secret, matched as whole words or snake_case parts (a
/// plural counts: `tokens`). Applies to every type under `src/agent/`.
const STRICT_WORDS: [&str; 6] = ["key", "secret", "password", "token", "credential", "api_key"];
/// Substrings that name a secret anywhere in `src/`. Weaker on purpose: `key`
/// alone is an ordinary word elsewhere (`engine_key`, `asset_key`).
const APP_WORDS: [&str; 6] = ["secret", "password", "credential", "api_key", "apikey", "bearer"];

/// Exact names (`field` or `Type.field`) the strict scan lets through, with the reason.
const STRICT_ALLOW: [(&str, &str); 4] = [
    ("key_source", "a KeySource (keychain, shell, none): where a key comes from, never one"),
    // No field has this name yet; it is ruled in ahead of the usage figure the runner will report.
    ("tokens", "a count of model tokens in a usage figure, not a credential"),
    ("max_tokens", "Anthropic's output-length limit in a request body (agent/wire/anthropic.rs), a number of model tokens"),
    ("AgentReadiness.key", "a KeySource, not a value; the readiness shape predates the key states and is replaced by them"),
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
    let stale: Vec<&str> = STRICT_ALLOW.iter().zip(used).filter(|((n, _), u)| !u && *n != "tokens").map(|((n, _), _)| *n).collect();
    assert!(stale.is_empty(), "a strict allowlist entry matches nothing now: {stale:?}");

    let app = sources_under("");
    let mut used = [false; APP_ALLOW.len()];
    let wide = unallowed(&app, false, &APP_ALLOW, &mut used);
    assert!(wide.is_empty(), "key-bearing fields in src/: {wide:#?}");

    // The scan must have seen the types it exists for, or an empty scan passes.
    let seen: Vec<String> = agent.iter().flat_map(|(_, t)| serialize_fields(t)).map(|h| h.ty).collect();
    for ty in ["AgentReadiness", "AgentEvent", "AiKeyStatus"] {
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

#[tokio::test]
async fn a_sentinel_key_reaches_no_reply_error_or_log_line() {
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
fn the_three_key_commands_format_nothing_log_nothing_and_are_registered() {
    let lib = include_str!("../src/lib.rs");
    let mut bodies = Vec::new();
    for name in ["set_ai_key", "clear_ai_key", "get_ai_key_status"] {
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
