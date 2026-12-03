//! Ported from CodeBurn (MIT, Copyright (c) 2026 AgentSeal; THIRD-PARTY-NOTICES.md),
//! commit c69d597355e250accf6f4f94bdee428c2c82198a: src/providers/codex.ts (the `mcp_tool_call_end` branch).
//!
//! The `McpToolCall` item shape is not CodeBurn's: it is from openai/codex at f85a6e05,
//! codex-rs/protocol/src/items.rs and codex-rs/rollout/src/policy.rs. Only MCP calls are counted for Codex.

use serde::Deserialize;
use serde_json::Value;

use super::{collect, BadLine, Found, Kind, Parsed};

/// What a rollout's first line says about every call after it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Head {
    pub folder: Option<String>,
    pub in_subagent: bool,
}

#[derive(Deserialize)]
struct First {
    #[serde(rename = "type")]
    kind: Option<String>,
    payload: Option<Meta>,
}

#[derive(Deserialize)]
struct Meta {
    cwd: Option<String>,
    // `source` is a string or an object depending on who started the session.
    parent_thread_id: Option<Value>,
    source: Option<Value>,
}

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    payload: Option<Payload>,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    call_id: Option<String>,
    invocation: Option<Invocation>,
    item: Option<Item>,
}

#[derive(Deserialize)]
struct Invocation {
    server: Option<String>,
    tool: Option<String>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    server: Option<String>,
    tool: Option<String>,
}

pub fn head(first_line: &[u8]) -> Head {
    match serde_json::from_slice::<First>(first_line) {
        Ok(First { kind: Some(kind), payload: Some(meta) }) if kind == "session_meta" => Head {
            in_subagent: meta.parent_thread_id.as_ref().and_then(Value::as_str).is_some_and(|id| !id.is_empty())
                || meta.source.as_ref().and_then(|s| s.get("subagent")).is_some_and(|s| !s.is_null()),
            folder: meta.cwd,
        },
        _ => Head::default(),
    }
}

pub fn calls_in_line(line: &[u8], head: &Head) -> Result<Parsed, BadLine> {
    let line: Line = serde_json::from_slice(line).map_err(|_| BadLine)?;
    let event = line.payload.as_ref().filter(|_| line.kind.as_deref() == Some("event_msg"));
    collect(event.and_then(mcp_call), line.timestamp.as_deref(), head.in_subagent, head.folder.as_deref())
}

fn mcp_call(payload: &Payload) -> Option<Found<'_>> {
    let (call_id, server, tool) = match payload.kind.as_deref()? {
        "mcp_tool_call_end" => {
            let invocation = payload.invocation.as_ref()?;
            (&payload.call_id, &invocation.server, &invocation.tool)
        }
        "item_completed" => {
            let item = payload.item.as_ref().filter(|i| i.kind.as_deref() == Some("McpToolCall"))?;
            // Unverified: that the item's `id` equals the legacy `call_id`.
            (&item.id, &item.server, &item.tool)
        }
        _ => return None,
    };
    Some(Found {
        kind: Kind::Mcp,
        call_id: call_id.as_deref().unwrap_or(""),
        name: server.as_deref()?,
        tool: Some(tool.as_deref()?),
    })
}
