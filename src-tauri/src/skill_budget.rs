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
