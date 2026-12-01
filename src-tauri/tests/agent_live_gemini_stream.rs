//! K0 / T3.0, the keyed Gemini streaming probe (docs/plans/2026-12-01-ask-streaming-and-ai-elements.md,
//! section 3 and P3's T3.0). Ignored by default. The coordinator runs it:
//!
//!   cd src-tauri && GEMINI_KEY=... cargo test --test agent_live_gemini_stream -- --ignored --nocapture
//!
//! Optional: GEMINI_MODEL=<id> (default `gemini-flash-lite-latest`); GEMINI_RECORD=<dir> writes each
//! variant's raw SSE body to `<dir>/gemini-stream-<A|B|C>.sse`, with `responseId` and `modelVersion`
//! replaced by fixed placeholders and only after the body is checked not to hold the key. That is the
//! only write the test makes. The recording holds the model's own words; the coordinator decides what
//! to commit.
//!
//! It answers two questions from the real API, with counts and shapes only (no model text is printed):
//!   Q1  does `:streamGenerateContent?alt=sse` deliver a `functionCall`'s `args` in pieces, or whole?
//!   Q2  does any prompt variant put prose BEFORE the call in the same turn, and does
//!       `thinkingConfig.includeThoughts` produce thought parts?
//! K1 (the final answer turn) is the second ignored test: after `list_engines` has been answered, what
//! does the model write, and what does its `submit_answer` carry? Run it alone with
//!
//!   cd src-tauri && GEMINI_KEY=... cargo test --test agent_live_gemini_stream k1 -- --ignored --nocapture
//!
//! D production prompt; E plus "Write your answer as a short plain-text reply first, then call
//! submit_answer with only references (no text blocks)."; F plus "Before you call submit_answer, write
//! your whole answer in plain text, then call submit_answer with the references you used and put the same
//! text in a text block."; G is E with the references-only schema of the P2a contract (commit c862e698^).
//! D, E and F send the production `ANSWER_SCHEMA`. Per variant it prints event shapes and block kinds
//! (never text), and `GEMINI_RECORD` records `gemini-stream-<D|E|F|G>.sse` the same way.
//!
//! K2 repeats F and H (H = F's instruction with the references-only schema and "no text blocks") three
//! times each, interleaved, 400 ms apart, and tallies per variant: runs with prose before the call, the
//! prose lengths, runs whose call carried a text block, runs whose call carried references, and the times
//! to the first text event and the last event. Run it alone with
//!
//!   cd src-tauri && GEMINI_KEY=... cargo test --test agent_live_gemini_stream k2 -- --ignored --nocapture
//!
//! `GEMINI_RECORD` records only each variant's first run (`gemini-stream-F.sse`, `gemini-stream-H.sse`).
//!
//! K0: three variants, one attempt each, stopping after the first model turn:
//!   A  the production system prompt and a tool set of a stand-in `list_engines` plus `submit_answer`
//!   B  A plus "Before you call any function, write one short sentence saying what you are about to do."
//!   C  B with `generationConfig.thinkingConfig.includeThoughts = true`
//!
//! The request is the production wire's own (`Wire::request`: the `x-goog-api-key` header, the
//! `functionDeclarations` cut, `ANSWER_SCHEMA`, `AGENT_SYSTEM_PROMPT`); only its path is swapped for
//! `:streamGenerateContent?alt=sse`. The key lives in a `MemoryStore`, goes out in that one header, and
//! every printed line is kept and checked at the end not to contain it.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};
use tauri_app_lib::agent::answer::ANSWER_SCHEMA;
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::runner::{system_prompt, SUBMIT_ANSWER, SUBMIT_ANSWER_DESCRIPTION};
use tauri_app_lib::agent::wire::{http_client, wire, ToolDef, ToolResult};

const QUESTION: &str = "Which engines are on this Mac?";
const DEFAULT_MODEL: &str = "gemini-flash-lite-latest";
const PROSE_FIRST: &str = "Before you call any function, write one short sentence saying what you are about to do.";
const MAX_EVENT_LINES: usize = 40;
/// K1 variant E (and G): ask for the answer as prose first, references only in the call.
const PLAIN_THEN_REFS: &str = "Write your answer as a short plain-text reply first, then call submit_answer with only references (no text blocks).";
/// K1 variant F: the whole answer as prose, then the call with references and the same text in a text block.
const PLAIN_THEN_BOTH: &str = "Before you call submit_answer, write your whole answer in plain text, then call submit_answer with the references you used and put the same text in a text block.";
/// K2 variant H: F's instruction with the references-only schema, so the text goes in prose and only references in the call.
const PLAIN_THEN_REFS_ONLY: &str = "Before you call submit_answer, write your whole answer in plain text, then call submit_answer with only the references you used. The answer has no text blocks.";
/// The P2a `ANSWER_SCHEMA` (references only, no `text` kind), copied from `src/agent/answer.rs` at
/// commit c862e698^ (`git show c862e698^:src-tauri/src/agent/answer.rs`). Production still sends the
/// schema with `text`; this copy exists only so variant G can ask the real API about the old shape.
const REFS_ONLY_SCHEMA: &str = r#"{"type":"object","properties":{"blocks":{"type":"array","maxItems":50,"items":{"type":"object","properties":{"kind":{"type":"string","enum":["asset","engine","proposal"]},"asset_id":{"type":"string","maxLength":512},"engine_id":{"type":"string","maxLength":512},"proposal_id":{"type":"string","maxLength":512}},"required":["kind"]}}},"required":["blocks"]}"#;
/// What the stand-in `list_engines` returned to the model in K1: two engines, invented paths.
const ENGINES_RESULT: &str = r#"{"engines":[{"id":"claude-code","name":"Claude Code","found":true,"path":"~/.claude"},{"id":"codex","name":"Codex","found":true,"path":"~/.codex"}]}"#;

