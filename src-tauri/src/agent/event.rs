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
/// provider text an outcome carries, and only on `failed`. Model text reaches an event in two
/// places: a validated answer, and a search's words in `ToolCalled`'s `detail`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderDetail {
    pub http_status: u16,
    /// The provider's own error status or type (`NOT_FOUND`, `invalid_request_error`), or a reply's finish reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// What a run tells its listener. `TurnStarted`, `TextDelta`, `ToolFinished` and `TurnEnded` are sent only
/// when the run streams (`Caps::stream` on a provider with a stream assembler); a run that does not stream
/// sends the events it always did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentEvent {
    Started { run_id: String },
    /// A provider request begins; `turn` counts from 1. A retry of a request is not a new turn.
    TurnStarted { turn: u32 },
    /// Preview text of `turn`: model text, so it has passed `answer::clean_text` and the `TEXT_CAP` running
    /// count of that turn. A preview only: the validated `Answered` replaces it. Frames of at most 4 KB.
    TextDelta { turn: u32, text: String },
    /// The tool is now running, on the MCP child or in the app (a host tool). `detail` is the words of a
    /// `search_skills` call, as Hanger sent them. They are model text, but Hanger checked them first: every
    /// word is one the person used in their questions, and the characters are a fixed class (`agent::host_tools`).
    /// A call that was refused sent nothing, so it has none; neither has a call to the child's tools.
    ToolCalled {
        tool: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// The tool's result is back: whether it was not an error, and how long it took. No result text.
    ToolFinished { tool: String, ok: bool, ms: u64 },
    /// The reply of `turn` is complete. `calls` is the Hanger tool calls in it that will run, never
    /// `submit_answer`: 0 for the reply that carries `submit_answer` or has no call at all.
    TurnEnded { turn: u32, calls: u32 },
    ProposalFiled { proposal_id: String },
    /// Model text, and only after `answer::validate`. With `TextDelta`, the only events that carry prose; a
    /// search's words in `ToolCalled` are the one other model text, made of words the person used.
    Answered { answer: Answer },
    /// `tokens` is what the provider said the run used, `None` if it never said. `ttft_ms` is from `Started`
    /// to the first `TextDelta` of the last turn, `None` when that turn streamed nothing; `worked_ms` is
    /// from `Started` to this event.
    Finished { outcome: Outcome, turns: Option<u32>, tokens: Option<u64>, ttft_ms: Option<u64>, worked_ms: u64 },
}
