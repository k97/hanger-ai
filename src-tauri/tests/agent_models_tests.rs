//! Listing a provider's models, picking a default by name, and the four commands'
//! inner functions. Providers are a loopback listener this file starts; no real
//! provider is called and no Keychain is touched. Every key is a made-up string.
//!
//! Fixtures, read 2026-11-30: the list-endpoint shapes are those printed at
//! platform.claude.com/docs/en/api/models/list (`data[].id`, `created_at`),
//! developers.openai.com/api/reference/resources/models/methods/list
//! (`data[].id`, `created`) and aistudio.google.com/api-reference/models
//! (`models[].name` as `models/<id>`, `supportedGenerationMethods`). The pages
//! print one example model each at most, so the ids around it are invented in
//! the style of each family; the point is the shape and the names' structure.

use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::{json, Value};
use tauri_app_lib::agent::key::KeySource;
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::models::{
    agent_setup, choose_provider, default_model, list_models, model_pref, resolve_model, set_model, set_provider, PROVIDER_PREF,
};
use tauri_app_lib::agent::wire::ModelInfo;
use tauri_app_lib::preferences::PreferencesStore;

const SENTINEL: &str = "test-sentinel-key-7777";

fn key() -> SecretKey {
    let s = MemoryStore::default();
    s.set(Provider::Anthropic, SENTINEL).unwrap();
    s.get(Provider::Anthropic).unwrap().unwrap()
}

fn prefs() -> (tempfile::TempDir, PreferencesStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = PreferencesStore::new(&dir.path().join("hanger.db")).unwrap();
    (dir, store)
}

/// A listener that answers its first request with `status` and `body`, and
/// hands back the request it read.
fn serve_once(status: u16, body: Value) -> (String, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 8192];
        let n = s.read(&mut buf).unwrap();
        let body = body.to_string();
        let reply = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        s.write_all(reply.as_bytes()).unwrap();
        String::from_utf8_lossy(&buf[..n]).into_owned()
    });
    (base, t)
}

fn info(id: &str, created: Option<i64>) -> ModelInfo {
    ModelInfo { id: id.into(), created, methods: vec![] }
}

fn ids(models: &[ModelInfo]) -> Vec<&str> {
    models.iter().map(|m| m.id.as_str()).collect()
}

/// A listener that answers its first request with `reply` as written, bytes and all.
fn serve_raw(reply: String) -> (String, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 8192];
        let _ = s.read(&mut buf).unwrap();
        // The client may hang up on an oversize body before the last byte is out.
        let _ = s.write_all(reply.as_bytes());
    });
    (base, t)
}

// ---- the default pick ------------------------------------------------------

#[test]
fn anthropic_defaults_to_the_newest_haiku_by_its_release_time() {
    let list = [
        info("claude-opus-5-5", Some(1_789_948_800)),
        info("claude-haiku-4-5", Some(1_760_000_000)),
        info("claude-haiku-5", Some(1_790_000_000)),
        info("claude-sonnet-5", Some(1_789_000_000)),
    ];
    assert_eq!(default_model(Provider::Anthropic, &list).as_deref(), Some("claude-haiku-5"));
    // Without release times the version in the name decides, and a date suffix is not a version.
    let undated = [info("claude-haiku-4-5-20251001", None), info("claude-haiku-4", None), info("claude-haiku-3-5", None)];
    assert_eq!(default_model(Provider::Anthropic, &undated).as_deref(), Some("claude-haiku-4-5-20251001"));
}

#[test]
fn openai_defaults_to_the_newest_gpt_mini_that_is_a_chat_model() {
    let list = [
        info("gpt-5", Some(1_754_000_000)),
        info("gpt-5-mini", Some(1_754_100_000)),
        info("gpt-4.1-mini", Some(1_744_000_000)),
        info("o4-mini", Some(1_760_000_000)), // newest, but not a gpt- model
        info("gpt-5-mini-audio-preview", Some(1_770_000_000)),
        info("gpt-5-mini-realtime", Some(1_771_000_000)),
    ];
    assert_eq!(default_model(Provider::OpenAi, &list).as_deref(), Some("gpt-5-mini"));
    // No created time: the version in the name decides, and "gpt-4o-mini" reads as 4.
    let undated = [info("gpt-4o-mini", None), info("gpt-5.1-mini", None), info("gpt-5-mini-2025-08-07", None)];
    assert_eq!(default_model(Provider::OpenAi, &undated).as_deref(), Some("gpt-5.1-mini"));
}

