//! Hanger's own note of where a skill came from (plan R2, 4.4 "Provenance"): one JSON file per
//! install in `<data dir>/skill-installs/`. This is the read side. Where a skill comes from, and so
//! what Update means, is decided here and never by anything inside the skill: the `github-*` keys
//! a `SKILL.md` carries are not read, and `skill_records_tests`' guard fails any file in this module
//! that names one.
//!
//! A skill's source is its newest record that is not undone. A record that does not parse, is a
//! link, is over 1 MiB or names no folder is skipped, so one damaged file hides nothing else.

use std::collections::{HashMap, HashSet};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::skill_switch::keep;
use crate::skill_switch::tree::fingerprint;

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
    /// After an Undo: the id of the backups entry the folder was moved into, which is the one Redo puts back.
    #[serde(default)]
    pub moved_aside: Option<String>,
    /// Fingerprint of the folder actually moved aside at Undo (may differ from `fingerprint` if edited before Undo).
    #[serde(default)]
    pub moved_fingerprint: Option<String>,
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

/// Write `record` as `<id>.json`, 0600 in a 0700 folder: a temp file, synced, renamed over its name, and the folder synced, by the
/// keep's own writer. A record is rewritten the same way when an Undo marks it undone. The id is a uuid in Hanger's one spelling
/// and the name a folder name, or nothing is written.
pub fn write(dir: &Path, record: &InstallRecord) -> io::Result<()> {
    if !dir.is_absolute() || !keep::is_id(&record.id) || !folder_name(&record.name) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let (target, temp) = (dir.join(format!("{}.json", record.id)), dir.join(format!("{}.json.tmp", record.id)));
    let written = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut file| keep::write_json_synced(&mut file, record))
        .and_then(|()| fs::rename(&temp, &target));
    if let Err(error) = written {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    keep::sync_folder(dir).map_err(|_| io::ErrorKind::Other.into())
}

/// One record by its id, read as `list` reads: a link, an oversized file or one that does not parse is not a record.
pub fn load(dir: &Path, id: &str) -> Option<InstallRecord> {
    if !keep::is_id(id) {
        return None;
    }
    read_record(&dir.join(format!("{id}.json"))).filter(|record| record.id == id)
}

/// Remove one record. A record that is not there is not an error: the point is that it is gone.
pub fn remove(dir: &Path, id: &str) -> io::Result<()> {
    if !keep::is_id(id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    match fs::remove_file(dir.join(format!("{id}.json"))) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    }
    keep::sync_folder(dir).map_err(|_| io::ErrorKind::Other.into())
}

fn read_record(path: &Path) -> Option<InstallRecord> {
    if path.extension().and_then(|e| e.to_str()) != Some("json") {
        return None;
    }
    // `symlink_metadata`, so a link is not a file: this folder holds Hanger's own writes.
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_RECORD_BYTES {
        return None;
    }
    let record: InstallRecord = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    folder_name(&record.name).then_some(record)
}

/// Every record in `dir` that reads. A missing folder is no records.
pub fn list(dir: &Path) -> Vec<InstallRecord> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().filter_map(|entry| read_record(&entry.path())).collect()
}

/// The records that still say what is in the store: not undone, and not replaced. An Update's record names the one it replaces in
/// `update_of`, so while the Update is live the install before it is not current (read from the records, never stored: Undo of the
/// Update makes the install current again by marking the Update undone and nothing else).
fn current(all: Vec<InstallRecord>) -> Vec<InstallRecord> {
    let replaced: HashSet<String> = all.iter().filter(|r| !r.undone).filter_map(|r| r.update_of.clone()).collect();
    all.into_iter().filter(|r| !r.undone && !replaced.contains(&r.id)).collect()
}

/// Every current record in `dir` (see `current`).
pub fn current_records(dir: &Path) -> Vec<InstallRecord> {
    current(list(dir))
}

/// The newest current record of each name.
fn newest_by_name(dir: &Path) -> HashMap<String, InstallRecord> {
    let mut newest: HashMap<String, InstallRecord> = HashMap::new();
    for record in current_records(dir) {
        match newest.get(&record.name) {
            Some(held) if held.installed_ms >= record.installed_ms => {}
            _ => {
                newest.insert(record.name.clone(), record);
            }
        }
    }
    newest
}

/// The source of each skill with one: its newest record that is not undone and not replaced. Ordered by name.
pub fn sources(dir: &Path) -> Vec<SkillSource> {
    let mut found: Vec<SkillSource> = newest_by_name(dir).into_values().map(|r| SkillSource { name: r.name, repo: r.repo, commit: r.commit }).collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// A source and whether its folder in the store still has the bytes the install wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceRow {
    #[serde(flatten)]
    pub source: SkillSource,
    /// The folder's `tree::fingerprint` is not the record's (a byte, a mode bit, a file added or removed; Finder's `.DS_Store` is
    /// not one). Read now, never stored. `false` when there is no folder to read: nothing is claimed about a skill switched off.
    pub changed_locally: bool,
    /// The store folder this row is read from, as the inventory spells it: the webview matches a selected skill to its record by it.
    pub path: String,
}

/// `sources`, each with its folder's standing in `store`.
pub fn source_rows(dir: &Path, store: &Path) -> Vec<SourceRow> {
    let newest = newest_by_name(dir);
    let mut rows: Vec<SourceRow> = newest
        .into_values()
        .map(|r| {
            let folder = store.join(&r.name);
            let changed_locally = fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) && fingerprint(&folder).ok().as_deref() != Some(r.fingerprint.as_str());
            SourceRow { source: SkillSource { name: r.name, repo: r.repo, commit: r.commit }, changed_locally, path: folder.to_string_lossy().into_owned() }
        })
        .collect();
    rows.sort_by(|a, b| a.source.name.cmp(&b.source.name));
    rows
}

/// Why an Update cannot start for a name. A code and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateRefusal {
    /// Hanger holds no current install record of this name: it was never installed here, or it was taken back.
    NoRecord,
    /// The record is there and the folder is not in the store: the person switched the skill off, so it sits in Hanger's keep.
    NotInStore,
}

impl UpdateRefusal {
    pub fn code(self) -> &'static str {
        match self {
            UpdateRefusal::NoRecord => "no_record",
            UpdateRefusal::NotInStore => "not_in_store",
        }
    }
}

/// The record an Update of `name` starts from: the newest current one, and only while its folder is a folder in `store`.
pub fn update_target(dir: &Path, store: &Path, name: &str) -> Result<InstallRecord, UpdateRefusal> {
    if !folder_name(name) {
        return Err(UpdateRefusal::NoRecord);
    }
    let record = newest_by_name(dir).remove(name).ok_or(UpdateRefusal::NoRecord)?;
    if !fs::symlink_metadata(store.join(name)).is_ok_and(|m| m.is_dir()) {
        return Err(UpdateRefusal::NotInStore);
    }
    Ok(record)
}
