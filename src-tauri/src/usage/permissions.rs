//! What Settings → Permissions shows: whether session files, engine folders and repositories could be read. The report
//! lists and reads no folder for it; its repositories row only resolves paths, the linked repositories' and those of
//! the protected folders under home. Session files are what the counting thread's last sweep saw; the other two are
//! what the last completed scan met, which it records as [`ScanAccess`].

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::store::{counting_from_stored, COUNTING_KEY};
use super::tail::SourceState;
use super::worker::Observed;
use crate::domain::ProjectScan;
use crate::preferences::{sanitise_msg, PreferencesStore};
use crate::scanner::{denial_warning, Denial};

/// The preference a completed scan writes its [`ScanAccess`] to, as JSON.
pub const SCAN_ACCESS_KEY: &str = "scan_access";

/// The Files and Folders pane. Hanger does not ask for Full Disk Access.
pub const PRIVACY_SETTINGS_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";

/// The folders under home that macOS asks about before an app may read them.
const PROTECTED: [&str; 3] = ["Documents", "Desktop", "Downloads"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanAccess {
    /// The machine pass's refusals: its warnings that are one, and the reads it was refused without warning. A line
    /// for the latter names the nearest of the path and the folders above it that answers an `lstat`.
    pub engine_denials: Vec<String>,
    /// Every scanned repository, and whether its own walk met a refusal.
    pub repos: BTreeMap<String, bool>,
}

/// Which refusal a warning reports: one of `scanner::denial_warning`'s sentences, or a `<path>: <io error>` line, as
/// an unreadable MCP config is written.
fn refusal(line: &str) -> Option<Denial> {
    let met = |denial, code| line.contains(&denial_warning(denial, "")) || line.ends_with(code);
    if met(Denial::MacosBlocked, "(os error 1)") {
        Some(Denial::MacosBlocked)
    } else if met(Denial::UnixPermission, "(os error 13)") {
        Some(Denial::UnixPermission)
    } else {
        None
    }
}

/// A sentence blocks a repository only where it leads the line, as `RepoPane.tsx` reads it: one led by an engine's
/// name is about that engine.
fn blocks_repo(line: &str) -> bool {
    [Denial::MacosBlocked, Denial::UnixPermission].into_iter().any(|d| line.starts_with(&denial_warning(d, "")))
        || line.ends_with("(os error 1)")
        || line.ends_with("(os error 13)")
}

/// `machine_warnings` are the machine pass's as it made them; each project's begin with a sanitised copy of them.
pub fn scan_access(machine_warnings: &[String], projects: &[ProjectScan]) -> ScanAccess {
    let mut engine_denials: Vec<String> = Vec::new();
    for line in machine_warnings {
        if refusal(line).is_some() && !engine_denials.contains(line) {
            engine_denials.push(line.clone());
        }
    }
    let machine: Vec<String> = machine_warnings.iter().map(|w| sanitise_msg(w)).collect();
    let repos = projects
        .iter()
        .map(|p| {
            // The machine's refusals are not the repository's own.
            let own = p.parse_warnings.strip_prefix(machine.as_slice()).unwrap_or(&p.parse_warnings);
            (p.path.clone(), own.iter().any(|w| blocks_repo(w)))
        })
        .collect();
    ScanAccess { engine_denials, repos }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowId {
    Sessions,
    Engines,
    Repositories,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowState {
    Reading,
    TurnedOff,
    BlockedByMacos,
    Blocked,
    NotReadable,
    Allowed,
    NotCheckedYet,
    NothingToRead,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PermissionRow {
    pub id: RowId,
    /// `None` is not known.
    pub state: Option<RowState>,
    /// The folders, or the scan's lines, that refused.
    pub paths: Vec<String>,
    /// The first of them as a path Finder can show.
    pub reveal: Option<String>,
}

fn row(id: RowId, state: Option<RowState>, paths: Vec<String>, reveal: Option<String>) -> PermissionRow {
    PermissionRow { id, state, paths, reveal }
}

/// A row whose paths are folders or files, the first one revealed.
fn folder_row(id: RowId, state: Option<RowState>, paths: Vec<String>) -> PermissionRow {
    let reveal = paths.first().cloned();
    row(id, state, paths, reveal)
}

fn sessions(counting: bool, seen: &Observed) -> PermissionRow {
    use RowState::*;
    if !counting {
        return folder_row(RowId::Sessions, Some(TurnedOff), Vec::new());
    }
    let any = |state| seen.0.iter().any(|r| r.state == state);
    let state = if seen.0.is_empty() {
        None
    } else if any(SourceState::BlockedByMacos) {
        Some(BlockedByMacos)
    } else if any(SourceState::NotReadable) {
        Some(NotReadable)
    } else if any(SourceState::Readable) {
        Some(Reading)
    } else {
        Some(NothingToRead)
    };
    let mut blocked: Vec<String> = seen.0.iter().filter_map(|r| r.blocked.as_deref()).map(|p| p.to_string_lossy().into_owned()).collect();
    // Codex's two roots sit side by side, so one refusing folder above them is named by both.
    blocked.dedup();
    folder_row(RowId::Sessions, state, blocked)
}

/// The folder or file a refusal line names, when it can be shown: outside home a sanitised line keeps only a name.
fn named_path(line: &str, home: &Path) -> Option<String> {
    let sentence = [Denial::MacosBlocked, Denial::UnixPermission]
        .into_iter()
        .find_map(|d| line.split_once(&denial_warning(d, "")));
    let named = match sentence {
        Some((_, path)) => path,
        None => {
            // `<path>: <io error>`, which some warnings lead with words of their own.
            let head = line.rsplit_once(": ")?.0;
            if head.starts_with('/') || head.starts_with("~/") {
                head
            } else {
                &head[head.find(" /").or_else(|| head.find(" ~/"))? + 1..]
            }
        }
    };
    match named.strip_prefix("~/") {
        Some(rest) => Some(home.join(rest).to_string_lossy().into_owned()),
        None => named.starts_with('/').then(|| named.to_string()),
    }
}

fn engines(access: Option<&ScanAccess>, home: &Path) -> PermissionRow {
    let Some(access) = access else {
        return row(RowId::Engines, None, Vec::new(), None);
    };
    let lines = &access.engine_denials;
    let state = if lines.iter().any(|l| refusal(l) == Some(Denial::MacosBlocked)) {
        RowState::Blocked
    } else if lines.is_empty() {
        RowState::Reading
    } else {
        RowState::NotReadable
    };
    let reveal = lines.first().and_then(|l| named_path(l, home));
    row(RowId::Engines, Some(state), lines.clone(), reveal)
}

/// A path as a scan records a repository: canonical, or as given where it cannot be resolved.
fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn repositories(access: Option<&ScanAccess>, linked: &[String], home: &Path) -> PermissionRow {
    let protected = PROTECTED.map(|name| canonical(&home.join(name)));
    let ours: Vec<String> = linked
        .iter()
        .map(|dir| canonical(Path::new(dir)))
        .filter(|dir| protected.iter().any(|p| dir.starts_with(p)))
        .map(|dir| dir.to_string_lossy().into_owned())
        .collect();
    let blocked = |dir: &String| access.and_then(|a| a.repos.get(dir)).copied();
    let refused: Vec<String> = ours.iter().filter(|dir| blocked(dir) == Some(true)).cloned().collect();
    let state = if ours.is_empty() {
        RowState::NothingToRead
    } else if !refused.is_empty() {
        RowState::Blocked
    } else if ours.iter().any(|dir| blocked(dir).is_none()) {
        RowState::NotCheckedYet
    } else {
        RowState::Allowed
    };
    folder_row(RowId::Repositories, Some(state), refused)
}

/// The three rows, in the order the screen draws them.
pub fn rows(counting: bool, seen: &Observed, access: Option<&ScanAccess>, linked: &[String], home: &Path) -> Vec<PermissionRow> {
    vec![sessions(counting, seen), engines(access, home), repositories(access, linked, home)]
}

/// The rows as the store stands. A read that fails leaves its rows without a state: what is not known is never
/// "Turned off", "Nothing to read" or any other claim.
pub fn report(db: &Path, seen: &Observed, home: &Path) -> Vec<PermissionRow> {
    let store = PreferencesStore::new(db).ok();
    let store = store.as_ref();
    let counting = store.and_then(|s| s.get_preference(COUNTING_KEY).ok()).map(counting_from_stored);
    // `Some(None)` is a store with no record yet; `None` is one that could not say.
    let access: Option<Option<ScanAccess>> = store
        .and_then(|s| s.get_preference(SCAN_ACCESS_KEY).ok())
        .and_then(|stored| stored.map(|json| serde_json::from_str(&json)).transpose().ok());
    let linked = store.and_then(|s| s.get_linked_directories().ok());
    let record = access.as_ref().and_then(Option::as_ref);
    let mut out = rows(counting.unwrap_or(true), seen, record, linked.as_deref().unwrap_or_default(), home);
    for r in &mut out {
        let known = match r.id {
            RowId::Sessions => counting.is_some(),
            RowId::Engines => access.is_some(),
            RowId::Repositories => access.is_some() && linked.is_some(),
        };
        if !known {
            *r = row(r.id, None, Vec::new(), None);
        }
    }
    out
}
