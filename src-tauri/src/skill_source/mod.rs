//! Where the Agent finds skills (plan `docs/plans/2026-12-01-agent-skill-search-and-install.md`,
//! 4.1 and R1). A source is an adapter with one function, `search`; Hanger, not the model, decides
//! which sources run. `lib.rs` builds the adapters and hands them to the Agent, which holds only
//! the trait: `src/agent/` never names a vendor CLI (`vendor_cli_boundary_tests.rs`).
//!
//! Everything a source returns is untrusted text from the internet. The adapter maps it into
//! `RawHit` and no further: cleaning, clamping and fixed shapes are the host tool's job.

pub mod fetch;
pub mod flags;
pub mod install;
pub mod pin;
pub mod recover;
pub mod records;
pub mod sources;
pub mod swap;
pub mod undo;
pub mod update;
pub mod view;

use std::future::Future;
use std::pin::Pin;

/// One result as a source gave it. Every string is a stranger's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawHit {
    pub repo: String,
    pub name: String,
    /// The `SKILL.md`'s path in `repo`.
    pub path: String,
    pub description: String,
    pub stars: u64,
}

/// Why a source gave no answer. A code and nothing else: no CLI or provider text crosses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFailure {
    NotInstalled,
    NoSkillCommand,
    NotSignedIn,
    /// The program ran and did not answer: a timeout, a refusal, a reply it could not read.
    Failed,
}

impl SourceFailure {
    /// The words a tool reply carries: the `GhStatus` codes `get_gh_skills` reports, and `failed`.
    pub fn reason(self) -> &'static str {
        match self {
            SourceFailure::NotInstalled => "not_installed",
            SourceFailure::NoSkillCommand => "no_skill_command",
            SourceFailure::NotSignedIn => "not_signed_in",
            SourceFailure::Failed => "failed",
        }
    }
}

/// What `search` returns. Boxed, so the trait stays object-safe without a new dependency.
pub type Searching<'a> = Pin<Box<dyn Future<Output = Result<Vec<RawHit>, SourceFailure>> + Send + 'a>>;

pub trait SearchSource: Send + Sync {
    /// The label each of this source's results carries: `github`.
    fn name(&self) -> &'static str;
    /// One request, no pages, nothing opened. `query` is already checked by the caller.
    fn search<'a>(&'a self, query: &'a str) -> Searching<'a>;
}
