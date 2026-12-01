//! The provider run: one loop between a model's HTTP API and Hanger's own MCP
//! child. The model sees the child's tools and one more, `submit_answer`, whose
//! arguments are the answer. Every provider-specific byte lives in `wire`; this
//! file never reads into a history or a reply it did not build.
//!
//! Ends, in the order they are checked each turn: a refusal (`failed: refused`);
//! a call to a tool Hanger did not offer (`failed: unexpected_tool`, and nothing
//! in that reply is called); `submit_answer` (`Answered`; the raw arguments and that reply's
//! own text go back. The prompt asks for text blocks inside the call, and those are the answer. When the reply
//! had prose and the call holds no text block with anything in it, the prose leads the answer: the defined
//! fallback, `answer::with_leading_text`, then `answer::validate_in` cleans and caps it like any text. An earlier
//! reply's text is never carried); the token cap; the turn cap. A reply with
//! text and no call gets one nudge, then `failed: no_answer`. A reply's calls run in
//! order, the first `MAX_CALLS_PER_REPLY` of them; the others get an error result.
//!
//! The runner also offers the run's host tools (`host_tools`: `search_skills`, and `propose_install_skill` for a run built with an installer) after the child's: a call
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
//!
//! A run streams when `Caps::stream` is set and the provider has a stream assembler (`Wire::assembler`, Gemini only
//! today; `Wire::streams` decides it for a real run and is false for all three). A 2xx `text/event-stream` reply is read
//! frame by frame (`sse`): the assembler turns the frames into the body the non-streaming call would have returned, which
//! `Wire::parse` reads unchanged, and each frame's text goes out as a `text_delta`, cleaned and counted against
//! `TEXT_CAP` for the turn. Only a streaming run sends `turn_started`, `text_delta`, `tool_finished` and `turn_ended`. A
//! stream has no 120 s total: `Caps::idle` bounds each wait for bytes. Quiet before any text was shown gets the one silent
//! retry; quiet after, or any failure inside the stream (an error frame, a cut), ends the run and is not retried.
//! A streaming run also asks for its answer as prose first, then in `submit_answer`'s text block (`system_prompt(true)`,
//! contract F); a run that does not stream keeps the prompt it had.
//! A run that a provider's reply ended also says which internal path did (`RunResult::ended`, a fixed `Ended` class), since
//! several share the code `provider_error`. It is not an event and is never sent.
//! Nothing here prints or logs.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use serde_json::Value;

use super::answer::{clean_text, ANSWER_SCHEMA, TEXT_CAP};
use super::event::{AgentEvent, Outcome};
use super::host_tools::{Call, HostTools, InstallCall};
use super::keystore::SecretKey;
use super::mcp_client::McpChild;
use super::run::RUN_TIMEOUT;
use super::sse::{SseError, SseReader};
use super::wire::{http_client, provider_detail, read_body, stream_client, BodyError, Rejected, ToolCall, ToolDef, ToolResult, Wire};
use crate::engine_status::stream::CancelToken;
use crate::mcp_server::agent::offers;
pub use crate::mcp_server::strings::AGENT_SYSTEM_PROMPT;
use crate::mcp_server::strings::STREAM_ANSWER_SENTENCE;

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
    /// One HTTP request, from the first byte sent to the last read. A stream has no such total.
    pub request: Duration,
    /// The whole run, tool calls included.
    pub wall: Duration,
    /// How long a provider may take to start replying (its response headers). A non-streaming reply
    /// starts when it is whole, so this is also the longest a reply may take to generate; a stream's
    /// headers arrive at once, so for one it bounds only them (`idle` bounds the rest).
    pub first_byte: Duration,
    /// The wait before the one retry of a 429, 500 or 503, before jitter (up to a quarter of it).
    pub retry_wait: Duration,
    /// The longest a `Retry-After` is honoured.
    pub retry_after_max: Duration,
    /// Ask the provider for a stream and send the preview events. Only a provider with a stream assembler
    /// streams; for the others this changes nothing. Off by default: `Wire::streams` decides it for a real run.
    pub stream: bool,
    /// The longest a stream may go without a byte before the run gives up on it (`unreachable`, after one silent retry if nothing was shown).
    pub idle: Duration,
}

