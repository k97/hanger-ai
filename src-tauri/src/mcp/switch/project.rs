//! A linked repository, as the project context knows it, and the two checks
//! Codex's per-project file needs before Hanger writes into it: git's and trust.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::engine_status::resolve::{resolve_in, search_path};
use crate::engine_status::run::run_capture;

/// A repository Hanger has linked, with its real path.
///
/// Built only by `among`, so a caller cannot hand the project context a path
/// the webview made up: the candidate must be, byte for byte, one of the
/// roots Hanger already knows.
#[derive(Debug, Clone)]
pub struct KnownProject {
    real: PathBuf,
    spelled: String,
}

impl KnownProject {
    /// `Some` only when `candidate` is byte-equal to one of `roots` and the
    /// path resolves. Claude Code keys its per-project lists by the real
    /// path, so that, not the spelling, is what is kept; the spelling stays
    /// for Codex, which may have recorded trust under either.
    pub fn among(candidate: &str, roots: &[String]) -> Option<KnownProject> {
        if !roots.iter().any(|root| root == candidate) {
            return None;
        }
        fs::canonicalize(candidate).ok().map(|real| KnownProject { real, spelled: candidate.to_string() })
    }

    pub fn real_path(&self) -> &Path {
        &self.real
    }

    /// The root as Hanger holds it, which may not be its real path.
    pub fn spelled(&self) -> &str {
        &self.spelled
    }
}

/// Codex's per-repository file, relative to the repo.
pub const CODEX_PROJECT_FILE: &str = ".codex/config.toml";

pub fn codex_file(real: &Path) -> PathBuf {
    real.join(CODEX_PROJECT_FILE)
}

/// The files among `files` that Hanger must not write: tracked by git, or
/// not askable. Fail-closed: no `git`, a failed run or a timeout puts the
/// file in the result.
///
/// Git runs only when `.git` (file or folder) exists at `real` or above it.
/// With none, nothing is tracked and nothing is asked.
pub async fn refused_files(real: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
    let path = search_path().await;
    let git = resolve_in("git", &path);
    refused_files_with(real, files, git.as_deref(), &path).await
}

/// `refused_files` with the `git` binary and search path supplied. `None` is
/// "no git on this machine".
#[doc(hidden)]
pub async fn refused_files_with(real: &Path, files: &[PathBuf], git: Option<&Path>, path: &str) -> Vec<PathBuf> {
    // A file reached through a link is written where the link points, which git's answer for this path does not cover.
    let (mut refused, direct): (Vec<PathBuf>, Vec<PathBuf>) = files.iter().cloned().partition(|file| !resolves_to_itself(file));
    // `symlink_metadata`: a dangling `.git` link is still a `.git`, and git must be asked.
    let in_a_repo = real.ancestors().any(|dir| fs::symlink_metadata(dir.join(".git")).is_ok());
    if direct.is_empty() || !in_a_repo {
        return refused;
    }
    let git = git.and_then(Path::to_str);
    for file in direct {
        let relative = file.strip_prefix(real).unwrap_or(&file);
        let untracked = match (git, real.to_str(), relative.to_str()) {
            (Some(git), Some(root), Some(relative)) => {
                // `env -u` because `run_capture` can only add variables, and an inherited one points git at another repo's index.
                let mut args = vec![];
                for var in INHERITED_GIT_STATE {
                    args.extend(["-u", var]);
                }
                args.extend([git, "-C", root, "ls-files", "--", relative]);
                let asked = run_capture(Path::new("/usr/bin/env"), &args, None, &[("PATH", path)], Duration::from_secs(5)).await;
                asked.is_some_and(|out| out.ok && out.stdout.trim().is_empty())
            }
            _ => false,
        };
        if !untracked {
            refused.push(file);
        }
    }
    refused
}

/// Variables that make git read some other repository's state.
const INHERITED_GIT_STATE: [&str; 4] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"];

/// Whether a path is where it says: no link in it, folder links included. The
/// part not there yet is judged by the nearest folder that is.
pub fn resolves_to_itself(file: &Path) -> bool {
    let mut missing = Vec::new();
    let mut here = file;
    loop {
        if let Ok(real) = fs::canonicalize(here) {
            return missing.iter().rev().fold(real, |p, name| p.join(name)) == file;
        }
        match (here.parent(), here.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name);
                here = parent;
            }
            _ => return false,
        }
    }
}

/// Whether Codex's own config marks this repo trusted, under its real path or
/// the root's own spelling.
///
/// shortcut: reads `[projects."<path>"] trust_level = "trusted"` as
/// codex-cli 0.172.0 wrote it on 2026-11-28 in a throwaway HOME; a trusted
/// parent folder or another spelling of the path reads as untrusted. Widen
/// when a live check shows Codex honouring one.
pub fn codex_trusts(config: Option<&str>, real: &Path, spelled: &str) -> bool {
    let Some(table) = config.and_then(|text| text.parse::<toml::Table>().ok()) else { return false };
    let Some(projects) = table.get("projects").and_then(|p| p.as_table()) else { return false };
    [real.to_str(), Some(spelled)].into_iter().flatten().any(|key| {
        projects.get(key).and_then(|p| p.get("trust_level")).and_then(|t| t.as_str()) == Some("trusted")
    })
}
