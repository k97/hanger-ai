//! Gemini `generateContent` (`POST /v1beta/models/{model}:generateContent`). Read 2026-11-30:
//! - aistudio.google.com/llms.txt: generateContent is under "legacy"; the Interactions API is
//!   "the default". docs/migrate-to-interactions.md: "generateContent remains fully supported";
//!   docs/deprecations.md lists no sunset for it. The rulings name generateContent, so it stays.
//! - docs/function-calling.md?generate-content=true: tools are `functionDeclarations`; "Always
//!   include the exact `id` from the `function_call` in your `function_response`"; the key goes
//!   in `x-goog-api-key`. docs/thought-signatures.md?generate-content=true: the signature sits
//!   on the first `functionCall` part, "You must return this signature in the exact part where
//!   it was received", and "Failure to include signatures will result in a 400 error". The model
//!   content is therefore replayed whole.
//! - api-reference/generate-content (and its generate-content.md): Part has `text`, `thought`,
//!   `thoughtSignature`, `functionCall` {name, id, args}, `functionResponse` {name, id,
//!   response, parts}; `response` is a JSON object and "the response can have an "error" key";
//!   `finishReason` values; `promptFeedback.blockReason` ("the prompt was blocked and no
//!   candidates are returned"); `usageMetadata` (promptTokenCount, candidatesTokenCount,
//!   totalTokenCount = "prompt + tool-use prompt + thoughts + response candidates").
//!   The `Schema` object is "a select subset of an OpenAPI 3.0 schema object"; its fields are
//!   listed there and `SCHEMA_FIELDS` below is that list. No page names the rejected keywords,
//!   so the schema is cut to the listed fields rather than by a list of the unwanted.
//! - api-reference/models/list-models.md: `GET /v1beta/models`, `pageSize` up to 1000,
//!   `models[]` of `name` ("models/{model}"), `supportedGenerationMethods`.
//! - Troubleshooting lists 403 PERMISSION_DENIED, 429 RESOURCE_EXHAUSTED, 503 UNAVAILABLE.
//!   An invalid key is reported by users as 400 with `error.details[].reason` of
//!   `API_KEY_INVALID` (discuss.ai.google.dev threads; no Google page says so). The reason is
//!   read to pick a code and is not kept.

use serde_json::{json, Map, Value};

use super::*;

pub struct Gemini;

/// The fields of the documented `Schema` object. Anything else (`additionalProperties`,
/// `$schema`, `$ref`, `const`, `oneOf`, `exclusive*`) is dropped from a tool schema.
const SCHEMA_FIELDS: [&str; 22] = [
    "type", "format", "title", "description", "nullable", "enum", "maxItems", "minItems", "properties", "required", "minProperties",
    "maxProperties", "minLength", "maxLength", "pattern", "example", "anyOf", "propertyOrdering", "default", "items", "minimum", "maximum",
];

/// `schema` cut to the documented fields, recursively. Only schema positions are cut:
/// the keys of `properties` are names the model sees, so a property called `default` stays.
fn schema_for_gemini(schema: &Value) -> Value {
    let Some(obj) = schema.as_object() else { return schema.clone() };
    let mut out = Map::new();
    for (k, v) in obj {
        match k.as_str() {
            "properties" => {
                let props = v.as_object().map(|p| p.iter().map(|(n, s)| (n.clone(), schema_for_gemini(s))).collect()).unwrap_or_default();
                out.insert(k.clone(), Value::Object(props));
            }
            "items" => {
                out.insert(k.clone(), schema_for_gemini(v));
            }
            "anyOf" | "oneOf" => {
                let branches = v.as_array().map(|a| a.iter().map(schema_for_gemini).collect()).unwrap_or_default();
                out.insert("anyOf".into(), Value::Array(branches));
            }
            // JSON Schema writes a nullable string as ["string", "null"].
            "type" if v.is_array() => {
                let kinds: Vec<&str> = v.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                if let Some(first) = kinds.iter().find(|t| **t != "null") {
                    out.insert("type".into(), json!(first));
                }
                if kinds.contains(&"null") {
                    out.insert("nullable".into(), json!(true));
                }
            }
            name if SCHEMA_FIELDS.contains(&name) => {
                out.insert(k.clone(), v.clone());
            }
            _ => {}
        }
    }
    Value::Object(out)
}

