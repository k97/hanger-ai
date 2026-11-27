//! `gh skill`, the read side: status, list, search and preview.
//!
//! Argv only, codes only, and no logging of arguments or output. `gh auth
//! status` is read for its exit status and nothing it prints.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{run, safe_arg, Cli, VendorFailure};
use crate::skill_switch::ops::{switch_info_for, SkillPlaces, SkillSwitchInfo};

const TIMEOUT: Duration = Duration::from_secs(30);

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
}

pub async fn search(gh: &Cli, query: &str) -> Result<GhSearch, VendorFailure> {
    search_with(gh, query, TIMEOUT).await
}

#[doc(hidden)]
pub async fn search_with(gh: &Cli, query: &str, timeout: Duration) -> Result<GhSearch, VendorFailure> {
    if !safe_arg(query) {
        return Err(VendorFailure::RefusedValue);
    }
    let out = run(gh, &["skill", "search", "--json", "skillName,repo,description,stars", query], timeout).await?;
    let rows: Vec<SearchRow> = serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)?;
    let hits: Vec<GhSearchHit> = rows
        .into_iter()
        .map(|r| GhSearchHit { name: r.name, repo: r.repo, description: r.description.unwrap_or_default(), stars: r.stars })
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

/// `owner/name`, each part of `[A-Za-z0-9_.-]`, at most 100 characters, and
/// neither starting with `-`.
pub fn valid_repo(s: &str) -> bool {
    let mut parts = s.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    [owner, name].iter().all(|p| {
        !p.is_empty()
            && p.len() <= 100
            && !p.starts_with('-')
            && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    })
}
