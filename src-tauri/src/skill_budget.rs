//! Claude Code's rules for the skill listing it puts in the model's context,
//! as a pure function. Every rule that differs from the docs was measured by
//! H1 (docs/plans/2026-11-28-slice5-skills-plugins-plan.md, Task 10 "Results
//! (H1", 2026-11-28, Claude Code 2.1.332).

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SkillOverride {
    On,
    NameOnly,
    UserInvocableOnly,
    Off,
}

#[derive(Debug, Clone)]
pub struct ListingSettings {
    pub overrides: HashMap<String, SkillOverride>,
    pub max_desc_chars: usize,
    pub budget_fraction: f64,
}

/// The `skillOverrides` object; an unknown value is left out, meaning `On`.
pub fn parse_skill_overrides(settings_json: &str) -> Result<HashMap<String, SkillOverride>, ()> {
    let v: serde_json::Value = serde_json::from_str(settings_json).map_err(|_| ())?;
    let Some(obj) = v.get("skillOverrides").and_then(|o| o.as_object()) else {
        return Ok(HashMap::new());
    };
    Ok(obj
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), serde_json::from_value(v.clone()).ok()?)))
        .collect())
}

/// Defaults: 1,536 characters and 0.01 of the window.
pub fn parse_listing_settings(settings_json: &str) -> Result<ListingSettings, ()> {
    let v: serde_json::Value = serde_json::from_str(settings_json).map_err(|_| ())?;
    Ok(ListingSettings {
        overrides: parse_skill_overrides(settings_json)?,
        max_desc_chars: v
            .get("skillListingMaxDescChars")
            .and_then(|n| n.as_u64())
            .map_or(1536, |n| n as usize),
        budget_fraction: v
            .get("skillListingBudgetFraction")
            .and_then(|n| n.as_f64())
            .unwrap_or(0.01),
    })
}

/// UTF-8 bytes of the line Claude Code writes for one skill, newline
/// included: `- <folder>[ (<name>)]: <text>\n`. `None` when the frontmatter
/// does not parse.
pub fn listing_bytes(
    folder: &str,
    skill_md: &str,
    overrides: &HashMap<String, SkillOverride>,
    max_desc_chars: usize,
) -> Option<u64> {
    let fm = crate::scanner::parse_skill_frontmatter(skill_md).ok()?;
    // H1: `disable-model-invocation` is honoured as a YAML `true` and as the
    // string "true" (FOXTROT absent); a list or a number does not count.
    let disabled = match &fm.disable_model_invocation {
        Some(serde_yaml::Value::Bool(b)) => *b,
        Some(serde_yaml::Value::String(s)) => s == "true",
        _ => false,
    };
    // H1: `skillOverrides` is keyed by the folder name, not the frontmatter name.
    let ov = overrides.get(folder).copied().unwrap_or(SkillOverride::On);
    if disabled || matches!(ov, SkillOverride::Off | SkillOverride::UserInvocableOnly) {
        return Some(0);
    }
    if ov == SkillOverride::NameOnly {
        return Some(format!("- {folder}\n").len() as u64);
    }
    // H1: the name shows in parentheses only when it differs from the folder.
    let label = if fm.name == folder { String::new() } else { format!(" ({})", fm.name) };
    // H1: `when_to_use` joins the description with " - ", and the cap applies
    // to the joined text.
    let mut text = fm.description;
    if let Some(w) = fm.when_to_use.as_ref().and_then(|v| v.as_str()) {
        text = format!("{text} - {w}");
    }
    if text.chars().count() > max_desc_chars {
        // H1: over the cap, the first `max - 1` characters plus an ellipsis.
        text = text.chars().take(max_desc_chars.saturating_sub(1)).collect::<String>() + "…";
    }
    Some(format!("- {folder}{label}: {text}\n").len() as u64)
}

/// Context windows by the `model` value as written in settings (round 45 Q1;
/// source: the claude-api skill's model table, cached 2026-11-03).
const CONTEXT_WINDOWS: &[(&str, u64)] = &[
    ("opus", 1_000_000),
    ("opus[1m]", 1_000_000),
    ("sonnet", 1_000_000),
    ("sonnet[1m]", 1_000_000),
    ("haiku", 1_000_000),
    ("haiku[1m]", 1_000_000),
    ("claude-opus-5-5", 1_000_000),
    ("claude-opus-5-5[1m]", 1_000_000),
    ("claude-opus-5", 1_000_000),
    ("claude-opus-5[1m]", 1_000_000),
    ("claude-opus-4-8", 1_000_000),
    ("claude-opus-4-8[1m]", 1_000_000),
    ("claude-opus-4-7", 1_000_000),
    ("claude-opus-4-7[1m]", 1_000_000),
    ("claude-opus-4-6", 1_000_000),
    ("claude-opus-4-6[1m]", 1_000_000),
    ("claude-sonnet-5-5", 1_000_000),
    ("claude-sonnet-5-5[1m]", 1_000_000),
    ("claude-sonnet-5", 1_000_000),
    ("claude-sonnet-5[1m]", 1_000_000),
    ("claude-sonnet-4-6", 1_000_000),
    ("claude-sonnet-4-6[1m]", 1_000_000),
    ("claude-haiku-5-5", 1_000_000),
    ("claude-haiku-5-5[1m]", 1_000_000),
    ("claude-haiku-4-5", 200_000),
    ("claude-haiku-4-5[1m]", 200_000),
];

