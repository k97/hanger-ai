//! Driving a vendor's own program by argv.
//!
//! The rules: arguments reach the program as argv entries and never through a
//! shell; a failure is a code from `VendorFailure` and nothing else; and
//! neither arguments nor output are logged, here or in a caller.

pub mod gh_skill;

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;

use crate::engine_status::run::run_capture;

/// The program to run and the `PATH` it sees.
#[derive(Debug, Clone)]
pub struct Cli {
    /// `None` when the program is not installed.
    pub program: Option<PathBuf>,
    pub path_env: String,
}

/// Why a vendor call did not give an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorFailure {
    NotInstalled,
    RefusedValue,
    NotRun,
    CliRefused,
    Unparseable,
    AlreadyThere,
    NotUndoable,
    NotUserScope,
    MarketplaceInUse,
}

impl VendorFailure {
    pub fn code(self) -> &'static str {
        match self {
            VendorFailure::NotInstalled => "not_installed",
            VendorFailure::RefusedValue => "refused_value",
            VendorFailure::NotRun => "not_run",
            VendorFailure::CliRefused => "cli_refused",
            VendorFailure::Unparseable => "unparseable",
            VendorFailure::AlreadyThere => "already_there",
            VendorFailure::NotUndoable => "not_undoable",
            VendorFailure::NotUserScope => "not_user_scope",
            VendorFailure::MarketplaceInUse => "marketplace_in_use",
        }
    }
}

/// Whether `value` may be handed to a program as one argument: not empty, at
/// most 200 characters, no leading `-` (it would read as a flag), no control
/// characters.
pub fn safe_arg(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= 200
        && !value.starts_with('-')
        && !value.chars().any(char::is_control)
}

/// Held by every call that changes something, so two writes never overlap.
/// Reads do not take it.
#[allow(dead_code)] // the write calls land with install and update
pub(crate) static WRITES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Run the program once and return its stdout.
pub(crate) async fn run(cli: &Cli, args: &[&str], timeout: Duration) -> Result<String, VendorFailure> {
    let program = cli.program.as_deref().ok_or(VendorFailure::NotInstalled)?;
    let envs = [("PATH", cli.path_env.as_str()), ("GH_PROMPT_DISABLED", "1"), ("NO_COLOR", "1")];
    match run_capture(program, args, None, &envs, timeout).await {
        None => Err(VendorFailure::NotRun),
        Some(done) if !done.ok => Err(VendorFailure::CliRefused),
        Some(done) => Ok(done.stdout),
    }
}
