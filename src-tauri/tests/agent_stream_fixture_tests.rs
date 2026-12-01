//! The recorded Gemini streams under `tests/fixtures/`: what may sit in a committed recording, and
//! (below) what the assembler makes of each one. Recordings are real provider output, so they are
//! redacted before they are committed: ids, call ids and thinking signatures become numbered
//! placeholders (`RESPONSE_ID`, `MODEL_VERSION`, `CALL_ID_1`, `SIGNATURE_1`), the same ones in a
//! recording and in its golden file.
//!
//! The redaction (T2b.R) normalised the recordings' line endings: Gemini's stream is CRLF-framed and the
//! committed files have LF only, so these replays do not exercise the reader on the provider's own bytes.
//! CRLF, a lone CR and a CRLF split across two chunks are covered by the synthetic tests in `agent/sse.rs`
//! (split at every byte). The recordings were not re-recorded for this.

use std::fs;
use std::path::{Path, PathBuf};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// Runs of letters, digits, `_` and `-` that look like a credential, by the rule `wire::provider_detail` applies to
/// provider text (`redact_key_shapes`): a known prefix (`AIza`, `sk-`) at 20 characters or more, or 24 or more with an
/// upper-case letter, a lower-case one and a digit. A copy, because that function is private; if one moves, so must the other.
fn key_shaped_runs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut check = |run: &str| {
        let (upper, lower, digit) = (run.chars().any(|c| c.is_ascii_uppercase()), run.chars().any(|c| c.is_ascii_lowercase()), run.chars().any(|c| c.is_ascii_digit()));
        let prefixed = run.len() >= 20 && (run.starts_with("AIza") || run.starts_with("sk-"));
        if prefixed || (run.len() >= 24 && upper && lower && digit) {
            found.push(run.to_string());
        }
    };
    let mut run = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            run.push(c);
        } else {
            check(&run);
            run.clear();
        }
    }
    check(&run);
    found
}

/// Every recording and golden file the stream tests read: `*.sse` and `*.golden.json`, in `fixtures/` and `fixtures/stream/`.
fn stream_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in [Path::new(FIXTURES).to_path_buf(), Path::new(FIXTURES).join("stream")] {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with(".sse") || name.ends_with(".golden.json") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// A committed recording is redacted: no run in it can pass for a key or a thinking signature. Reports file and length only.
#[test]
fn no_recording_holds_a_key_shaped_run() {
    let files = stream_files();
    assert!(files.len() >= 9, "the recordings were not found: {files:?}");
    let mut bad = Vec::new();
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        for run in key_shaped_runs(&text) {
            bad.push(format!("{}: a {}-character run starting {:?}", path.file_name().unwrap().to_string_lossy(), run.len(), &run[..4]));
        }
    }
    assert!(bad.is_empty(), "key-shaped runs in committed recordings:\n{}", bad.join("\n"));
}

/// The check itself can fail: a planted 40-character mixed-case string and a provider prefix are caught, and the placeholders are not.
#[test]
fn the_hygiene_check_catches_a_planted_run_and_passes_the_placeholders() {
    assert_eq!(key_shaped_runs("a-b: Qw3rTy9uIo1pAs5dFg7hJk2lZx4cVb6nM8qWe0rT"), ["Qw3rTy9uIo1pAs5dFg7hJk2lZx4cVb6nM8qWe0rT"]);
    assert_eq!(key_shaped_runs("\"x\": \"AIzaSyA1b2C3d4E5f6G7h8I9j0K1l\""), ["AIzaSyA1b2C3d4E5f6G7h8I9j0K1l"]);
    assert!(key_shaped_runs("\"thoughtSignature\": \"SIGNATURE_12\", \"id\": \"CALL_ID_3\", \"responseId\": \"RESPONSE_ID\", \"modelVersion\": \"MODEL_VERSION\"").is_empty());
    assert!(key_shaped_runs("gemini-3.5-flash-lite and a lower-case run of twenty-four chars aaaaaaaaaaaaaaaaaaaaaaaa").is_empty());
}

// ---- the Gemini assembler against the recordings -----------------------------------------------------

use serde_json::{json, Value};
use tauri_app_lib::agent::answer::{validate, Block};
use tauri_app_lib::agent::keystore::Provider;
use tauri_app_lib::agent::sse::SseReader;
use tauri_app_lib::agent::wire::{wire, Rejected};
use tauri_app_lib::mcp_server::agent::Scope;

