//! What each provider's HTTP API looks like, as pure functions: build a request,
//! read a reply, grow the conversation. Nothing here opens a socket or reads a
//! file; the runner (Task 5) and the model lister (Task 7) do the sending.
//!
//! # The interface (`Wire`)
//!
//! One unit struct per provider (`Anthropic`, `OpenAi`, `Gemini`) implements
//! [`Wire`]; [`wire`] picks one at run time. The history is a `Vec<serde_json::Value>`
//! the wire owns the shape of: the runner never reads into it, it only calls the
//! `push_*` methods. The system prompt and the tools are not in it; they go to
//! `request` on every turn.
//!
//! A tool-use loop, generic over the provider:
//!
//! ```text
//! let w = wire(provider);
//! let client = http_client(Duration::from_secs(120))?;      // redirects off, always
//! let mut history = Vec::new();
//! w.push_user(&mut history, question);
//! loop {
//!     let req = w.request(base_url, &key, model, system, &history, &tools)?;
//!     let (status, body) = send(&client, req);               // runner's job
//!     let reply = w.parse(status, &body)?;                   // Err(WireFailure) -> failed: <code>
//!     tokens += reply.tokens;                                // Option: the provider may omit it
//!     if reply.refused { /* failed: refused */ }
//!     if reply.calls.is_empty() { /* text only: nudge once with push_user, then no_answer */ }
//!     w.push_assistant(&mut history, &reply);                // BEFORE the results
//!     let results = reply.calls.iter().map(|c| ToolResult { id: c.id.clone(), name: c.name.clone(), text, is_error }).collect();
//!     w.push_results(&mut history, &results);                // one entry per call, same order
//! }
//! ```
//!
//! - `request` takes the key as a `&SecretKey` and calls `expose()` once, into a
//!   header value marked sensitive. The URL and body never carry it. `Request` has
//!   no `Debug`. `base_url` is `w.origin()` in production and a loopback origin in
//!   a test; anything else over plain `http` is refused so a key cannot be pointed
//!   at a remote host in the clear. `model` is the id `parse_models` returned.
//! - `parse` never copies a response body into its error: a failure is a
//!   [`WireFailure`], whose `code()` is one of decision 5's codes. A refusal or a
//!   safety block is not a failure; it is `Reply::refused`, with no text.
//! - `Reply` carries the provider's own turn, private, so `push_assistant` can
//!   replay it exactly: thinking blocks (Anthropic), reasoning items (OpenAI) and
//!   thought signatures (Gemini) must go back unchanged or the next request is a
//!   400. Do not rebuild a turn from `calls`. `Reply::text` skips those parts.
//! - `ToolCall::id` ties a result to its call. It is opaque, and for Gemini it is
//!   empty when the provider sent none (older models); results are then matched
//!   by order, so keep one result per call, in call order.
//! - `ToolCall::args` is `Null` when the provider's argument string was not JSON;
//!   the runner's tool call then fails and the model reads the error.
//! - A tool result's text is capped at [`MAX_RESULT_CHARS`] characters by
//!   `push_results`; the runner does not need to.
//! - `models_request` and `parse_models` list a provider's models. One page of
//!   1,000 is asked for, which is more than any of the three offers today
//!   (shortcut: no paging; add it if a list ever comes back with a next-page marker).
//!   `ModelInfo::methods` is filled for Gemini only (`supportedGenerationMethods`).
//!
//! # Endpoints chosen (read 2026-11-30; each provider's file cites its pages)
//!
//! - Anthropic: Messages, `POST /v1/messages`.
//! - OpenAI: Responses, `POST /v1/responses`. Its function-calling guide
//!   (developers.openai.com/api/docs/guides/function-calling) is written for Responses
//!   only, and its migration guide says "While Chat Completions remains supported,
//!   Responses is recommended for all new projects", and that tool calling
//!   with reasoning needs Responses on newer models. The brief's "`tool` role" is
//!   Chat Completions vocabulary; Responses carries a `function_call_output` item.
//! - Gemini: `generateContent`, `POST /v1beta/models/{model}:generateContent`.
//!   Google now labels it legacy and recommends its Interactions API, but says it
//!   "remains fully supported" and lists no sunset. The rulings name it, so it stays.

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use reqwest::{Method, Url};
use serde_json::Value;

