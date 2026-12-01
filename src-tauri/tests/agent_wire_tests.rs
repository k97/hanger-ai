//! The three provider wire formats, as pure functions: no socket is opened here
//! (the one exception is `redirects_are_not_followed`, which talks to two
//! loopback listeners it starts itself). Every key is a made-up string.
//!
//! Where each fixture comes from, read 2026-11-30: a field or an example the
//! provider's page prints is used as printed; a body the pages only describe
//! field by field (OpenAI and Gemini print no whole response) is assembled from
//! those field lists, and its numbers are invented. The comment above each
//! fixture says which.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use serde_json::{json, Value};
use tauri_app_lib::agent::answer::ANSWER_SCHEMA;
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::wire::{http_client, wire, ModelInfo, Reply, ToolCall, ToolDef, ToolResult, Wire, WireFailure, MAX_RESULT_CHARS};

const SENTINEL: &str = "test-sentinel-key-0000";

fn key(value: &str) -> SecretKey {
    let s = MemoryStore::default();
    s.set(Provider::Anthropic, value).unwrap();
    s.get(Provider::Anthropic).unwrap().unwrap()
}

fn weather() -> ToolDef {
    ToolDef {
        name: "get_weather".into(),
        description: "Get the current weather in a given location".into(),
        schema: json!({"type": "object", "properties": {"location": {"type": "string", "description": "The city and state, e.g. San Francisco, CA"}}, "required": ["location"]}),
    }
}

fn call_result(id: &str, name: &str, text: &str) -> ToolResult {
    ToolResult { id: id.into(), name: name.into(), text: text.into(), is_error: false }
}

fn parse(w: &dyn Wire, status: u16, body: &Value) -> Result<Reply, WireFailure> {
    w.parse(status, body.to_string().as_bytes())
}

fn body_of(r: &tauri_app_lib::agent::wire::Request) -> Value {
    serde_json::from_slice(&r.body).unwrap()
}

/// The request carries the key in `header`, marked sensitive, and nowhere else.
fn assert_key_only_in_header(r: &tauri_app_lib::agent::wire::Request, header: &str, value: &str) {
    let h = r.headers.get(header).unwrap();
    assert_eq!(h.to_str().unwrap(), value);
    assert!(h.is_sensitive(), "{header} must be sensitive");
    assert!(!r.url.contains(SENTINEL), "key in the URL");
    assert!(!String::from_utf8_lossy(&r.body).contains(SENTINEL), "key in the body");
    for (name, v) in r.headers.iter() {
        if name.as_str() != header {
            assert!(!v.to_str().unwrap_or("").contains(SENTINEL), "key in header {name}");
        }
    }
}

fn longest_string(v: &Value) -> usize {
    match v {
        Value::String(s) => s.chars().count(),
        Value::Array(a) => a.iter().map(longest_string).max().unwrap_or(0),
        Value::Object(o) => o.values().map(longest_string).max().unwrap_or(0),
        _ => 0,
    }
}

// ---- Anthropic ------------------------------------------------------------------

mod anthropic {
    use super::*;