// ---- pure helpers (unit-tested below, no network) ----------------------------

/// The key from an environment value: trimmed, and absent when empty.
fn key_from(raw: Option<String>) -> Option<String> {
    raw.map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// Server-sent events, fed bytes as they arrive. A frame is one event's `data:` lines, joined with `\n`.
/// Handles `\r\n`, a line split across chunks, `data:` with or without the space, and ignores
/// comments and other fields.
#[derive(Default)]
struct SseFrames {
    line: Vec<u8>,
    data: Vec<String>,
}

impl SseFrames {
    fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for &b in bytes {
            if b != b'\n' {
                self.line.push(b);
                continue;
            }
            // Split on bytes, decode per line: a multibyte character cut by a chunk edge stays whole.
            let line = String::from_utf8_lossy(&self.line).trim_end_matches('\r').to_string();
            self.line.clear();
            if line.is_empty() {
                if !self.data.is_empty() {
                    out.push(self.data.drain(..).collect::<Vec<_>>().join("\n"));
                }
            } else if let Some(d) = line.strip_prefix("data:") {
                self.data.push(d.strip_prefix(' ').unwrap_or(d).to_string());
            }
        }
        out
    }
    /// The last event when the stream ends without a blank line after it.
    fn finish(&mut self) -> Vec<String> {
        self.feed(b"\n\n")
    }
}

#[derive(Debug, PartialEq)]
enum Kind {
    Text(usize),
    Thought(usize),
    /// `blocks` is the `kind` of each item in `args.blocks`, in order; never their text.
    Call { name: String, keys: Vec<String>, bytes: usize, signed: bool, blocks: Vec<String> },
}

impl Kind {
    fn show(&self) -> String {
        match self {
            Kind::Text(n) => format!("text({n})"),
            Kind::Thought(n) => format!("thought({n})"),
            Kind::Call { name, keys, bytes, signed, blocks } => {
                let blocks = if blocks.is_empty() { String::new() } else { format!(", blocks[{}]", blocks_summary(blocks)) };
                format!("functionCall({name}, [{}], {bytes}{}{blocks})", keys.join(","), if *signed { ", signed" } else { "" })
            }
        }
    }
}

/// The part kinds under `candidates[0].content.parts` of one frame, in order. Lengths are characters.
fn kinds(frame: &Value) -> Vec<Kind> {
    let parts = frame.pointer("/candidates/0/content/parts").and_then(Value::as_array).into_iter().flatten();
    parts
        .filter_map(|p| {
            if let Some(c) = p.get("functionCall") {
                let args = c.get("args");
                let keys = args.and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default();
                let name = c.get("name").and_then(Value::as_str).unwrap_or("?").to_string();
                let blocks = args.and_then(|a| a.get("blocks")).and_then(Value::as_array).map(|b| b.iter().map(|i| i.get("kind").and_then(Value::as_str).unwrap_or("?").to_string()).collect()).unwrap_or_default();
                return Some(Kind::Call { name, keys, bytes: args.map_or(0, |a| a.to_string().len()), signed: p.get("thoughtSignature").is_some(), blocks });
            }
            let n = p.get("text").and_then(Value::as_str)?.chars().count();
            Some(if p.get("thought") == Some(&json!(true)) { Kind::Thought(n) } else { Kind::Text(n) })
        })
        .collect()
}

#[derive(Debug, PartialEq)]
struct Facts {
    events: usize,
    calls: usize,
    /// The most events any one function name appeared in: 1 is "whole", more is "split".
    max_events_per_call: usize,
    /// For a split call: whether the first event's args are already the final size. None when not split.
    first_args_final: Option<bool>,
    /// Characters of non-thought text before the first functionCall part; None when there is none, or no call.
    prose_before_call: Option<usize>,
    thought_parts: usize,
    /// Characters of all non-thought text in the stream, before or after any call.
    text_chars: usize,
    /// The `kind` of each block in the last `submit_answer` call's args; None when it was never called.
    submit_blocks: Option<Vec<String>>,
}

/// `kind=count` pairs, sorted by kind: "engine=2,text=1".
fn blocks_summary(kinds: &[String]) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for k in kinds {
        *counts.entry(k).or_default() += 1;
    }
    counts.iter().map(|(k, n)| format!("{k}={n}")).collect::<Vec<_>>().join(",")
}

fn analyse(frames: &[Value]) -> Facts {
    let (mut text, mut seen_call, mut prose, mut thoughts, mut all_text, mut submit) = (0, false, None, 0, 0, None);
    let mut calls: Vec<(String, usize, usize)> = Vec::new(); // (name, args bytes, event index)
    for (i, f) in frames.iter().enumerate() {
        for k in kinds(f) {
            match k {
                Kind::Text(n) => {
                    all_text += n;
                    if !seen_call {
                        text += n;
                    }
                }
                Kind::Thought(_) => thoughts += 1,
                Kind::Call { name, bytes, blocks, .. } => {
                    if name == SUBMIT_ANSWER {
                        submit = Some(blocks);
                    }
                    if !seen_call {
                        seen_call = true;
                        prose = (text > 0).then_some(text);
                    }
                    calls.push((name, bytes, i));
                }
            }
        }
    }
    let events_of = |name: &str| {
        let mut idx: Vec<usize> = calls.iter().filter(|c| c.0 == name).map(|c| c.2).collect();
        idx.dedup();
        idx.len()
    };
    let max_events_per_call = calls.iter().map(|c| events_of(&c.0)).max().unwrap_or(0);
    // shortcut: compares by function name, so two parallel calls to one function read as a split; the printed per-event shapes tell them apart.
    let first_args_final = calls.first().filter(|c| events_of(&c.0) > 1).map(|first| calls.iter().rfind(|c| c.0 == first.0).is_some_and(|last| last.1 == first.1));
    Facts { events: frames.len(), calls: calls.len(), max_events_per_call, first_args_final, prose_before_call: prose, thought_parts: thoughts, text_chars: all_text, submit_blocks: submit }
}