use crate::agent::event::ProviderDetail;
use crate::agent::keystore::{Provider, SecretKey};
use crate::agent::sse::Frame;

mod anthropic;
mod gemini;
mod openai;

pub use anthropic::Anthropic;
pub use gemini::Gemini;
pub use openai::OpenAi;

/// What one reply may generate, in each provider's own limit field. The run's own token
/// cap bounds the total; this bounds how far one reply can overshoot it. Read 2026-11-30.
///
/// Anthropic stays at 16,000: it is a non-streaming request, and the docs warn against a
/// large `max_tokens` without streaming (idle connections drop; the SDK refuses requests
/// that could pass 10 minutes) https://platform.claude.com/docs/en/api/errors#long-requests
pub const ANTHROPIC_MAX_OUTPUT_TOKENS: u64 = 16_000;
/// OpenAI counts reasoning tokens in `max_output_tokens` and "recommends reserving at least
/// 25,000 tokens for reasoning and outputs"; a reply that hits the cap first is `incomplete`
/// with no visible output. 32,000 leaves that reserve and some room above it.
/// https://developers.openai.com/api/docs/guides/reasoning
pub const OPENAI_MAX_OUTPUT_TOKENS: u64 = 32_000;
/// Gemini's thinking guide says the limit "includes thought tokens"; its non-streaming
/// default output on the newest models is 32,768, so 32,000 stays under it.
/// https://aistudio.google.com/docs/thinking (moved from ai.google.dev/gemini-api/docs/thinking)
pub const GEMINI_MAX_OUTPUT_TOKENS: u64 = 32_000;

/// A tool result is cut to this many characters (not bytes) before it is sent.
pub const MAX_RESULT_CHARS: usize = 30_000;
const CUT_MARK: &str = "\n[truncated]";

/// One HTTP request, ready to send. It holds the key in a sensitive header, so it
/// has no `Debug`, `Clone` or `Serialize`.
///
/// ```compile_fail
/// fn show(r: tauri_app_lib::agent::wire::Request) -> String {
///     format!("{:?}", r)
/// }
/// ```
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: HeaderMap,
    /// JSON text; empty for a GET.
    pub body: Vec<u8>,
}

/// A tool the model may call: what the MCP child's `tools/list` gave, plus `submit_answer`.
#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    /// A JSON Schema object (`inputSchema`). Each wire adapts it to what its provider accepts.
    pub schema: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub id: String,
    pub name: String,
    pub text: String,
    pub is_error: bool,
}

/// What one provider answer came to.
#[derive(Debug, Clone)]
pub struct Reply {
    /// The visible text, without thinking.
    pub text: String,
    pub calls: Vec<ToolCall>,
    /// What the provider says this request used, input and output; `None` if it did not say.
    pub tokens: Option<u64>,
    /// The provider declined or blocked it. `text` and `calls` are then not to be trusted.
    pub refused: bool,
    /// The history entries `push_assistant` appends, exactly as the provider sent them.
    turn: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    /// Unix seconds, when the provider gives a release time.
    pub created: Option<i64>,
    /// Gemini's `supportedGenerationMethods`; empty for the others.
    pub methods: Vec<String>,
}

/// Why a provider call produced no usable reply. Fixed on purpose: no variant
/// holds text from the response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireFailure {
    /// 401, 403, or a key the provider calls invalid.
    AuthenticationFailed,
    /// 429.
    RateLimited,
    /// Any other non-2xx, a body that is not the expected JSON, or a reply cut short.
    ProviderError,
    /// The model id cannot be put in a request.
    NoModel,
}

