//! A change an engine asked for and the user has not yet decided: one
//! `<uuid>.json` per proposal, 0600 in a 0700 folder. The record holds ids and
//! keys Hanger resolved, never text a client wrote.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::skill_switch::keep::is_id;

/// A waiting proposal older than this reads `Expired`.
pub const EXPIRES_AFTER_MS: i64 = 600_000;
/// Unexpired waiting proposals the folder may hold (enforced by the filing tool).
pub const MAX_WAITING: usize = 5;
/// `sweep` removes proposals older than this, whatever their status.
pub const FORGET_AFTER_MS: i64 = 86_400_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    /// A UUID v4.
    pub id: String,
    pub at_ms: i64,
    /// An engine id from a fixed table, never client text.
    pub asked_by: Option<String>,
    pub ask: Ask,
    pub status: Status,
}

/// `key` is the resolved key: `skill:<name>` for a skill going off,
/// `kept-skill:<uuid>` for one coming back on. `of` is a proposal id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum Ask {
    Server { engine_id: String, key: String, enabled: bool },
    Skill { key: String, enabled: bool },
    Undo { of: String },
}

/// `Expired` is derived on read and never written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Waiting,
    Applied {
        receipt_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped_at: Option<String>,
    },
    Undone { receipt_id: Option<String> },
    Declined,
    Expired,
    Failed { code: String },
}

fn file_name(id: &str) -> String {
    format!("{id}.json")
}

/// Writes `<id>.json` through a temp file in `dir` and a rename. Refuses a relative `dir`.
pub fn save(dir: &Path, p: &Proposal) -> io::Result<()> {
    if !dir.is_absolute() || !is_id(&p.id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let temp = dir.join(format!(".{}.tmp", p.id));
    let written = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(&serde_json::to_vec(p).map_err(io::Error::other)?)?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&temp, dir.join(file_name(&p.id))));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

fn read(dir: &Path, id: &str, now_ms: i64) -> Option<Proposal> {
    let mut p: Proposal = serde_json::from_slice(&fs::read(dir.join(file_name(id))).ok()?).ok()?;
    if p.status == Status::Waiting && now_ms - p.at_ms > EXPIRES_AFTER_MS {
        p.status = Status::Expired;
    }
    Some(p)
}

/// `None` unless `id` is a canonical uuid; no filesystem call is made before that.
pub fn load(dir: &Path, id: &str, now_ms: i64) -> Option<Proposal> {
    is_id(id).then(|| read(dir, id, now_ms)).flatten()
}

fn ids(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_string))
        .filter(|stem| is_id(stem))
        .collect()
}

/// Unexpired `Waiting` proposals, oldest first. Skips files that don't parse.
pub fn waiting(dir: &Path, now_ms: i64) -> Vec<Proposal> {
    let mut found: Vec<Proposal> = ids(dir)
        .iter()
        .filter_map(|id| read(dir, id, now_ms))
        .filter(|p| p.status == Status::Waiting)
        .collect();
    found.sort_by_key(|p| p.at_ms);
    found
}

/// Removes proposals older than `FORGET_AFTER_MS`, whatever their status.
pub fn sweep(dir: &Path, now_ms: i64) {
    for id in ids(dir) {
        if read(dir, &id, now_ms).is_some_and(|p| now_ms - p.at_ms > FORGET_AFTER_MS) {
            let _ = fs::remove_file(dir.join(file_name(&id)));
        }
    }
}
