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
//! Three variants, one attempt each, stopping after the first model turn:
//!   A  the production system prompt and a tool set of a stand-in `list_engines` plus `submit_answer`
//!   B  A plus "Before you call any function, write one short sentence saying what you are about to do."
//!   C  B with `generationConfig.thinkingConfig.includeThoughts = true`
//!
//! The request is the production wire's own (`Wire::request`: the `x-goog-api-key` header, the
//! `functionDeclarations` cut, `ANSWER_SCHEMA`, `AGENT_SYSTEM_PROMPT`); only its path is swapped for
//! `:streamGenerateContent?alt=sse`. The key lives in a `MemoryStore`, goes out in that one header, and
//! every printed line is kept and checked at the end not to contain it.

use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};
use tauri_app_lib::agent::answer::ANSWER_SCHEMA;
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::runner::{system_prompt, SUBMIT_ANSWER, SUBMIT_ANSWER_DESCRIPTION};
use tauri_app_lib::agent::wire::{http_client, wire, ToolDef};

const QUESTION: &str = "Which engines are on this Mac?";
const DEFAULT_MODEL: &str = "gemini-flash-lite-latest";
const PROSE_FIRST: &str = "Before you call any function, write one short sentence saying what you are about to do.";
const MAX_EVENT_LINES: usize = 40;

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
    Call { name: String, keys: Vec<String>, bytes: usize, signed: bool },
}

impl Kind {
    fn show(&self) -> String {
        match self {
            Kind::Text(n) => format!("text({n})"),
            Kind::Thought(n) => format!("thought({n})"),
            Kind::Call { name, keys, bytes, signed } => format!("functionCall({name}, [{}], {bytes}{})", keys.join(","), if *signed { ", signed" } else { "" }),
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
                return Some(Kind::Call { name, keys, bytes: args.map_or(0, |a| a.to_string().len()), signed: p.get("thoughtSignature").is_some() });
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
}

fn analyse(frames: &[Value]) -> Facts {
    let (mut text, mut seen_call, mut prose, mut thoughts) = (0, false, None, 0);
    let mut calls: Vec<(String, usize, usize)> = Vec::new(); // (name, args bytes, event index)
    for (i, f) in frames.iter().enumerate() {
        for k in kinds(f) {
            match k {
                Kind::Text(n) if !seen_call => text += n,
                Kind::Text(_) => {}
                Kind::Thought(_) => thoughts += 1,
                Kind::Call { name, bytes, .. } => {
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
    Facts { events: frames.len(), calls: calls.len(), max_events_per_call, first_args_final, prose_before_call: prose, thought_parts: thoughts }
}

/// `responseId` and `modelVersion` values replaced by fixed placeholders.
fn redact_sse(raw: &str) -> String {
    let re = Regex::new(r#"("(responseId|modelVersion)"\s*:\s*")[^"]*""#).expect("a valid pattern");
    re.replace_all(raw, |c: &regex::Captures| format!("{}{}\"", &c[1], if &c[2] == "responseId" { "RESPONSE_ID" } else { "MODEL_VERSION" })).into_owned()
}

fn variant_system(v: char) -> String {
    if v == 'A' {
        system_prompt()
    } else {
        format!("{}\n{PROSE_FIRST}", system_prompt())
    }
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

async fn probe(v: char, model: &str, key: &SecretKey, secret: &str, say: &mut impl FnMut(String)) -> Run {
    let w = wire(Provider::Gemini);
    let mut history = Vec::new();
    w.push_user(&mut history, QUESTION);
    let req = w.request(w.origin(), key, model, &variant_system(v), &history, &tools()).expect("the production request builds");
    let url = req.url.replace(":generateContent", ":streamGenerateContent?alt=sse");
    let body = variant_body(v, serde_json::from_slice(&req.body).expect("the request body is JSON"));
    let client = http_client(Duration::from_secs(30)).expect("a client");
    let began = Instant::now();
    let mut resp = match client.post(&url).headers(req.headers).body(body.to_string()).send().await {
        Ok(r) => r,
        Err(e) => {
            say(format!("{v}: transport error: timeout={} connect={}", e.is_timeout(), e.is_connect()));
            return Run { status: 0, error_status: None, facts: None };
        }
    };
    let status = resp.status().as_u16();
    let ctype = resp.headers().get("content-type").and_then(|c| c.to_str().ok()).unwrap_or("-").to_string();
    say(format!("{v}: HTTP {status}, content-type {ctype}"));
    if !resp.status().is_success() {
        let text = resp.bytes().await.unwrap_or_default();
        let error_status = serde_json::from_slice::<Value>(&text).ok().and_then(|j| j.pointer("/error/status").and_then(Value::as_str).map(str::to_string));
        say(format!("{v}: error.status = {}", error_status.as_deref().unwrap_or("-")));
        return Run { status, error_status, facts: None };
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
    let values: Vec<Value> = frames.into_iter().map(|(_, f)| f).collect();
    let facts = analyse(&values);

    if let Ok(dir) = std::env::var("GEMINI_RECORD") {
        let text = String::from_utf8_lossy(&raw);
        if text.contains(secret) {
            say(format!("{v}: recording aborted, the body holds the key"));
        } else {
            std::fs::create_dir_all(&dir).expect("the record dir");
            std::fs::write(std::path::Path::new(&dir).join(format!("gemini-stream-{v}.sse")), redact_sse(&text)).expect("the recording");
            say(format!("{v}: recorded {} bytes to gemini-stream-{v}.sse", text.len()));
        }
    }
    Run { status, error_status: None, facts: Some(facts) }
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

#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn gemini_streams_a_function_call() {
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
    say(format!("K0 probe: model = {model}; variants A (production prompt), B (prose-first), C (B + includeThoughts)"));
    let mut rows = Vec::new();
    for v in ['A', 'B', 'C'] {
        let run = probe(v, &model, &key, &secret, &mut say).await;
        rows.push(row(v, &run));
    }
    say("SUMMARY (variant | status | Q1 args | Q2 prose | Q2 thoughts)".into());
    for r in rows {
        say(r);
    }
    assert!(!lines.iter().any(|l| l.contains(&secret)), "the key appeared in printed output");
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
    assert_eq!(f, Facts { events: 1, calls: 1, max_events_per_call: 1, first_args_final: None, prose_before_call: None, thought_parts: 0 });
    assert_eq!(kinds(&frames_of(WHOLE)[0]), vec![Kind::Call { name: "list_engines".into(), keys: vec![], bytes: 2, signed: true }]);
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
fn the_recording_loses_the_response_id_and_model_version_only() {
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
    assert_eq!(variant_system('A'), system_prompt());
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