impl Default for Caps {
    fn default() -> Self {
        Caps { turns: TURN_CAP, tokens: TOKEN_CAP, request: Duration::from_secs(120), wall: RUN_TIMEOUT, first_byte: Duration::from_secs(30), retry_wait: Duration::from_secs(2), retry_after_max: Duration::from_secs(10), stream: false, idle: Duration::from_secs(30) }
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
    /// The text of the reply that carried `submit_answer`, whatever the arguments held. It leads the answer
    /// only when the call holds no text block (`answer::with_leading_text`, the defined fallback). An earlier
    /// reply's text is never carried over.
    pub answer_text: Option<String>,
    /// Which internal path ended a run that failed on a provider's reply, as a fixed class (`None` for a run that
    /// answered or ended some other way). For a test or a report to tell apart failures that share one outcome code;
    /// nothing sends it anywhere.
    pub ended: Option<Ended>,
}

/// The internal reason a reply ended a run, whatever code the person sees. A fixed set: no variant carries provider text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// A stream held an `error` object (its words reach `detail`, cleaned).
    StreamErrorFrame,
    /// A stream frame the assembler could not read (not JSON).
    StreamFrameRefused,
    /// A stream closed with no finish event.
    StreamNoFinish,
    /// A stream's bytes were not UTF-8.
    StreamNotUtf8,
    /// A stream passed `MAX_BODY_BYTES`.
    StreamTooLong,
    /// No byte for `Caps::idle`.
    StreamIdle,
    /// The connection failed or timed out while a reply was being read.
    Transport,
    /// A body read whole passed `MAX_BODY_BYTES`.
    BodyTooLong,
    /// `Wire::parse` refused the body, whole or assembled: an HTTP error status, or a 2xx the wire cannot read
    /// (a finish reason other than a stop, no usable content). `detail.http_status` tells them apart.
    ReplyRejected,
    /// The provider declined to answer.
    Refused,
    /// A call to a tool Hanger did not offer.
    UnexpectedTool,
    /// A second reply with no `submit_answer`, after the nudge.
    NoAnswer,
}

