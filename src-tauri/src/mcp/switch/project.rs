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
    if files.is_empty() || !real.ancestors().any(|dir| dir.join(".git").exists()) {
        return Vec::new();
    }
    let path = search_path().await;
    let Some(git) = resolve_in("git", &path) else { return files.to_vec() };
    let mut refused = Vec::new();
    for file in files {
        let relative = file.strip_prefix(real).unwrap_or(file);
        let untracked = match (real.to_str(), relative.to_str()) {
            (Some(root), Some(relative)) => {
                let args = ["-C", root, "ls-files", "--", relative];
                let asked = run_capture(&git, &args, None, &[("PATH", path.as_str())], Duration::from_secs(5)).await;
                asked.is_some_and(|out| out.ok && out.stdout.trim().is_empty())
            }
            _ => false,
        };
        if !untracked {
            refused.push(file.clone());
        }
    }
    refused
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
