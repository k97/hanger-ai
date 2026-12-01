//! The run's answer: the one place model prose reaches an event, and only after
//! this module has checked it. (A search's words in `ToolCalled` are the other model text an
//! event carries; `host_tools` checks them against the person's own questions.) Blocks carry ids, never names; Hanger resolves
//! the names. Text is shown, never parsed into an action.

use serde::{Deserialize, Serialize};

use crate::mcp::registry::host_by_engine_key;
use crate::mcp_server::agent::Scope;
use crate::mcp_server::tools::public_key;

pub const TEXT_CAP: usize = 16_000;
const MAX_BLOCKS: usize = 50;

/// What `claude --json-schema` is told to produce. Validation below does not
/// trust the model to have honoured it.
pub const ANSWER_SCHEMA: &str = r#"{"type":"object","properties":{"blocks":{"type":"array","maxItems":50,"items":{"type":"object","properties":{"kind":{"type":"string","enum":["text","asset","engine","proposal"]},"text":{"type":"string","maxLength":16000},"asset_id":{"type":"string","maxLength":512},"engine_id":{"type":"string","maxLength":512},"proposal_id":{"type":"string","maxLength":512}},"required":["kind"]}}},"required":["blocks"]}"#;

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
    /// Text was cut, or a text block dropped, for lack of room. The full text is not kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shortened: bool,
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

/// Model text as a person may be shown it: newlines and every `plain` character, nothing else.
/// One per-character filter, so cleaning each piece of a stream and joining equals cleaning the whole.
pub(crate) fn clean_text(text: &str) -> String {
    text.chars().filter(|c| *c == '\n' || plain(*c)).collect()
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

/// `text` cut to at most `room` characters at the last paragraph break, else line break, else
/// whitespace that leaves something before it; at the cap only for one unbroken run.
/// `None` when it already fits.
fn cut(text: &str, room: usize) -> Option<&str> {
    let (end, _) = text.char_indices().nth(room)?;
    let head = &text[..end];
    let kept = |i: &usize| !head[..*i].trim().is_empty();
    let at = if text[end..].starts_with(char::is_whitespace) {
        end
    } else {
        head.rfind("\n\n").filter(kept).or_else(|| head.rfind('\n').filter(kept)).or_else(|| head.rfind(char::is_whitespace).filter(kept)).unwrap_or(end)
    };
    Some(head[..at].trim_end())
}

/// The arguments `validate_in` should read, given the text of the reply that carried the call: the
/// defined fallback for a call with no text block. When `raw` holds no text block with anything in it,
/// `said` goes in front as one, so the prose a person watched stream is the answer's leading text and
/// the call's references follow it. `validate_in` then cleans and caps it like any text. A call that
/// carries its own text block is used as written (it is the answer), and so is anything that is not
/// an object with `blocks`. Only the reply that carried the call counts; an earlier reply's text never gets here.
pub fn with_leading_text(raw: &serde_json::Value, said: Option<&str>) -> serde_json::Value {
    let holds_text = |blocks: &Vec<serde_json::Value>| blocks.iter().any(|b| b["kind"] == "text" && b["text"].as_str().is_some_and(|t| !t.trim().is_empty()));
    let mut out = raw.clone();
    if let (Some(said), Some(blocks)) = (said.filter(|t| !t.trim().is_empty()), out.get_mut("blocks").and_then(|b| b.as_array_mut())) {
        if !holds_text(blocks) {
            blocks.insert(0, serde_json::json!({"kind": "text", "text": said}));
        }
    }
    out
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
    let Answer { blocks, .. } = serde_json::from_value(raw.clone()).ok()?;
    let mut room = TEXT_CAP;
    let mut shortened = false;
    let kept: Vec<Block> = blocks
        .into_iter()
        .filter_map(|b| match b {
            Block::Text { text } => {
                let text = clean_text(&text);
                let text = match cut(&text, room) {
                    Some(head) if !text.trim().is_empty() => {
                        shortened = true;
                        let head = head.to_string();
                        room = 0; // nothing later may fill the gap the cut leaves
                        head
                    }
                    _ => {
                        room = room.saturating_sub(text.chars().count());
                        text
                    }
                };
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
    (!kept.is_empty()).then_some(Answer { blocks: kept, shortened })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The filter `validate_in` carried inline before `clean_text`: the oracle the shared one must equal.
    fn old_inline(text: &str) -> String {
        text.chars().filter(|c| *c == '\n' || plain(*c)).collect()
    }

    #[test]
    fn clean_text_keeps_newlines_and_drops_the_rest_of_the_controls() {
        for (input, want) in [
            ("a\nb\n\nc", "a\nb\n\nc"),
            ("a\r\nb", "a\nb"),
            ("tab\there", "tabhere"),
            ("esc\u{1b}[31m", "esc[31m"),
            ("nul\u{0}x", "nulx"),
            ("bidi\u{202e}override\u{2066}x", "bidioverridex"),
            ("zero\u{200b}width\u{feff}joiner\u{200d}", "zerowidthjoiner"),
            ("soft\u{ad}hyphen", "softhyphen"),
            ("line\u{2028}sep", "line\u{2028}sep"),
            ("héllo 世界 🙂", "héllo 世界 🙂"),
            ("", ""),
        ] {
            assert_eq!(clean_text(input), want, "{input:?}");
        }
    }

    #[test]
    fn clean_text_equals_the_old_inline_filter_on_every_char() {
        for c in (0..=0x10FFFFu32).filter_map(char::from_u32) {
            let s = c.to_string();
            assert_eq!(clean_text(&s), old_inline(&s), "U+{:04X}", c as u32);
        }
    }

    /// A per-character filter: cleaning each delta and joining equals cleaning the whole.
    #[test]
    fn clean_text_of_pieces_joined_equals_clean_text_of_the_whole() {
        let whole = "one\r\ntwo\u{202e}\n\u{200b}three\tfour \u{1f642}";
        let pieces: String = whole.chars().map(|c| clean_text(&c.to_string())).collect();
        assert_eq!(pieces, clean_text(whole));
    }
}
