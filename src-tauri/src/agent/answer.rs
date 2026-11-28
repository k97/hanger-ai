//! The run's answer: the one place model text reaches an event, and only after
//! this module has checked it. Blocks carry ids, never names; Hanger resolves
//! the names. Text is shown, never parsed into an action.

use serde::{Deserialize, Serialize};

use crate::mcp_server::agent::Scope;

pub const TEXT_CAP: usize = 4000;
const MAX_BLOCKS: usize = 50;

/// What `claude --json-schema` is told to produce. Validation below does not
/// trust the model to have honoured it.
pub const ANSWER_SCHEMA: &str = r#"{"type":"object","properties":{"blocks":{"type":"array","maxItems":50,"items":{"type":"object","properties":{"kind":{"type":"string","enum":["text","asset","engine","proposal"]},"text":{"type":"string"},"asset_id":{"type":"string"},"engine_id":{"type":"string"},"proposal_id":{"type":"string"}},"required":["kind"]}}},"required":["blocks"]}"#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Text { text: String },
    Asset { asset_id: String },
    Engine { engine_id: String },
    Proposal { proposal_id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub blocks: Vec<Block>,
}

/// `None` when `raw` is not the schema's shape or nothing survives. Ids go only
/// if in scope (a machine run is in scope everywhere, as the server's reads
/// are) or filed by this run; the rest are dropped.
pub fn validate(raw: &serde_json::Value, scope: &Scope, filed: &[String]) -> Option<Answer> {
    let Answer { blocks } = serde_json::from_value(raw.clone()).ok()?;
    let mut room = TEXT_CAP;
    let kept: Vec<Block> = blocks
        .into_iter()
        .filter_map(|b| match b {
            Block::Text { text } => {
                let text: String = text.chars().filter(|c| *c == '\n' || !c.is_control()).take(room).collect();
                room -= text.chars().count();
                (!text.trim().is_empty()).then_some(Block::Text { text })
            }
            Block::Asset { ref asset_id } => (scope.machine || scope.asset_ids.contains(asset_id)).then_some(b),
            Block::Engine { ref engine_id } => (scope.machine || scope.engine_ids.contains(engine_id)).then_some(b),
            Block::Proposal { ref proposal_id } => filed.contains(proposal_id).then_some(b),
        })
        .take(MAX_BLOCKS)
        .collect();
    (!kept.is_empty()).then_some(Answer { blocks: kept })
}