impl WireFailure {
    /// The `failed` code of decision 5.
    pub fn code(self) -> &'static str {
        match self {
            WireFailure::AuthenticationFailed => "authentication_failed",
            WireFailure::RateLimited => "rate_limited",
            WireFailure::ProviderError => "provider_error",
            WireFailure::NoModel => "no_model",
        }
    }
}

/// A stream the provider cannot be read from: an error frame, a frame that is not JSON, or a stream that
/// ended before its terminal event. `body` is the error frame, for `provider_detail`; it is the only
/// provider text that survives, and only through `provider_detail`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub body: Option<Vec<u8>>,
}

/// Turns one provider reply's frames into the body its non-streaming call would have returned, so that
/// `Wire::parse` and the exact `Reply::turn` replay run unchanged. One assembler is made per request.
pub trait Assembler: Send {
    /// One frame in. Out: the visible model text the frame carried (not yet cleaned), empty when none.
    fn push(&mut self, frame: &Frame) -> Result<String, Rejected>;
    /// The stream is over. The assembled body, or `Rejected` when it ended before its terminal event.
    fn finish(self: Box<Self>) -> Result<Vec<u8>, Rejected>;
}

pub trait Wire: Send + Sync {
    /// The provider's public origin, the production `base_url`.
    fn origin(&self) -> &'static str;
    /// Whether this provider's runs stream in production. False until the provider has a stream assembler and its recording is
    /// committed (`tests/fixtures/stream/`), which `agent_stream_fixture_tests.rs` enforces. Only Gemini overrides it.
    fn streams(&self) -> bool {
        false
    }
    /// This provider's stream assembler, `None` while it has none (Anthropic and OpenAI).
    fn assembler(&self) -> Option<Box<dyn Assembler>> {
        None
    }
    /// `request`, asking for a stream. Only called when `assembler` is `Some`.
    fn stream_request(&self, base_url: &str, key: &SecretKey, model: &str, system: &str, history: &[Value], tools: &[ToolDef]) -> Result<Request, WireFailure> {
        self.request(base_url, key, model, system, history, tools)
    }
    fn request(
        &self,
        base_url: &str,
        key: &SecretKey,
        model: &str,
        system: &str,
        history: &[Value],
        tools: &[ToolDef],
    ) -> Result<Request, WireFailure>;
    fn parse(&self, status: u16, body: &[u8]) -> Result<Reply, WireFailure>;
    /// The question, or a nudge.
    fn push_user(&self, history: &mut Vec<Value>, text: &str);
    fn push_assistant(&self, history: &mut Vec<Value>, reply: &Reply);
    /// An earlier run's answer, as the plain text the person was shown: no thinking, no calls.
    fn push_assistant_text(&self, history: &mut Vec<Value>, text: &str);
    fn push_results(&self, history: &mut Vec<Value>, results: &[ToolResult]);
    fn models_request(&self, base_url: &str, key: &SecretKey) -> Result<Request, WireFailure>;
    fn parse_models(&self, status: u16, body: &[u8]) -> Result<Vec<ModelInfo>, WireFailure>;
}

pub fn wire(provider: Provider) -> &'static dyn Wire {
    match provider {
        Provider::Anthropic => &Anthropic,
        Provider::OpenAi => &OpenAi,
        Provider::Gemini => &Gemini,
    }
}

/// The only client a provider request should go through. Redirects are off:
/// reqwest drops only `Authorization` and `Cookie` when a redirect leaves the
/// origin, so `x-api-key` and `x-goog-api-key` would follow it.
pub fn http_client(timeout: Duration) -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(timeout).build()
}

/// The client for a stream: `http_client` without its total timeout, which would cut a long answer mid-stream
/// (the run's wall clock and the idle limit bound a stream instead), and with redirects still off, so the key
/// never follows one.
pub fn stream_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build()
}