/// `AGENT_SYSTEM_PROMPT` and the one sentence that tells the model how to finish. A run that streams gets one more
/// sentence, `STREAM_ANSWER_SENTENCE`; a run that does not gets the prompt it always had.
pub fn system_prompt(stream: bool) -> String {
    let prompt = format!("{AGENT_SYSTEM_PROMPT}\n{ENDING}");
    if stream { format!("{prompt}\n{STREAM_ANSWER_SENTENCE}") } else { prompt }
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
    ended: Option<Ended>,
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
    RunResult { outcome, turns: progress.turns, tokens: progress.tokens, answer_raw, answer_text: progress.answer_text, ended: progress.ended }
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
    // A provider with no stream assembler (Anthropic and OpenAI for now) never streams, whatever `caps.stream` says.
    let streaming = caps.stream && wire.assembler().is_some();
    let Ok(client) = (if streaming { stream_client() } else { http_client(caps.request) }) else { return (failed("unreachable"), None) };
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
        let turn = progress.turns;
        if streaming {
            sink(AgentEvent::TurnStarted { turn });
        }
        let mut retried = false;
        let (status, body) = loop {
            let built = if streaming { wire.stream_request(base_url, key, model, system, &history, &tools) } else { wire.request(base_url, key, model, system, &history, &tools) };
            let request = match built {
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
            // A 2xx that is not an event stream (a gateway that ignored the request) is read whole, as today.
            if streaming && (200..300).contains(&status) && is_event_stream(&res) {
                match read_stream(res, wire, caps, turn, key, sink).await {
                    Streamed::Body(body) => break (status, body),
                    // Quiet before anything reached the sink: ask once more, like a reply that never started.
                    Streamed::Idle { shown: false } if !retried => {
                        retried = true;
                        tokio::time::sleep(wait_before_retry(caps, None)).await;
                        continue;
                    }
                    Streamed::Idle { .. } => {
                        progress.ended = Some(Ended::StreamIdle);
                        return (failed("unreachable"), None);
                    }
                    Streamed::Failed(outcome, why) => {
                        progress.ended = Some(why);
                        return (outcome, None);
                    }
                }
            }
            // The stream client has no total timeout, so a body read whole (a 2xx that is not an event stream, or an error
            // reply) is bounded here by `Caps::request`, as the plain client bounds it. Elapsed is `timed_out`, as `transport` says.
            let read = if streaming {
                match tokio::time::timeout(caps.request, read_body(res)).await {
                    Ok(read) => read,
                    Err(_) => return (Outcome::TimedOut, None),
                }
            } else {
                read_body(res).await
            };
            let body = match read {
                Ok(body) => body,
                Err(BodyError::TooLong) => {
                    progress.ended = Some(Ended::BodyTooLong);
                    return (failed("provider_error"), None);
                }
                Err(BodyError::Read(e)) => {
                    progress.ended = Some(Ended::Transport);
                    return (transport(&e), None);
                }
            };
            if retried || !RETRIED.contains(&status) {
                break (status, body);
            }
            retried = true;
            tokio::time::sleep(wait_before_retry(caps, retry_after.as_deref())).await;
        };
        let reply = match wire.parse(status, &body) {
            Ok(r) => r,
            Err(f) => {
                progress.ended = Some(Ended::ReplyRejected);
                return (Outcome::Failed { code: f.code().into(), detail: Some(provider_detail(status, &body, key)) }, None);
            }
        };
        if let Some(t) = reply.tokens {
            progress.tokens = Some(progress.tokens.unwrap_or(0) + t);
        }
        if reply.refused {
            progress.ended = Some(Ended::Refused);
            return (failed("refused"), None);
        }
        if reply.calls.iter().any(|c| c.name != SUBMIT_ANSWER && !offers(&c.name) && !host.as_ref().is_some_and(|h| h.offers(&c.name))) {
            progress.ended = Some(Ended::UnexpectedTool);
            return (failed("unexpected_tool"), None);
        }
        let submitted = reply.calls.iter().find(|c| c.name == SUBMIT_ANSWER);
        if streaming {
            // `submit_answer` ends the run before any other call in its reply runs.
            let runs = if submitted.is_some() { 0 } else { reply.calls.len().min(MAX_CALLS_PER_REPLY) };
            sink(AgentEvent::TurnEnded { turn, calls: runs as u32 });
        }
        if let Some(answer) = submitted {
            progress.answer_text = Some(reply.text);
            return (Outcome::Answered, Some(answer.args.clone()));
        }
        if progress.tokens.is_some_and(|t| t >= caps.tokens) {
            return (Outcome::TokensReached, None);
        }
        wire.push_assistant(&mut history, &reply);
        if reply.calls.is_empty() {
            if nudged {
                progress.ended = Some(Ended::NoAnswer);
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
            match run_tool(mcp, host.as_deref_mut(), call, streaming, sink).await {
                Ok(r) => results.push(r),
                Err(code) => return (from_mcp(code), None),
            }
        }
        wire.push_results(&mut history, &results);
    }
}

/// One call: on the host's own tools when it offers the name, else on the child. `Err` is a dead child; a refusal
/// by the tool is a result the model reads. The event goes out once the call is checked, before it runs. When the run
/// streams, a call that was reported as called is reported as finished too, with no result text.
async fn run_tool(mcp: &mut McpChild, host: Option<&mut HostTools>, call: &ToolCall, streaming: bool, sink: &mut impl FnMut(AgentEvent)) -> Result<ToolResult, String> {
    let result = |text: String, is_error: bool| ToolResult { id: call.id.clone(), name: call.name.clone(), text, is_error };
    if !call.args.is_object() {
        return Ok(result(BAD_ARGUMENTS.into(), true));
    }
    if let Some(host) = host.filter(|h| h.offers(&call.name)) {
        let began = Instant::now();
        let reply = if let Some(install) = host.begin_install(&call.name, &call.args) {
            // The card the person reads carries the skill, so the step line says only that the tool was called.
            sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: None });
            match install {
                InstallCall::Refused(reply) => reply,
                InstallCall::Run(entry) => host.install(entry).await,
            }
        } else {
            match host.begin(&call.name, &call.args) {
                Call::Refused(reply) => {
                    sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: None });
                    reply
                }
                // The words go out with the request, so the person reads them as they leave, not before.
                Call::Search(query) => {
                    sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: Some(query.as_str().to_string()) });
                    host.search(query).await
                }
            }
        };
        if streaming {
            sink(AgentEvent::ToolFinished { tool: call.name.clone(), ok: !reply.is_error, ms: began.elapsed().as_millis() as u64 });
        }
        return Ok(result(reply.text, reply.is_error));
    }
    sink(AgentEvent::ToolCalled { tool: call.name.clone(), detail: None });
    let began = Instant::now();
    let reply = mcp.call(&call.name, call.args.clone()).await?;
    if streaming {
        sink(AgentEvent::ToolFinished { tool: call.name.clone(), ok: !reply.is_error, ms: began.elapsed().as_millis() as u64 });
    }
    Ok(result(reply.text, reply.is_error))
}