fn gemini_list(ids: &[&str]) -> Vec<ModelInfo> {
    ids.iter().map(|id| ModelInfo { id: (*id).into(), created: None, methods: vec!["generateContent".into()] }).collect()
}

/// The names a real key's list held on 2026-11-30 (the chat models among them). `gemini-3.8-flash`
/// timed out or answered 503, `gemini-2.5-flash` and `-lite` answered 404 "no longer available to
/// new users", and `gemini-flash-lite-latest` answered in 1.5 s: a model's name does not say which works.
const REAL_GEMINI: [&str; 22] = [
    "gemini-2.5-flash", "gemini-2.5-pro", "gemma-4-26b-a4b-it", "gemini-flash-latest", "gemini-flash-lite-latest", "gemini-pro-latest",
    "gemini-2.5-flash-lite", "gemini-3-flash-preview", "gemini-3.1-pro-preview", "gemini-3.1-flash-lite-preview", "gemini-3.1-flash-lite",
    "gemini-3.5-flash", "gemini-3.5-flash-lite", "gemini-omni-flash-preview", "gemini-omni-1.1-flash", "gemini-3.6-flash", "gemini-3.7-flash",
    "gemini-3.8-flash", "gemini-4-argon", "gemini-2.5-computer-use-preview-10-2025", "antigravity-preview-05-2026", "gemini-robotics-er-2-preview",
];

#[test]
fn gemini_prefers_a_stable_flash_lite_then_a_stable_flash() {
    // The real list: the lite alias, which follows retirements, wins.
    assert_eq!(default_model(Provider::Gemini, &gemini_list(&REAL_GEMINI)).as_deref(), Some("gemini-flash-lite-latest"));
    // Without the alias, the newest lite that is not a preview.
    let no_alias: Vec<&str> = REAL_GEMINI.into_iter().filter(|id| *id != "gemini-flash-lite-latest").collect();
    assert_eq!(default_model(Provider::Gemini, &gemini_list(&no_alias)).as_deref(), Some("gemini-3.5-flash-lite"));
    // No lite at all: the newest plain flash that is not a preview.
    let no_lite: Vec<&str> = no_alias.into_iter().filter(|id| !id.contains("lite")).collect();
    assert_eq!(default_model(Provider::Gemini, &gemini_list(&no_lite)).as_deref(), Some("gemini-3.8-flash"));
    // A preview or experimental flash is chosen only when nothing else is.
    let only_unstable = gemini_list(&["gemini-3-flash-preview", "gemini-3.1-flash-lite-preview", "gemini-2-flash-exp", "gemini-3.5-pro"]);
    assert_eq!(default_model(Provider::Gemini, &only_unstable).as_deref(), Some("gemini-3.1-flash-lite-preview"));
}

#[test]
fn gemini_never_defaults_to_image_tts_or_live_flash() {
    let list = gemini_list(&["gemini-2.5-pro", "gemini-3.5-flash-lite-image", "gemini-3.5-flash-live", "gemini-3.5-flash-tts", "gemini-3-flash"]);
    assert_eq!(default_model(Provider::Gemini, &list).as_deref(), Some("gemini-3-flash"));
}

#[test]
fn no_match_is_none_never_a_hard_coded_id() {
    assert_eq!(default_model(Provider::Anthropic, &[info("claude-opus-5-5", None)]), None);
    assert_eq!(default_model(Provider::OpenAi, &[info("gpt-5", None), info("o4-mini", None)]), None);
    assert_eq!(default_model(Provider::Gemini, &[info("gemini-3-pro", None)]), None);
    for p in Provider::ALL {
        assert_eq!(default_model(p, &[]), None);
    }
}

