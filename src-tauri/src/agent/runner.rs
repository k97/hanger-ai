//! The provider run: one loop between a model's HTTP API and Hanger's own MCP
//! child. The model sees the child's tools and one more, `submit_answer`, whose
//! arguments are the answer. Every provider-specific byte lives in `wire`; this
//! file never reads into a history or a reply it did not build.
//!
//! Ends, in the order they are checked each turn: a refusal (`failed: refused`);
//! a call to a tool Hanger did not offer (`failed: unexpected_tool`, and nothing
//! in that reply is called); `submit_answer` (`Answered`, the raw arguments go
//! back for `answer::validate_in`); the token cap; the turn cap. A reply with
//! text and no call gets one nudge, then `failed: no_answer`. A reply's calls run in
//! order, the first `MAX_CALLS_PER_REPLY` of them; the others get an error result.
//!
//! The key is only ever handed to `Wire::request`, which exposes it once per
//! request, into a header. A failure is a fixed code; no response body is kept.
//! Nothing here prints or logs.

use std::time::Duration;

use serde_json::Value;

use super::answer::ANSWER_SCHEMA;
use super::event::{AgentEvent, Outcome};
use super::keystore::SecretKey;
use super::mcp_client::McpChild;
use super::run::RUN_TIMEOUT;
use super::wire::{http_client, read_body, BodyError, ToolCall, ToolDef, ToolResult, Wire};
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
}

impl Default for Caps {
    fn default() -> Self {
        Caps { turns: TURN_CAP, tokens: TOKEN_CAP, request: Duration::from_secs(120), wall: RUN_TIMEOUT }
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
}

/// `AGENT_SYSTEM_PROMPT` and the one sentence that tells the model how to finish.
pub fn system_prompt() -> String {
    format!("{AGENT_SYSTEM_PROMPT}\n{ENDING}")
}

fn failed(code: &str) -> Outcome {
    Outcome::Failed { code: code.into() }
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
}

/// Run `question` to an end after the thread's `prior` turns, which go in as plain text with no
/// tool calls or results. `mcp` is a started child; `cancel` is the token it was started with.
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
    let mut progress = Progress::default();
    let mut watch = cancel.clone();
    let (outcome, answer_raw) = tokio::select! {
        biased;
        r = turns(wire, base_url, model, key, mcp, system, question, prior, caps, sink, &mut progress) => r,
        _ = watch.cancelled() => (Outcome::Cancelled, None),
        _ = tokio::time::sleep(caps.wall) => (Outcome::TimedOut, None),
    };
    RunResult { outcome, turns: progress.turns, tokens: progress.tokens, answer_raw }
}

#[allow(clippy::too_many_arguments)]
async fn turns(
    wire: &dyn Wire,
    base_url: &str,
    model: &str,
    key: &SecretKey,
    mcp: &mut McpChild,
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
        let request = match wire.request(base_url, key, model, system, &history, &tools) {
            Ok(r) => r,
            Err(f) => return (failed(f.code()), None),
        };
        let sent = client.request(request.method, &request.url).headers(request.headers).body(request.body).send().await;
        let (status, body) = match sent {
            Ok(res) => {
                let status = res.status().as_u16();
                match read_body(res).await {
                    Ok(body) => (status, body),
                    Err(BodyError::TooLong) => return (failed("provider_error"), None),
                    Err(BodyError::Read(e)) => return (transport(&e), None),
                }
            }
            Err(e) => return (transport(&e), None),
        };
        let reply = match wire.parse(status, &body) {
            Ok(r) => r,
            Err(f) => return (failed(f.code()), None),
        };
        if let Some(t) = reply.tokens {
            progress.tokens = Some(progress.tokens.unwrap_or(0) + t);
        }
        if reply.refused {
            return (failed("refused"), None);
        }
        if reply.calls.iter().any(|c| c.name != SUBMIT_ANSWER && !offers(&c.name)) {
            return (failed("unexpected_tool"), None);
        }
        if let Some(answer) = reply.calls.iter().find(|c| c.name == SUBMIT_ANSWER) {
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
            match run_tool(mcp, call, sink).await {
                Ok(r) => results.push(r),
                Err(code) => return (from_mcp(code), None),
            }
        }
        wire.push_results(&mut history, &results);
    }
}

/// One call on the child. `Err` is a dead child; a refusal by the tool is a result the model reads.
async fn run_tool(mcp: &mut McpChild, call: &ToolCall, sink: &mut impl FnMut(AgentEvent)) -> Result<ToolResult, String> {
    let result = |text: String, is_error: bool| ToolResult { id: call.id.clone(), name: call.name.clone(), text, is_error };
    if !call.args.is_object() {
        return Ok(result(BAD_ARGUMENTS.into(), true));
    }
    sink(AgentEvent::ToolCalled { tool: call.name.clone() });
    let reply = mcp.call(&call.name, call.args.clone()).await?;
    Ok(result(reply.text, reply.is_error))
}

/// A request that never got a full answer: out of time, or the provider could not be reached.
fn transport(e: &reqwest::Error) -> Outcome {
    if e.is_timeout() { Outcome::TimedOut } else { failed("unreachable") }
}

/// The child's codes pass through as the failure code, except the cancel the child saw itself.
pub fn from_mcp(code: String) -> Outcome {
    if code == "mcp_cancelled" { Outcome::Cancelled } else { Outcome::Failed { code } }
}