    fn w() -> &'static dyn Wire {
        wire(Provider::Anthropic)
    }

    // Assembled: platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls prints the
    // text and tool_use blocks and `stop_reason: tool_use`; the usage block is the one on
    // .../handling-stop-reasons; the thinking block is the shape the docs describe, with a fake signature.
    fn tool_call() -> Value {
        json!({
            "id": "msg_01Aq9w938a90dw8q", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
            "content": [
                {"type": "thinking", "thinking": "The person wants the weather.", "signature": "fake-signature-0000"},
                {"type": "text", "text": "I'll check the current weather in San Francisco for you."},
                {"type": "tool_use", "id": "toolu_01A09q90qw90lq917835lq9", "name": "get_weather", "input": {"location": "San Francisco, CA", "unit": "celsius"}}
            ],
            "stop_reason": "tool_use", "stop_sequence": null, "stop_details": null,
            "usage": {"input_tokens": 100, "output_tokens": 50}
        })
    }

    // The example body on .../handling-stop-reasons.
    fn plain() -> Value {
        json!({
            "id": "msg_01234", "type": "message", "role": "assistant",
            "content": [{"type": "text", "text": "Here's the answer to your question..."}],
            "stop_reason": "end_turn", "stop_sequence": null, "stop_details": null,
            "usage": {"input_tokens": 100, "output_tokens": 50}
        })
    }

    // The example on .../build-with-claude/refusals-and-fallback ("What a refusal looks like").
    fn refusal() -> Value {
        json!({
            "id": "msg_01XFUDYJgAACzvnptvVoYEL", "type": "message", "role": "assistant", "model": "claude-fable-5",
            "content": [], "stop_reason": "refusal",
            "stop_details": {"type": "refusal", "category": "cyber", "explanation": "This request was declined because it could enable cyber harm."},
            "usage": {"input_tokens": 412, "output_tokens": 0}
        })
    }

    // The error shape on .../api/errors, with its authentication_error type.
    fn error(kind: &str) -> Value {
        json!({"type": "error", "error": {"type": kind, "message": "leaky-body-text"}, "request_id": "req_011CSHoEeqs5C35K2UUqR7Fy"})
    }

    #[test]
    fn a_tool_call_parses_with_text_call_and_usage() {
        let r = parse(w(), 200, &tool_call()).unwrap();
        assert_eq!(r.text, "I'll check the current weather in San Francisco for you.");
        assert_eq!(
            r.calls,
            [ToolCall { id: "toolu_01A09q90qw90lq917835lq9".into(), name: "get_weather".into(), args: json!({"location": "San Francisco, CA", "unit": "celsius"}) }]
        );
        assert_eq!(r.tokens, Some(150));
        assert!(!r.refused);
    }

    #[test]
    fn a_plain_answer_has_text_and_no_calls() {
        let r = parse(w(), 200, &plain()).unwrap();
        assert_eq!((r.text.as_str(), r.calls.len(), r.tokens, r.refused), ("Here's the answer to your question...", 0, Some(150), false));
    }

    #[test]
    fn a_refusal_is_a_reply_not_a_failure() {
        let r = parse(w(), 200, &refusal()).unwrap();
        assert!(r.refused);
        assert_eq!((r.text.as_str(), r.calls.len(), r.tokens), ("", 0, Some(412)));
    }

    #[test]
    fn failures_map_to_codes_and_a_cut_reply_is_one() {
        let codes = |status, body: Value| parse(w(), status, &body).err().map(WireFailure::code);
        assert_eq!(codes(401, error("authentication_error")), Some("authentication_failed"));
        assert_eq!(codes(403, error("permission_error")), Some("authentication_failed"));
        assert_eq!(codes(429, error("rate_limit_error")), Some("rate_limited"));
        assert_eq!(codes(529, error("overloaded_error")), Some("provider_error"));
        assert_eq!(codes(400, error("invalid_request_error")), Some("provider_error"));
        let mut cut = plain();
        cut["stop_reason"] = json!("max_tokens");
        assert_eq!(codes(200, cut), Some("provider_error"));
        assert_eq!(w().parse(200, b"not json").err(), Some(WireFailure::ProviderError));
    }

    #[test]
    fn the_request_carries_the_key_only_in_a_header() {
        let r = w().request("https://api.anthropic.com/", &key(SENTINEL), "model-x", "be brief", &[json!({"role": "user", "content": "hi"})], &[weather()]).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str()), ("POST", "https://api.anthropic.com/v1/messages"));
        assert_key_only_in_header(&r, "x-api-key", SENTINEL);
        assert_eq!(r.headers.get("anthropic-version").unwrap(), "2026-10-21");
        assert_eq!(r.headers.get("content-type").unwrap(), "application/json");
        let b = body_of(&r);
        assert_eq!((b["model"].as_str(), b["system"].as_str()), (Some("model-x"), Some("be brief")));
        assert!(b["max_tokens"].as_u64().unwrap() > 0, "the API requires max_tokens");
        assert_eq!(b["messages"], json!([{"role": "user", "content": "hi"}]));
        assert_eq!(b["tools"], json!([{"name": "get_weather", "description": weather().description, "input_schema": weather().schema}]));
    }

    #[test]
    fn the_history_replays_the_provider_turn_then_the_results() {
        let reply = parse(w(), 200, &tool_call()).unwrap();
        let mut h = Vec::new();
        w().push_user(&mut h, "what is the weather");
        w().push_assistant(&mut h, &reply);
        w().push_results(&mut h, &[ToolResult { id: "toolu_01A09q90qw90lq917835lq9".into(), name: "get_weather".into(), text: "15 degrees".into(), is_error: true }]);
        assert_eq!(
            h,
            [
                json!({"role": "user", "content": "what is the weather"}),
                // The thinking block and its signature go back unchanged.
                json!({"role": "assistant", "content": tool_call()["content"]}),
                json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01A09q90qw90lq917835lq9", "content": "15 degrees", "is_error": true}]}),
            ]
        );
    }

    #[test]
    fn parallel_results_share_one_user_message_in_call_order() {
        let mut h = Vec::new();
        w().push_results(&mut h, &[call_result("a", "x", "1"), call_result("b", "y", "2")]);
        assert_eq!(h.len(), 1);
        let ids: Vec<&str> = h[0]["content"].as_array().unwrap().iter().map(|b| b["tool_use_id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert!(h[0]["content"][0].get("is_error").is_none());
    }

    // The example on .../api/models-list, trimmed to the fields Hanger reads.
    #[test]
    fn the_model_list_parses_with_a_release_time() {
        let body = json!({"data": [
            {"id": "claude-opus-5-5", "created_at": "2026-09-21T00:00:00Z", "display_name": "Claude Opus 5.5", "lifecycle": "active", "type": "model"},
            {"id": "claude-unknown-date", "created_at": "1970-01-01T00:00:00Z", "type": "model"}
        ], "first_id": "first_id", "has_more": false, "last_id": "last_id"});
        assert_eq!(
            parse_models(w(), 200, &body),
            [
                ModelInfo { id: "claude-opus-5-5".into(), created: Some(1_789_948_800), methods: vec![] },
                ModelInfo { id: "claude-unknown-date".into(), created: None, methods: vec![] },
            ]
        );
        assert_eq!(w().parse_models(401, b"{}").err(), Some(WireFailure::AuthenticationFailed));
        let r = w().models_request("http://127.0.0.1:9", &key(SENTINEL)).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str(), r.body.len()), ("GET", "http://127.0.0.1:9/v1/models?limit=1000", 0));
        assert_key_only_in_header(&r, "x-api-key", SENTINEL);
        assert_eq!(r.headers.get("anthropic-version").unwrap(), "2026-10-21");
    }
}