// ---- the list and its filter -------------------------------------------------

#[tokio::test]
async fn openai_keeps_chat_models_and_drops_the_rest() {
    let data: Vec<Value> = [
        "gpt-5", "gpt-5-mini", "o3", "o4-mini", "chatgpt-4o-latest", // kept
        "gpt-4o-audio-preview", "gpt-realtime", "gpt-4o-transcribe", "gpt-4o-mini-tts", "gpt-image-1", "text-embedding-3-small",
        "omni-moderation-latest", "gpt-4o-search-preview", "whisper-1", "dall-e-3", "omni", "davinci-002",
    ]
    .iter()
    .map(|id| json!({"id": id, "object": "model", "created": 1_700_000_000, "owned_by": "openai"}))
    .collect();
    let (base, seen) = serve_once(200, json!({"object": "list", "data": data}));
    let got = list_models(Provider::OpenAi, &base, &key()).await.unwrap();
    assert_eq!(ids(&got), ["gpt-5", "gpt-5-mini", "o3", "o4-mini", "chatgpt-4o-latest"]);
    let head = seen.join().unwrap().to_lowercase();
    assert!(head.starts_with("get /v1/models "), "{head}");
    assert!(head.contains(&format!("authorization: bearer {SENTINEL}")), "the key goes in the header: {head}");
}

#[tokio::test]
async fn gemini_keeps_models_that_generate_content_and_drops_the_rest() {
    let m = |name: &str, methods: &[&str]| json!({"name": format!("models/{name}"), "baseModelId": name, "version": "1", "supportedGenerationMethods": methods});
    let body = json!({"models": [
        m("gemini-3-flash", &["generateContent", "countTokens"]),
        m("gemini-3-pro", &["generateContent"]),
        m("text-embedder", &["embedContent"]),
        m("gemini-3-flash-image", &["generateContent"]),
        m("gemini-3-flash-live", &["generateContent"]),
        m("gemini-3-flash-tts", &["generateContent"]),
        m("aqa", &["generateAnswer"]),
        m("aqa-chat", &["generateContent"]),
        m("gemini-embedding-001", &["generateContent"]),
    ]});
    let (base, seen) = serve_once(200, body);
    let got = list_models(Provider::Gemini, &base, &key()).await.unwrap();
    assert_eq!(ids(&got), ["gemini-3-flash", "gemini-3-pro"]);
    let head = seen.join().unwrap().to_lowercase();
    assert!(head.contains(&format!("x-goog-api-key: {SENTINEL}")), "{head}");
}

#[tokio::test]
async fn anthropic_keeps_every_model() {
    let body = json!({"data": [
        {"id": "claude-opus-5-5", "created_at": "2026-09-21T00:00:00Z", "type": "model"},
        {"id": "claude-haiku-5", "created_at": "2026-10-01T00:00:00Z", "type": "model"}
    ], "has_more": false});
    let (base, seen) = serve_once(200, body);
    let got = list_models(Provider::Anthropic, &base, &key()).await.unwrap();
    assert_eq!(ids(&got), ["claude-opus-5-5", "claude-haiku-5"]);
    assert!(seen.join().unwrap().to_lowercase().contains(&format!("x-api-key: {SENTINEL}")));
}

#[tokio::test]
async fn a_failed_list_is_a_fixed_code_that_names_nothing_from_the_body() {
    let (base, t) = serve_once(401, json!({"error": {"message": format!("bad key {SENTINEL}")}}));
    assert_eq!(list_models(Provider::Anthropic, &base, &key()).await.err().as_deref(), Some("authentication_failed"));
    t.join().unwrap();
    let (base, t) = serve_once(429, json!({}));
    assert_eq!(list_models(Provider::OpenAi, &base, &key()).await.err().as_deref(), Some("rate_limited"));
    t.join().unwrap();
    let (base, t) = serve_once(500, json!({}));
    assert_eq!(list_models(Provider::Gemini, &base, &key()).await.err().as_deref(), Some("provider_error"));
    t.join().unwrap();
    // A port nothing listens on.
    let dead = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", dead.local_addr().unwrap().port());
    drop(dead);
    assert_eq!(list_models(Provider::Anthropic, &base, &key()).await.err().as_deref(), Some("unreachable"));
    // A key sent over plain http to a remote host is refused before any socket opens.
    assert_eq!(list_models(Provider::Anthropic, "http://example.com", &key()).await.err().as_deref(), Some("provider_error"));
}

