//! Anthropic Messages. Read 2026-11-30:
//! - platform.claude.com/docs/en/api/messages: body `model`, `max_tokens` (required),
//!   `system`, `messages`, `tools`; a tool is `name`, `description`, `input_schema`.
//! - .../api/versioning: "you must send an `anthropic-version` request header";
//!   `2026-10-21` is the latest. .../api/migration-2026-10-21: the Claude API accepts a
//!   key as `x-api-key` or as `Authorization: Bearer`; `x-api-key` is used here.
//! - .../agents-and-tools/tool-use/handle-tool-calls: the reply has `tool_use` blocks
//!   (`id`, `name`, `input`); add the response `content` unchanged as an assistant
//!   message, then one user message with a `tool_result` block per call
//!   (`tool_use_id`, `content`, `is_error`), `tool_result` blocks first.
//! - .../build-with-claude/handling-stop-reasons and .../refusals-and-fallback:
//!   `stop_reason` is `end_turn`, `max_tokens`, `stop_sequence`, `tool_use`,
//!   `pause_turn`, `refusal`, `model_context_window_exceeded`; a refusal is an HTTP 200
//!   with empty `content`. Newer models think by default, so the thinking blocks in
//!   `content` must go back with the tool results; the whole `content` is replayed.
//! - .../api/errors: 401 authentication, 403 permission, 429 rate limit, 529 overloaded.
//! - .../api/models-list: `GET /v1/models`, `limit` 1 to 1000 (default 20), `data[]` of
//!   `id` and `created_at` (RFC 3339, "may be set to an epoch value if the release date
//!   is unknown").
//!
//! Forced tool use (`tool_choice` any or tool) is not sent: newer models refuse it.

use serde_json::{json, Map, Value};

use super::*;

pub struct Anthropic;

const VERSION: &str = "2026-10-21";
/// Required by the API. Thinking counts against it, so it is generous; the run's own
/// token cap is what bounds spend. Below the size at which the API wants streaming.
const MAX_TOKENS: u64 = 16_000;

fn auth(key: &SecretKey) -> Result<HeaderMap, WireFailure> {
    headers("x-api-key", key.expose().to_string(), &[("anthropic-version", VERSION)])
}

impl Wire for Anthropic {
    fn origin(&self) -> &'static str {
        "https://api.anthropic.com"
    }

    fn request(&self, base_url: &str, key: &SecretKey, model: &str, system: &str, history: &[Value], tools: &[ToolDef]) -> Result<Request, WireFailure> {
        let url = endpoint(base_url, "/v1/messages")?;
        let mut body = json!({"model": model, "max_tokens": MAX_TOKENS, "system": system, "messages": history});
        if !tools.is_empty() {
            let defs: Vec<Value> = tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect();
            body["tools"] = Value::Array(defs);
        }
        Ok(post(url, auth(key)?, &body))
    }

    fn parse(&self, status: u16, body: &[u8]) -> Result<Reply, WireFailure> {
        let v = ok_json(status, body)?;
        let content = v.get("content").and_then(Value::as_array).ok_or(WireFailure::ProviderError)?;
        // A cut or paused reply is not an answer, and a cut tool call may be half an input.
        let stop = v.get("stop_reason").and_then(Value::as_str).unwrap_or("");
        if matches!(stop, "max_tokens" | "pause_turn" | "model_context_window_exceeded") {
            return Err(WireFailure::ProviderError);
        }
        let (mut text, mut calls) = (String::new(), Vec::new());
        for block in content {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => text.push_str(block.get("text").and_then(Value::as_str).unwrap_or("")),
                Some("tool_use") => calls.push(ToolCall {
                    id: str_of(block, "id"),
                    name: str_of(block, "name"),
                    args: block.get("input").cloned().unwrap_or_else(|| json!({})),
                }),
                _ => {}
            }
        }
        // Cache fields are summed too; Hanger sends no cache control, so they are zero or absent.
        let tokens = sum_tokens(v.get("usage"), &["input_tokens", "output_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]);
        let turn = vec![json!({"role": "assistant", "content": content})];
        Ok(Reply { text, calls, tokens, refused: stop == "refusal", turn })
    }

    fn push_user(&self, history: &mut Vec<Value>, text: &str) {
        history.push(json!({"role": "user", "content": text}));
    }

    fn push_assistant(&self, history: &mut Vec<Value>, reply: &Reply) {
        history.extend(reply.turn.iter().cloned());
    }

    fn push_results(&self, history: &mut Vec<Value>, results: &[ToolResult]) {
        let blocks: Vec<Value> = results
            .iter()
            .map(|r| {
                let mut b = Map::new();
                b.insert("type".into(), json!("tool_result"));
                b.insert("tool_use_id".into(), json!(r.id));
                b.insert("content".into(), json!(cap_result(&r.text)));
                if r.is_error {
                    b.insert("is_error".into(), json!(true));
                }
                Value::Object(b)
            })
            .collect();
        history.push(json!({"role": "user", "content": blocks}));
    }

    fn models_request(&self, base_url: &str, key: &SecretKey) -> Result<Request, WireFailure> {
        Ok(get(endpoint(base_url, "/v1/models?limit=1000")?, auth(key)?))
    }

    fn parse_models(&self, status: u16, body: &[u8]) -> Result<Vec<ModelInfo>, WireFailure> {
        let v = ok_json(status, body)?;
        let data = v.get("data").and_then(Value::as_array).ok_or(WireFailure::ProviderError)?;
        Ok(data
            .iter()
            .filter_map(|m| {
                let created = m.get("created_at").and_then(Value::as_str).and_then(epoch_of_utc);
                Some(ModelInfo { id: m.get("id")?.as_str()?.to_string(), created, methods: Vec::new() })
            })
            .collect())
    }
}
