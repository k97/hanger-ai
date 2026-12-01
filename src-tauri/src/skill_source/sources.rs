//! The adapters. GitHub's runs `gh skill search`, which holds the person's own token, so GitHub
//! receives each query as that account (`docs/telemetry.md`). Hanger never sees the token.

use crate::vendor_cli::gh_skill::{self, GhStatus};
use crate::vendor_cli::Cli;

use super::{RawHit, SearchSource, Searching, SourceFailure};

/// Results asked of `gh`, and the most the Agent shows.
pub const GITHUB_LIMIT: u32 = 8;

pub struct Github {
    gh: Cli,
}

impl Github {
    pub fn new(gh: Cli) -> Self {
        Github { gh }
    }
}

impl SearchSource for Github {
    fn name(&self) -> &'static str {
        "github"
    }

    fn search<'a>(&'a self, query: &'a str) -> Searching<'a> {
        Box::pin(async move {
            match gh_skill::status(&self.gh).await {
                Ok(GhStatus::Ready) => {}
                Ok(GhStatus::NotInstalled) => return Err(SourceFailure::NotInstalled),
                Ok(GhStatus::NoSkillCommand) => return Err(SourceFailure::NoSkillCommand),
                Ok(GhStatus::NotSignedIn) => return Err(SourceFailure::NotSignedIn),
                Err(_) => return Err(SourceFailure::Failed),
            }
            let found = gh_skill::search_limited(&self.gh, query, GITHUB_LIMIT).await.map_err(|_| SourceFailure::Failed)?;
            Ok(found.hits.into_iter().map(|h| RawHit { repo: h.repo, name: h.name, path: h.path, description: h.description, stars: h.stars }).collect())
        })
    }
}
