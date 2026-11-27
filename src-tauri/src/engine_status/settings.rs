//! Where an engine CLI's settings file is, and whether it opens. The content
//! is never read or parsed: some of these files hold comments or trailing
//! commas that a strict parser would call broken.
//!
//! shortcut: OpenCode's `opencode.jsonc` is not looked for; add it when a
//! user's lives there.

use std::fs::File;
use std::path::Path;
use std::time::UNIX_EPOCH;

use super::clis::EngineCli;
use crate::agents::engine_base;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsHealth {
    Missing,
    Ok,
    Unreadable,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SettingsFile {
    pub path: String,
    pub health: SettingsHealth,
    pub modified_ms: Option<i64>,
}

/// Nothing at the path is `Missing`; a dangling symlink there is `Unreadable`
/// (orchestrator ruling R-E, 2026-11-28: a broken link is a fault the user can fix).
pub fn inspect(path: &Path) -> SettingsFile {
    let (health, modified_ms) = match std::fs::metadata(path) {
        // `metadata` follows links, so a broken link also reads NotFound; a link
        // is something the user put there, and fixing it is theirs to do.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::fs::symlink_metadata(path).is_err() => {
            (SettingsHealth::Missing, None)
        }
        Err(_) => (SettingsHealth::Unreadable, None),
        Ok(m) if m.is_dir() || File::open(path).is_err() => (SettingsHealth::Unreadable, None),
        Ok(m) => {
            let ms = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64);
            (SettingsHealth::Ok, ms)
        }
    };
    SettingsFile { path: path.to_string_lossy().into_owned(), health, modified_ms }
}

pub fn settings_for(cli: &EngineCli, home: &Path) -> Vec<SettingsFile> {
    cli.settings_files.iter().map(|rel| inspect(&engine_base(home, rel))).collect()
}