fn declaration(t: &ToolDef) -> Value {
    let params = schema_for_gemini(&t.schema);
    let has_properties = params.get("properties").and_then(Value::as_object).is_some_and(|p| !p.is_empty());
    let mut d = json!({"name": t.name, "description": t.description});
    // A function with no parameters declares none: an object schema with no properties is refused.
    if has_properties {
        d["parameters"] = params;
    }
    d
}

/// A model id as one path segment. `models.list` names models `models/<id>`.
fn model_segment(model: &str) -> Result<&str, WireFailure> {
    let id = model.strip_prefix("models/").unwrap_or(model);
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    plain.then_some(id).ok_or(WireFailure::NoModel)
}

fn auth(key: &SecretKey) -> Result<HeaderMap, WireFailure> {
    headers("x-goog-api-key", key.expose().to_string(), &[])
}

/// A finish reason that means the provider declined to answer.
fn declined(reason: &str) -> bool {
    matches!(
        reason,
        "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" | "IMAGE_SAFETY" | "IMAGE_PROHIBITED_CONTENT" | "IMAGE_RECITATION" | "ESCALATION" | "PUP_LIMITED_DISABLED"
    )
}

/// The request for `action` (`generateContent`, or `streamGenerateContent?alt=sse`): one body for both, the key in
/// `x-goog-api-key` and nowhere else.
fn build(base_url: &str, key: &SecretKey, model: &str, system: &str, history: &[Value], tools: &[ToolDef], action: &str) -> Result<Request, WireFailure> {
    // `generationConfig.maxOutputTokens`: "The maximum number of tokens to include in a response
    // candidate" (aistudio.google.com/api-reference/generate-content, read 2026-11-30). A reply
    // cut by it has `finishReason: "MAX_TOKENS"`, which `parse` fails as a provider error.
    let url = endpoint(base_url, &format!("/v1beta/models/{}:{action}", model_segment(model)?))?;
    let mut body = json!({"systemInstruction": {"parts": [{"text": system}]}, "contents": history, "generationConfig": {"maxOutputTokens": GEMINI_MAX_OUTPUT_TOKENS}});
    if !tools.is_empty() {
        let decls: Vec<Value> = tools.iter().map(declaration).collect();
        body["tools"] = json!([{"functionDeclarations": decls}]);
    }
    Ok(post(url, auth(key)?, &body))
}

/// Gemini's `streamGenerateContent?alt=sse` frames, assembled into the one `generateContent` body that
/// `parse` reads. Built from the recordings in `tests/fixtures/` (observed on `gemini-flash-lite-latest`,
/// 2026-12-01), not from the reference:
/// - each frame is a `GenerateContentResponse`; text arrives as several frames, a `functionCall` part whole in
///   one frame, with its `id` and `thoughtSignature` on the same part;
/// - the last frame carries `finishReason` and an empty text part, which is dropped; a call's own frame has none;
/// - `usageMetadata` is on every frame and cumulative, so the last one is the total.
///
/// Adjacent plain text parts (no signature, not a thought) merge into one; a signed part and every other kind
/// of part is kept as it came and never moved, because the replay must return a signature on the part that
/// carried it. A stream that ends with no `finishReason` is refused: `parse` would read the missing one as `STOP`.
#[derive(Default)]
struct GeminiAssembler {
    parts: Vec<Value>,
    candidate: bool,
    finish_reason: Option<Value>,
    finish_message: Option<Value>,
    usage: Option<Value>,
    prompt_feedback: Option<Value>,
}

fn is_plain_text(part: &Value) -> bool {
    part.get("text").is_some_and(Value::is_string) && part.get("thoughtSignature").is_none() && part.get("thought").is_none() && part.get("functionCall").is_none()
}