fn parse_models(w: &dyn Wire, status: u16, body: &Value) -> Vec<ModelInfo> {
    w.parse_models(status, body.to_string().as_bytes()).unwrap()
}

// ---- OpenAI (Responses) ---------------------------------------------------------

mod openai {
    use super::*;

    fn w() -> &'static dyn Wire {
        wire(Provider::OpenAi)
    }

    // Assembled. developers.openai.com/api/docs/guides/function-calling prints the function_call
    // fields (id, call_id, type, name, arguments); the reference lists the reasoning item
    // (id, summary, encrypted_content), message/output_text, and usage (input_tokens,
    // output_tokens, total_tokens) without a whole body. The numbers and ids marked fake are invented.
    fn tool_call() -> Value {
        json!({
            "id": "resp_fake0001", "object": "response", "status": "completed", "error": null, "incomplete_details": null,
            "output": [
                {"id": "rs_fake0001", "type": "reasoning", "summary": [], "encrypted_content": "fake-encrypted-0000"},
                {"id": "msg_fake0001", "type": "message", "status": "completed", "role": "assistant", "content": [{"type": "output_text", "text": "Checking.", "annotations": []}]},
                {"id": "fc_12345xyz", "call_id": "call_12345xyz", "type": "function_call", "name": "get_weather", "arguments": "{\"location\":\"Paris, France\"}", "status": "completed"}
            ],
            "usage": {"input_tokens": 100, "output_tokens": 50, "total_tokens": 150}
        })
    }

    fn plain() -> Value {
        json!({
            "id": "resp_fake0002", "status": "completed",
            "output": [{"id": "msg_fake0002", "type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Sunny."}]}],
            "usage": {"input_tokens": 20, "output_tokens": 5, "total_tokens": 25}
        })
    }

    // A message item whose content part has type "refusal" and a field `refusal`
    // (guides/structured-outputs: "a new field called `refusal`").
    fn refusal() -> Value {
        json!({
            "id": "resp_fake0003", "status": "completed",
            "output": [{"id": "msg_fake0003", "type": "message", "role": "assistant", "content": [{"type": "refusal", "refusal": "leaky-body-text"}]}],
            "usage": {"input_tokens": 20, "output_tokens": 5, "total_tokens": 25}
        })
    }

    #[test]
    fn a_tool_call_parses_with_text_call_and_usage() {
        let r = parse(w(), 200, &tool_call()).unwrap();
        assert_eq!(r.text, "Checking.");
        assert_eq!(r.calls, [ToolCall { id: "call_12345xyz".into(), name: "get_weather".into(), args: json!({"location": "Paris, France"}) }]);
        assert_eq!((r.tokens, r.refused), (Some(150), false));
    }

    #[test]
    fn arguments_that_are_not_json_become_null() {
        let mut b = tool_call();
        b["output"][2]["arguments"] = json!("{oops");
        assert_eq!(parse(w(), 200, &b).unwrap().calls[0].args, Value::Null);
    }

    #[test]
    fn a_plain_answer_has_text_and_no_calls() {
        let r = parse(w(), 200, &plain()).unwrap();
        assert_eq!((r.text.as_str(), r.calls.len(), r.tokens, r.refused), ("Sunny.", 0, Some(25), false));
    }

    #[test]
    fn a_refusal_part_or_a_content_filter_is_a_refusal_without_text() {
        let r = parse(w(), 200, &refusal()).unwrap();
        assert_eq!((r.refused, r.text.as_str(), r.calls.len()), (true, "", 0));
        let mut filtered = plain();
        filtered["status"] = json!("incomplete");
        filtered["incomplete_details"] = json!({"reason": "content_filter"});
        assert!(parse(w(), 200, &filtered).unwrap().refused);
    }

    #[test]
    fn failures_map_to_codes_and_an_unfinished_reply_is_one() {
        let codes = |status, body: Value| parse(w(), status, &body).err().map(WireFailure::code);
        let err = json!({"error": {"message": "leaky-body-text", "type": "invalid_request_error", "code": "invalid_api_key"}});
        assert_eq!(codes(401, err.clone()), Some("authentication_failed"));
        assert_eq!(codes(403, err.clone()), Some("authentication_failed"));
        assert_eq!(codes(429, err.clone()), Some("rate_limited"));
        assert_eq!(codes(500, err.clone()), Some("provider_error"));
        assert_eq!(codes(503, err), Some("provider_error"));
        let mut cut = plain();
        cut["status"] = json!("incomplete");
        cut["incomplete_details"] = json!({"reason": "max_output_tokens"});
        assert_eq!(codes(200, cut), Some("provider_error"));
        let mut failed = plain();
        failed["status"] = json!("failed");
        assert_eq!(codes(200, failed), Some("provider_error"));
    }

    #[test]
    fn the_request_is_stateless_and_carries_the_key_only_in_a_header() {
        let r = w().request("https://api.openai.com", &key(SENTINEL), "model-x", "be brief", &[json!({"role": "user", "content": "hi"})], &[weather()]).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str()), ("POST", "https://api.openai.com/v1/responses"));
        assert_key_only_in_header(&r, "authorization", &format!("Bearer {SENTINEL}"));
        let b = body_of(&r);
        assert_eq!((b["model"].as_str(), b["instructions"].as_str(), b["store"].as_bool()), (Some("model-x"), Some("be brief"), Some(false)));
        assert_eq!(b["include"], json!(["reasoning.encrypted_content"]));
        assert_eq!(b["input"], json!([{"role": "user", "content": "hi"}]));
        // strict is explicit: left out, Responses tries strict mode and the optional fields would not fit.
        assert_eq!(b["tools"], json!([{"type": "function", "name": "get_weather", "description": weather().description, "parameters": weather().schema, "strict": false}]));
    }

    #[test]
    fn the_history_replays_every_output_item_then_the_results() {
        let reply = parse(w(), 200, &tool_call()).unwrap();
        let mut h = Vec::new();
        w().push_user(&mut h, "what is the weather");
        w().push_assistant(&mut h, &reply);
        w().push_results(&mut h, &[call_result("call_12345xyz", "get_weather", "15 degrees")]);
        let mut want = vec![json!({"role": "user", "content": "what is the weather"})];
        // The reasoning item, with its encrypted content, goes back with the call.
        want.extend(tool_call()["output"].as_array().unwrap().iter().cloned());
        want.push(json!({"type": "function_call_output", "call_id": "call_12345xyz", "output": "15 degrees"}));
        assert_eq!(h, want);
    }

    // The fields on developers.openai.com/api/reference/resources/models/methods/list.
    #[test]
    fn the_model_list_parses_with_a_created_time() {
        let body = json!({"object": "list", "data": [{"id": "model-id-0", "object": "model", "created": 1686935002, "owned_by": "organization-owner"}]});
        assert_eq!(parse_models(w(), 200, &body), [ModelInfo { id: "model-id-0".into(), created: Some(1_686_935_002), methods: vec![] }]);
        assert_eq!(w().parse_models(429, b"{}").err(), Some(WireFailure::RateLimited));
        let r = w().models_request("https://api.openai.com", &key(SENTINEL)).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str()), ("GET", "https://api.openai.com/v1/models"));
        assert_key_only_in_header(&r, "authorization", &format!("Bearer {SENTINEL}"));
    }
}

