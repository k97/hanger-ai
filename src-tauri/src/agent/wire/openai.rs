//! OpenAI Responses (`POST /v1/responses`). Read 2026-11-30:
//! - developers.openai.com/api/docs/guides/function-calling (Responses only): a function
//!   tool is `type`, `name`, `description`, `parameters`, `strict`; a call is an output item
//!   `type: function_call` with `call_id`, `name`, `arguments` (a JSON string); the result goes
//!   back as an input item `type: function_call_output` with the same `call_id` and an
//!   `output` string, after the model's own output items. "Any reasoning items returned in
//!   model responses with tool calls must also be passed back with tool call outputs."
//! - .../guides/migrate-to-responses: "While Chat Completions remains supported, Responses
//!   is recommended for all new projects." Responses are stored by default and `store: false`
//!   turns that off; then "Preserve and replay every returned reasoning item", each of which
//!   carries `encrypted_content`. Omitting `strict` "attempts strict mode", so it is set
//!   explicitly here: Hanger's tool schemas have optional fields, which strict mode forbids.
//! - .../api/reference/resources/responses/methods/create: `instructions`, `input` (a string
//!   or items), `include: ["reasoning.encrypted_content"]`, response `status` (completed,
//!   failed, in_progress, cancelled, queued, incomplete), `usage` (input_tokens,
//!   output_tokens, total_tokens), message content parts `output_text` and `refusal`
//!   (guides/structured-outputs: a field `refusal`). `incomplete_details.reason` is
//!   max_output_tokens or content_filter (a search result, not the page itself).
//! - .../api/docs/guides/error-codes: 401 invalid authentication, 403 unsupported region,
//!   429 rate limit or quota, 500 and 503 server side.
//! - .../api/reference/resources/models/methods/list: `GET /v1/models`, `data[]` of `id`,
//!   `created`.
//!
//! `store` is false: Hanger's tool results name a person's files and servers, and the
//! provider need not keep them. The cost is that every output item is replayed inline.

use serde_json::{json, Value};

use super::*;

pub struct OpenAi;

fn auth(key: &SecretKey) -> Result<HeaderMap, WireFailure> {
    headers("authorization", format!("Bearer {}", key.expose()), &[])
}

impl Wire for OpenAi {
    fn origin(&self) -> &'static str {
        "https://api.openai.com"
    }

    fn request(&self, base_url: &str, key: &SecretKey, model: &str, system: &str, history: &[Value], tools: &[ToolDef]) -> Result<Request, WireFailure> {
        // `max_output_tokens` counts reasoning tokens too, and a reply that hits it is
        // `status: "incomplete"` (developers.openai.com/api/docs/guides/reasoning, read 2026-11-30).
        let url = endpoint(base_url, "/v1/responses")?;
        let mut body = json!({"model": model, "instructions": system, "input": history, "store": false, "include": ["reasoning.encrypted_content"], "max_output_tokens": OPENAI_MAX_OUTPUT_TOKENS});
        if !tools.is_empty() {
            let defs: Vec<Value> = tools
                .iter()
                .map(|t| json!({"type": "function", "name": t.name, "description": t.description, "parameters": t.schema, "strict": false}))
                .collect();
            body["tools"] = Value::Array(defs);
        }
        Ok(post(url, auth(key)?, &body))
    }

    fn parse(&self, status: u16, body: &[u8]) -> Result<Reply, WireFailure> {
        let v = ok_json(status, body)?;
        let mut refused = false;
        match v.get("status").and_then(Value::as_str).unwrap_or("completed") {
            "completed" => {}
            "incomplete" if v.pointer("/incomplete_details/reason").and_then(Value::as_str) == Some("content_filter") => refused = true,
            _ => return Err(WireFailure::ProviderError),
        }
        let output = v.get("output").and_then(Value::as_array).ok_or(WireFailure::ProviderError)?;
        let (mut text, mut calls) = (String::new(), Vec::new());
        for item in output {
            match item.get("type").and_then(Value::as_str) {
                Some("message") => {
                    for part in item.get("content").and_then(Value::as_array).into_iter().flatten() {
                        match part.get("type").and_then(Value::as_str) {
                            Some("output_text") => text.push_str(part.get("text").and_then(Value::as_str).unwrap_or("")),
                            Some("refusal") => refused = true,
                            _ => {}
                        }
                    }
                }
                Some("function_call") => calls.push(ToolCall {
                    id: str_of(item, "call_id"),
                    name: str_of(item, "name"),
                    args: item.get("arguments").and_then(Value::as_str).and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null),
                }),
                _ => {}
            }
        }
        let usage = v.get("usage");
        let tokens = sum_tokens(usage, &["total_tokens"]).or_else(|| sum_tokens(usage, &["input_tokens", "output_tokens"]));
        Ok(Reply { text, calls, tokens, refused, turn: output.clone() })
    }

    fn push_user(&self, history: &mut Vec<Value>, text: &str) {
        history.push(json!({"role": "user", "content": text}));
    }

    fn push_assistant(&self, history: &mut Vec<Value>, reply: &Reply) {
        history.extend(reply.turn.iter().cloned());
    }

    // A plain string, as the conversation-state guide writes a prior turn (EasyInputMessage takes one).
    fn push_assistant_text(&self, history: &mut Vec<Value>, text: &str) {
        history.push(json!({"role": "assistant", "content": text}));
    }

    fn push_results(&self, history: &mut Vec<Value>, results: &[ToolResult]) {
        history.extend(results.iter().map(|r| json!({"type": "function_call_output", "call_id": r.id, "output": cap_result(&r.text)})));
    }

    fn models_request(&self, base_url: &str, key: &SecretKey) -> Result<Request, WireFailure> {
        Ok(get(endpoint(base_url, "/v1/models")?, auth(key)?))
    }

    fn parse_models(&self, status: u16, body: &[u8]) -> Result<Vec<ModelInfo>, WireFailure> {
        let v = ok_json(status, body)?;
        let data = v.get("data").and_then(Value::as_array).ok_or(WireFailure::ProviderError)?;
        Ok(data
            .iter()
            .filter_map(|m| Some(ModelInfo { id: m.get("id")?.as_str()?.to_string(), created: m.get("created").and_then(Value::as_i64), methods: Vec::new() }))
            .collect())
    }
}