/// H1 measured the cap near 3 characters per token (1M window, 0.01 fraction).
const CHARS_PER_TOKEN_CAP: f64 = 3.0;

#[derive(serde::Serialize, Debug, Clone, PartialEq)]
pub struct SkillBudget {
    pub engine_id: String,
    pub skills_counted: usize,
    pub estimated_tokens: Option<u64>,
    pub over_cap: bool,
    /// The model is unset or not in the window table: the figure is the
    /// uncapped sum, an upper bound.
    pub at_most: bool,
}

fn no_estimate() -> SkillBudget {
    SkillBudget { engine_id: "claude-code".into(), skills_counted: 0, estimated_tokens: None, over_cap: false, at_most: false }
}

/// `claude_budget` on a store path: it opens the connection itself, so a
/// caller can run the whole read on a blocking thread. A store that cannot be
/// opened gives no estimate, and the headline stays MCP-only.
pub fn claude_budget_at(db_path: &std::path::Path, settings_path: &std::path::Path) -> SkillBudget {
    match rusqlite::Connection::open(db_path) {
        Ok(conn) => claude_budget(&conn, settings_path),
        Err(_) => no_estimate(),
    }
}

/// Claude Code's skill-listing budget from user settings and the store.
///
/// The skills are the `asset_annotations_on` rows (which read only
/// `engine_global` roots, right for a user-level figure) whose asset is a
/// `skill` and whose Claude Code reach is `reached`, deduplicated by the
/// canonical path of `<abs_path>/SKILL.md`. A SKILL.md that cannot be read or
/// whose frontmatter does not parse is left out of the sum and of
/// `skills_counted`. A settings file that is absent means defaults and an
/// unknown model (`at_most`); one that exists but cannot be read or does not
/// parse gives no figure (`estimated_tokens: None`, `at_most: false`).
// shortcut: user settings only; project, local and managed settings also set skillOverrides; upgrade when the card gains a per-project view.
pub fn claude_budget(conn: &rusqlite::Connection, settings_path: &std::path::Path) -> SkillBudget {
    let mut budget = no_estimate();
    let (settings, model) = match std::fs::read_to_string(settings_path) {
        Ok(text) => {
            let Ok(s) = parse_listing_settings(&text) else { return budget };
            let model = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|v| v.get("model")?.as_str().map(String::from));
            (s, model)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            (ListingSettings { overrides: HashMap::new(), max_desc_chars: 1536, budget_fraction: 0.01 }, None)
        }
        Err(_) => return budget,
    };
    let Ok(annotations) = crate::annotations::asset_annotations_on(conn) else { return budget };
    let Ok(mut stmt) = conn.prepare("SELECT abs_path FROM assets WHERE category = 'skill'") else {
        return budget;
    };
    let skill_paths: std::collections::HashSet<String> = stmt
        .query_map([], |r| r.get(0))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    let mut total = 0u64;
    for a in annotations {
        let reached = a.reach.iter().any(|r| r.engine_key == "claude_code" && r.reached);
        if !reached || !skill_paths.contains(&a.asset_path) {
            continue;
        }
        let folder_path = std::path::Path::new(&a.asset_path);
        let (Some(folder), Ok(file)) = (
            folder_path.file_name().and_then(|n| n.to_str()),
            std::fs::canonicalize(folder_path.join("SKILL.md")),
        ) else {
            continue;
        };
        if seen.contains(&file) {
            continue;
        }
        let Some(bytes) = std::fs::read_to_string(&file)
            .ok()
            .and_then(|md| listing_bytes(folder, &md, &settings.overrides, settings.max_desc_chars))
        else {
            continue;
        };
        seen.insert(file);
        total += bytes;
    }
    budget.skills_counted = seen.len();
    let window = model.and_then(|m| CONTEXT_WINDOWS.iter().find(|(k, _)| *k == m).map(|(_, w)| *w));
    let counted = match window {
        Some(w) => {
            let cap = (settings.budget_fraction * w as f64 * CHARS_PER_TOKEN_CAP).round() as u64;
            budget.over_cap = total > cap;
            total.min(cap)
        }
        None => {
            budget.at_most = true;
            total
        }
    };
    budget.estimated_tokens = Some(counted / 4);
    budget
}

/// Adds Claude Code's skills estimate to its context's headline figure. The
/// sum is made here so the webview adds nothing (`invariants.md`). A budget
/// with no estimate, or another engine's, leaves the context alone;
/// `on_tokens_measured` is never changed, since the MCP servers row reads it.
pub fn fold_skills(ctx: &mut crate::mcp::switch::context::EngineContext, budget: &SkillBudget) {
    if ctx.engine_id != budget.engine_id {
        return;
    }
    if let Some(skills) = budget.estimated_tokens {
        ctx.with_skills = Some(crate::mcp::switch::context::WithSkills {
            tokens: ctx.on_tokens_measured + skills,
            at_most: budget.at_most,
        });
    }
}