/// A recording made committable: `responseId` and `modelVersion` become fixed placeholders, and each distinct
/// thinking signature and call id becomes `SIGNATURE_n` / `CALL_ID_n` (numbered in order of appearance, so the same
/// value keeps the same placeholder within one recording).
fn redact_sse(raw: &str) -> String {
    let re = Regex::new(r#"("(responseId|modelVersion)"\s*:\s*")[^"]*""#).expect("a valid pattern");
    let out = re.replace_all(raw, |c: &regex::Captures| format!("{}{}\"", &c[1], if &c[2] == "responseId" { "RESPONSE_ID" } else { "MODEL_VERSION" })).into_owned();
    let number = |out: String, field: &str, label: &str| {
        let re = Regex::new(&format!(r#"("{field}"\s*:\s*")([^"]*)""#)).expect("a valid pattern");
        let mut seen: Vec<String> = Vec::new();
        re.replace_all(&out, |c: &regex::Captures| {
            let n = seen.iter().position(|v| v == &c[2]).unwrap_or_else(|| {
                seen.push(c[2].to_string());
                seen.len() - 1
            });
            format!("{}{label}_{}\"", &c[1], n + 1)
        })
        .into_owned()
    };
    number(number(out, "thoughtSignature", "SIGNATURE"), "id", "CALL_ID")
}

/// The tools of a variant: the stand-in `list_engines` and `submit_answer` with the production schema,
/// or, for G, the references-only one.
fn variant_tools(v: char) -> Vec<ToolDef> {
    let mut t = tools();
    if matches!(v, 'G' | 'H') {
        t[1].schema = serde_json::from_str(REFS_ONLY_SCHEMA).expect("REFS_ONLY_SCHEMA is JSON");
    }
    t
}

/// The conversation of a variant. A-C: the question. D-G (K1): the question, the model's earlier
/// `list_engines` call replayed from the K0 recording A (its id and thought signature are real), and
/// the stand-in's two-engine result in the production wire's own `functionResponse` shape.
fn variant_history(v: char) -> Vec<Value> {
    let w = wire(Provider::Gemini);
    let mut history = Vec::new();
    w.push_user(&mut history, QUESTION);
    if !matches!(v, 'D'..='H') {
        return history;
    }
    let turn = frames_of(REC_A)[0]["candidates"][0]["content"].clone();
    let id = turn["parts"][0]["functionCall"]["id"].as_str().unwrap_or("").to_string();
    history.push(turn);
    w.push_results(&mut history, &[ToolResult { id, name: "list_engines".into(), text: ENGINES_RESULT.into(), is_error: false }]);
    history
}

/// A K1 summary line: whether prose came before the call and what blocks the call carried.
fn row_k1(v: char, r: &Run) -> String {
    let Some(f) = &r.facts else {
        let why = if r.status == 0 { "no response".to_string() } else { format!("HTTP {} {}", r.status, r.error_status.as_deref().unwrap_or("-")) };
        return format!("{v}: {why}; no stream");
    };
    let prose = f.prose_before_call.map_or("no".to_string(), |n| format!("yes {n} chars"));
    let blocks = f.submit_blocks.as_ref().map_or("no submit_answer call".to_string(), |b| format!("kinds=[{}]", blocks_summary(b)));
    format!("{v}: prose before call: {prose}; call blocks: {blocks}")
}

fn variant_system(v: char) -> String {
    let extra = match v {
        'A' | 'D' => return system_prompt(false),
        'E' | 'G' => PLAIN_THEN_REFS,
        'F' => PLAIN_THEN_BOTH,
        'H' => PLAIN_THEN_REFS_ONLY,
        _ => PROSE_FIRST,
    };
    format!("{}\n{extra}", system_prompt(false))
}

fn variant_body(v: char, mut body: Value) -> Value {
    if v == 'C' {
        body["generationConfig"]["thinkingConfig"] = json!({"includeThoughts": true});
    }
    body
}

// ---- the probe ----------------------------------------------------------------

struct Run {
    status: u16,
    error_status: Option<String>,
    facts: Option<Facts>,
    /// Milliseconds from the send to the first event holding non-thought text, and to the last event.
    first_text_ms: Option<u128>,
    last_ms: Option<u128>,
}

/// (the first event with non-thought text, the last event), in ms from the send.
fn timings(frames: &[(u128, Value)]) -> (Option<u128>, Option<u128>) {
    let first_text = frames.iter().find(|(_, f)| kinds(f).iter().any(|k| matches!(k, Kind::Text(n) if *n > 0))).map(|f| f.0);
    (first_text, frames.last().map(|f| f.0))
}

/// K2's per-variant tally over its runs (a failed run counts against every figure).
fn tally(v: char, runs: &[&Run]) -> String {
    let n = runs.len();
    let list = |items: Vec<Option<String>>| format!("[{}]", items.into_iter().map(|i| i.unwrap_or_else(|| "-".into())).collect::<Vec<_>>().join(","));
    let facts: Vec<Option<&Facts>> = runs.iter().map(|r| r.facts.as_ref()).collect();
    let blocks_with = |pred: &dyn Fn(&String) -> bool| facts.iter().filter(|f| f.and_then(|f| f.submit_blocks.as_ref()).is_some_and(|b| b.iter().any(pred))).count();
    let prose: Vec<Option<usize>> = facts.iter().map(|f| f.and_then(|f| f.prose_before_call)).collect();
    format!(
        "{v}: runs={n} ({} answered); prose before call={}/{n} lengths={}; call has text block={}/{n}; call has references={}/{n}; first text event ms={}; last event ms={}",
        facts.iter().flatten().count(),
        prose.iter().flatten().count(),
        list(prose.iter().map(|p| p.map(|n| n.to_string())).collect()),
        blocks_with(&|k| k == "text"),
        blocks_with(&|k| k != "text"),
        list(runs.iter().map(|r| r.first_text_ms.map(|m| m.to_string())).collect()),
        list(runs.iter().map(|r| r.last_ms.map(|m| m.to_string())).collect()),
    )
}

fn tools() -> Vec<ToolDef> {
    // `list_engines` stands in for the MCP child's tools; `submit_answer` is runner.rs's own pair
    // (SUBMIT_ANSWER, SUBMIT_ANSWER_DESCRIPTION, ANSWER_SCHEMA).
    vec![
        ToolDef { name: "list_engines".into(), description: "List the AI engines Hanger found on this Mac.".into(), schema: json!({"type": "object", "properties": {}}) },
        ToolDef { name: SUBMIT_ANSWER.into(), description: SUBMIT_ANSWER_DESCRIPTION.into(), schema: serde_json::from_str(ANSWER_SCHEMA).expect("ANSWER_SCHEMA is JSON") },
    ]
}

fn u(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_u64).map_or("-".into(), |n| n.to_string())
}

async fn probe(v: char, model: &str, key: &SecretKey, secret: &str, record: bool, say: &mut impl FnMut(String)) -> Run {
    let w = wire(Provider::Gemini);
    let req = w.request(w.origin(), key, model, &variant_system(v), &variant_history(v), &variant_tools(v)).expect("the production request builds");
    let url = req.url.replace(":generateContent", ":streamGenerateContent?alt=sse");
    let body = variant_body(v, serde_json::from_slice(&req.body).expect("the request body is JSON"));
    let client = http_client(Duration::from_secs(30)).expect("a client");
    let began = Instant::now();
    let mut resp = match client.post(&url).headers(req.headers).body(body.to_string()).send().await {
        Ok(r) => r,
        Err(e) => {
            say(format!("{v}: transport error: timeout={} connect={}", e.is_timeout(), e.is_connect()));
            return Run { status: 0, error_status: None, facts: None, first_text_ms: None, last_ms: None };
        }
    };
    let status = resp.status().as_u16();
    let ctype = resp.headers().get("content-type").and_then(|c| c.to_str().ok()).unwrap_or("-").to_string();
    say(format!("{v}: HTTP {status}, content-type {ctype}"));
    if !resp.status().is_success() {
        let text = resp.bytes().await.unwrap_or_default();
        let error_status = serde_json::from_slice::<Value>(&text).ok().and_then(|j| j.pointer("/error/status").and_then(Value::as_str).map(str::to_string));
        say(format!("{v}: error.status = {}", error_status.as_deref().unwrap_or("-")));
        return Run { status, error_status, facts: None, first_text_ms: None, last_ms: None };
    }

    let (mut sse, mut raw, mut frames, mut unparsed) = (SseFrames::default(), Vec::new(), Vec::<(u128, Value)>::new(), 0usize);
    let mut take = |frames_in: Vec<String>, at: u128, unparsed: &mut usize| {
        for f in frames_in {
            match serde_json::from_str::<Value>(&f) {
                Ok(j) => frames.push((at, j)),
                Err(_) => *unparsed += 1,
            }
        }
    };
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                raw.extend_from_slice(&chunk);
                take(sse.feed(&chunk), began.elapsed().as_millis(), &mut unparsed);
            }
            Ok(None) => break,
            Err(e) => {
                say(format!("{v}: stream error: timeout={}", e.is_timeout()));
                break;
            }
        }
    }
    take(sse.finish(), began.elapsed().as_millis(), &mut unparsed);

    say(format!("{v}: {} SSE data events ({unparsed} not JSON); first at {} ms, last at {} ms", frames.len(), frames.first().map_or(0, |f| f.0), frames.last().map_or(0, |f| f.0)));
    for (i, (at, f)) in frames.iter().enumerate().take(MAX_EVENT_LINES) {
        let parts: Vec<String> = kinds(f).iter().map(Kind::show).collect();
        let finish = f.pointer("/candidates/0/finishReason").and_then(Value::as_str).unwrap_or("-");
        let total = f.get("usageMetadata").map_or("-".into(), |m| u(m, "totalTokenCount"));
        say(format!("{v}:   event {i:>2} +{at} ms parts=[{}] finishReason={finish} usage.total={total}", parts.join(", ")));
    }
    if let Some(m) = frames.iter().rev().find_map(|(_, f)| f.get("usageMetadata")) {
        let carriers = frames.iter().filter(|(_, f)| f.get("usageMetadata").is_some()).count();
        say(format!("{v}: usageMetadata on {carriers} events; last: prompt={} candidates={} thoughts={} total={}", u(m, "promptTokenCount"), u(m, "candidatesTokenCount"), u(m, "thoughtsTokenCount"), u(m, "totalTokenCount")));
    }
    let (first_text_ms, last_ms) = timings(&frames);
    let values: Vec<Value> = frames.into_iter().map(|(_, f)| f).collect();
    let facts = analyse(&values);

    if let Some(dir) = record.then(|| std::env::var("GEMINI_RECORD").ok()).flatten() {
        let text = String::from_utf8_lossy(&raw);
        if text.contains(secret) {
            say(format!("{v}: recording aborted, the body holds the key"));
        } else {
            std::fs::create_dir_all(&dir).expect("the record dir");
            std::fs::write(std::path::Path::new(&dir).join(format!("gemini-stream-{v}.sse")), redact_sse(&text)).expect("the recording");
            say(format!("{v}: recorded {} bytes to gemini-stream-{v}.sse", text.len()));
        }
    }
    Run { status, error_status: None, facts: Some(facts), first_text_ms, last_ms }
}