impl Assembler for GeminiAssembler {
    fn push(&mut self, frame: &Frame) -> Result<String, Rejected> {
        let v: Value = serde_json::from_str(&frame.data).map_err(|_| Rejected { body: None })?;
        if v.get("error").is_some() {
            return Err(Rejected { body: Some(frame.data.clone().into_bytes()) });
        }
        if let Some(u) = v.get("usageMetadata") {
            self.usage = Some(u.clone());
        }
        if let Some(f) = v.get("promptFeedback") {
            self.prompt_feedback = Some(f.clone());
        }
        let Some(candidate) = v.get("candidates").and_then(Value::as_array).and_then(|c| c.first()) else { return Ok(String::new()) };
        self.candidate = true;
        if let Some(r) = candidate.get("finishReason") {
            self.finish_reason = Some(r.clone());
        }
        if let Some(m) = candidate.get("finishMessage") {
            self.finish_message = Some(m.clone());
        }
        let mut said = String::new();
        for part in candidate.pointer("/content/parts").and_then(Value::as_array).into_iter().flatten() {
            let text = part.get("text").and_then(Value::as_str);
            let thought = part.get("thought").and_then(Value::as_bool) == Some(true);
            if part.get("functionCall").is_none() && text == Some("") && part.get("thoughtSignature").is_none() && !thought {
                continue; // the empty part that rides on the closing frame
            }
            match text {
                Some(t) if is_plain_text(part) => {
                    said.push_str(t);
                    match self.parts.last_mut().filter(|last| is_plain_text(last)) {
                        Some(last) => last["text"] = json!(format!("{}{t}", last["text"].as_str().unwrap_or(""))),
                        None => self.parts.push(part.clone()),
                    }
                }
                Some(t) if !thought && part.get("functionCall").is_none() => {
                    said.push_str(t);
                    self.parts.push(part.clone());
                }
                _ => self.parts.push(part.clone()),
            }
        }
        Ok(said)
    }

    fn finish(self: Box<Self>) -> Result<Vec<u8>, Rejected> {
        let blocked = !self.candidate && self.prompt_feedback.as_ref().and_then(|f| f.get("blockReason")).is_some();
        if self.finish_reason.is_none() && !blocked {
            return Err(Rejected { body: None });
        }
        let mut body = json!({});
        if self.candidate {
            let mut candidate = json!({"content": {"role": "model", "parts": self.parts}, "index": 0});
            if let Some(r) = self.finish_reason {
                candidate["finishReason"] = r;
            }
            if let Some(m) = self.finish_message {
                candidate["finishMessage"] = m;
            }
            body["candidates"] = json!([candidate]);
        }
        if let Some(u) = self.usage {
            body["usageMetadata"] = u;
        }
        if let Some(f) = self.prompt_feedback {
            body["promptFeedback"] = f;
        }
        Ok(body.to_string().into_bytes())
    }
}