/// The mock provider's origin, if `raw` is one: `http` on `127.0.0.1` or `localhost`
/// with a port, and no path, query or credentials. Anything else is `None`, so a
/// debug override can never point a key at a host that is not this machine.
pub fn loopback_origin(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    let host = url.host_str().filter(|h| matches!(*h, "127.0.0.1" | "localhost"))?;
    let bare = url.scheme() == "http"
        && matches!(url.path(), "" | "/")
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    // `port()` is `None` for a default port, which is refused: the override names its port.
    let port = url.port().filter(|_| bare)?;
    Some(format!("http://{host}:{port}"))
}

/// The most a provider's reply body may hold, for a model list and for a turn alike.
/// The real replies are far smaller (a turn is capped by the per-provider `*_MAX_OUTPUT_TOKENS`).
pub const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

/// Why a reply body was not read.
pub enum BodyError {
    /// More than `MAX_BODY_BYTES`, by its `Content-Length` or by what arrived.
    TooLong,
    /// The connection failed or timed out part-way.
    Read(reqwest::Error),
}

/// The body of `res`, read in chunks and stopped as soon as it passes `MAX_BODY_BYTES`.
pub async fn read_body(mut res: reqwest::Response) -> Result<Vec<u8>, BodyError> {
    if res.content_length().is_some_and(|n| n > MAX_BODY_BYTES as u64) {
        return Err(BodyError::TooLong);
    }
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(BodyError::Read)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(BodyError::TooLong);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// The longest provider text an outcome carries, in characters.
pub const DETAIL_CHARS: usize = 200;

/// What a failed reply said, for the person: the HTTP status and the provider's own error
/// status (Gemini `error.status`, Anthropic and OpenAI `error.type`, else `error.code`; for a
/// 2xx reply the candidate's `finishReason`) and `error.message`. Each text is cleaned by `shown`.
/// A body that is not JSON gives the HTTP status alone.
pub fn provider_detail(http_status: u16, body: &[u8], key: &SecretKey) -> ProviderDetail {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let err = v.get("error");
    let field = |name: &str| err.and_then(|e| e.get(name)).and_then(Value::as_str);
    let status = field("status").or_else(|| field("type")).or_else(|| field("code")).or_else(|| v.pointer("/candidates/0/finishReason").and_then(Value::as_str));
    let message = field("message").or_else(|| err.and_then(Value::as_str)).or_else(|| v.pointer("/candidates/0/finishMessage").and_then(Value::as_str));
    ProviderDetail { http_status, status: status.map(|t| shown(t, key)), message: message.map(|t| shown(t, key)) }
}

/// `text` as it may reach a screen: the run's own key, then anything shaped like a key, then
/// `observe::redact`'s flag, header and URL rules, then the first `DETAIL_CHARS` characters.
/// That redactor reads command lines and passes a bare key in prose, which `redact_key_shapes` catches.
fn shown(text: &str, key: &SecretKey) -> String {
    let own = key.expose();
    let text = if own.is_empty() { text.to_string() } else { text.replace(own, "<redacted>") };
    crate::mcp::observe::redact(&redact_key_shapes(&text)).chars().take(DETAIL_CHARS).collect()
}

/// Replaces each run of letters, digits, `_` and `-` that looks like a credential: a known prefix
/// (`AIza`, `sk-`) at 20 characters or more, or 24 or more with an upper-case letter, a lower-case
/// one and a digit. A model id is lower-case, so `gemini-3.5-flash-lite` stays.
pub(crate) fn redact_key_shapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    let mut flush = |run: &mut String, out: &mut String| {
        let (upper, lower, digit) = (run.chars().any(|c| c.is_ascii_uppercase()), run.chars().any(|c| c.is_ascii_lowercase()), run.chars().any(|c| c.is_ascii_digit()));
        let prefixed = run.len() >= 20 && (run.starts_with("AIza") || run.starts_with("sk-"));
        out.push_str(if prefixed || (run.len() >= 24 && upper && lower && digit) { "<redacted>" } else { run });
        run.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

// ---- helpers the three share -------------------------------------------------

/// `base_url` plus `path`, if `base_url` is https or a loopback http origin.
fn endpoint(base_url: &str, path_and_query: &str) -> Result<String, WireFailure> {
    let base = base_url.trim_end_matches('/');
    let url = Url::parse(base).map_err(|_| WireFailure::ProviderError)?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let plain = url.scheme() == "http" && loopback;
    if !(plain || url.scheme() == "https") || !url.username().is_empty() || url.password().is_some() || url.query().is_some() {
        return Err(WireFailure::ProviderError);
    }
    Ok(format!("{base}{path_and_query}"))
}

/// Headers for a JSON request: the key under `name` (sensitive), then `extra`.
fn headers(name: &'static str, value: String, extra: &[(&'static str, &'static str)]) -> Result<HeaderMap, WireFailure> {
    // A key with a control character cannot be a header value; say so without saying what it was.
    let mut secret = HeaderValue::from_str(&value).map_err(|_| WireFailure::AuthenticationFailed)?;
    secret.set_sensitive(true);
    let mut map = HeaderMap::new();
    map.insert(HeaderName::from_static(name), secret);
    for (k, v) in extra {
        map.insert(HeaderName::from_static(k), HeaderValue::from_static(v));
    }
    Ok(map)
}

fn json_headers(mut map: HeaderMap) -> HeaderMap {
    map.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    map
}

pub(crate) fn post(url: String, headers: HeaderMap, body: &Value) -> Request {
    Request { method: Method::POST, url, headers: json_headers(headers), body: body.to_string().into_bytes() }
}

pub(crate) fn get(url: String, headers: HeaderMap) -> Request {
    Request { method: Method::GET, url, headers, body: Vec::new() }
}

/// The failure for a non-2xx status alone; a wire may look at its own body first.
fn status_failure(status: u16) -> WireFailure {
    match status {
        401 | 403 => WireFailure::AuthenticationFailed,
        429 => WireFailure::RateLimited,
        _ => WireFailure::ProviderError,
    }
}

fn ok_json(status: u16, body: &[u8]) -> Result<Value, WireFailure> {
    if !(200..300).contains(&status) {
        return Err(status_failure(status));
    }
    serde_json::from_slice(body).map_err(|_| WireFailure::ProviderError)
}

fn str_of(v: &Value, field: &str) -> String {
    v.get(field).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The sum of the numeric fields `names` of `usage`, or `None` if none is there.
fn sum_tokens(usage: Option<&Value>, names: &[&str]) -> Option<u64> {
    let found: Vec<u64> = names.iter().filter_map(|n| usage?.get(*n)?.as_u64()).collect();
    (!found.is_empty()).then(|| found.iter().sum())
}

/// `text` cut to `MAX_RESULT_CHARS` characters, the mark included.
fn cap_result(text: &str) -> String {
    if text.chars().count() <= MAX_RESULT_CHARS {
        return text.to_string();
    }
    let keep = MAX_RESULT_CHARS - CUT_MARK.chars().count();
    text.chars().take(keep).chain(CUT_MARK.chars()).collect()
}

/// Unix seconds of `YYYY-MM-DDTHH:MM:SS[.fff]Z`; `None` for anything else, and
/// for the epoch itself, which Anthropic uses when a release date is unknown.
fn epoch_of_utc(stamp: &str) -> Option<i64> {
    let b = stamp.strip_suffix('Z')?;
    let (date, time) = b.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let (h, mi) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let s = t.next()?.split('.').next()?.parse::<i64>().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from the civil date (H. Hinnant's algorithm), 1970-01-01 = 0.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let secs = days * 86_400 + h * 3_600 + mi * 60 + s;
    (secs != 0).then_some(secs)
}
