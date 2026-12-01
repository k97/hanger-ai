//! The provider run: one loop between a model's HTTP API and Hanger's own MCP
//! child. The model sees the child's tools and one more, `submit_answer`, whose
//! arguments are the answer. Every provider-specific byte lives in `wire`; this
//! file never reads into a history or a reply it did not build.
//!
//! Ends, in the order they are checked each turn: a refusal (`failed: refused`);
//! a call to a tool Hanger did not offer (`failed: unexpected_tool`, and nothing
//! in that reply is called); `submit_answer` (`Answered`; the raw arguments and that reply's
//! own text go back, for `answer::with_leading_text` and `answer::validate_in`; today's prompt asks for text
//! blocks inside the call, so the reply's text is normally empty and unused); the token cap; the turn cap. A reply with
//! text and no call gets one nudge, then `failed: no_answer`. A reply's calls run in
//! order, the first `MAX_CALLS_PER_REPLY` of them; the others get an error result.
//!
//! The runner also offers the run's host tools (`host_tools`, S1: `search_skills`) after the child's: a call
//! to one runs in this process, a call to any other name Hanger did not offer still ends the run.
//!
//! The key is only ever handed to `Wire::request`, which exposes it once per
//! request, into a header. A failure is a fixed code; the body is not kept. When a
//! provider's reply fails the turn, the outcome also carries `ProviderDetail`: the HTTP
//! status and the provider's own error status and message, cleaned by
//! `wire::provider_detail` (the key and key-shaped strings removed, 200 characters).
//! A provider call that gets 429, 500 or 503 is made once more, after `Caps::retry_wait` plus
//! jitter, or after the reply's `Retry-After` (whole seconds, at most `Caps::retry_after_max`).
//! Each call retries at most once, no other status is retried, and a cancel or the wall clock
//! ends the wait. A call whose reply has not started within `Caps::first_byte` gets the same one
//! retry, then ends `failed: unreachable`. A retry is not a turn: `Progress::turns` counts the replies asked for.
//! Nothing here prints or logs.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::RETRY_AFTER;
use serde_json::Value;

use super::answer::ANSWER_SCHEMA;
use super::event::{AgentEvent, Outcome};
use super::host_tools::{Call, HostTools};
use super::keystore::SecretKey;
use super::mcp_client::McpChild;
use super::run::RUN_TIMEOUT;
use super::wire::{http_client, provider_detail, read_body, BodyError, ToolCall, ToolDef, ToolResult, Wire};
use crate::engine_status::stream::CancelToken;
use crate::mcp_server::agent::offers;
pub use crate::mcp_server::strings::AGENT_SYSTEM_PROMPT;

pub const SUBMIT_ANSWER: &str = "submit_answer";
/// Model-facing: the `submit_answer` tool's description.
pub const SUBMIT_ANSWER_DESCRIPTION: &str = "Send your final answer to the person. Write it as blocks. Use text blocks for sentences. Point to an asset, an engine or a proposal by the id a tool gave you, never by name.";
/// Appended to `AGENT_SYSTEM_PROMPT`.
const ENDING: &str = "End by calling submit_answer with your answer. Plain text isn't an answer.";
const NUDGE: &str = "Call submit_answer with your answer. Plain text isn't an answer.";
const BAD_ARGUMENTS: &str = "Those arguments weren't a JSON object. Call the tool again with one.";

/// Tool calls run from one reply; the rest are answered with an error and not run.
pub const MAX_CALLS_PER_REPLY: usize = 8;

/// Provider requests a run may make.
pub const TURN_CAP: u32 = 12;
/// Tokens a run may use, summed over the provider's usage figures.
pub const TOKEN_CAP: u64 = 200_000;

/// What a run may spend. Hanger knows no prices, so none of it is money.
pub struct Caps {
    /// Provider requests.
    pub turns: u32,
    /// Summed over the usage figures the provider sends. A provider that sends none never trips it.
    pub tokens: u64,
    /// One HTTP request, from the first byte sent to the last read.
    pub request: Duration,
    /// The whole run, tool calls included.
    pub wall: Duration,
    /// How long a provider may take to start replying (its response headers). A non-streaming reply
    /// starts when it is whole, so this is also the longest a reply may take to generate.
    pub first_byte: Duration,
    /// The wait before the one retry of a 429, 500 or 503, before jitter (up to a quarter of it).
    pub retry_wait: Duration,
    /// The longest a `Retry-After` is honoured.
    pub retry_after_max: Duration,
}

impl Default for Caps {
    fn default() -> Self {
        Caps { turns: TURN_CAP, tokens: TOKEN_CAP, request: Duration::from_secs(120), wall: RUN_TIMEOUT, first_byte: Duration::from_secs(30), retry_wait: Duration::from_secs(2), retry_after_max: Duration::from_secs(10) }
    }
}

