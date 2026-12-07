//! Ported from CodeBurn (MIT, Copyright (c) 2026 AgentSeal; THIRD-PARTY-NOTICES.md),
//! commit c69d597355e250accf6f4f94bdee428c2c82198a: src/providers/session-message.ts:121-130 (buildAssistantCall).
//!
//! Differs: it reads `session_part` and the `name` key, where CodeBurn reads `part` and the `tool` key; the skill is in
//! `input.id`; the subagent tool is `subagent`, named by `input.agent`; and no MCP call or token is read.
//! Every status counts, as a Claude Code `tool_use` counts whatever its result.

use serde::Deserialize;
use serde_json::Value;

use super::{collect_at, BadLine, Found, Kind, Parsed};

#[derive(Deserialize)]
struct Part {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    name: Option<String>,
    state: Option<State>,
}

#[derive(Deserialize)]
struct State {
    input: Option<Input>,
}

#[derive(Deserialize)]
struct Input {
    id: Option<Value>,
    agent: Option<Value>,
}

/// The call in one `session_part.data`, made at `ts_ms` in `folder`.
pub fn calls_in_part(data: &[u8], ts_ms: i64, in_subagent: bool, folder: Option<&str>) -> Result<Parsed, BadLine> {
    let part: Part = serde_json::from_slice(data).map_err(|_| BadLine)?;
    collect_at(tool_call(&part), Some(ts_ms), in_subagent, folder)
}

fn tool_call(part: &Part) -> Option<Found<'_>> {
    if part.kind.as_deref() != Some("tool") {
        return None;
    }
    let input = part.state.as_ref()?.input.as_ref()?;
    let (kind, name) = match part.name.as_deref()? {
        "skill" => (Kind::Skill, input.id.as_ref()?.as_str()?),
        "subagent" => (Kind::Agent, input.agent.as_ref()?.as_str()?),
        _ => return None,
    };
    Some(Found { kind, call_id: part.id.as_deref().unwrap_or(""), name, tool: None })
}
