//! The run's answer: the one place model text reaches an event, and only after
//! this module has checked it. Blocks carry ids, never names; Hanger resolves
//! the names. Text is shown, never parsed into an action.

use serde::{Deserialize, Serialize};

use crate::mcp::registry::host_by_engine_key;
use crate::mcp_server::agent::Scope;
use crate::mcp_server::tools::public_key;

pub const TEXT_CAP: usize = 4000;
const MAX_BLOCKS: usize = 50;

/// What `claude --json-schema` is told to produce. Validation below does not
/// trust the model to have honoured it.
pub const ANSWER_SCHEMA: &str = r#"{"type":"object","properties":{"blocks":{"type":"array","maxItems":50,"items":{"type":"object","properties":{"kind":{"type":"string","enum":["text","asset","engine","proposal"]},"text":{"type":"string"},"asset_id":{"type":"string","maxLength":512},"engine_id":{"type":"string","maxLength":512},"proposal_id":{"type":"string","maxLength":512}},"required":["kind"]}}},"required":["blocks"]}"#;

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

const ID_CAP: usize = 512;

/// Unicode format characters (category Cf): invisible, and they reorder or hide text.
fn is_format(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}' | '\u{180E}' | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0001}' | '\u{E0020}'..='\u{E007F}')
}

fn plain(c: char) -> bool {
    !c.is_control() && !is_format(c)
}

/// An id a person could be shown: bounded, non-empty, nothing invisible.
fn plausible(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= ID_CAP && id.chars().all(plain)
}

/// The real key a public id names among `keys`: the exact key, or the one key
/// whose `public_key` it is. More than one is ambiguous and none is unknown.
fn real_key(id: &str, keys: &mut dyn Iterator<Item = &String>) -> Result<String, usize> {
    let mut hits: Vec<&String> = Vec::new();
    for k in keys {
        if k == id {
            return Ok(k.clone());
        }
        if public_key(k) == id {
            hits.push(k);
        }
    }
    if hits.len() == 1 { Ok(hits[0].clone()) } else { Err(hits.len()) }
}

/// The scope's engine id for what the model wrote: the id itself, or the
/// registry id of the host whose engine key it is (`reach` answers with keys).
fn real_engine(id: &str, scope: &Scope) -> Option<String> {
    if scope.engine_ids.contains(id) {
        return Some(id.to_string());
    }
    let id = host_by_engine_key(id).map_or(id, |h| h.id);
    (scope.machine || scope.engine_ids.contains(id)).then(|| id.to_string())
}

/// `validate` for a caller with no store to ask: a machine run keeps an asset id it cannot resolve.
pub fn validate(raw: &serde_json::Value, scope: &Scope, filed: &[String]) -> Option<Answer> {
    validate_in(raw, scope, filed, &[])
}

/// `None` when `raw` is not the schema's shape or nothing survives. The model
/// names assets by the public ids the server gave it, so each is mapped back to
/// the one real key it stands for, which is what the panel resolves: in the
/// scope's keys, or for a machine run in `machine_keys` (the store's). An id no
/// key has is dropped, as is one two keys share; only a machine run keeps an
/// id `machine_keys` does not know. Engines go by registry id. Proposal ids go only if
/// filed by this run.
pub fn validate_in(raw: &serde_json::Value, scope: &Scope, filed: &[String], machine_keys: &[String]) -> Option<Answer> {
    let Answer { blocks } = serde_json::from_value(raw.clone()).ok()?;
    let mut room = TEXT_CAP;
    let kept: Vec<Block> = blocks
        .into_iter()
        .filter_map(|b| match b {
            Block::Text { text } => {
                let text: String = text.chars().filter(|c| *c == '\n' || plain(*c)).take(room).collect();
                room -= text.chars().count();
                (!text.trim().is_empty()).then_some(Block::Text { text })
            }
            Block::Asset { asset_id } if plausible(&asset_id) => {
                let found = if scope.machine { real_key(&asset_id, &mut machine_keys.iter()) } else { real_key(&asset_id, &mut scope.asset_ids.iter()) };
                match found {
                    Ok(asset_id) => Some(Block::Asset { asset_id }),
                    Err(0) if scope.machine => Some(Block::Asset { asset_id }),
                    Err(_) => None,
                }
            }
            Block::Engine { engine_id } if plausible(&engine_id) => real_engine(&engine_id, scope).map(|engine_id| Block::Engine { engine_id }),
            Block::Proposal { ref proposal_id } => (plausible(proposal_id) && filed.contains(proposal_id)).then_some(b),
            _ => None,
        })
        .take(MAX_BLOCKS)
        .collect();
    (!kept.is_empty()).then_some(Answer { blocks: kept })
}
