//! Ported from CodeBurn (MIT, Copyright (c) 2026 AgentSeal; THIRD-PARTY-NOTICES.md),
//! commit c69d597355e250accf6f4f94bdee428c2c82198a: src/parser.ts (extractSkillNames, extractSubagentTypes,
//! extractMcpTools and the 200-character name cap) and src/optimize.ts (the two typed-command openers toSessionOpener
//! tests for).
//!
//! Differs: a name over 200 characters is rejected, where CodeBurn truncates it. CodeBurn de-duplicates by message id
//! to count tokens; here the store's (engine, call id) key covers copied lines, and skipping a message id already seen
//! would lose the later blocks of a message written over several lines.
//! Typed commands include built-ins such as `/clear`.

use serde::Deserialize;
use serde_json::Value;

use super::{collect, BadLine, Found, Kind, Parsed};

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    cwd: Option<String>,
    #[serde(rename = "isSidechain")]
    is_sidechain: Option<bool>,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<Content>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    name: Option<String>,
    text: Option<String>,
    input: Option<Input>,
}

#[derive(Deserialize)]
struct Input {
    skill: Option<Value>,
    name: Option<Value>,
    subagent_type: Option<Value>,
}

pub fn calls_in_line(line: &[u8], in_subagent_file: bool) -> Result<Parsed, BadLine> {
    let line: Line = serde_json::from_slice(line).map_err(|_| BadLine)?;
    let content = line.message.as_ref().and_then(|m| m.content.as_ref());
    let found: Vec<Found> = match (line.kind.as_deref(), content) {
        (Some("assistant"), Some(Content::Blocks(blocks))) => blocks.iter().filter_map(tool_call).collect(),
        (Some("user"), Some(content)) => typed_command(content).into_iter().collect(),
        _ => Vec::new(),
    };
    let in_subagent = in_subagent_file || line.is_sidechain == Some(true);
    collect(found, line.timestamp.as_deref(), in_subagent, line.cwd.as_deref())
}

fn tool_call(block: &Block) -> Option<Found<'_>> {
    if block.kind.as_deref() != Some("tool_use") {
        return None;
    }
    let called = block.name.as_deref()?;
    let input = block.input.as_ref();
    let (kind, name, tool) = match called {
        "Skill" => (Kind::Skill, input.and_then(|i| i.skill.as_ref().or(i.name.as_ref()))?.as_str()?, None),
        "Agent" | "Task" => (Kind::Agent, input?.subagent_type.as_ref()?.as_str()?, None),
        _ => {
            let (server, tool) = called.strip_prefix("mcp__")?.split_once("__")?;
            (Kind::Mcp, server, Some(tool))
        }
    };
    Some(Found { kind, call_id: block.id.as_deref().unwrap_or(""), name, tool })
}

/// A typed `/skill`: a user line that opens with the command tags. The same tags further in are somebody's prose.
fn typed_command(content: &Content) -> Option<Found<'_>> {
    let text = match content {
        Content::Text(text) => text,
        Content::Blocks(blocks) => blocks.iter().find_map(|b| b.text.as_deref())?,
    };
    let head = text.trim_start();
    if !head.starts_with("<command-name>") && !head.starts_with("<command-message>") {
        return None;
    }
    let (name, _) = head.split_once("<command-name>")?.1.split_once("</command-name>")?;
    let name = name.trim();
    Some(Found { kind: Kind::Typed, call_id: "", name: name.strip_prefix('/').unwrap_or(name), tool: None })
}