// ---- Gemini (generateContent) ---------------------------------------------------

mod gemini {
    use super::*;

    fn w() -> &'static dyn Wire {
        wire(Provider::Gemini)
    }

    // Assembled from the field lists in aistudio.google.com/api-reference/generate-content (Part:
    // text, thought, thoughtSignature, functionCall {name, id, args}; usageMetadata fields) and
    // docs/thought-signatures (the signature sits on the first functionCall part only). Ids,
    // signatures and numbers are invented. The second call has no id, as older models send.
    fn tool_call() -> Value {
        json!({
            "candidates": [{"content": {"role": "model", "parts": [
                {"text": "weighing it up", "thought": true},
                {"text": "Checking."},
                {"functionCall": {"id": "call-fake-0001", "name": "get_current_temperature", "args": {"location": "London"}}, "thoughtSignature": "fake-signature-0000"},
                {"functionCall": {"name": "get_current_temperature", "args": {"location": "Paris"}}}
            ]}, "finishReason": "STOP", "index": 0}],
            "usageMetadata": {"promptTokenCount": 100, "candidatesTokenCount": 50, "totalTokenCount": 160, "thoughtsTokenCount": 10}
        })
    }

    fn plain() -> Value {
        json!({
            "candidates": [{"content": {"role": "model", "parts": [{"text": "Rainy."}]}, "finishReason": "STOP"}],
            "usageMetadata": {"promptTokenCount": 20, "candidatesTokenCount": 5, "totalTokenCount": 25}
        })
    }

    // promptFeedback.blockReason and the SAFETY finish reason are values on the reference page.
    fn blocked() -> Value {
        json!({"promptFeedback": {"blockReason": "SAFETY", "safetyRatings": []}, "usageMetadata": {"promptTokenCount": 10, "totalTokenCount": 10}})
    }

    #[test]
    fn a_tool_call_parses_without_thoughts_and_with_the_total_usage() {
        let r = parse(w(), 200, &tool_call()).unwrap();
        assert_eq!(r.text, "Checking.");
        assert_eq!(
            r.calls,
            [
                ToolCall { id: "call-fake-0001".into(), name: "get_current_temperature".into(), args: json!({"location": "London"}) },
                ToolCall { id: "".into(), name: "get_current_temperature".into(), args: json!({"location": "Paris"}) },
            ]
        );
        assert_eq!((r.tokens, r.refused), (Some(160), false));
    }

    #[test]
    fn a_plain_answer_has_text_and_no_calls() {
        let r = parse(w(), 200, &plain()).unwrap();
        assert_eq!((r.text.as_str(), r.calls.len(), r.tokens, r.refused), ("Rainy.", 0, Some(25), false));
    }

    #[test]
    fn a_blocked_prompt_or_a_safety_stop_is_a_refusal() {
        let r = parse(w(), 200, &blocked()).unwrap();
        assert_eq!((r.refused, r.text.as_str(), r.calls.len(), r.tokens), (true, "", 0, Some(10)));
        let mut stopped = plain();
        stopped["candidates"][0] = json!({"finishReason": "SAFETY"});
        assert!(parse(w(), 200, &stopped).unwrap().refused);
        stopped["candidates"][0] = json!({"finishReason": "PROHIBITED_CONTENT"});
        assert!(parse(w(), 200, &stopped).unwrap().refused);
    }

    #[test]
    fn failures_map_to_codes_and_a_broken_stop_is_one() {
        let codes = |status, body: Value| parse(w(), status, &body).err().map(WireFailure::code);
        let err = |code: u16, status: &str, reason: Option<&str>| {
            let details = reason.map(|r| json!([{"@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": r}])).unwrap_or(json!([]));
            json!({"error": {"code": code, "message": "leaky-body-text", "status": status, "details": details}})
        };
        assert_eq!(codes(401, err(401, "UNAUTHENTICATED", None)), Some("authentication_failed"));
        assert_eq!(codes(403, err(403, "PERMISSION_DENIED", None)), Some("authentication_failed"));
        assert_eq!(codes(429, err(429, "RESOURCE_EXHAUSTED", None)), Some("rate_limited"));
        assert_eq!(codes(503, err(503, "UNAVAILABLE", None)), Some("provider_error"));
        // An invalid key comes back as a 400 (forum reports; no Google page says so).
        assert_eq!(codes(400, err(400, "INVALID_ARGUMENT", Some("API_KEY_INVALID"))), Some("authentication_failed"));
        assert_eq!(codes(400, err(400, "INVALID_ARGUMENT", None)), Some("provider_error"));
        for reason in ["MAX_TOKENS", "MALFORMED_FUNCTION_CALL", "MISSING_THOUGHT_SIGNATURE", "OTHER"] {
            let mut b = plain();
            b["candidates"][0]["finishReason"] = json!(reason);
            assert_eq!(codes(200, b), Some("provider_error"), "{reason}");
        }
        assert_eq!(codes(200, json!({"usageMetadata": {}})), Some("provider_error"), "no candidates and no block is not an answer");
    }

    #[test]
    fn the_request_carries_the_key_only_in_a_header() {
        let r = w().request("https://generativelanguage.googleapis.com", &key(SENTINEL), "model-x", "be brief", &[json!({"role": "user", "parts": [{"text": "hi"}]})], &[weather()]).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str()), ("POST", "https://generativelanguage.googleapis.com/v1beta/models/model-x:generateContent"));
        assert_key_only_in_header(&r, "x-goog-api-key", SENTINEL);
        let b = body_of(&r);
        assert_eq!(b["systemInstruction"], json!({"parts": [{"text": "be brief"}]}));
        assert_eq!(b["contents"], json!([{"role": "user", "parts": [{"text": "hi"}]}]));
        assert_eq!(b["tools"][0]["functionDeclarations"][0]["name"], "get_weather");
    }

    /// `streamGenerateContent?alt=sse` with the key in `x-goog-api-key`, which a keyed probe observed to answer 200
    /// `text/event-stream` (docs/TODO.md T49). The body is the plain request's, byte for byte.
    #[test]
    fn the_stream_request_is_the_plain_one_with_the_stream_url_and_the_key_still_only_in_the_header() {
        let history = [json!({"role": "user", "parts": [{"text": "hi"}]})];
        let plain = w().request("https://generativelanguage.googleapis.com", &key(SENTINEL), "model-x", "be brief", &history, &[weather()]).unwrap();
        let stream = w().stream_request("https://generativelanguage.googleapis.com", &key(SENTINEL), "model-x", "be brief", &history, &[weather()]).unwrap();
        assert_eq!((stream.method.as_str(), stream.url.as_str()), ("POST", "https://generativelanguage.googleapis.com/v1beta/models/model-x:streamGenerateContent?alt=sse"));
        assert_key_only_in_header(&stream, "x-goog-api-key", SENTINEL);
        assert_eq!(stream.body, plain.body);
        assert_eq!(stream.headers, plain.headers);
        // The same checks as a plain request: a model id is one path segment, and a base with a query is refused.
        assert_eq!(w().stream_request("https://h.example", &key(SENTINEL), "a/b", "", &[], &[]).err(), Some(WireFailure::NoModel));
        assert!(w().stream_request("https://h.example?x=1", &key(SENTINEL), "model-x", "", &[], &[]).is_err());
        assert!(w().stream_request("http://example.com", &key(SENTINEL), "model-x", "", &[], &[]).is_err(), "a key does not go out in the clear");
    }

    #[test]
    fn a_model_id_is_a_path_segment_and_nothing_else() {
        let url = |m: &str| w().request("https://h.example", &key(SENTINEL), m, "", &[], &[]).map(|r| r.url);
        // models.list names models "models/<id>"; the prefix is not doubled.
        assert_eq!(url("models/model-x").unwrap(), "https://h.example/v1beta/models/model-x:generateContent");
        for bad in ["", "../x", "a/b", "a?b=c", "a#b", "a b", "a:b", "models/"] {
            assert_eq!(url(bad).err(), Some(WireFailure::NoModel), "{bad:?}");
        }
    }

    fn declared(schema: Value) -> Value {
        let tool = ToolDef { name: "t".into(), description: "d".into(), schema };
        let r = w().request("https://h.example", &key(SENTINEL), "m", "", &[], &[tool]).unwrap();
        body_of(&r)["tools"][0]["functionDeclarations"][0].clone()
    }

    #[test]
    fn the_schema_is_cut_to_what_gemini_accepts() {
        let d = declared(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema", "type": "object", "additionalProperties": false,
            "properties": {
                "asset_id": {"type": "string", "maxLength": 512, "additionalProperties": false},
                "default": {"type": "string", "description": "a property that shares a keyword's name"},
                "kind": {"type": "string", "enum": ["a", "b"], "const": "a"},
                "maybe": {"type": ["string", "null"]},
                "list": {"type": "array", "maxItems": 3, "items": {"type": "object", "properties": {"x": {"type": "integer", "exclusiveMinimum": 0}}, "required": ["x"], "$ref": "#/nowhere"}},
                "either": {"oneOf": [{"type": "string"}, {"type": "integer"}]}
            },
            "required": ["asset_id"]
        }));
        assert_eq!(
            d["parameters"],
            json!({
                "type": "object",
                "properties": {
                    "asset_id": {"type": "string", "maxLength": 512},
                    "default": {"type": "string", "description": "a property that shares a keyword's name"},
                    "kind": {"type": "string", "enum": ["a", "b"]},
                    "maybe": {"type": "string", "nullable": true},
                    "list": {"type": "array", "maxItems": 3, "items": {"type": "object", "properties": {"x": {"type": "integer"}}, "required": ["x"]}},
                    "either": {"anyOf": [{"type": "string"}, {"type": "integer"}]}
                },
                "required": ["asset_id"]
            })
        );
    }

    #[test]
    fn the_answer_schema_goes_through_whole_and_a_tool_without_parameters_declares_none() {
        let answer: Value = serde_json::from_str(ANSWER_SCHEMA).unwrap();
        assert_eq!(declared(answer.clone())["parameters"], answer);
        for empty in [json!({"type": "object"}), json!({"type": "object", "properties": {}, "additionalProperties": false})] {
            assert!(declared(empty).get("parameters").is_none());
        }
    }

    #[test]
    fn the_history_replays_the_model_content_then_the_results_in_one_turn() {
        let reply = parse(w(), 200, &tool_call()).unwrap();
        let mut h = Vec::new();
        w().push_user(&mut h, "what is the weather");
        w().push_assistant(&mut h, &reply);
        let mut failed = call_result("", "get_current_temperature", "no such city");
        failed.is_error = true;
        w().push_results(&mut h, &[call_result("call-fake-0001", "get_current_temperature", "11 degrees"), failed]);
        assert_eq!(
            h,
            [
                json!({"role": "user", "parts": [{"text": "what is the weather"}]}),
                // The thought part and the signature on the first call go back unchanged.
                tool_call()["candidates"][0]["content"].clone(),
                json!({"role": "user", "parts": [
                    {"functionResponse": {"name": "get_current_temperature", "id": "call-fake-0001", "response": {"output": "11 degrees"}}},
                    {"functionResponse": {"name": "get_current_temperature", "response": {"error": "no such city"}}}
                ]}),
            ]
        );
    }

    // The shape on aistudio.google.com/api-reference/models/list-models.
    #[test]
    fn the_model_list_drops_the_models_prefix_and_keeps_the_methods() {
        let body = json!({"models": [
            {"name": "models/gemini-example-flash", "baseModelId": "gemini-example-flash", "version": "1", "displayName": "Example Flash", "supportedGenerationMethods": ["generateContent", "countTokens"]},
            {"name": "models/embedding-example", "supportedGenerationMethods": ["embedContent"]}
        ], "nextPageToken": "t"});
        assert_eq!(
            parse_models(w(), 200, &body),
            [
                ModelInfo { id: "gemini-example-flash".into(), created: None, methods: vec!["generateContent".into(), "countTokens".into()] },
                ModelInfo { id: "embedding-example".into(), created: None, methods: vec!["embedContent".into()] },
            ]
        );
        assert_eq!(w().parse_models(403, b"{}").err(), Some(WireFailure::AuthenticationFailed));
        let r = w().models_request("https://h.example", &key(SENTINEL)).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str()), ("GET", "https://h.example/v1beta/models?pageSize=1000"));
        assert_key_only_in_header(&r, "x-goog-api-key", SENTINEL);
    }
}

