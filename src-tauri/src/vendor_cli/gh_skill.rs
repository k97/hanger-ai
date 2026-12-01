//! `gh skill`: status, list, search and preview, then install and update into
//! the global store.
//!
//! Argv only, codes only, and no logging of arguments or output. `gh auth
//! status` is read for its exit status and nothing it prints.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{prepare_receipts, record, run, safe_arg, Cli, VendorFailure, WRITES};
use crate::mcp::switch::apply::ReverseProgram;
use crate::skill_switch::ops::{install_slot, is_store_name, switch_info_for, SkillPlaces, SkillReadOnly, SkillSwitchFailure, SkillSwitchInfo};
use crate::skill_switch::tree::fingerprint;

const TIMEOUT: Duration = Duration::from_secs(30);
const WRITE_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GhStatus {
    Ready,
    NotInstalled,
    NoSkillCommand,
    NotSignedIn,
}

/// `Err` when `gh` could not answer (timeout, spawn failure): that is not a
/// state of `gh`, and must not be shown as one.
pub async fn status(gh: &Cli) -> Result<GhStatus, VendorFailure> {
    status_with(gh, TIMEOUT).await
}

#[doc(hidden)]
pub async fn status_with(gh: &Cli, timeout: Duration) -> Result<GhStatus, VendorFailure> {
    match run(gh, &["skill", "--help"], timeout).await {
        Err(VendorFailure::NotInstalled) => return Ok(GhStatus::NotInstalled),
        Err(VendorFailure::CliRefused) => return Ok(GhStatus::NoSkillCommand),
        Err(other) => return Err(other),
        Ok(_) => {}
    }
    match run(gh, &["auth", "status"], timeout).await {
        Ok(_) => Ok(GhStatus::Ready),
        Err(VendorFailure::CliRefused) => Ok(GhStatus::NotSignedIn),
        Err(other) => Err(other),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GhSkill {
    pub name: String,
    pub path: String,
    pub source_url: Option<String>,
    pub version: Option<String>,
    pub pinned: bool,
    pub switch: Option<SkillSwitchInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GhSkills {
    pub status: GhStatus,
    pub skills: Vec<GhSkill>,
    pub count: usize,
}

#[derive(Deserialize)]
struct ListRow {
    #[serde(rename = "skillName")]
    name: String,
    #[serde(rename = "sourceURL", default)]
    source_url: Option<String>,
    scope: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    pinned: bool,
    path: String,
}

/// The skills `gh` installed at user scope. A missing program or one without
/// `skill` is `Ok` with its status and no skills; a `gh` that fails, hangs or
/// answers something unreadable is `Err`, never an empty list.
pub async fn list(gh: &Cli, places: &SkillPlaces) -> Result<GhSkills, VendorFailure> {
    list_with(gh, places, TIMEOUT).await
}

#[doc(hidden)]
pub async fn list_with(gh: &Cli, places: &SkillPlaces, timeout: Duration) -> Result<GhSkills, VendorFailure> {
    let status = status_with(gh, timeout).await?;
    if matches!(status, GhStatus::NotInstalled | GhStatus::NoSkillCommand) {
        return Ok(GhSkills { status, skills: Vec::new(), count: 0 });
    }
    let args = ["skill", "list", "--json", "skillName,sourceURL,scope,version,pinned,path,agentHosts"];
    let out = run(gh, &args, timeout).await?;
    let rows: Vec<ListRow> = serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)?;
    let skills: Vec<GhSkill> = rows
        .into_iter()
        .filter(|row| row.scope == "user")
        .map(|row| GhSkill {
            switch: switch_info_for(places, std::path::Path::new(&row.path)),
            name: row.name,
            path: row.path,
            source_url: row.source_url,
            // gh prints "" for a local install.
            version: row.version.filter(|v| !v.is_empty()),
            pinned: row.pinned,
        })
        .collect();
    Ok(GhSkills { status, count: skills.len(), skills })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GhSearchHit {
    pub name: String,
    pub repo: String,
    pub description: String,
    pub stars: u64,
    /// The `SKILL.md`'s path in `repo`. Not sent to the webview: the Agent's search keeps it, `get_gh_skills`' reader never had it.
    #[serde(skip)]
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GhSearch {
    pub hits: Vec<GhSearchHit>,
    pub count: usize,
}

#[derive(Deserialize)]
struct SearchRow {
    #[serde(rename = "skillName")]
    name: String,
    repo: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    stars: u64,
    #[serde(default)]
    path: String,
}

pub async fn search(gh: &Cli, query: &str) -> Result<GhSearch, VendorFailure> {
    search_with(gh, query, TIMEOUT).await
}

#[doc(hidden)]
pub async fn search_with(gh: &Cli, query: &str, timeout: Duration) -> Result<GhSearch, VendorFailure> {
    run_search(gh, query, None, timeout).await
}

/// `search` asking `gh` for at most `limit` results (`--limit`), for a caller that shows only a few.
pub async fn search_limited(gh: &Cli, query: &str, limit: u32) -> Result<GhSearch, VendorFailure> {
    run_search(gh, query, Some(limit), TIMEOUT).await
}

async fn run_search(gh: &Cli, query: &str, limit: Option<u32>, timeout: Duration) -> Result<GhSearch, VendorFailure> {
    if !safe_arg(query) {
        return Err(VendorFailure::RefusedValue);
    }
    let limit = limit.map(|n| n.to_string());
    // `path` is asked for only by a caller that limits its results (the Agent's), so the Skills screen's search keeps the
    // four fields it always sent and a `gh` without `path` cannot break it.
    let mut args = vec!["skill", "search", "--json", if limit.is_some() { "skillName,repo,description,stars,path" } else { "skillName,repo,description,stars" }];
    if let Some(n) = limit.as_deref() {
        args.extend(["--limit", n]);
    }
    args.push(query);
    let out = run(gh, &args, timeout).await?;
    let rows: Vec<SearchRow> = serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)?;
    let hits: Vec<GhSearchHit> = rows
        .into_iter()
        .map(|r| GhSearchHit { name: r.name, repo: r.repo, description: r.description.unwrap_or_default(), stars: r.stars, path: r.path })
        .collect();
    Ok(GhSearch { count: hits.len(), hits })
}

/// The text `gh skill preview` prints, unparsed.
pub async fn preview(gh: &Cli, repo: &str, skill: &str) -> Result<String, VendorFailure> {
    if !valid_repo(repo) || !safe_arg(skill) {
        return Err(VendorFailure::RefusedValue);
    }
    run(gh, &["skill", "preview", repo, skill], TIMEOUT).await
}

/// `owner/name`, each part of `[A-Za-z0-9_.-]`, at most 100 characters,
/// neither starting with `-` nor made only of dots.
pub fn valid_repo(s: &str) -> bool {
    let mut parts = s.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    [owner, name].iter().all(|p| {
        !p.is_empty()
            && p.len() <= 100
            && !p.starts_with('-')
            && !p.chars().all(|c| c == '.')
            && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GhInstalled {
    pub name: String,
    pub path: String,
    pub read_only: Option<SkillReadOnly>,
    pub receipt_id: Option<String>,
}

/// Install `skill` from `repo` into the store (`--agent universal --scope
/// user`). Refuses a name that is taken, or kept, before spawning anything.
pub async fn install(gh: &Cli, places: &SkillPlaces, receipts: &Path, repo: &str, skill: &str) -> Result<GhInstalled, VendorFailure> {
    // `@` is gh's own `name@version`: the slot checked below would not be the one gh writes.
    if !valid_repo(repo) || !safe_arg(skill) || skill.contains('@') {
        return Err(VendorFailure::RefusedValue);
    }
    prepare_receipts(receipts)?;
    let _write = WRITES.lock().await;
    let slot = install_slot(places, skill).map_err(|f| match f {
        SkillSwitchFailure::AlreadyThere => VendorFailure::AlreadyThere,
        _ => VendorFailure::RefusedValue,
    })?;
    run(gh, &["skill", "install", repo, skill, "--agent", "universal", "--scope", "user"], WRITE_TIMEOUT).await?;
    if std::fs::symlink_metadata(&slot).is_err() {
        return Err(VendorFailure::Unparseable);
    }
    let read_only = switch_info_for(places, &slot).and_then(|info| info.read_only);
    // A read-only skill cannot be switched off, so its install has no Undo.
    let reverse = if read_only.is_none() { vec![format!("skill:{skill}")] } else { Vec::new() };
    let receipt_id = record(receipts, format!("gh skill · install · {skill}"), ReverseProgram::SkillSwitch, reverse);
    Ok(GhInstalled { name: skill.to_string(), path: slot.to_string_lossy().into_owned(), read_only, receipt_id })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GhUpdated {
    pub name: String,
    pub changed: bool,
    pub previous_version: Option<String>,
    pub receipt_id: Option<String>,
    /// Always false: gh cannot reinstall an earlier tree without pinning it, so an update's receipt has no
    /// reverse. Kept so the webview contract does not move.
    pub undoable: bool,
}

/// Update one store skill. `--dir` limits `gh` to the store: a bare name would
/// scan every engine's skills folder and could rewrite a same-named skill there.
pub async fn update(gh: &Cli, places: &SkillPlaces, receipts: &Path, name: &str) -> Result<GhUpdated, VendorFailure> {
    let store = places.store.to_str().filter(|s| safe_arg(s)).ok_or(VendorFailure::RefusedValue)?;
    if !safe_arg(name) || !is_store_name(name) {
        return Err(VendorFailure::RefusedValue);
    }
    prepare_receipts(receipts)?;
    let _write = WRITES.lock().await;
    let listed = list(gh, places).await?;
    let folder = places.store.join(name);
    // gh may spell a path as /private/var where we have /var, so compare real paths.
    let same = |p: &str| {
        let p = std::path::Path::new(p);
        p == folder || matches!((std::fs::canonicalize(p), std::fs::canonicalize(&folder)), (Ok(a), Ok(b)) if a == b)
    };
    let row = listed.skills.iter().find(|s| s.name == name && same(&s.path)).ok_or(VendorFailure::NotUndoable)?;
    // `--dir` limits gh to the store, where a frontmatter `name:` can give two folders one listed name. gh would update
    // whichever it finds first, so a second store row under this name is refused with a code of its own.
    let in_store = |p: &str| {
        let p = std::path::Path::new(p);
        p.parent() == Some(places.store.as_path())
            || matches!((p.parent().map(std::fs::canonicalize), std::fs::canonicalize(&places.store)), (Some(Ok(a)), Ok(b)) if a == b)
    };
    if listed.skills.iter().filter(|s| s.name == name && in_store(&s.path)).count() > 1 {
        return Err(VendorFailure::AmbiguousName);
    }
    if row.pinned || row.source_url.is_none() {
        return Err(VendorFailure::NotUndoable);
    }
    let before = fingerprint(&folder).map_err(|_| VendorFailure::NotUndoable)?;
    run(gh, &["skill", "update", name, "--dir", store], WRITE_TIMEOUT).await?;
    let after = fingerprint(&folder).map_err(|_| VendorFailure::Unparseable)?;
    let changed = before != after;
    let previous_version = row.version.clone();
    // No reverse: gh records a branch ref as the version, and reinstalling `name@<ref>` pins the skill.
    let receipt_id = changed.then(|| record(receipts, format!("gh skill · update · {name}"), ReverseProgram::Gh, Vec::new())).flatten();
    Ok(GhUpdated { name: name.to_string(), changed, previous_version, receipt_id, undoable: false })
}