// ---- the stored choice -------------------------------------------------------

fn anthropic_list() -> Value {
    json!({"data": [
        {"id": "claude-opus-5-5", "created_at": "2026-09-21T00:00:00Z"},
        {"id": "claude-haiku-5", "created_at": "2026-10-01T00:00:00Z"}
    ]})
}

#[tokio::test]
async fn with_nothing_stored_the_default_is_picked_and_stored() {
    let (_d, p) = prefs();
    let (base, _t) = serve_once(200, anthropic_list());
    assert_eq!(resolve_model(&p, Provider::Anthropic, &base, &key()).await.as_deref(), Ok("claude-haiku-5"));
    assert_eq!(p.get_preference(&model_pref(Provider::Anthropic)).unwrap().as_deref(), Some("claude-haiku-5"));
    assert_eq!(model_pref(Provider::Gemini), "agent_model_gemini");
}

#[tokio::test]
async fn a_stored_model_that_is_still_listed_is_kept() {
    let (_d, p) = prefs();
    p.set_preference(&model_pref(Provider::Anthropic), "claude-opus-5-5").unwrap();
    let (base, _t) = serve_once(200, anthropic_list());
    assert_eq!(resolve_model(&p, Provider::Anthropic, &base, &key()).await.as_deref(), Ok("claude-opus-5-5"));
    assert_eq!(p.get_preference(&model_pref(Provider::Anthropic)).unwrap().as_deref(), Some("claude-opus-5-5"));
}

#[tokio::test]
async fn a_stored_model_that_is_no_longer_listed_is_replaced_by_the_default() {
    let (_d, p) = prefs();
    p.set_preference(&model_pref(Provider::Anthropic), "claude-retired-1").unwrap();
    let (base, _t) = serve_once(200, anthropic_list());
    assert_eq!(resolve_model(&p, Provider::Anthropic, &base, &key()).await.as_deref(), Ok("claude-haiku-5"));
    assert_eq!(p.get_preference(&model_pref(Provider::Anthropic)).unwrap().as_deref(), Some("claude-haiku-5"));
}

#[tokio::test]
async fn a_list_with_nothing_usable_is_no_model_and_stores_nothing() {
    let (_d, p) = prefs();
    let (base, _t) = serve_once(200, json!({"data": [{"id": "claude-opus-5-5", "created_at": "2026-09-21T00:00:00Z"}]}));
    assert_eq!(resolve_model(&p, Provider::Anthropic, &base, &key()).await.err().as_deref(), Some("no_model"));
    assert_eq!(p.get_preference(&model_pref(Provider::Anthropic)).unwrap(), None);
}

// ---- the commands' inner functions -------------------------------------------

#[test]
fn set_ai_model_takes_a_plain_id_and_rejects_a_path_like_one() {
    let (_d, p) = prefs();
    for ok in ["claude-haiku-5", "gpt-4.1-mini", "ft:gpt-4o:org::abc123", "org/model-1", "x".repeat(100).as_str()] {
        assert_eq!(set_model(&p, "openai", ok), Ok(()), "{ok}");
        assert_eq!(p.get_preference("agent_model_openai").unwrap().as_deref(), Some(ok));
    }
    p.set_preference("agent_model_openai", "kept").unwrap();
    for bad in ["", "../../etc/passwd", "..", "/etc/passwd", "a b", "a?b=c", "a#b", "a\nb", "é", &"x".repeat(101)] {
        assert_eq!(set_model(&p, "openai", bad), Err("invalid_model".to_string()), "{bad:?}");
    }
    assert_eq!(p.get_preference("agent_model_openai").unwrap().as_deref(), Some("kept"), "a refusal stores nothing");
    assert_eq!(set_model(&p, "../openai", "gpt-5"), Err("unknown_provider".to_string()));
    assert_eq!(p.get_preference("agent_model_../openai").unwrap(), None);
}