fn row(v: char, r: &Run) -> String {
    let Some(f) = &r.facts else {
        let why = if r.status == 0 { "no response".to_string() } else { format!("HTTP {} {}", r.status, r.error_status.as_deref().unwrap_or("-")) };
        let thoughts = if v == 'C' { format!("thought parts: field rejected or run failed ({why})") } else { "thought parts: n/a".into() };
        return format!("{v} | {why} | functionCall: none observed | prose before call: n/a | {thoughts}");
    };
    let q1 = match (f.calls, f.max_events_per_call, f.first_args_final) {
        (0, _, _) => "functionCall: none in the stream".to_string(),
        (_, 1, _) => "functionCall args arrived whole in 1 event".to_string(),
        (_, n, fin) => format!("functionCall args split across {n} events (first event args {} final size)", if fin == Some(true) { "already" } else { "not yet" }),
    };
    let prose = match f.prose_before_call {
        Some(n) => format!("prose before call: yes {n} chars"),
        None => "prose before call: no".into(),
    };
    format!("{v} | HTTP {} | {q1} | {prose} | thought parts: {}", r.status, if f.thought_parts > 0 { format!("yes {}", f.thought_parts) } else { "no".into() })
}

/// Runs `variants` once each against the real API and prints `rows`; checks the key is in no printed line.
/// Requests go out in `plan` order, 400 ms apart; only the first run of each variant is recorded.
async fn run_live(title: &str, plan: &[char], row_of: fn(char, &Run) -> String, tallied: bool) {
    let Some(secret) = key_from(std::env::var("GEMINI_KEY").ok()) else {
        eprintln!("SKIPPED: GEMINI_KEY is not set, so no live request was made");
        return;
    };
    let store = MemoryStore::default();
    store.set(Provider::Gemini, &secret).unwrap();
    let key = store.get(Provider::Gemini).unwrap().unwrap();
    let model = std::env::var("GEMINI_MODEL").ok().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| DEFAULT_MODEL.into());

    let mut lines: Vec<String> = Vec::new();
    let mut say = |l: String| {
        println!("{l}");
        lines.push(l);
    };
    say(format!("{title}: model = {model}"));
    let mut runs: Vec<(char, Run)> = Vec::new();
    for &v in plan {
        if !runs.is_empty() {
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        let first = !runs.iter().any(|(seen, _)| *seen == v);
        let run = probe(v, &model, &key, &secret, first, &mut say).await;
        runs.push((v, run));
    }
    say("SUMMARY".into());
    for (v, run) in &runs {
        say(row_of(*v, run));
    }
    if tallied {
        let mut order: Vec<char> = Vec::new();
        for (v, _) in &runs {
            if !order.contains(v) {
                order.push(*v);
            }
        }
        say("TALLY".into());
        for v in order {
            say(tally(v, &runs.iter().filter(|(x, _)| *x == v).map(|(_, r)| r).collect::<Vec<_>>()));
        }
    }
    assert!(!lines.iter().any(|l| l.contains(&secret)), "the key appeared in printed output");
}