fn recording(name: &str) -> String {
    fs::read_to_string(Path::new(FIXTURES).join(format!("{name}.sse"))).unwrap()
}

fn golden(name: &str) -> Value {
    serde_json::from_slice(&fs::read(Path::new(FIXTURES).join("stream").join(format!("{name}.golden.json"))).unwrap()).unwrap()
}

struct Assembled {
    /// The text each frame carried, in order.
    texts: Vec<String>,
    body: Result<Value, Rejected>,
}

/// `sse` through the reader (in 7-byte chunks, so every line is split somewhere) and the Gemini assembler.
fn assemble(sse: &str) -> Assembled {
    let mut assembler = wire(Provider::Gemini).assembler().expect("Gemini has an assembler");
    let mut reader = SseReader::default();
    let mut frames = Vec::new();
    for chunk in sse.as_bytes().chunks(7) {
        frames.extend(reader.feed(chunk).unwrap());
    }
    frames.extend(reader.finish());
    let mut texts = Vec::new();
    for f in &frames {
        match assembler.push(f) {
            Ok(t) => texts.push(t),
            Err(r) => return Assembled { texts, body: Err(r) },
        }
    }
    Assembled { texts, body: assembler.finish().map(|b| serde_json::from_slice(&b).expect("the assembled body is JSON")) }
}

/// Frames written by hand: labelled `synthetic` where they are used, because they prove nothing about the provider.
fn synthetic(events: &[Value]) -> String {
    events.iter().map(|e| format!("data: {e}\n\n")).collect()
}

fn parsed(body: &Value) -> tauri_app_lib::agent::wire::Reply {
    wire(Provider::Gemini).parse(200, body.to_string().as_bytes()).expect("the assembled body parses")
}

const RECORDINGS: [&str; 9] = ["gemini-stream-A", "gemini-stream-B", "gemini-stream-C", "k1-D", "k1-E", "k1-F", "k1-G", "k2-F", "k2-H"];

/// The golden of each recording was derived from its frames by a separate script, not by this code.
#[test]
fn each_recording_assembles_to_its_golden_body() {
    for name in RECORDINGS {
        let got = assemble(&recording(name));
        assert_eq!(got.body.as_ref().expect(name), &golden(name), "{name}");
    }
}

#[test]
fn the_empty_closing_part_is_dropped_the_finish_is_read_and_usage_is_the_last_figure() {
    // B: two text events, the call, then a closing event holding `{"text": ""}` and `finishReason`.
    let b = assemble(&recording("gemini-stream-B"));
    assert_eq!(b.texts, ["I am", " going to list the AI engines on this Mac.", "", ""]);
    let body = b.body.unwrap();
    let parts = body.pointer("/candidates/0/content/parts").and_then(Value::as_array).unwrap();
    assert_eq!(parts.len(), 2, "one merged text part and the call; the empty part is gone: {parts:?}");
    assert_eq!(parts[0], json!({"text": "I am going to list the AI engines on this Mac."}));
    assert_eq!(body.pointer("/candidates/0/finishReason"), Some(&json!("STOP")));
    // usageMetadata rides on every event and is cumulative (414, 424, 434); a sum would be 1,272.
    let reply = parsed(&body);
    assert_eq!(reply.tokens, Some(434));
    assert_eq!(reply.text, "I am going to list the AI engines on this Mac.");
    assert!(!reply.refused);
}

#[test]
fn the_id_and_the_signature_stay_on_the_call_part_and_the_replay_is_the_provider_turn() {
    let body = assemble(&recording("gemini-stream-B")).body.unwrap();
    let call = &body["candidates"][0]["content"]["parts"][1];
    assert_eq!((call["functionCall"]["id"].as_str(), call["thoughtSignature"].as_str()), (Some("CALL_ID_1"), Some("SIGNATURE_1")));
    let reply = parsed(&body);
    assert_eq!(reply.calls.len(), 1);
    assert_eq!((reply.calls[0].id.as_str(), reply.calls[0].name.as_str(), &reply.calls[0].args), ("CALL_ID_1", "list_engines", &json!({})));
    // What goes back on turn 2 is the whole model turn, signature on the part it came on.
    let mut history = Vec::new();
    wire(Provider::Gemini).push_assistant(&mut history, &reply);
    assert_eq!(history, [json!({"role": "model", "parts": body["candidates"][0]["content"]["parts"]})]);
    assert_eq!(history[0]["parts"][1]["thoughtSignature"], "SIGNATURE_1");
}

