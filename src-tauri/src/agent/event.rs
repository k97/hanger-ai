//! What a provider run tells its listener. The same shapes `claude.rs` carries,
//! with the budget in tokens: Hanger knows no prices, so there is no dollar cap
//! and nothing here estimates one. `claude.rs` keeps its own copies until the
//! callers switch to these.

use serde::{Deserialize, Serialize};

use super::answer::Answer;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Answered,
    TokensReached,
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
    /// `tokens` is what the provider said the run used, `None` if it never said.
    Finished { outcome: Outcome, turns: Option<u32>, tokens: Option<u64> },
}