impl Wire for Gemini {
    /// Gemini streams in production: it has an assembler (`GeminiAssembler`) and a recording of the production request's
    /// first turn (`tests/fixtures/stream/gemini-turn1.*`, a copy of probe recording A, which
    /// `agent_stream_fixture_tests.rs` requires of any provider that streams). Anthropic and OpenAI keep the trait's `false`.
    fn streams(&self) -> bool {
        true
    }
    fn origin(&self) -> &'static str {
        "https://generativelanguage.googleapis.com"
    }

    fn assembler(&self) -> Option<Box<dyn Assembler>> {
        Some(Box::new(GeminiAssembler::default()))
    }

    fn stream_request(&self, base_url: &str, key: &SecretKey, model: &str, system: &str, history: &[Value], tools: &[ToolDef]) -> Result<Request, WireFailure> {
        build(base_url, key, model, system, history, tools, "streamGenerateContent?alt=sse")
    }

    fn request(&self, base_url: &str, key: &SecretKey, model: &str, system: &str, history: &[Value], tools: &[ToolDef]) -> Result<Request, WireFailure> {
        build(base_url, key, model, system, history, tools, "generateContent")
    }

    fn parse(&self, status: u16, body: &[u8]) -> Result<Reply, WireFailure> {
        if status == 400 && invalid_key(body) {
            return Err(WireFailure::AuthenticationFailed);
        }
        let v = ok_json(status, body)?;
        let usage = v.get("usageMetadata");
        let tokens = sum_tokens(usage, &["totalTokenCount"]).or_else(|| sum_tokens(usage, &["promptTokenCount", "candidatesTokenCount"]));
        let blocked = || Reply { text: String::new(), calls: Vec::new(), tokens, refused: true, turn: Vec::new() };
        let Some(candidate) = v.get("candidates").and_then(Value::as_array).and_then(|c| c.first()) else {
            // No candidates is a block when the prompt feedback says so, and a broken reply otherwise.
            return match v.pointer("/promptFeedback/blockReason").and_then(Value::as_str) {
                Some(reason) if reason != "BLOCK_REASON_UNSPECIFIED" => Ok(blocked()),
                _ => Err(WireFailure::ProviderError),
            };
        };
        let finish = candidate.get("finishReason").and_then(Value::as_str).unwrap_or("STOP");
        if declined(finish) {
            return Ok(blocked());
        }
        if !matches!(finish, "STOP" | "FINISH_REASON_UNSPECIFIED") {
            return Err(WireFailure::ProviderError);
        }
        let content = candidate.get("content").filter(|c| c.is_object()).ok_or(WireFailure::ProviderError)?;
        let (mut text, mut calls) = (String::new(), Vec::new());
        for part in content.get("parts").and_then(Value::as_array).into_iter().flatten() {
            if let Some(call) = part.get("functionCall") {
                calls.push(ToolCall { id: str_of(call, "id"), name: str_of(call, "name"), args: call.get("args").cloned().unwrap_or_else(|| json!({})) });
            } else if part.get("thought").and_then(Value::as_bool) != Some(true) {
                text.push_str(part.get("text").and_then(Value::as_str).unwrap_or(""));
            }
        }
        let mut turn = content.clone();
        turn["role"] = json!("model");
        Ok(Reply { text, calls, tokens, refused: false, turn: vec![turn] })
    }

    fn push_user(&self, history: &mut Vec<Value>, text: &str) {
        history.push(json!({"role": "user", "parts": [{"text": text}]}));
    }

    fn push_assistant(&self, history: &mut Vec<Value>, reply: &Reply) {
        history.extend(reply.turn.iter().cloned());
    }

    fn push_assistant_text(&self, history: &mut Vec<Value>, text: &str) {
        history.push(json!({"role": "model", "parts": [{"text": text}]}));
    }

    fn push_results(&self, history: &mut Vec<Value>, results: &[ToolResult]) {
        let parts: Vec<Value> = results
            .iter()
            .map(|r| {
                let text = cap_result(&r.text);
                let response = if r.is_error { json!({"error": text}) } else { json!({"output": text}) };
                let mut f = json!({"name": r.name, "response": response});
                // Echoed only when the provider sent one; matching is otherwise by order.
                if !r.id.is_empty() {
                    f["id"] = json!(r.id);
                }
                json!({"functionResponse": f})
            })
            .collect();
        history.push(json!({"role": "user", "parts": parts}));
    }

    fn models_request(&self, base_url: &str, key: &SecretKey) -> Result<Request, WireFailure> {
        Ok(get(endpoint(base_url, "/v1beta/models?pageSize=1000")?, auth(key)?))
    }

    fn parse_models(&self, status: u16, body: &[u8]) -> Result<Vec<ModelInfo>, WireFailure> {
        let v = ok_json(status, body)?;
        let models = v.get("models").and_then(Value::as_array).ok_or(WireFailure::ProviderError)?;
        Ok(models
            .iter()
            .filter_map(|m| {
                let name = m.get("name")?.as_str()?;
                let methods = m.get("supportedGenerationMethods").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                Some(ModelInfo { id: name.strip_prefix("models/").unwrap_or(name).to_string(), created: None, methods })
            })
            .collect())
    }
}

/// Whether a 400 body says the key is invalid. Reads one fixed token and keeps nothing.
fn invalid_key(body: &[u8]) -> bool {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    v.pointer("/error/details").and_then(Value::as_array).into_iter().flatten().any(|d| d.get("reason").and_then(Value::as_str) == Some("API_KEY_INVALID"))
}