#[test]
fn each_answer_turn_recording_reads_as_its_expected_reply() {
    let expect = [
        ("gemini-stream-A", "", "list_engines", 403),
        ("k1-D", "", "submit_answer", 519),
        ("k1-E", "", "submit_answer", 560),
        ("k1-G", "", "submit_answer", 515),
        ("k2-H", "", "submit_answer", 524),
    ];
    for (name, text, call, tokens) in expect {
        let reply = parsed(&assemble(&recording(name)).body.unwrap());
        assert_eq!((reply.text.as_str(), reply.calls.len(), reply.calls[0].name.as_str(), reply.tokens), (text, 1, call, Some(tokens)), "{name}");
    }
    // F: the prose, then the call, whose args are whole.
    let reply = parsed(&assemble(&recording("k2-F")).body.unwrap());
    assert_eq!((reply.calls[0].name.as_str(), reply.tokens), ("submit_answer", Some(600)));
    assert_eq!(reply.calls[0].args["blocks"].as_array().unwrap().len(), 3);
}

/// FINDING for ruling 8: in both committed F recordings the prose events join to the sentence TWICE, while the
/// call's text block holds it once, so P and V are not equal under ruling 8's comparison. They are the only F
/// recordings there are, and they came from the probe's fixed conversation, so this is one run of a stand-in.
#[test]
fn in_the_recorded_f_streams_the_prose_is_written_twice_so_the_preview_differs_from_the_answer() {
    for name in ["k1-F", "k2-F"] {
        let got = assemble(&recording(name));
        let preview: String = got.texts.concat();
        let reply = parsed(&got.body.unwrap());
        let scope = Scope { machine: true, engine_ids: Default::default(), asset_ids: Default::default() };
        let answer = validate(&reply.calls[0].args, &scope, &[]).unwrap();
        let [Block::Text { text }, ..] = &answer.blocks[..] else { panic!("{name}: no leading text block") };
        let sentence = "I found two AI engines on this Mac: Claude Code and Codex.";
        assert_eq!(text, sentence, "{name}");
        assert_eq!(preview, format!("{sentence}\n\n{sentence}\n"), "{name}");
        assert_ne!(preview.trim_end(), text.trim_end(), "{name}: P equals V here, which this stream does not show");
    }
}

// Synthetic streams below: hand-written frames in the shape the recordings show. They exercise the assembler's rules
// and prove nothing about the provider.

fn part_text(t: &str) -> Value {
    json!({"candidates": [{"content": {"role": "model", "parts": [{"text": t}]}, "index": 0}], "usageMetadata": {"totalTokenCount": 5}})
}

fn finish(reason: &str) -> Value {
    json!({"candidates": [{"content": {"role": "model", "parts": [{"text": ""}]}, "finishReason": reason, "index": 0}], "usageMetadata": {"totalTokenCount": 9}})
}

#[test]
fn synthetic_adjacent_plain_text_merges_but_a_signed_part_is_never_merged_or_moved() {
    let signed = json!({"candidates": [{"content": {"role": "model", "parts": [{"text": " B", "thoughtSignature": "SIGNATURE_1"}]}}]});
    let got = assemble(&synthetic(&[part_text("A"), part_text("a"), signed, part_text("c"), part_text("d"), finish("STOP")]));
    let body = got.body.unwrap();
    assert_eq!(body["candidates"][0]["content"]["parts"], json!([{"text": "Aa"}, {"text": " B", "thoughtSignature": "SIGNATURE_1"}, {"text": "cd"}]));
    assert_eq!(got.texts.concat(), "Aa Bcd");
}

#[test]
fn synthetic_a_thought_part_is_kept_for_the_replay_and_never_shown() {
    let thought = json!({"candidates": [{"content": {"role": "model", "parts": [{"text": "pondering", "thought": true}, {"text": "Hi"}]}}]});
    let got = assemble(&synthetic(&[thought, finish("STOP")]));
    assert_eq!(got.texts.concat(), "Hi", "the thought is not preview text");
    let body = got.body.unwrap();
    assert_eq!(body["candidates"][0]["content"]["parts"], json!([{"text": "pondering", "thought": true}, {"text": "Hi"}]));
    assert_eq!(parsed(&body).text, "Hi");
}