// ---- the three together -----------------------------------------------------------

#[test]
fn an_earlier_answer_goes_back_as_plain_assistant_text_in_each_providers_shape() {
    // OpenAI: developers.openai.com/api/docs/guides/conversation-state (read 2026-11-30) writes a prior
    // turn by hand as {"role": "assistant", "content": "<string>"}; the reference's EasyInputMessage
    // takes a string, and its array form lists input_text/input_image/input_file, not output_text.
    let want = [
        (Provider::Anthropic, json!([{"role": "user", "content": "q1"}, {"role": "assistant", "content": "a1"}])),
        (Provider::OpenAi, json!([{"role": "user", "content": "q1"}, {"role": "assistant", "content": "a1"}])),
        (Provider::Gemini, json!([{"role": "user", "parts": [{"text": "q1"}]}, {"role": "model", "parts": [{"text": "a1"}]}])),
    ];
    for (p, expected) in want {
        let mut h = Vec::new();
        wire(p).push_user(&mut h, "q1");
        wire(p).push_assistant_text(&mut h, "a1");
        assert_eq!(Value::Array(h), expected, "{p:?}");
    }
}


/// Anthropic and OpenAI have no stream assembler in this phase: they are asked the plain request, and never stream.
#[test]
fn a_provider_with_no_assembler_gets_the_plain_request_and_does_not_stream() {
    for (p, base) in [(Provider::Anthropic, "https://api.anthropic.com"), (Provider::OpenAi, "https://api.openai.com")] {
        let w = wire(p);
        assert!(w.assembler().is_none() && !w.streams(), "{p:?}");
        let (plain, stream) = (w.request(base, &key(SENTINEL), "m", "s", &[], &[]).unwrap(), w.stream_request(base, &key(SENTINEL), "m", "s", &[], &[]).unwrap());
        assert_eq!((plain.url, plain.body), (stream.url, stream.body), "{p:?}");
    }
}