pub struct RunResult {
    pub outcome: Outcome,
    pub turns: u32,
    /// `None` when no reply carried a usage figure.
    pub tokens: Option<u64>,
    /// The `submit_answer` arguments as the model wrote them, for `answer::validate_in`.
    /// `Value::Null` when the provider's argument string was not JSON.
    pub answer_raw: Option<Value>,
    /// The text of the reply that carried `submit_answer`, whatever the arguments held: the answer's
    /// prose, for `answer::with_leading_text`. An earlier reply's text is never carried over.
    pub answer_text: Option<String>,
}

/// `AGENT_SYSTEM_PROMPT` and the one sentence that tells the model how to finish.
pub fn system_prompt() -> String {
    format!("{AGENT_SYSTEM_PROMPT}\n{ENDING}")
}

fn failed(code: &str) -> Outcome {
    Outcome::Failed { code: code.into(), detail: None }
}

/// An earlier run of the thread: the question as asked and the text of its answer.
#[derive(Debug, Clone, PartialEq)]
pub struct PriorTurn {
    pub question: String,
    pub answer: String,
}

/// What the loop knows so far; outside the loop's future so a timeout or a cancel can still report it.
#[derive(Default)]
struct Progress {
    turns: u32,
    tokens: Option<u64>,
    answer_text: Option<String>,
}

/// Run `question` to an end after the thread's `prior` turns, which go in as plain text with no
/// tool calls or results. `mcp` is a started child; `cancel` is the token it was started with.
/// The run offers the child's tools and nothing of its own: see `drive_with`. Kept with no production caller on purpose: the
/// app calls `drive_with`, and five test files that call this need no edit.
#[allow(clippy::too_many_arguments)]
pub async fn drive(
    wire: &dyn Wire,
    base_url: &str,
    model: &str,
    key: &SecretKey,
    mcp: &mut McpChild,
    system: &str,
    question: &str,
    prior: &[PriorTurn],
    caps: &Caps,
    cancel: &CancelToken,
    sink: &mut impl FnMut(AgentEvent),
) -> RunResult {
    drive_with(wire, base_url, model, key, mcp, None, system, question, prior, caps, cancel, sink).await
}

/// `drive`, offering `host`'s tools after the child's. A call to one runs in this process; the run's
/// cancel token and wall clock end it mid-call, because the call is a future inside `turns`.
#[allow(clippy::too_many_arguments)]
pub async fn drive_with(
    wire: &dyn Wire,
    base_url: &str,
    model: &str,
    key: &SecretKey,
    mcp: &mut McpChild,
    mut host: Option<&mut HostTools>,
    system: &str,
    question: &str,
    prior: &[PriorTurn],
    caps: &Caps,
    cancel: &CancelToken,
    sink: &mut impl FnMut(AgentEvent),
) -> RunResult {
    let mut progress = Progress::default();
    let mut watch = cancel.clone();
    let (outcome, answer_raw) = tokio::select! {
        biased;
        r = turns(wire, base_url, model, key, mcp, host.as_deref_mut(), system, question, prior, caps, sink, &mut progress) => r,
        _ = watch.cancelled() => (Outcome::Cancelled, None),
        _ = tokio::time::sleep(caps.wall) => (Outcome::TimedOut, None),
    };
    RunResult { outcome, turns: progress.turns, tokens: progress.tokens, answer_raw, answer_text: progress.answer_text }
}

