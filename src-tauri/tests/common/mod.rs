//! Shared by the mock-provider tests that stream (`agent_runner_tests`, `agent_run_tests`, `ai_key_leak_tests`).
//!
//! Each of those files has its own private `Step` enum and its own `serve`, and folding them together is the open
//! item in `.claude/rules/known-debt.md`. So what is shared is not a script type but a generic frame writer: the
//! status line, `content-type: text/event-stream`, then each pre-built frame after its delay. Each file adds one
//! `Step::Sse(Vec<Frame>)` arm that calls `write_sse`. `Frame`s are built here for Gemini's shape, as
//! `tests/fixtures/` recorded it (`gemini_*`); the frames are written by hand, so they prove nothing about the provider.

#![allow(dead_code)]

pub mod usage;

use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Bytes to write after `delay`. An empty `bytes` after a long `delay` is a stall.
#[derive(Clone, Debug)]
pub struct Frame {
    pub delay: Duration,
    pub bytes: Vec<u8>,
}

impl Frame {
    pub fn now(bytes: Vec<u8>) -> Frame {
        Frame { delay: Duration::ZERO, bytes }
    }

    pub fn after(delay: Duration, bytes: Vec<u8>) -> Frame {
        Frame { delay, bytes }
    }

    /// Nothing for this long: the provider has gone quiet with the connection still open.
    pub fn stall(delay: Duration) -> Frame {
        Frame { delay, bytes: Vec::new() }
    }
}

/// One server-sent event: an optional `event:` line and the `data:` line, closed by a blank line.
pub fn sse_frame(event: Option<&str>, data: &str) -> Vec<u8> {
    let name = event.map(|e| format!("event: {e}\n")).unwrap_or_default();
    format!("{name}data: {data}\n\n").into_bytes()
}

/// Writes the head of a 200 event stream, then each frame after its delay. Returns `true` as soon as the client has
/// hung up (a write fails, or the socket reads EOF while a delay runs), `false` when every frame went out with the
/// client still there. The connection is left open either way: the caller decides when it ends.
pub async fn write_sse(stream: &mut TcpStream, frames: &[Frame]) -> bool {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";
    if stream.write_all(head.as_bytes()).await.is_err() {
        return true;
    }
    for f in frames {
        let mut probe = [0u8; 1];
        tokio::select! {
            _ = tokio::time::sleep(f.delay) => {}
            read = stream.read(&mut probe) => {
                if matches!(read, Ok(0) | Err(_)) {
                    return true;
                }
            }
        }
        if (!f.bytes.is_empty() && stream.write_all(&f.bytes).await.is_err()) || stream.flush().await.is_err() {
            return true;
        }
    }
    false
}

// ---- Gemini's frames, in the shape the recordings show -------------------------------------------------

fn gemini(parts: Value, finish: Option<&str>, total: u64) -> Frame {
    let mut candidate = json!({"content": {"parts": parts, "role": "model"}, "index": 0});
    if let Some(f) = finish {
        candidate["finishReason"] = json!(f);
    }
    let event = json!({"candidates": [candidate], "usageMetadata": {"promptTokenCount": total, "candidatesTokenCount": 0, "totalTokenCount": total}});
    Frame::now(sse_frame(None, &event.to_string()))
}

/// A text event.
pub fn gemini_text(text: &str, total: u64) -> Frame {
    gemini(json!([{"text": text}]), None, total)
}

/// A `functionCall` event: the call whole, with its id and a signature on the same part, no `finishReason`.
pub fn gemini_call(id: &str, name: &str, args: Value, total: u64) -> Frame {
    gemini(json!([{"functionCall": {"name": name, "args": args, "id": id}, "thoughtSignature": "SIGNATURE_1"}]), None, total)
}

/// The closing event: an empty text part and `finishReason: STOP`.
pub fn gemini_finish(total: u64) -> Frame {
    gemini(json!([{"text": ""}]), Some("STOP"), total)
}

/// The closing event of a reply the model did not finish cleanly: `finishReason` is `reason` and there is no content,
/// as Gemini sends `MALFORMED_FUNCTION_CALL` or `MAX_TOKENS`. The frame carries no recorded provider text; its message is invented.
pub fn gemini_stopped_by(reason: &str, total: u64) -> Frame {
    let candidate = json!({"finishReason": reason, "finishMessage": "invented for a test", "index": 0});
    Frame::now(sse_frame(None, &json!({"candidates": [candidate], "usageMetadata": {"promptTokenCount": total, "candidatesTokenCount": 0, "totalTokenCount": total}}).to_string()))
}

/// An error object in a frame of its own, as a provider sends one mid-stream.
pub fn gemini_error(message: &str) -> Frame {
    Frame::now(sse_frame(None, &json!({"error": {"code": 503, "message": message, "status": "UNAVAILABLE"}}).to_string()))
}
