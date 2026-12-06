//! Synthetic session lines for the usage tests. The shapes are the ones
//! `docs/plans/research/2026-12-03-invocation-usage-telemetry.md` §3 records; nothing here is copied from a session.

use serde_json::{json, Value};

pub const TS: &str = "2026-11-01T10:00:00.000Z";
pub const TS_MS: i64 = 1_793_527_200_000;

pub fn tool_line(kind: &str, id: &str, name: &str, input: Value) -> String {
    json!({"type":kind,"timestamp":TS,"cwd":"/work/demo","isSidechain":false,"sessionId":"s1",
           "message":{"id":"msg_1","role":"assistant",
             "content":[{"type":"tool_use","id":id,"name":name,"input":input}]}})
    .to_string()
}

pub fn typed_line(content: &str) -> String {
    json!({"type":"user","timestamp":TS,"cwd":"/work/demo","message":{"role":"user","content":content}}).to_string()
}
