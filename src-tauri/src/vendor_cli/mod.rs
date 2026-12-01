//! Driving a vendor's own program by argv.
//!
//! The rules: arguments reach the program as argv entries and never through a
//! shell; a failure is a code from `VendorFailure` and nothing else; and
//! neither arguments nor output are logged, here or in a caller.

pub mod claude_plugin;
pub mod gh_skill;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::engine_status::run::run_capture_scrubbed;
use crate::mcp::switch::apply::{record_command, CommandReceipt, ReverseProgram};
use crate::skill_source::undo::{redo_install, reverse_record_id, undo_install, Redone, UndoError, Undone};
use crate::skill_switch::ops::{is_store_name, set_enabled_for, SkillPlaces, SkillSwitchFailure};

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
    /// Two store folders answer to one listed name, so `gh skill update <name>` would not say which it changed.
    AmbiguousName,
    /// An install's Undo moved the folder and could not save the record of it.
    NotRecorded,
    /// An Update's Undo: the folder the Update set aside is gone from its backup. Nothing was moved; the new files stay.
    BackupGone,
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
            VendorFailure::AmbiguousName => "ambiguous_name",
            VendorFailure::NotRecorded => "not_recorded",
            VendorFailure::BackupGone => "backup_gone",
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
pub(crate) static WRITES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Takes `WRITES` for a test that needs to hold another writer in place (an approval of an Update must wait for it). Not for the app.
#[doc(hidden)]
pub async fn hold_writes() -> tokio::sync::MutexGuard<'static, ()> {
    WRITES.lock().await
}

/// Run the program once and return its stdout.
pub(crate) async fn run(cli: &Cli, args: &[&str], timeout: Duration) -> Result<String, VendorFailure> {
    let program = cli.program.as_deref().ok_or(VendorFailure::NotInstalled)?;
    let envs = [("PATH", cli.path_env.as_str()), ("GH_PROMPT_DISABLED", "1"), ("NO_COLOR", "1")];
    match run_capture_scrubbed(program, args, None, &envs, timeout).await {
        None => Err(VendorFailure::NotRun),
        Some(done) if !done.ok => Err(VendorFailure::CliRefused),
        Some(done) => Ok(done.stdout),
    }
}

/// A receipt for a write that just succeeded. `None` when it cannot be kept:
/// the write stands, only its Undo is missing.
pub(crate) fn record(dir: &Path, what: String, program: ReverseProgram, reverse_args: Vec<String>) -> Option<String> {
    let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let receipt = CommandReceipt { id: format!("cmd:{}", uuid::Uuid::new_v4()), at_ms, what, program, reverse_args, reverse_stdin_stash: None };
    record_command(dir, &receipt).ok().map(|()| receipt.id)
}