enum Streamed {
    /// The body the non-streaming call would have returned, for `Wire::parse`.
    Body(Vec<u8>),
    /// No byte for `Caps::idle`. `shown`: a preview text of this request has reached the sink.
    Idle { shown: bool },
    Failed(Outcome, Ended),
}

fn is_event_stream(res: &reqwest::Response) -> bool {
    res.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.trim_start().to_ascii_lowercase().starts_with("text/event-stream"))
}

/// The cleaned text of one frame as a `TextDelta`, cut at what is left of this turn's `TEXT_CAP` characters.
/// No `cut()`: that looks back for a break and cannot run on text still arriving.
fn preview(said: &str, turn: u32, room: &mut usize, shown: &mut bool, sink: &mut impl FnMut(AgentEvent)) {
    let text: String = clean_text(said).chars().take(*room).collect();
    if !text.is_empty() {
        *room -= text.chars().count();
        *shown = true;
        sink(AgentEvent::TextDelta { turn, text });
    }
}

/// A stream the assembler refused, as the run's failure. An error frame's words go through `provider_detail`, as a
/// failed reply's do: the run's key and key-shaped strings removed, 200 characters. The HTTP status is the stream's
/// own (a 2xx), since an error inside a stream has none of its own. Anything else the provider sent stays unread.
fn rejected(why: Rejected, status: u16, key: &SecretKey) -> Outcome {
    Outcome::Failed { code: "provider_error".into(), detail: why.body.map(|body| provider_detail(status, &body, key)) }
}

/// Why the assembler refused a frame: an error object (it kept the frame as the body) or a frame it could not read.
fn refused_frame(why: &Rejected) -> Ended {
    if why.body.is_some() { Ended::StreamErrorFrame } else { Ended::StreamFrameRefused }
}

/// The frames of a streamed reply through the provider's assembler, each text it carries sent as a preview,
/// until the stream ends. The body is `MAX_BODY_BYTES` at most, as a whole reply is.
async fn read_stream(mut res: reqwest::Response, wire: &dyn Wire, caps: &Caps, turn: u32, key: &SecretKey, sink: &mut impl FnMut(AgentEvent)) -> Streamed {
    let Some(mut assembler) = wire.assembler() else { return Streamed::Failed(failed("provider_error"), Ended::StreamNoFinish) };
    let status = res.status().as_u16();
    let (mut reader, mut room, mut shown) = (SseReader::default(), TEXT_CAP, false);
    loop {
        // The idle limit: each wait for bytes is bounded, and a byte resets it. Dropping `res` closes the connection.
        let chunk = match tokio::time::timeout(caps.idle, res.chunk()).await {
            Err(_) => return Streamed::Idle { shown },
            Ok(Ok(Some(chunk))) => chunk,
            Ok(Ok(None)) => break,
            Ok(Err(e)) => return Streamed::Failed(transport(&e), Ended::Transport),
        };
        let frames = match reader.feed(&chunk) {
            Ok(frames) => frames,
            Err(SseError::NotUtf8) => return Streamed::Failed(failed("provider_error"), Ended::StreamNotUtf8),
            Err(SseError::TooLong) => return Streamed::Failed(failed("provider_error"), Ended::StreamTooLong),
        };
        for frame in frames {
            match assembler.push(&frame) {
                Ok(said) => preview(&said, turn, &mut room, &mut shown, sink),
                Err(why) => {
                    let ended = refused_frame(&why);
                    return Streamed::Failed(rejected(why, status, key), ended);
                }
            }
        }
    }
    if let Some(frame) = reader.finish() {
        match assembler.push(&frame) {
            Ok(said) => preview(&said, turn, &mut room, &mut shown, sink),
            Err(why) => {
                    let ended = refused_frame(&why);
                    return Streamed::Failed(rejected(why, status, key), ended);
                }
        }
    }
    match assembler.finish() {
        Ok(body) => Streamed::Body(body),
        Err(why) => Streamed::Failed(rejected(why, status, key), Ended::StreamNoFinish),
    }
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
