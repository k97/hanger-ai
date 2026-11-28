//! The `claude` child's command line and its stream-json output, read down to
//! events that carry no model text.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::answer::{Answer, ANSWER_SCHEMA};
use super::key::SpawnAuth;
use crate::mcp_server::agent::AGENT_TOOLS;
pub use crate::mcp_server::strings::AGENT_SYSTEM_PROMPT;

const TOOL_PREFIX: &str = "mcp__hanger__";
/// `terminal_reason` values that may become a failure code; anything else is "failed".
const KNOWN_REASONS: &[&str] = &["api_error", "authentication_failed"];

/// The server's config goes in the run folder so no JSON or home path is on the
/// command line. Claude's own HOME is the run folder, so the server gets the real one.
pub fn write_mcp_config(run_dir: &Path, app_exe: &Path, run_id: &str, real_home: &Path) -> std::io::Result<PathBuf> {
    if !run_dir.is_absolute() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "run folder must be absolute"));
    }
    let config = serde_json::json!({"mcpServers": {"hanger": {
        "command": app_exe.to_string_lossy(),
        "args": ["mcp", "--agent", run_id],
        "env": {"HOME": real_home.to_string_lossy()},
    }}});
    let tmp = run_dir.join("mcp-config.json.tmp");
    // A stale temp file would keep its old mode; start from nothing so 0600 always applies.
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let path = run_dir.join("mcp-config.json");
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    file.write_all(config.to_string().as_bytes())?;
    drop(file);
    std::fs::rename(&tmp, &path)?;
    Ok(path)
}

/// The prompt goes on stdin. The key goes by environment (`SpawnAuth::env`), so
/// `_auth` only proves the caller has one.
pub fn claude_argv(mcp_config: &Path, _auth: &SpawnAuth) -> Vec<String> {
    [
        "--bare", "-p", "--tools", "", "--strict-mcp-config", "--mcp-config", &mcp_config.to_string_lossy(),
        "--allowedTools", "mcp__hanger__*", "--append-system-prompt", AGENT_SYSTEM_PROMPT,
        "--output-format", "stream-json", "--verbose", "--no-session-persistence",
        "--max-turns", "12", "--max-budget-usd", "0.50",
        "--json-schema", ANSWER_SCHEMA,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Answered,
    BudgetReached,
    TurnsReached,
    Cancelled,
    TimedOut,
    Failed { code: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentEvent {
    Started { run_id: String },
    ToolCalled { tool: String },
    ProposalFiled { proposal_id: String },
    /// The one event that carries model text, and only after `answer::validate`.
    Answered { answer: Answer },
    Finished { outcome: Outcome, turns: Option<u32>, cost_usd_estimate: Option<f64> },
}

fn finished(outcome: Outcome, turns: Option<u32>, cost: Option<f64>) -> AgentEvent {
    AgentEvent::Finished { outcome, turns, cost_usd_estimate: cost }
}

#[derive(Default)]
pub struct ParseState {
    done: Option<AgentEvent>,
    auth_failed: bool,
    structured: Option<serde_json::Value>,
}

impl ParseState {
    /// The result event's raw `structured_output`, for `answer::validate`.
    pub fn take_structured(&mut self) -> Option<serde_json::Value> {
        self.structured.take()
    }

    pub fn finish(self) -> AgentEvent {
        self.done.unwrap_or_else(|| finished(Outcome::Failed { code: "unreadable_stream".into() }, None, None))
    }
}

/// One line can hold several tool calls, so this returns every event it gives.
pub fn parse_line(line: &str, state: &mut ParseState) -> Vec<AgentEvent> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return vec![] };
    match v.get("type").and_then(|t| t.as_str()) {
        Some("assistant") => {
            state.auth_failed |= v.get("error").and_then(|e| e.as_str()) == Some("authentication_failed");
            if state.done.is_some() {
                return vec![];
            }
            // Every block ending in "tool_use" counts (server_tool_use, mcp_tool_use, ...).
            let names: Vec<&str> = v.pointer("/message/content").and_then(|c| c.as_array()).into_iter().flatten()
                .filter(|c| c.get("type").and_then(|t| t.as_str()).is_some_and(|t| t.ends_with("tool_use")))
                .map(|c| c.get("name").and_then(|n| n.as_str()).unwrap_or(""))
                // With --json-schema the answer likely arrives as a synthetic tool call of this exact
                // name. Unverified until the keyed live run; if Claude never emits it this is inert.
                .filter(|n| *n != "StructuredOutput")
                .collect();
            let tools: Vec<&str> = names.iter()
                .filter_map(|n| n.strip_prefix(TOOL_PREFIX).filter(|t| AGENT_TOOLS.iter().any(|(k, _)| k == t)))
                .collect();
            if tools.len() < names.len() {
                let ev = finished(Outcome::Failed { code: "unexpected_tool".into() }, None, None);
                state.done = Some(ev.clone());
                return vec![ev];
            }
            tools.into_iter().map(|t| AgentEvent::ToolCalled { tool: t.to_string() }).collect()
        }
        Some("result") if state.done.is_none() => {
            let outcome = match v.get("subtype").and_then(|s| s.as_str()) {
                Some("error_max_budget_usd") => Outcome::BudgetReached,
                Some("error_max_turns") => Outcome::TurnsReached,
                // subtype is "success" even when the run failed (no key): is_error decides.
                Some("success")
                    if v.get("is_error").and_then(|e| e.as_bool()) != Some(true)
                        // Keyed shapes are unverified: only a known failure token blocks Answered.
                        // Tighten after the keyed live run.
                        && !v.get("terminal_reason").and_then(|r| r.as_str()).is_some_and(|r| KNOWN_REASONS.contains(&r)) =>
                {
                    Outcome::Answered
                }
                _ => {
                    let reason = v.get("terminal_reason").and_then(|r| r.as_str()).filter(|r| KNOWN_REASONS.contains(r));
                    let code = if state.auth_failed { "authentication_failed" } else { reason.unwrap_or("failed") };
                    Outcome::Failed { code: code.into() }
                }
            };
            state.structured = v.get("structured_output").cloned();
            let turns = v.get("num_turns").and_then(|n| n.as_u64()).map(|n| n as u32);
            let ev = finished(outcome, turns, v.get("total_cost_usd").and_then(|c| c.as_f64()));
            state.done = Some(ev.clone());
            vec![ev]
        }
        _ => vec![],
    }
}
