//! Driving a vendor's own program by argv.
//!
//! The rules: arguments reach the program as argv entries and never through a
//! shell; a failure is a code from `VendorFailure` and nothing else; and
//! neither arguments nor output are logged, here or in a caller.

pub mod gh_skill;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::engine_status::run::run_capture;
use crate::mcp::switch::apply::{record_command, CommandReceipt, ReverseProgram};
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

/// A receipt for a write that just succeeded. `None` when it cannot be kept:
/// the write stands, only its Undo is missing.
pub(crate) fn record(dir: &Path, what: String, program: ReverseProgram, reverse_args: Vec<String>) -> Option<String> {
    let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let receipt = CommandReceipt { id: format!("cmd:{}", uuid::Uuid::new_v4()), at_ms, what, program, reverse_args, reverse_stdin_stash: None };
    record_command(dir, &receipt).ok().map(|()| receipt.id)
}

/// Flags and fixed values a reverse may carry beyond `safe_arg` values, by
/// program and verb. A receipt is a file, so Undo cannot know what Hanger wrote.
const ALLOWED_FLAGS: &[(ReverseProgram, &str, &[&str])] = &[
    (ReverseProgram::Gh, "install", &["--agent", "--scope", "--force", "universal", "user"]),
    (ReverseProgram::Gh, "update", &["--dir"]),
    (ReverseProgram::Claude, "plugin", &["--scope", "--keep-data", "--json", "user"]),
];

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
}

/// Take a receipt's write back. A `SkillSwitch` failure maps `AlreadyThere` to
/// `AlreadyThere` and every other one (`NotFound` included) to `NotUndoable`;
/// its reply's `kept:<uuid>` is this Undo's receipt. A `Gh` or `Claude` reverse
/// records a receipt whose own reverse is the original write.
pub async fn undo(receipt: &CommandReceipt, ctx: &UndoContext) -> Result<UndoReply, VendorFailure> {
    let args = &receipt.reverse_args;
    if args.is_empty() {
        return Err(VendorFailure::NotUndoable);
    }
    let _write = WRITES.lock().await;
    let (cli, verb) = match receipt.program {
        ReverseProgram::SkillSwitch => {
            let key = match args.as_slice() {
                [key] if key.strip_prefix("skill:").is_some_and(is_store_name) => key,
                _ => return Err(VendorFailure::RefusedValue),
            };
            return match set_enabled_for(&ctx.places, &ctx.projects, key, false) {
                Ok(reply) => Ok(UndoReply { receipt_id: reply.receipt_id }),
                Err(SkillSwitchFailure::AlreadyThere) => Err(VendorFailure::AlreadyThere),
                Err(_) => Err(VendorFailure::NotUndoable),
            };
        }
        // P3 adds the `mcp` arm.
        ReverseProgram::Claude if args[0] == "mcp" => return Err(VendorFailure::NotUndoable),
        ReverseProgram::Claude => (&ctx.claude, args[0].as_str()),
        ReverseProgram::Gh if args[0] == "skill" => (&ctx.gh, args.get(1).map_or("", String::as_str)),
        ReverseProgram::Gh => return Err(VendorFailure::RefusedValue),
    };
    let allowed = ALLOWED_FLAGS
        .iter()
        .find(|(p, v, _)| *p == receipt.program && *v == verb)
        .map(|(_, _, flags)| *flags)
        .ok_or(VendorFailure::RefusedValue)?;
    if !args.iter().skip(if receipt.program == ReverseProgram::Gh { 2 } else { 1 }).all(|a| allowed.contains(&a.as_str()) || safe_arg(a)) {
        return Err(VendorFailure::RefusedValue);
    }
    // The reverse of a reinstall is the update that undid it; shortcut: no reverse is kept for a Claude reverse or a bare `gh` update, upgrade with 5c.
    let name = args.get(3).and_then(|a| a.split('@').next()).filter(|n| is_store_name(n));
    let store = ctx.places.store.to_str().filter(|s| safe_arg(s));
    let reverse_of_reverse = match (receipt.program, verb, name, store) {
        (ReverseProgram::Gh, "install", Some(n), Some(s)) => ["skill", "update", n, "--dir", s].map(String::from).to_vec(),
        _ => Vec::new(),
    };
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    run(cli, &argv, Duration::from_secs(180)).await?;
    let what = format!("{} · undo", receipt.what);
    Ok(UndoReply { receipt_id: record(&ctx.receipts, what, receipt.program, reverse_of_reverse) })
}