/// K0: variants A (production prompt), B (prose-first), C (B + includeThoughts), first turn.
#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn gemini_streams_a_function_call() {
    run_live("K0 probe, variants A (production prompt), B (prose-first), C (B + includeThoughts)", &['A', 'B', 'C'], row, false).await;
}

/// K1: the final answer turn, after `list_engines` has been answered. D (production prompt),
/// E (prose, then references only), F (prose, then references and the same text), G (E with the P2a schema).
#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn k1_final_answer_turn() {
    run_live("K1 probe, final answer turn, variants D (production), E (prose then refs), F (prose then refs + text), G (E + references-only schema)", &['D', 'E', 'F', 'G'], row_k1, false).await;
}

/// K2: F and H (F's instruction with the references-only schema), three runs each, interleaved, 400 ms apart,
/// each its own conversation replay. Prints a tally per variant.
#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn k2_prose_then_references_repeated() {
    run_live("K2 probe, F (prose then refs + text) against H (prose then refs only, references-only schema), three runs each", &['F', 'H', 'F', 'H', 'F', 'H'], row_k1, true).await;
}

// ---- unit tests over canned SSE text -----------------------------------------

fn frames_of(sse: &str) -> Vec<Value> {
    let mut p = SseFrames::default();
    let mut out = p.feed(sse.as_bytes());
    out.extend(p.finish());
    out.iter().map(|f| serde_json::from_str(f).unwrap()).collect()
}

const WHOLE: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"list_engines\",\"args\":{}},\"thoughtSignature\":\"x\"}],\"role\":\"model\"},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"totalTokenCount\":9}}\r\n\r\n";
const SPLIT: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"submit_answer\",\"args\":{\"blocks\":[]}}}]}}]}\n\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"submit_answer\",\"args\":{\"blocks\":[{\"kind\":\"text\",\"text\":\"hello\"}]}}}]},\"finishReason\":\"STOP\"}]}\n\n";
const TEXT_THEN_CALL: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Checking.\"}]}}]}\n\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\" Now.\"},{\"functionCall\":{\"name\":\"list_engines\",\"args\":{}}}]}}]}\n\n";
const THOUGHT: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"I should look.\",\"thought\":true}]}}]}\n\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"list_engines\",\"args\":{}}}]}}]}\n\n";