fn status(anthropic: KeySource, openai: KeySource, gemini: KeySource) -> Vec<(Provider, KeySource)> {
    vec![(Provider::Anthropic, anthropic), (Provider::OpenAi, openai), (Provider::Gemini, gemini)]
}

#[test]
fn set_agent_provider_refuses_a_provider_without_a_key() {
    let (_d, p) = prefs();
    let st = status(KeySource::Keychain, KeySource::None, KeySource::Shell);
    assert_eq!(set_provider(&p, &st, "openai"), Err("no_key".to_string()));
    assert_eq!(p.get_preference(PROVIDER_PREF).unwrap(), None);
    assert_eq!(set_provider(&p, &st, "gemini"), Ok(())); // a shell key counts
    assert_eq!(p.get_preference(PROVIDER_PREF).unwrap().as_deref(), Some("gemini"));
    assert_eq!(set_provider(&p, &st, "nope"), Err("unknown_provider".to_string()));
    assert_eq!(p.get_preference(PROVIDER_PREF).unwrap().as_deref(), Some("gemini"));
}

#[test]
fn the_provider_choice_is_the_stored_one_if_it_has_a_key_else_the_first_that_has_one() {
    let st = status(KeySource::None, KeySource::Keychain, KeySource::Shell);
    assert_eq!(choose_provider(Some("gemini"), &st), Some(Provider::Gemini));
    assert_eq!(choose_provider(None, &st), Some(Provider::OpenAi));
    assert_eq!(choose_provider(Some("anthropic"), &st), Some(Provider::OpenAi), "stored, but its key is gone");
    assert_eq!(choose_provider(Some("junk"), &st), Some(Provider::OpenAi));
    assert_eq!(choose_provider(Some("gemini"), &status(KeySource::None, KeySource::None, KeySource::None)), None);
}

#[test]
fn get_agent_setup_has_each_provider_its_stored_model_the_choice_and_busy_and_no_key() {
    let (_d, p) = prefs();
    p.set_preference("agent_model_openai", "gpt-5-mini").unwrap();
    p.set_preference(PROVIDER_PREF, "openai").unwrap();
    let st = status(KeySource::None, KeySource::Keychain, KeySource::Shell);
    let setup = agent_setup(&p, &st, true).unwrap();
    let wire = serde_json::to_value(&setup).unwrap();
    assert_eq!(
        wire,
        json!({
            "providers": [
                {"provider": "anthropic", "state": "none", "model": null},
                {"provider": "openai", "state": "keychain", "model": "gpt-5-mini"},
                {"provider": "gemini", "state": "shell", "model": null},
            ],
            "selected": "openai",
            "auto": false,
            "busy": true,
        })
    );
    assert!(!wire.to_string().contains(SENTINEL));
    // Nothing keyed: nothing selected.
    let none = serde_json::to_value(agent_setup(&p, &status(KeySource::None, KeySource::None, KeySource::None), false).unwrap()).unwrap();
    assert_eq!(none["selected"], Value::Null);
    assert_eq!(none["busy"], false);
    assert_eq!(none["auto"], true, "nothing keyed is nothing picked");
}

