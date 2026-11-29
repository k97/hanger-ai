//! Which of the four kinds each engine has, under which word, and how many
//! of each it reaches, for the category tabs with an engine picked.
//!
//! Counting rule. A file kind (skill, rule, subagent) counts the global
//! assets the engine *reaches*: the same `annotations::asset_annotations_on`
//! verdict the picked-engine lens filters its list by, so a skill in the
//! shared `.agents/` store counts for every engine that reads it and an
//! engine's own skills count for that engine alone (`docs/harness.md`:
//! ownership is exclusive, reach is not). MCP servers are not reached through
//! a root, and a host with no directory has no reach entry at all, so they
//! count distinct server names the engine registers, as
//! `scanner::count_distinct_tools` does across the machine.
//!
//! A kind is listed when Hanger models it for the engine, or when the engine
//! reaches at least one of it. Nothing is cached and nothing is stored.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::agents::{config_for_id, engine_words, Word};
use crate::mcp::registry::HOSTS;

/// One kind on one engine. `category` is the `assets.category` value; `label`
/// is the engine's own word and `None` where Hanger's name stands.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EngineKind {
    pub category: &'static str,
    pub label: Option<&'static str>,
    pub count: i64,
}

/// One engine's tabs, in tab order, and the All total over them.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EngineKinds {
    pub engine_id: String,
    pub kinds: Vec<EngineKind>,
    pub all: i64,
}

pub fn engine_kinds(db_path: &Path) -> Result<Vec<EngineKinds>, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    engine_kinds_on(&conn)
}

pub fn engine_kinds_on(conn: &Connection) -> Result<Vec<EngineKinds>, String> {
    // asset path -> category, for the global file kinds.
    let categories: BTreeMap<String, String> = {
        let mut stmt = conn
            .prepare(
                "SELECT abs_path, category FROM assets
                 WHERE scope = 'global' AND category IN ('skill', 'rule', 'subagent')",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        rows.into_iter().collect()
    };
    // (engine key, category) -> assets reached.
    let mut reached: BTreeMap<(String, &str), i64> = BTreeMap::new();
    for annotation in crate::annotations::asset_annotations_on(conn)? {
        let Some(category) = categories.get(&annotation.asset_path) else { continue };
        let category = match category.as_str() {
            "skill" => "skill",
            "rule" => "rule",
            _ => "subagent",
        };
        for reach in annotation.reach.iter().filter(|r| r.reached) {
            *reached.entry((reach.engine_key.clone(), category)).or_insert(0) += 1;
        }
    }
    // engine key -> distinct servers registered.
    let tools: BTreeMap<String, i64> = {
        let mut stmt = conn
            .prepare(
                "SELECT e.key, COUNT(DISTINCT a.name) FROM assets a
                 JOIN engines e ON e.id = a.engine_id
                 WHERE a.category = 'tool' AND a.scope = 'global' GROUP BY e.key",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        rows.into_iter().collect()
    };

    let mut out = Vec::new();
    for host in HOSTS {
        let key = host.engine_key();
        let words = engine_words(host.id);
        let config = config_for_id(host.id);
        let modelled = |category: &str| match category {
            "skill" => config.is_some_and(|c| c.skills.is_some() || c.reads_agents_dir),
            "rule" => config.is_some_and(|c| c.rules.is_some()),
            "subagent" => config.is_some_and(|c| c.subagents.is_some()),
            _ => true,
        };
        let mut kinds = Vec::new();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for category in ["skill", "tool", "rule", "subagent"] {
            let count = if category == "tool" {
                tools.get(&key).copied().unwrap_or(0)
            } else {
                reached.get(&(key.clone(), category)).copied().unwrap_or(0)
            };
            if !(modelled(category) || count > 0) || !seen.insert(category) {
                continue;
            }
            let word = words.map(|w| match category {
                "skill" => w.skills,
                "tool" => w.tools,
                "rule" => w.rules,
                _ => w.subagents,
            });
            let label = match word {
                Some(Word::Own(own)) => Some(own),
                _ => None,
            };
            kinds.push(EngineKind { category, label, count });
        }
        let all = kinds.iter().map(|k| k.count).sum();
        out.push(EngineKinds { engine_id: host.id.to_string(), kinds, all });
    }
    Ok(out)
}