#[test]
fn a_whole_call_in_one_event() {
    let f = analyse(&frames_of(WHOLE));
    assert_eq!(f, Facts { events: 1, calls: 1, max_events_per_call: 1, first_args_final: None, prose_before_call: None, thought_parts: 0, text_chars: 0, submit_blocks: None });
    assert_eq!(kinds(&frames_of(WHOLE)[0]), vec![Kind::Call { name: "list_engines".into(), keys: vec![], bytes: 2, signed: true, blocks: vec![] }]);
}

#[test]
fn a_split_call_is_seen_and_its_first_event_is_not_final() {
    let f = analyse(&frames_of(SPLIT));
    assert_eq!((f.events, f.calls, f.max_events_per_call, f.first_args_final), (2, 2, 2, Some(false)));
}

#[test]
fn prose_before_the_call_is_counted_in_characters() {
    let f = analyse(&frames_of(TEXT_THEN_CALL));
    assert_eq!(f.prose_before_call, Some(14));
    assert_eq!(f.max_events_per_call, 1);
}

#[test]
fn a_thought_part_is_not_prose() {
    let f = analyse(&frames_of(THOUGHT));
    assert_eq!((f.thought_parts, f.prose_before_call), (1, None));
    assert_eq!(Kind::Thought(14).show(), "thought(14)");
}