#[test]
fn synthetic_a_call_and_its_finish_in_one_event_assemble() {
    let call = json!({"candidates": [{"content": {"role": "model", "parts": [{"functionCall": {"name": "list_engines", "args": {}, "id": "CALL_ID_1"}}]}, "finishReason": "STOP"}], "usageMetadata": {"totalTokenCount": 7}});
    let reply = parsed(&assemble(&synthetic(&[call])).body.unwrap());
    assert_eq!((reply.calls.len(), reply.tokens, reply.refused), (1, Some(7), false));
}

#[test]
fn synthetic_a_stream_that_ends_without_a_finish_reason_is_rejected_not_parsed_as_a_stop() {
    // The cut case: `parse` reads a missing finishReason as STOP, so the assembler has to refuse it first.
    let got = assemble(&synthetic(&[part_text("Half an ans")]));
    assert_eq!(got.body, Err(Rejected { body: None }));
    assert_eq!(assemble("").body, Err(Rejected { body: None }));
}

#[test]
fn synthetic_an_error_object_in_a_frame_is_rejected_with_that_frame_kept_for_the_detail() {
    let error = json!({"error": {"code": 503, "message": "The model is overloaded.", "status": "UNAVAILABLE"}});
    let got = assemble(&synthetic(&[part_text("Hel"), error.clone()]));
    assert_eq!(got.texts, ["Hel"]);
    let Err(Rejected { body: Some(body) }) = got.body else { panic!("{:?}", got.body) };
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), error);
}

#[test]
fn synthetic_a_frame_that_is_not_json_is_rejected() {
    assert_eq!(assemble("data: {\"candidates\": [\n\n").body, Err(Rejected { body: None }));
}

#[test]
fn synthetic_a_blocked_prompt_with_no_candidates_is_a_refusal_and_a_cut_reply_is_a_provider_error() {
    let blocked = json!({"promptFeedback": {"blockReason": "SAFETY"}, "usageMetadata": {"totalTokenCount": 12}});
    let reply = parsed(&assemble(&synthetic(&[blocked])).body.unwrap());
    assert!(reply.refused);
    assert_eq!(reply.tokens, Some(12));
    // MAX_TOKENS is the provider's own finish: the assembled body goes to `parse` unchanged, which fails it.
    let body = assemble(&synthetic(&[part_text("Long"), finish("MAX_TOKENS")])).body.unwrap();
    assert!(wire(Provider::Gemini).parse(200, body.to_string().as_bytes()).is_err());
    let safety = assemble(&synthetic(&[finish("SAFETY")])).body.unwrap();
    assert!(parsed(&safety).refused);
}

// ---- the gate ---------------------------------------------------------------------------------------

/// Exactly Gemini streams in production: it is the one provider with a stream assembler and a recording of its own
/// (P2b-2 flipped it, after the keyed run of `agent_live_gemini.rs`). Anthropic and OpenAI do not. A provider that streams
/// needs a recording: its `<provider>-turn1.sse` and `<provider>-turn1.golden.json` under `tests/fixtures/stream/`, so
/// flipping another one without a recording fails here.
#[test]
fn exactly_gemini_streams_and_a_provider_that_streams_needs_a_recording() {
    let streams: Vec<bool> = [Provider::Anthropic, Provider::OpenAi, Provider::Gemini].map(|p| wire(p).streams()).to_vec();
    assert_eq!(streams, [false, false, true], "streams() for Anthropic, OpenAI, Gemini");
    for (p, id) in [(Provider::Anthropic, "anthropic"), (Provider::OpenAi, "openai"), (Provider::Gemini, "gemini")] {
        if wire(p).streams() {
            for ext in ["sse", "golden.json"] {
                let path = Path::new(FIXTURES).join("stream").join(format!("{id}-turn1.{ext}"));
                assert!(path.exists(), "{id} streams with no recording at {}", path.display());
            }
        }
    }
    // Only Gemini has an assembler to stream with.
    assert!(wire(Provider::Gemini).assembler().is_some());
    assert!(wire(Provider::Anthropic).assembler().is_none() && wire(Provider::OpenAi).assembler().is_none());
}
