//! Hanger's own note of where a skill came from (plan R2, 4.4 "Provenance"): one JSON file per
//! install in `<data dir>/skill-installs/`. This is the read side. Where a skill comes from, and so
//! what Update means, is decided here and never by anything inside the skill: the `github-*` keys
//! a `SKILL.md` carries are not read, and `skill_records_tests`' guard fails any file in this module
//! that names one.
//!
//! A skill's source is its newest record that is not undone. A record that does not parse, is a
//! link, is over 1 MiB or names no folder is skipped, so one damaged file hides nothing else.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A record is a few tens of KiB at most (200 files, each a path and two hashes).
const MAX_RECORD_BYTES: u64 = 1024 * 1024;

/// `<data dir>/skill-installs`.
pub fn records_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("skill-installs")
}

/// One file the install wrote, as hashed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordFile {
    pub path: String,
    pub blob_sha: String,
    pub size: u64,
    /// The tree's mode: `100644` or `100755`.
    pub mode: String,
}

/// An install's record (R2). Nothing in it comes from the skill's own files but the bytes it hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRecord {
    pub id: String,
    /// The store folder's name.
    pub name: String,
    pub repo: String,
    pub repo_id: u64,
    pub folder: String,
    /// The commit Hanger resolved: 40 hex.
    pub commit: String,
    pub tree_sha: String,
    pub installed_ms: u64,
    pub found_by: Option<String>,
    /// `tree::fingerprint` of the folder as installed.
    pub fingerprint: String,
    pub files: Vec<RecordFile>,
    /// The record this one replaces; `None` for an Agent's install.
    pub update_of: Option<String>,
    #[serde(default)]
    pub undone: bool,
}

/// What the webview learns of a record: which skill, from where, at which commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillSource {
    pub name: String,
    pub repo: String,
    pub commit: String,
}

/// A name that can be a folder directly under the store.
fn folder_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\') && !name.contains('\0')
}

/// Every record in `dir` that reads. A missing folder is no records.
pub fn list(dir: &Path) -> Vec<InstallRecord> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                return None;
            }
            // `symlink_metadata`, so a link is not a file: this folder holds Hanger's own writes.
            let meta = fs::symlink_metadata(&path).ok()?;
            if !meta.is_file() || meta.len() > MAX_RECORD_BYTES {
                return None;
            }
            let record: InstallRecord = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
            folder_name(&record.name).then_some(record)
        })
        .collect()
}

/// The source of each skill with one: its newest record that is not undone. Ordered by name.
pub fn sources(dir: &Path) -> Vec<SkillSource> {
    let mut newest: HashMap<String, InstallRecord> = HashMap::new();
    for record in list(dir).into_iter().filter(|r| !r.undone) {
        match newest.get(&record.name) {
            Some(held) if held.installed_ms >= record.installed_ms => {}
            _ => {
                newest.insert(record.name.clone(), record);
            }
        }
    }
    let mut found: Vec<SkillSource> = newest.into_values().map(|r| SkillSource { name: r.name, repo: r.repo, commit: r.commit }).collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}
