//! A linked repository, as the project context knows it.

use std::fs;
use std::path::{Path, PathBuf};

/// A repository Hanger has linked, with its real path.
///
/// Built only by `among`, so a caller cannot hand the project context a path
/// the webview made up: the candidate must be, byte for byte, one of the
/// roots Hanger already knows.
#[derive(Debug, Clone)]
pub struct KnownProject {
    real: PathBuf,
}

impl KnownProject {
    /// `Some` only when `candidate` is byte-equal to one of `roots` and the
    /// path resolves. Claude Code keys its per-project lists by the real
    /// path, so that, not the spelling, is what is kept.
    pub fn among(candidate: &str, roots: &[String]) -> Option<KnownProject> {
        if !roots.iter().any(|root| root == candidate) {
            return None;
        }
        fs::canonicalize(candidate).ok().map(|real| KnownProject { real })
    }

    pub fn real_path(&self) -> &Path {
        &self.real
    }
}