#[test]
fn the_sse_parser_survives_crlf_split_chunks_comments_and_a_missing_final_blank_line() {
    let mut p = SseFrames::default();
    let mut got = p.feed(b": ping\r\nevent: message\r\ndata: {\"a\"");
    got.extend(p.feed(b":1}\r\n\r\ndata:{\"b\":2}\r"));
    got.extend(p.feed(b"\n\r\ndata: {\"c\":3}"));
    got.extend(p.finish());
    assert_eq!(got, vec![r#"{"a":1}"#, r#"{"b":2}"#, r#"{"c":3}"#]);
}

#[test]
fn a_multibyte_character_split_across_chunks_is_kept() {
    let line = "data: {\"t\":\"é\"}\n\n".as_bytes();
    let mut p = SseFrames::default();
    let mut got = p.feed(&line[..10]);
    got.extend(p.feed(&line[10..]));
    assert_eq!(got, vec!["{\"t\":\"é\"}"]);
}

#[test]
fn a_recording_loses_signatures_and_call_ids_to_numbered_placeholders_the_same_value_the_same_number() {
    let raw = "data: {\"parts\":[{\"functionCall\":{\"id\":\"call_9\",\"args\":{}},\"thoughtSignature\":\"Zm9v+YmFy/AAAA==\"}]}\n\ndata: {\"parts\":[{\"functionCall\":{\"id\":\"call_7\"},\"thoughtSignature\":\"c2Vjb25k\"},{\"functionCall\":{\"id\":\"call_9\"},\"thoughtSignature\":\"Zm9v+YmFy/AAAA==\"}]}\n\n";
    let out = redact_sse(raw);
    assert!(!out.contains("call_9") && !out.contains("call_7") && !out.contains("Zm9v") && !out.contains("c2Vjb25k"), "{out}");
    assert_eq!(out.matches("CALL_ID_1").count(), 2, "{out}");
    assert_eq!((out.matches("CALL_ID_2").count(), out.matches("SIGNATURE_1").count(), out.matches("SIGNATURE_2").count()), (1, 2, 1), "{out}");
}

#[test]
fn the_recording_loses_the_response_id_and_model_version_too() {
    let out = redact_sse("data: {\"responseId\": \"abc123\",\"modelVersion\":\"gemini-x-001\",\"keep\":\"abc123\"}\n\n");
    assert!(!out.contains("gemini-x-001") && out.contains("RESPONSE_ID") && out.contains("MODEL_VERSION"), "{out}");
    assert!(out.contains("\"keep\":\"abc123\""), "{out}");
}

#[test]
fn the_key_comes_trimmed_and_empty_means_skip() {
    assert_eq!(key_from(Some("  k \n".into())), Some("k".into()));
    assert_eq!(key_from(Some("  ".into())), None);
    assert_eq!(key_from(None), None);
}

#[test]
fn only_variant_c_asks_for_thoughts_and_only_b_and_c_ask_for_prose_first() {
    let base = json!({"generationConfig": {"maxOutputTokens": 1}});
    assert!(variant_body('A', base.clone()).pointer("/generationConfig/thinkingConfig").is_none());
    assert!(variant_body('B', base.clone()).pointer("/generationConfig/thinkingConfig").is_none());
    assert_eq!(variant_body('C', base).pointer("/generationConfig/thinkingConfig/includeThoughts"), Some(&json!(true)));
    assert_eq!(variant_system('A'), system_prompt(false));
    assert!(variant_system('B').ends_with(PROSE_FIRST) && variant_system('C').ends_with(PROSE_FIRST));
}

// ---- the recordings of the first live run (K0, 2026-12-01) ---------------------

const REC_A: &str = include_str!("fixtures/gemini-stream-A.sse");
const REC_B: &str = include_str!("fixtures/gemini-stream-B.sse");
const REC_C: &str = include_str!("fixtures/gemini-stream-C.sse");

#[test]
fn the_k0_recordings_say_whole_args_prose_before_the_call_and_no_thoughts() {
    let (a, b, c) = (analyse(&frames_of(REC_A)), analyse(&frames_of(REC_B)), analyse(&frames_of(REC_C)));
    // A: the call alone, in one event, then a closing event with finishReason.
    assert_eq!((a.calls, a.max_events_per_call, a.first_args_final, a.prose_before_call, a.thought_parts), (1, 1, None, None, 0));
    // B and C: two text events (4 then 42 characters) before the call, which is whole.
    for f in [&b, &c] {
        assert_eq!((f.calls, f.max_events_per_call, f.prose_before_call, f.thought_parts), (1, 1, Some(46), 0));
    }
    assert!([REC_A, REC_B, REC_C].iter().all(|r| !r.contains("AIza")), "a recording holds a key-shaped string");
}

// ---- K1: the final answer turn --------------------------------------------------

const ANSWER_CALL: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Two engines.\"}]}}]}\n\ndata: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"submit_answer\",\"args\":{\"blocks\":[{\"kind\":\"text\",\"text\":\"PRIVATEWORDS\"},{\"kind\":\"engine\",\"engine_id\":\"codex\"},{\"kind\":\"engine\",\"engine_id\":\"claude-code\"}]}}}]},\"finishReason\":\"STOP\"}]}\n\n";

#[test]
fn a_submit_answer_call_reports_its_block_kinds_and_never_their_text() {
    let frames = frames_of(ANSWER_CALL);
    let Kind::Call { blocks, .. } = &kinds(&frames[1])[0] else { panic!("a call") };
    assert_eq!(blocks, &["text", "engine", "engine"]);
    let shown = kinds(&frames[1])[0].show();
    assert!(shown.contains("blocks[engine=2,text=1]") && !shown.contains("PRIVATEWORDS"), "{shown}");
    let f = analyse(&frames);
    assert_eq!((f.prose_before_call, f.text_chars), (Some(12), 12));
    assert_eq!(f.submit_blocks, Some(vec!["text".to_string(), "engine".into(), "engine".into()]));
    assert_eq!(analyse(&frames_of(WHOLE)).submit_blocks, None, "list_engines is not submit_answer");
    assert_eq!(blocks_summary(&[]), "");
}

#[test]
fn the_final_turn_replays_the_recorded_call_and_answers_it() {
    assert_eq!(variant_history('A').len(), 1);
    let h = variant_history('D');
    assert_eq!(h.len(), 3);
    assert_eq!(h[0]["role"], "user");
    let call = &h[1]["parts"][0];
    assert_eq!((h[1]["role"].as_str(), call["functionCall"]["name"].as_str()), (Some("model"), Some("list_engines")));
    assert!(call["thoughtSignature"].is_string(), "the recorded signature goes back with the call");
    let reply = &h[2]["parts"][0]["functionResponse"];
    assert_eq!((h[2]["role"].as_str(), reply["name"].as_str()), (Some("user"), Some("list_engines")));
    assert_eq!(reply["id"], call["functionCall"]["id"]);
    let out: Value = serde_json::from_str(reply["response"]["output"].as_str().unwrap()).unwrap();
    assert_eq!(out["engines"].as_array().unwrap().len(), 2);
}

#[test]
fn only_variant_g_takes_the_references_only_schema() {
    let kinds_of = |v| variant_tools(v)[1].schema.pointer("/properties/blocks/items/properties/kind/enum").unwrap().clone();
    for v in ['A', 'D', 'E', 'F'] {
        assert_eq!(variant_tools(v)[0].name, "list_engines");
        assert_eq!(kinds_of(v), json!(["text", "asset", "engine", "proposal"]), "{v}");
    }
    assert_eq!(kinds_of('G'), json!(["asset", "engine", "proposal"]));
}

#[test]
fn the_final_turn_variants_add_their_own_sentence_to_the_production_prompt() {
    assert_eq!(variant_system('D'), system_prompt(false));
    assert!(variant_system('E').ends_with(PLAIN_THEN_REFS) && variant_system('E').starts_with(&system_prompt(false)));
    assert!(variant_system('F').ends_with(PLAIN_THEN_BOTH));
    assert_eq!(variant_system('G'), variant_system('E'));
    assert_eq!(variant_system('B'), variant_system('C'));
}

#[test]
fn the_k1_summary_line_names_prose_and_block_kinds() {
    let run = |prose, blocks: Option<Vec<&str>>| Run {
        status: 200,
        error_status: None,
        first_text_ms: None,
        last_ms: None,
        facts: Some(Facts { events: 2, calls: 1, max_events_per_call: 1, first_args_final: None, prose_before_call: prose, thought_parts: 0, text_chars: 0, submit_blocks: blocks.map(|b| b.into_iter().map(String::from).collect()) }),
    };
    assert_eq!(row_k1('E', &run(Some(30), Some(vec!["engine", "engine", "asset"]))), "E: prose before call: yes 30 chars; call blocks: kinds=[asset=1,engine=2]");
    assert_eq!(row_k1('D', &run(None, Some(vec!["text"]))), "D: prose before call: no; call blocks: kinds=[text=1]");
    assert_eq!(row_k1('D', &run(None, None)), "D: prose before call: no; call blocks: no submit_answer call");
    assert_eq!(row_k1('F', &Run { status: 400, error_status: Some("INVALID_ARGUMENT".into()), facts: None, first_text_ms: None, last_ms: None }), "F: HTTP 400 INVALID_ARGUMENT; no stream");
}

// ---- K2: repeated F and H -------------------------------------------------------

fn ran(prose: Option<usize>, blocks: Option<Vec<&str>>, first_text_ms: Option<u128>, last_ms: u128) -> Run {
    Run {
        status: 200,
        error_status: None,
        first_text_ms,
        last_ms: Some(last_ms),
        facts: Some(Facts { events: 3, calls: 1, max_events_per_call: 1, first_args_final: None, prose_before_call: prose, thought_parts: 0, text_chars: 0, submit_blocks: blocks.map(|b| b.into_iter().map(String::from).collect()) }),
    }
}

#[test]
fn timings_are_the_first_text_event_and_the_last_event() {
    let ev = |t, parts: Value| (t, json!({"candidates": [{"content": {"parts": parts}}]}));
    let frames = vec![
        ev(300, json!([{"text": ""}])),
        ev(410, json!([{"text": "thinking about it", "thought": true}])),
        ev(520, json!([{"text": "Two engines."}])),
        ev(900, json!([{"functionCall": {"name": "submit_answer", "args": {}}}])),
    ];
    assert_eq!(timings(&frames), (Some(520), Some(900)));
    assert_eq!(timings(&frames[3..]), (None, Some(900)));
    assert_eq!(timings(&[]), (None, None));
}

#[test]
fn the_tally_counts_prose_text_blocks_references_and_failures() {
    let a = ran(Some(119), Some(vec!["text", "engine"]), Some(450), 1200);
    let b = ran(None, Some(vec!["engine", "engine"]), None, 800);
    let failed = Run { status: 429, error_status: Some("RESOURCE_EXHAUSTED".into()), facts: None, first_text_ms: None, last_ms: None };
    assert_eq!(
        tally('F', &[&a, &b, &failed]),
        "F: runs=3 (2 answered); prose before call=1/3 lengths=[119,-,-]; call has text block=1/3; call has references=2/3; first text event ms=[450,-,-]; last event ms=[1200,800,-]"
    );
}

#[test]
fn variant_h_is_f_with_the_references_only_schema() {
    assert!(variant_system('H').ends_with(PLAIN_THEN_REFS_ONLY) && variant_system('H') != variant_system('F'));
    assert_eq!(variant_tools('H')[1].schema.pointer("/properties/blocks/items/properties/kind/enum").unwrap(), &json!(["asset", "engine", "proposal"]));
    assert_eq!(variant_tools('F')[1].schema.pointer("/properties/blocks/items/properties/kind/enum").unwrap().as_array().unwrap().len(), 4);
    assert_eq!(variant_history('H').len(), 3);
}

// ---- the recordings of the K1 and K2 live runs (2026-12-01, gemini-flash-lite-latest) ----
// The facts asserted are the ones docs/TODO.md T49 records for those runs.

const K1_D: &str = include_str!("fixtures/k1-D.sse");
const K1_E: &str = include_str!("fixtures/k1-E.sse");
const K1_F: &str = include_str!("fixtures/k1-F.sse");
const K1_G: &str = include_str!("fixtures/k1-G.sse");
const K2_F: &str = include_str!("fixtures/k2-F.sse");
const K2_H: &str = include_str!("fixtures/k2-H.sse");

/// Non-empty text events before the first functionCall event.
fn text_events_before_call(sse: &str) -> usize {
    let mut n = 0;
    for f in frames_of(sse) {
        let ks = kinds(&f);
        n += ks.iter().filter(|k| matches!(k, Kind::Text(c) if *c > 0)).count();
        if ks.iter().any(|k| matches!(k, Kind::Call { .. })) {
            break;
        }
    }
    n
}

fn submit_kinds(sse: &str) -> Vec<String> {
    analyse(&frames_of(sse)).submit_blocks.expect("a submit_answer call")
}

#[test]
fn k1_d_is_the_call_alone_with_a_text_block() {
    let f = analyse(&frames_of(K1_D));
    assert_eq!((f.prose_before_call, f.max_events_per_call), (None, 1));
    assert!(submit_kinds(K1_D).contains(&"text".to_string()));
}

#[test]
fn k1_e_has_no_prose_and_the_call_holds_engine_and_text_blocks() {
    assert_eq!(analyse(&frames_of(K1_E)).prose_before_call, None);
    let b = submit_kinds(K1_E);
    assert!(b.contains(&"engine".to_string()) && b.contains(&"text".to_string()), "{b:?}");
}

#[test]
fn k1_f_writes_119_chars_in_three_text_events_then_calls_with_engine_and_text_blocks() {
    assert_eq!(analyse(&frames_of(K1_F)).prose_before_call, Some(119));
    assert_eq!(text_events_before_call(K1_F), 3);
    let b = submit_kinds(K1_F);
    assert!(b.contains(&"engine".to_string()) && b.contains(&"text".to_string()), "{b:?}");
}

#[test]
fn k1_g_has_no_prose_and_only_engine_blocks() {
    assert_eq!(analyse(&frames_of(K1_G)).prose_before_call, None);
    let b = submit_kinds(K1_G);
    assert!(!b.is_empty() && b.iter().all(|k| k == "engine"), "{b:?}");
}

#[test]
fn k2_f_has_prose_before_a_call_with_a_text_block() {
    assert!(analyse(&frames_of(K2_F)).prose_before_call.is_some_and(|n| n > 0));
    assert!(submit_kinds(K2_F).contains(&"text".to_string()));
}

#[test]
fn k2_h_has_no_prose_and_only_engine_blocks() {
    assert_eq!(analyse(&frames_of(K2_H)).prose_before_call, None);
    let b = submit_kinds(K2_H);
    assert!(!b.is_empty() && b.iter().all(|k| k == "engine"), "{b:?}");
}

#[test]
fn no_recording_holds_a_key_or_the_key_header() {
    let all = [REC_A, REC_B, REC_C, K1_D, K1_E, K1_F, K1_G, K2_F, K2_H];
    for (i, r) in all.iter().enumerate() {
        assert!(!r.contains("AIza") && !r.to_lowercase().contains("x-goog-api-key"), "recording {i} holds a key-shaped string or the header name");
    }
}