#[test]
fn every_provider_has_a_wire_on_its_public_origin() {
    let origins: Vec<&str> = Provider::ALL.iter().map(|p| wire(*p).origin()).collect();
    assert_eq!(origins, ["https://api.anthropic.com", "https://api.openai.com", "https://generativelanguage.googleapis.com"]);
}

#[test]
fn a_key_goes_to_https_or_to_loopback_and_nowhere_else() {
    for p in Provider::ALL {
        let go = |base: &str| wire(p).request(base, &key(SENTINEL), "m", "", &[], &[]).map(|r| r.url);
        assert!(go("http://127.0.0.1:8080/").unwrap().starts_with("http://127.0.0.1:8080/v"), "{p:?} trims the slash");
        assert!(go("http://localhost:1").is_ok() && go("http://[::1]:1").is_ok() && go("https://example.com").is_ok());
        for bad in ["http://example.com", "http://127.0.0.1.example.com", "ftp://127.0.0.1", "http://u:p@127.0.0.1", "https://example.com?x=1", "not a url", ""] {
            assert_eq!(go(bad).err(), Some(WireFailure::ProviderError), "{p:?} {bad:?}");
        }
        assert_eq!(wire(p).models_request("http://example.com", &key(SENTINEL)).err(), Some(WireFailure::ProviderError));
    }
}

