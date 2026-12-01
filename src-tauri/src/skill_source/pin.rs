//! Pins one skill folder of a public repository to a commit Hanger resolved (plan 4.3, steps 3 and 4).
//!
//! Three API calls, never more: the repository, its `HEAD` commit, and `git/trees/{commit}:{folder}`
//! for the skill's own folder. The commit comes from the repository's default branch and from nowhere
//! else: not from a search result and not from the model, because a GitHub URL under `owner/repo`
//! answers for any commit in the fork network. Everything it checks is checked before a file is fetched.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::fetch::{Fetcher, SourceError, MAX_DEPTH, MAX_FILES, MAX_FILE_BYTES, MAX_TOTAL_BYTES};
use crate::agent::host_tools::{component_ok, name_ok, path_ok, repo_ok};

/// One file of the folder as the tree listed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedFile {
    /// Relative to the skill's folder.
    pub path: String,
    /// git's blob id, 40 lower-case hex.
    pub blob_sha: String,
    pub size: u64,
    /// `100644` or `100755`.
    pub mode: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    /// `owner/name`, in the spelling it was asked for: GitHub's `full_name` agrees with it ignoring case (`resolve`).
    pub repo: String,
    pub repo_id: u64,
    /// 40 hex, resolved from the repository's `HEAD`.
    pub commit: String,
    /// The skill's folder in the repository.
    pub folder: String,
    /// The folder's own tree sha, for the record. Not the staging key.
    pub tree_sha: String,
    /// The store folder's name: the folder's last component.
    pub name: String,
    /// Sorted by path; `SKILL.md` is among them.
    pub files: Vec<PinnedFile>,
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The folder and the store name a `SKILL.md` path names, from the entry rules alone: nothing is requested for a path they refuse.
fn target(repo: &str, skill_path: &str) -> Result<(String, String), SourceError> {
    if !repo_ok(repo) || !path_ok(skill_path) {
        return Err(SourceError::UnsupportedEntry);
    }
    let Some(folder) = skill_path.strip_suffix("/SKILL.md") else { return Err(SourceError::RootSkill) };
    let name = folder.rsplit('/').next().unwrap_or(folder);
    if !name_ok(name) {
        return Err(SourceError::UnsupportedEntry);
    }
    Ok((folder.to_string(), name.to_string()))
}

/// What an Update already has: the install's repository id, commit and folder tree. A repository with another id is not the one
/// installed from (the name was deleted and made again), and a commit or a folder tree the same as these is nothing to update.
pub struct Known<'a> {
    pub repo_id: u64,
    pub commit: &'a str,
    pub tree_sha: &'a str,
}

/// `repo` and `skill_path` are a search result's, shaped by `host_tools`, which makes the one call; they are checked again here.
/// `precheck` runs after those checks and before the first request: the caller's own caps (a full queue) refuse here,
/// so a refused proposal costs none of the 60 unauthenticated API calls an hour. `deadline` covers all three calls.
pub async fn pin(
    fetcher: &Fetcher,
    repo: &str,
    skill_path: &str,
    precheck: impl FnOnce() -> Result<(), SourceError>,
    deadline: Duration,
) -> Result<Pinned, SourceError> {
    let (folder, name) = target(repo, skill_path)?;
    precheck()?;
    let resolved = tokio::time::timeout(deadline, resolve(fetcher, repo, folder, name, None)).await.map_err(|_| SourceError::Unreachable)??;
    resolved.ok_or(SourceError::Unreachable)
}

/// As `pin`, for an Update: `None` when the repository's `HEAD` is the installed commit, or its folder's tree is the installed one.
/// Both are decided before any file is fetched, and the first before the folder's tree is asked for.
pub async fn pin_update(
    fetcher: &Fetcher,
    repo: &str,
    skill_path: &str,
    known: &Known<'_>,
    precheck: impl FnOnce() -> Result<(), SourceError>,
    deadline: Duration,
) -> Result<Option<Pinned>, SourceError> {
    let (folder, name) = target(repo, skill_path)?;
    precheck()?;
    tokio::time::timeout(deadline, resolve(fetcher, repo, folder, name, Some(known))).await.map_err(|_| SourceError::Unreachable)?
}

