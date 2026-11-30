//! What a provider run tells its listener. The budget is in tokens: Hanger knows
//! no prices, so there is no dollar cap and nothing here estimates one.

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
    /// `detail` is what the provider said, when it said anything; see `ProviderDetail`.
    Failed {
        code: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<ProviderDetail>,
    },
}

/// What a provider's failed reply said, made safe to show: `wire::provider_detail` removes the
/// run's key and anything shaped like one, and cuts each text to 200 characters. It is the only
/// provider text an outcome carries, and only on `failed`; model text still reaches an event
/// only as a validated answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderDetail {
    pub http_status: u16,
    /// The provider's own error status or type (`NOT_FOUND`, `invalid_request_error`), or a reply's finish reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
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
