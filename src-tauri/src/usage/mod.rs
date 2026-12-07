//! Which skills, MCP tools and subagents a session called, read from Claude Code's and Codex's session files one line at
//! a time and from OpenCode's database one part at a time.
//! Only ids, names, a time and the session's folder leave a line or a part: never message text, arguments or output.

pub mod claude;
pub mod codex;
pub mod names;
pub mod opencode;
pub mod permissions;
pub mod show;
pub mod store;
pub mod tail;
pub mod worker;

use crate::provenance::parse_iso_ms;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    ClaudeCode,
    Codex,
    OpenCode,
}

impl Engine {
    /// The id `agents.rs` gives the engine.
    pub fn id(self) -> &'static str {
        match self {
            Engine::ClaudeCode => "claude-code",
            Engine::Codex => "codex",
            Engine::OpenCode => "opencode",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Skill,
    Typed,
    Mcp,
    Agent,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Skill => "skill",
            Kind::Typed => "typed",
            Kind::Mcp => "mcp",
            Kind::Agent => "agent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub call_id: String,
    pub ts_ms: i64,
    pub kind: Kind,
    pub name: String,
    pub tool: Option<String>,
    pub in_subagent: bool,
    pub folder: Option<String>,
}

/// A line that could not be read. It carries nothing: a serde error quotes its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLine;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub calls: Vec<Call>,
    /// Calls dropped because an id or a name failed its check.
    pub rejected: u32,
}

pub fn name_ok(s: &str) -> bool {
    (1..=200).contains(&s.chars().count()) && !s.chars().any(char::is_control)
}

/// Typed commands only: a person can paste anything between the tags, so no spaces and no punctuation beyond these.
pub fn typed_ok(s: &str) -> bool {
    name_ok(s) && s.chars().all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
}

/// A call as a line spells it, before its names are checked and its time and folder are attached.
struct Found<'a> {
    kind: Kind,
    /// Unused for a typed command, whose id is made from its time and name.
    call_id: &'a str,
    name: &'a str,
    tool: Option<&'a str>,
}

fn collect<'a>(
    found: impl IntoIterator<Item = Found<'a>>,
    timestamp: Option<&str>,
    in_subagent: bool,
    folder: Option<&str>,
) -> Result<Parsed, BadLine> {
    collect_at(found, timestamp.and_then(parse_iso_ms), in_subagent, folder)
}

/// `collect` for a caller that has the time in unix ms already.
fn collect_at<'a>(
    found: impl IntoIterator<Item = Found<'a>>,
    ts_ms: Option<i64>,
    in_subagent: bool,
    folder: Option<&str>,
) -> Result<Parsed, BadLine> {
    let mut parsed = Parsed::default();
    for f in found {
        let (name, tool) = (f.name.trim(), f.tool.map(str::trim));
        if name.is_empty() || tool == Some("") {
            continue;
        }
        let typed = f.kind == Kind::Typed;
        let ok = if typed { typed_ok(name) } else { name_ok(name) && name_ok(f.call_id) };
        if !(ok && tool.is_none_or(name_ok)) {
            parsed.rejected += 1;
            continue;
        }
        let ts_ms = ts_ms.ok_or(BadLine)?;
        parsed.calls.push(Call {
            // Not the line's uuid: a copy of the line can carry a new one.
            call_id: if typed { format!("typed:{ts_ms}:{name}") } else { f.call_id.to_string() },
            ts_ms,
            kind: f.kind,
            name: name.to_string(),
            tool: tool.map(str::to_string),
            in_subagent,
            // A cut path would name a different folder, so an overlong one is dropped.
            folder: folder.filter(|f| f.chars().count() <= 4096).map(str::to_string),
        });
    }
    Ok(parsed)
}
