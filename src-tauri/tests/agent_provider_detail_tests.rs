//! What a failed provider reply keeps for the person (`wire::provider_detail`): the HTTP status and
//! the provider's own error status and message, with the run's key and key-shaped strings removed and
//! each text cut to 200 characters. The shapes below are the three providers' documented error bodies
//! (Gemini `error.status`, Anthropic and OpenAI `error.type`); the numbers and words are invented.

use serde_json::json;
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::wire::provider_detail;

const OWN: &str = "run-key-not-shaped-like-one";

fn key() -> SecretKey {
    let s = MemoryStore::default();
    s.set(Provider::Gemini, OWN).unwrap();
    s.get(Provider::Gemini).unwrap().unwrap()
}

fn said(status: u16, body: serde_json::Value) -> (Option<String>, Option<String>) {
    let d = provider_detail(status, body.to_string().as_bytes(), &key());
    assert_eq!(d.http_status, status);
    (d.status, d.message)
}

fn message(text: &str) -> String {
    said(400, json!({"error": {"message": text}})).1.unwrap()
}

#[test]
fn each_providers_error_shape_is_read() {
    let gemini = json!({"error": {"code": 404, "message": "This model is gone.", "status": "NOT_FOUND"}});
    assert_eq!(said(404, gemini), (Some("NOT_FOUND".into()), Some("This model is gone.".into())));
    let anthropic = json!({"type": "error", "error": {"type": "invalid_request_error", "message": "tools.0: bad"}});
    assert_eq!(said(400, anthropic), (Some("invalid_request_error".into()), Some("tools.0: bad".into())));
    let openai = json!({"error": {"message": "Unknown parameter.", "type": "invalid_request_error", "param": "x", "code": "unknown_parameter"}});
    assert_eq!(said(400, openai), (Some("invalid_request_error".into()), Some("Unknown parameter.".into())));
    let only_code = json!({"error": {"message": "m", "code": "rate_limit_exceeded"}});
    assert_eq!(said(429, only_code).0.as_deref(), Some("rate_limit_exceeded"));
    assert_eq!(said(502, json!({"error": "bad gateway"})), (None, Some("bad gateway".into())));
}

#[test]
fn a_cut_short_reply_gives_its_finish_reason() {
    let body = json!({"candidates": [{"finishReason": "MAX_TOKENS", "finishMessage": "Cut at the limit."}]});
    assert_eq!(said(200, body), (Some("MAX_TOKENS".into()), Some("Cut at the limit.".into())));
}

#[test]
fn a_body_that_is_not_json_gives_the_status_alone() {
    let d = provider_detail(503, b"<html>nope</html>", &key());
    assert_eq!((d.http_status, d.status, d.message), (503, None, None));
}

#[test]
fn the_runs_own_key_is_removed_wherever_it_sits() {
    assert_eq!(message(&format!("bad {OWN} and again {OWN}.")), "bad <redacted> and again <redacted>.");
    let d = provider_detail(400, json!({"error": {"status": OWN, "message": "m"}}).to_string().as_bytes(), &key());
    assert_eq!(d.status.as_deref(), Some("<redacted>"));
}

#[test]
fn a_string_shaped_like_a_key_is_removed_whoever_owns_it() {
    for secret in [
        concat!("AIza", "SyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q"),
        "sk-ant-api03-abcDEF123_ghiJKL456-mnoPQR789",
        "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789",
        "Zk3nQ8vT1xB7mW5cJ2rY9aLd4HfS6uEp",
    ] {
        let out = message(&format!("API key \"{secret}\" is not valid ({secret})."));
        assert_eq!(out, "API key \"<redacted>\" is not valid (<redacted>).", "{secret}");
    }
}

#[test]
fn the_command_line_redactors_rules_still_apply() {
    assert_eq!(message("run with --api-key hunter2 now"), "run with --api-key <redacted> now");
    assert!(!message("see https://x.test/v1?key=abc123def&a=1").contains("abc123def"));
}

#[test]
fn ordinary_words_and_model_ids_survive() {
    let text = "models/gemini-3.5-flash-lite-preview is no longer available. Please pass a valid API key.";
    assert_eq!(message(text), text);
}

#[test]
fn each_text_is_cut_to_200_characters() {
    let long = "é".repeat(500);
    assert_eq!(message(&long).chars().count(), 200);
    let d = provider_detail(400, json!({"error": {"status": "S".repeat(500), "message": "m"}}).to_string().as_bytes(), &key());
    assert_eq!(d.status.unwrap().chars().count(), 200);
}