pub struct UndoContext {
    pub gh: Cli,
    pub claude: Cli,
    pub places: SkillPlaces,
    pub projects: Vec<PathBuf>,
    pub receipts: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UndoReply {
    pub receipt_id: Option<String>,
    /// An install's Undo says what it found (the folder changed, or was already gone); no other receipt has this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install: Option<Undone>,
}

/// The one reverse a `SkillSwitch` receipt may carry: a single `skill:<store name>`.
fn skill_key(args: &[String]) -> Option<&String> {
    match args {
        [key] if key.strip_prefix("skill:").is_some_and(is_store_name) => Some(key),
        _ => None,
    }
}

/// Whether [`undo`] would take this receipt on, judged by the receipt alone:
/// it has a reverse, and its program is one `undo` can run today. A runtime
/// refusal (the skill is gone, `gh` is missing) is not covered.
pub fn can_undo(receipt: &CommandReceipt) -> bool {
    match receipt.program {
        ReverseProgram::SkillSwitch => skill_key(&receipt.reverse_args).is_some(),
        ReverseProgram::Claude => claude_plugin::Write::parse_reverse(&receipt.reverse_args).is_some(),
        ReverseProgram::Gh => false,
        ReverseProgram::SkillInstall => reverse_record_id(&receipt.reverse_args).is_some(),
    }
}

/// Take a receipt's write back. A `SkillSwitch` failure maps `AlreadyThere` to
/// `AlreadyThere` and every other one (`NotFound` included) to `NotUndoable`;
/// its reply's `kept:<uuid>` is this Undo's receipt. Every `Gh` receipt is
/// `NotUndoable`: a gh update cannot be reversed without pinning. A `Claude`
/// receipt runs one of the six plugin and marketplace reverses Hanger writes
/// and records the mirror write as its own reverse; any other non-empty
/// reverse is `RefusedValue`, except an `mcp` one, which stays `NotUndoable`
/// until P3 adds its arm.
pub async fn undo(receipt: &CommandReceipt, ctx: &UndoContext) -> Result<UndoReply, VendorFailure> {
    let args = &receipt.reverse_args;
    if !can_undo(receipt) {
        // A skill switch with a reverse that is not one `skill:` key is a bad value, not a missing reverse.
        let bad_value = match receipt.program {
            ReverseProgram::SkillSwitch => !args.is_empty(),
            ReverseProgram::Claude => !args.is_empty() && args[0] != "mcp",
            ReverseProgram::SkillInstall => !args.is_empty(),
            ReverseProgram::Gh => false,
        };
        return Err(if bad_value { VendorFailure::RefusedValue } else { VendorFailure::NotUndoable });
    }
    let _write = WRITES.lock().await;
    match receipt.program {
        ReverseProgram::SkillSwitch => {
            let key = skill_key(args).ok_or(VendorFailure::RefusedValue)?;
            match set_enabled_for(&ctx.places, &ctx.projects, key, false) {
                Ok(reply) => Ok(UndoReply { receipt_id: reply.receipt_id, install: None }),
                Err(SkillSwitchFailure::AlreadyThere) => Err(VendorFailure::AlreadyThere),
                Err(_) => Err(VendorFailure::NotUndoable),
            }
        }
        ReverseProgram::Claude => {
            let write = claude_plugin::Write::parse_reverse(args).ok_or(VendorFailure::RefusedValue)?;
            prepare_receipts(&ctx.receipts)?;
            let (receipt_id, ..) = claude_plugin::apply(&ctx.claude, &ctx.receipts, &write).await?;
            Ok(UndoReply { receipt_id, install: None })
        }
        ReverseProgram::Gh => Err(VendorFailure::NotUndoable),
        ReverseProgram::SkillInstall => {
            let id = reverse_record_id(args).ok_or(VendorFailure::RefusedValue)?;
            // Receipts live in `<data dir>/commands`, and so do Hanger's other folders.
            let data_dir = ctx.receipts.parent().ok_or(VendorFailure::RefusedValue)?;
            match undo_install(&ctx.places, data_dir, &ctx.projects, id) {
                Ok(undone) => Ok(UndoReply { receipt_id: None, install: Some(undone) }),
                Err(UndoError::AlreadyThere) => Err(VendorFailure::AlreadyThere),
                Err(UndoError::NotRecorded) => Err(VendorFailure::NotRecorded),
                Err(UndoError::BackupGone) => Err(VendorFailure::BackupGone),
                Err(_) => Err(VendorFailure::NotUndoable),
            }
        }
    }
}

/// Put an install's folder back where its Undo moved it from. The receipt is the install's own (`ReverseProgram::SkillInstall` and one
/// `install:<uuid>` key), which is how an Undo finds the record, so a Redo takes the same receipt id the row holds. Under the same lock
/// as every other write, so it cannot overlap an Undo of the same skill.
pub async fn redo(receipt: &CommandReceipt, places: &SkillPlaces, data_dir: &Path) -> Result<Redone, UndoError> {
    let (ReverseProgram::SkillInstall, Some(id)) = (receipt.program, reverse_record_id(&receipt.reverse_args)) else {
        return Err(UndoError::NotUndoable);
    };
    let _write = WRITES.lock().await;
    redo_install(places, data_dir, id)
}

/// Create `dir` (0700) before a write, so a receipt can follow it. A relative
/// path is refused: `record_command` would refuse it after the write.
pub(crate) fn prepare_receipts(dir: &Path) -> Result<(), VendorFailure> {
    use std::os::unix::fs::DirBuilderExt;
    if !dir.is_absolute() {
        return Err(VendorFailure::RefusedValue);
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(|_| VendorFailure::NotRun)
}

#[cfg(test)]
mod redo_lock_tests {
    use super::*;
    use std::time::Duration;

    /// S2d review F5. `redo` takes the same lock as every vendor write (`gh skill update` holds it around its subprocess), so a Redo
    /// cannot run while one is in flight. `WRITES` is `pub(crate)`, so only a test in this crate can hold it. The receipt names a
    /// record that does not exist: past the lock, `redo` answers `not_undoable` at once, so what the test sees is the wait.
    #[tokio::test]
    async fn redo_waits_for_the_vendor_write_lock() {
        let receipt = CommandReceipt {
            id: "cmd:00000000-0000-4000-8000-0000000000e1".into(),
            at_ms: 0,
            what: "gh skill · install · pdf-tools".into(),
            program: ReverseProgram::SkillInstall,
            reverse_args: vec!["install:00000000-0000-4000-8000-0000000000e2".into()],
            reverse_stdin_stash: None,
        };
        let dir = std::env::temp_dir().join(format!("hanger-redo-lock-{}", uuid::Uuid::new_v4()));
        let places = SkillPlaces::under(dir.join("home"), &dir);
        let held = WRITES.lock().await;
        let waiting = tokio::time::timeout(Duration::from_millis(300), redo(&receipt, &places, &dir)).await;
        assert!(waiting.is_err(), "a Redo does not run while another vendor write holds the lock");
        drop(held);
        let done = tokio::time::timeout(Duration::from_secs(5), redo(&receipt, &places, &dir)).await.expect("it runs once the lock is free");
        assert_eq!(done, Err(UndoError::NotUndoable), "and finds no such install");
    }
}