async fn resolve(fetcher: &Fetcher, repo: &str, folder: String, name: String, known: Option<&Known<'_>>) -> Result<Option<Pinned>, SourceError> {
    let about = fetcher.api_json(&format!("repos/{repo}")).await?;
    // A rename or transfer answers 3xx (RepoMoved above); a repository that answers under another name is the same.
    if !about["full_name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(repo)) {
        return Err(SourceError::RepoMoved);
    }
    if about["archived"].as_bool() != Some(false) {
        return Err(SourceError::Archived);
    }
    if about["visibility"].as_str() != Some("public") {
        return Err(SourceError::NotPublic);
    }
    let repo_id = about["id"].as_u64().ok_or(SourceError::Unreachable)?;
    if known.is_some_and(|k| k.repo_id != repo_id) {
        return Err(SourceError::RepoMoved);
    }

    let head = fetcher.api_json(&format!("repos/{repo}/commits/HEAD")).await?;
    let commit = head["sha"].as_str().filter(|s| is_sha(s)).ok_or(SourceError::Unreachable)?.to_string();
    if known.is_some_and(|k| k.commit == commit) {
        return Ok(None);
    }

    // The folder's own tree, not the repository's: `awesome-copilot`'s whole tree is 1.4 MB, one folder of it about 1 KB.
    let tree = fetcher.api_json(&format!("repos/{repo}/git/trees/{commit}:{folder}?recursive=1")).await?;
    if tree["truncated"].as_bool() != Some(false) {
        return Err(SourceError::TooLarge);
    }
    let tree_sha = tree["sha"].as_str().filter(|s| is_sha(s)).ok_or(SourceError::Unreachable)?.to_string();
    if known.is_some_and(|k| k.tree_sha == tree_sha) {
        return Ok(None);
    }
    let entries = tree["tree"].as_array().ok_or(SourceError::Unreachable)?;
    let files = check(entries)?;
    Ok(Some(Pinned { repo: repo.to_string(), repo_id, commit, folder, tree_sha, name, files }))
}

/// Whether `pinned` is what `pin` would have built. `stage` is public and `Pinned`'s fields are too, so `stage` asks again
/// rather than trusting a value it did not make (S2a review, finding 6): the same repository, folder, name, commit and
/// entry rules, and the same order. Any difference is one answer, `unsupported_entry`.
pub(crate) fn revalidate(pinned: &Pinned) -> Result<(), SourceError> {
    let refused = |_| SourceError::UnsupportedEntry;
    let (folder, name) = target(&pinned.repo, &format!("{}/SKILL.md", pinned.folder))?;
    if folder != pinned.folder || name != pinned.name || !is_sha(&pinned.commit) || !is_sha(&pinned.tree_sha) {
        return Err(SourceError::UnsupportedEntry);
    }
    let entries: Vec<Value> = pinned
        .files
        .iter()
        .map(|f| serde_json::json!({ "path": f.path, "mode": f.mode, "type": "blob", "sha": f.blob_sha, "size": f.size }))
        .collect();
    let checked = check(&entries).map_err(refused)?;
    if checked != pinned.files {
        return Err(SourceError::UnsupportedEntry);
    }
    Ok(())
}

/// The entry rules (plan 4.3 step 4): what may be in a skill folder and how much of it. Refuses the whole folder
/// on the first entry that breaks one.
fn check(entries: &[Value]) -> Result<Vec<PinnedFile>, SourceError> {
    // Every path prefix, lower-cased, with its spelling: macOS volumes are case insensitive, so `Docs/a` and `docs/b` collide.
    let mut spelled: HashMap<String, String> = HashMap::new();
    let mut paths: HashSet<&str> = HashSet::new();
    let mut files = Vec::new();
    let mut total = 0u64;
    for entry in entries {
        let text = |key: &str| entry[key].as_str().ok_or(SourceError::UnsupportedEntry);
        let (path, mode, kind) = (text("path")?, text("mode")?, text("type")?);
        let parts: Vec<&str> = path.split('/').collect();
        if !parts.iter().all(|c| component_ok(c)) || !paths.insert(path) {
            return Err(SourceError::UnsupportedEntry);
        }
        if parts.len() > MAX_DEPTH {
            return Err(SourceError::TooLarge);
        }
        for end in 1..=parts.len() {
            let prefix = parts[..end].join("/");
            let held = spelled.entry(prefix.to_ascii_lowercase()).or_insert_with(|| prefix.clone());
            if *held != prefix {
                return Err(SourceError::UnsupportedEntry);
            }
        }
        match (kind, mode) {
            ("tree", "040000") => continue,
            // Everything else is refused, not only the two modes the plan names: a symlink is 120000, a submodule 160000.
            ("blob", "100644" | "100755") => {}
            _ => return Err(SourceError::UnsupportedEntry),
        }
        let size = entry["size"].as_u64().ok_or(SourceError::UnsupportedEntry)?;
        let blob_sha = text("sha")?;
        if !is_sha(blob_sha) {
            return Err(SourceError::UnsupportedEntry);
        }
        if size > MAX_FILE_BYTES {
            return Err(SourceError::TooLarge);
        }
        total += size;
        files.push(PinnedFile { path: path.to_string(), blob_sha: blob_sha.to_string(), size, mode: mode.to_string() });
        if files.len() > MAX_FILES {
            return Err(SourceError::TooLarge);
        }
    }
    if total > MAX_TOTAL_BYTES {
        return Err(SourceError::TooLarge);
    }
    if !files.iter().any(|f| f.path == "SKILL.md") {
        return Err(SourceError::SourceGone);
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}