#[test]
fn auto_is_no_usable_stored_provider_and_the_pick_of_auto_clears_the_stored_one() {
    let (_d, p) = prefs();
    let st = status(KeySource::None, KeySource::Keychain, KeySource::Shell);
    let auto_of = |p: &_| agent_setup(p, &st, false).unwrap();
    // Nothing stored: Auto, resolving to the first keyed provider in the fixed order.
    let fresh = auto_of(&p);
    assert!(fresh.auto);
    assert_eq!(fresh.selected, Some(Provider::OpenAi));
    // A person's pick leaves Auto, even when it is the provider Auto would have chosen.
    set_provider(&p, &st, "openai").unwrap();
    let picked = auto_of(&p);
    assert!(!picked.auto);
    assert_eq!(picked.selected, Some(Provider::OpenAi));
    set_provider(&p, &st, "gemini").unwrap();
    assert!(!auto_of(&p).auto);
    assert_eq!(auto_of(&p).selected, Some(Provider::Gemini));
    // Picking Auto goes back: the first keyed provider again, and a run reads the same stored value.
    assert_eq!(set_provider(&p, &st, "auto"), Ok(()));
    let back = auto_of(&p);
    assert!(back.auto);
    assert_eq!(back.selected, Some(Provider::OpenAi));
    assert_eq!(choose_provider(p.get_preference(PROVIDER_PREF).unwrap().as_deref(), &st), Some(Provider::OpenAi));
    // A stored provider whose key is gone is not a pick: Auto again.
    set_provider(&p, &st, "gemini").unwrap();
    let gone = status(KeySource::None, KeySource::Keychain, KeySource::None);
    let after = agent_setup(&p, &gone, false).unwrap();
    assert!(after.auto);
    assert_eq!(after.selected, Some(Provider::OpenAi));
}

#[test]
fn picking_auto_needs_no_key_and_touches_no_model() {
    let (_d, p) = prefs();
    let none = status(KeySource::None, KeySource::None, KeySource::None);
    p.set_preference("agent_model_openai", "gpt-5-mini").unwrap();
    assert_eq!(set_provider(&p, &none, "auto"), Ok(()));
    assert_eq!(p.get_preference("agent_model_openai").unwrap().as_deref(), Some("gpt-5-mini"));
    assert_eq!(set_provider(&p, &none, "openai"), Err("no_key".to_string()), "a named provider still needs its key");
}

#[tokio::test]
async fn a_redirect_from_the_list_endpoint_is_not_followed() {
    // reqwest's default would repeat the request at the Location with x-api-key / x-goog-api-key on it.
    for p in Provider::ALL {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let to = format!("http://127.0.0.1:{}/elsewhere", elsewhere.local_addr().unwrap().port());
        let (base, served) = serve_raw(format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"));
        let got = list_models(p, &base, &key()).await;
        served.join().unwrap();
        assert_eq!(got.err().as_deref(), Some("provider_error"), "{p:?}");
        assert!(elsewhere.accept().is_err(), "{p:?}: the redirect was followed, key and all");
    }
}

#[tokio::test]
async fn a_list_reply_over_4_mib_is_a_provider_error() {
    // A valid, empty list padded past the cap, framed with a Content-Length and then without one.
    let pad = "a".repeat(4 * 1024 * 1024 + 1);
    for p in Provider::ALL {
        let body = match p {
            Provider::Anthropic => json!({"data": [], "pad": pad}),
            Provider::OpenAi => json!({"data": [], "object": "list", "pad": pad}),
            Provider::Gemini => json!({"models": [], "pad": pad}),
        }
        .to_string();
        for length in [format!("Content-Length: {}\r\n", body.len()), String::new()] {
            let (base, served) = serve_raw(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{length}Connection: close\r\n\r\n{body}"));
            let got = list_models(p, &base, &key()).await;
            // Not a plain join: this runtime must stay free to close the connection the server is still writing to.
            tokio::task::spawn_blocking(move || served.join()).await.unwrap().unwrap();
            assert_eq!(got.err().as_deref(), Some("provider_error"), "{p:?} / {length:?}");
        }
    }
    // Control: the same list without the padding is read, so the failure above is the cap's.
    let (base, served) = serve_raw("HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"data\":[]}".to_string());
    assert_eq!(list_models(Provider::Anthropic, &base, &key()).await.unwrap(), Vec::<ModelInfo>::new());
    served.join().unwrap();
}