#[test]
fn the_mock_override_takes_a_loopback_http_origin_with_a_port_and_nothing_else() {
    use tauri_app_lib::agent::wire::loopback_origin;
    for (given, kept) in [
        ("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
        ("http://127.0.0.1:8080/", "http://127.0.0.1:8080"),
        ("http://localhost:9", "http://localhost:9"),
    ] {
        assert_eq!(loopback_origin(given).as_deref(), Some(kept), "{given}");
    }
    // A real provider's origin, another host, a lookalike, no port, a path, credentials: all ignored.
    for bad in [
        "https://api.anthropic.com",
        "https://127.0.0.1:8080",
        "https://evil.example",
        "http://evil.example:80",
        "http://127.0.0.1.evil.example:80",
        "http://127.0.0.1",
        "http://[::1]:8080",
        "http://0.0.0.0:8080",
        "http://127.0.0.1:8080/v1",
        "http://127.0.0.1:8080?x=1",
        "http://u:p@127.0.0.1:8080",
        "ftp://127.0.0.1:8080",
        "127.0.0.1:8080",
        "",
    ] {
        assert_eq!(loopback_origin(bad), None, "{bad:?}");
    }
}

#[test]
fn every_request_caps_what_one_reply_may_generate() {
    // One reply may not run past the run's own token cap by more than this; each provider names the limit its own way.
    let history = [json!({"role": "user", "content": "hi"})];
    // Each provider's own value: the two that count reasoning against the cap get room for it.
    for (p, at, cap) in [
        (Provider::Anthropic, "/max_tokens", 16_000),
        (Provider::OpenAi, "/max_output_tokens", 32_000),
        (Provider::Gemini, "/generationConfig/maxOutputTokens", 32_000),
    ] {
        let r = wire(p).request("http://127.0.0.1:1", &key(SENTINEL), "m", "", &history, &[]).unwrap();
        let body: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(body.pointer(at), Some(&json!(cap)), "{p:?}: {body}");
    }
    // A reply the cap cut short is not an answer, whichever way the provider says so.
    let cut = |p: Provider, body: Value| wire(p).parse(200, body.to_string().as_bytes()).err();
    assert_eq!(cut(Provider::OpenAi, json!({"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}, "output": []})), Some(WireFailure::ProviderError));
    let gemini = json!({"candidates": [{"content": {"role": "model", "parts": [{"text": "half"}]}, "finishReason": "MAX_TOKENS"}]});
    assert_eq!(cut(Provider::Gemini, gemini), Some(WireFailure::ProviderError));
}

#[test]
fn a_key_that_cannot_be_a_header_is_an_authentication_failure_that_does_not_name_it() {
    for p in Provider::ALL {
        let r = wire(p).request("https://example.com", &key("bad\nkey"), "m", "", &[], &[]);
        assert_eq!(r.err(), Some(WireFailure::AuthenticationFailed));
    }
}

#[test]
fn a_tool_result_is_cut_to_the_cap_in_characters() {
    // 'é' is two bytes: a cut by bytes would land inside one.
    let exact = "é".repeat(MAX_RESULT_CHARS);
    let over = "é".repeat(MAX_RESULT_CHARS + 1);
    for p in Provider::ALL {
        let pushed = |text: &str| {
            let mut h = Vec::new();
            wire(p).push_results(&mut h, &[call_result("c", "n", text)]);
            Value::Array(h)
        };
        let a = pushed(&exact);
        assert_eq!(longest_string(&a), MAX_RESULT_CHARS, "{p:?}");
        assert!(!a.to_string().contains("[truncated]"), "{p:?} cut a result that fit");
        let b = pushed(&over);
        assert_eq!(longest_string(&b), MAX_RESULT_CHARS, "{p:?}");
        assert!(b.to_string().contains("[truncated]"), "{p:?} gave no sign it cut");
    }
}

#[test]
fn failures_are_fixed_codes() {
    let all = [WireFailure::AuthenticationFailed, WireFailure::RateLimited, WireFailure::ProviderError, WireFailure::NoModel];
    let codes: Vec<&str> = all.iter().map(|f| f.code()).collect();
    assert_eq!(codes, ["authentication_failed", "rate_limited", "provider_error", "no_model"]);
}

/// A listener that answers its first request with `reply` and reports what it read.
fn serve_once(reply: String) -> (u16, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = s.read(&mut buf).unwrap();
        s.write_all(reply.as_bytes()).unwrap();
        String::from_utf8_lossy(&buf[..n]).into_owned()
    });
    (port, t)
}

#[tokio::test]
async fn redirects_are_not_followed() {
    // B is where the redirect points. It must never be asked.
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    other.set_nonblocking(true).unwrap();
    let b = other.local_addr().unwrap().port();
    let (a, seen) = serve_once(format!("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{b}/stolen\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"));

    // One wire is enough: the client is the same for all three, and each wire's key header is sensitive (above).
    let req = wire(Provider::Anthropic).models_request(&format!("http://127.0.0.1:{a}"), &key(SENTINEL)).unwrap();
    let client = http_client(Duration::from_secs(5)).unwrap();
    let res = client.get(&req.url).headers(req.headers).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 302, "the redirect is the answer");
    assert!(seen.join().unwrap().to_lowercase().contains(&format!("x-api-key: {SENTINEL}")), "the first hop did get the key");
    assert!(other.accept().is_err(), "the second origin was contacted");
}