#[allow(clippy::too_many_arguments)]
async fn turns(
    wire: &dyn Wire,
    base_url: &str,
    model: &str,
    key: &SecretKey,
    mcp: &mut McpChild,
    mut host: Option<&mut HostTools>,
    system: &str,
    question: &str,
    prior: &[PriorTurn],
    caps: &Caps,
    sink: &mut impl FnMut(AgentEvent),
    progress: &mut Progress,
) -> (Outcome, Option<Value>) {
    let Ok(client) = http_client(caps.request) else { return (failed("unreachable"), None) };
    let mut tools: Vec<ToolDef> = match mcp.list_tools().await {
        Ok(listed) => listed.into_iter().map(|t| ToolDef { name: t.name, description: t.description, schema: t.input_schema }).collect(),
        Err(code) => return (from_mcp(code), None),
    };
    if let Some(host) = &host {
        tools.extend(host.defs());
    }
    let schema = serde_json::from_str(ANSWER_SCHEMA).expect("ANSWER_SCHEMA is JSON");
    tools.push(ToolDef { name: SUBMIT_ANSWER.into(), description: SUBMIT_ANSWER_DESCRIPTION.into(), schema });

    let mut history = Vec::new();
    for t in prior {
        wire.push_user(&mut history, &t.question);
        wire.push_assistant_text(&mut history, &t.answer);
    }
    wire.push_user(&mut history, question);
    let mut nudged = false;
    loop {
        if progress.turns >= caps.turns {
            return (Outcome::TurnsReached, None);
        }
        progress.turns += 1;
        let mut retried = false;
        let (status, body) = loop {
            let request = match wire.request(base_url, key, model, system, &history, &tools) {
                Ok(r) => r,
                Err(f) => return (failed(f.code()), None),
            };
            let sending = client.request(request.method, &request.url).headers(request.headers).body(request.body).send();
            let res = match tokio::time::timeout(caps.first_byte, sending).await {
                Ok(Ok(res)) => res,
                Ok(Err(e)) => return (transport(&e), None),
                // No reply started in time: ask once more, then give up as unreachable.
                Err(_) if retried => return (failed("unreachable"), None),
                Err(_) => {
                    retried = true;
                    tokio::time::sleep(wait_before_retry(caps, None)).await;
                    continue;
                }
            };
            let status = res.status().as_u16();
            let retry_after = res.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).map(str::to_string);
            let body = match read_body(res).await {
                Ok(body) => body,
                Err(BodyError::TooLong) => return (failed("provider_error"), None),
                Err(BodyError::Read(e)) => return (transport(&e), None),
            };
            if retried || !RETRIED.contains(&status) {
                break (status, body);
            }
            retried = true;
            tokio::time::sleep(wait_before_retry(caps, retry_after.as_deref())).await;
        };
        let reply = match wire.parse(status, &body) {
            Ok(r) => r,
            Err(f) => return (Outcome::Failed { code: f.code().into(), detail: Some(provider_detail(status, &body, key)) }, None),
        };
        if let Some(t) = reply.tokens {
            progress.tokens = Some(progress.tokens.unwrap_or(0) + t);
        }
        if reply.refused {
            return (failed("refused"), None);
        }
        if reply.calls.iter().any(|c| c.name != SUBMIT_ANSWER && !offers(&c.name) && !host.as_ref().is_some_and(|h| h.offers(&c.name))) {
            return (failed("unexpected_tool"), None);
        }
        if let Some(answer) = reply.calls.iter().find(|c| c.name == SUBMIT_ANSWER) {
            progress.answer_text = Some(reply.text);
            return (Outcome::Answered, Some(answer.args.clone()));
        }
        if progress.tokens.is_some_and(|t| t >= caps.tokens) {
            return (Outcome::TokensReached, None);
        }
        wire.push_assistant(&mut history, &reply);
        if reply.calls.is_empty() {
            if nudged {
                return (failed("no_answer"), None);
            }
            nudged = true;
            wire.push_user(&mut history, NUDGE);
            continue;
        }
        let mut results = Vec::with_capacity(reply.calls.len());
        for (i, call) in reply.calls.iter().enumerate() {
            if i >= MAX_CALLS_PER_REPLY {
                let text = format!("Only the first {MAX_CALLS_PER_REPLY} calls in a reply run; this one didn't. Call it again if you still need it.");
                results.push(ToolResult { id: call.id.clone(), name: call.name.clone(), text, is_error: true });
                continue;
            }
            match run_tool(mcp, host.as_deref_mut(), call, sink).await {
                Ok(r) => results.push(r),
                Err(code) => return (from_mcp(code), None),
            }
        }
        wire.push_results(&mut history, &results);
    }
}

/// One call: on the host's own tools when it offers the name, else on the child. `Err` is a dead child; a refusal
/// by the tool is a result the model reads. The event goes out once the call is checked, before it runs.
async fn run_tool(mcp: &mut McpChild, host: Option<&mut HostTools>, call: &ToolCall, sink: &mut impl FnMut(AgentEvent)) -> Result<ToolResult, String> {
    let result = |text: String, is_error: bool| ToolResult { id: call.id.clone(), name: call.name.clone(), text, is_error };
    if !call.args.is_object() {
        return Ok(result(BAD_ARGUMENTS.into(), true));
    }
    if let Some(host) = host.filter(|h| h.offers(&call.name)) {
        let reply = match host.begin(&call.name, &call.args) {
            Call::Refused(reply) => {
                sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: None });
                reply
            }
            // The words go out with the request, so the person reads them as they leave, not before.
            Call::Search(query) => {
                sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: Some(query.as_str().to_string()) });
                host.search(query).await
            }
        };
        return Ok(result(reply.text, reply.is_error));
    }
    sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: None });
    let reply = mcp.call(&call.name, call.args.clone()).await?;
    Ok(result(reply.text, reply.is_error))
}

/// Statuses that mean "try again shortly": rate limited, server error, overloaded.
const RETRIED: [u16; 3] = [429, 500, 503];

/// The reply's `Retry-After` in whole seconds (the date form is not read), cut to `retry_after_max`;
/// without one, `retry_wait` and up to a quarter of it again.
fn wait_before_retry(caps: &Caps, retry_after: Option<&str>) -> Duration {
    if let Some(secs) = retry_after.and_then(|v| v.trim().parse::<u64>().ok()) {
        return Duration::from_secs(secs).min(caps.retry_after_max);
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    caps.retry_wait + (caps.retry_wait / 4).mul_f64(f64::from(nanos % 1000) / 1000.0)
}

/// A request that never got a full answer: out of time, or the provider could not be reached.
fn transport(e: &reqwest::Error) -> Outcome {
    if e.is_timeout() { Outcome::TimedOut } else { failed("unreachable") }
}

/// The child's codes pass through as the failure code, except the cancel the child saw itself.
pub fn from_mcp(code: String) -> Outcome {
    if code == "mcp_cancelled" { Outcome::Cancelled } else { Outcome::Failed { code, detail: None } }
}
