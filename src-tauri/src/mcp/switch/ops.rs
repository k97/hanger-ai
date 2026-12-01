//! What the webview may ask of `mcp::switch`: one engine's context, every
//! engine's, a switch, an Undo, a measurement, and the servers Hanger is
//! keeping off.
//!
//! Six commands in `lib.rs` call this module and nothing else in
//! `mcp::switch`: `get_engine_context`, `get_engine_contexts`,
//! `set_mcp_server_enabled`, `undo_mcp_switch`, `measure_engine_context` and
//! `get_kept_off_servers`.
//! Each is a thin wrapper.
//! Every folder is a parameter here (`SwitchPlaces`), so the tests in
//! `tests/mcp_switch_tests.rs` and `tests/ipc_boundary_tests.rs` run against
//! a temp folder and never the real home.
//!
//! This module logs nothing.
//!
//! # A key is not a path
//!
//! The webview sends a key and never a path, and the key is not trusted. It
//! is accepted only when it is, byte for byte, the key of an item in this
//! engine's context as Hanger has just built it: a server the machine pass
//! (`discover::discover_machine_at`) found for this engine a moment ago, or a
//! server `vendor` is keeping. The file that is then read and written is the
//! one that registration names, in discovery's own spelling. Nothing is
//! parsed out of the key, and `discover::resolve_registration` is never
//! called with it: that function falls back to reading any path as a config
//! file, which a command that writes must not be able to reach.
//!
//! | The key | Answer |
//! |---|---|
//! | is no item of this engine's context, and is one of another engine's | `WrongEngine` |
//! | is no item of any engine's | `NotFound` |
//! | is an item Hanger shows with a reason and no switch | `ReadOnly` |
//! | is a kept server (`stash:<id>`), asked to be off | `ReadOnly` |
//!
//! In the machine context a server pinned to one project (Claude Code's
//! local scope) is no item, so no key reaches it, and a project's own config
//! file is not in the machine pass either. In a project context both are
//! items: a local-scope item shares its User twin's key, and a repo-declared
//! server is switched through its engine's project row.
//!
//! # A project is not a path either
//!
//! A project context is built only for a `project::KnownProject`, which exists
//! only for a root Hanger already holds. The folder discovery reads is that
//! root's real path, and nothing the webview sends names a file. A switch in a
//! project is one engine's `registry::PROJECT_SWITCHES` row; Claude Code's
//! edits one list in `~/.claude.json`.
//!
//! # What a switch does
//!
//! By the engine's row in `registry::SWITCHES`:
//!
//! - a flag in the file (Codex): `edit::set_enabled` on the file's text, a
//!   second check that nothing but that flag changed
//!   (`only_the_flag_differs`), then `apply::safe_replace`.
//! - Gemini CLI: `edit::gemini_set_enabled` on its state file, then
//!   `apply::safe_replace`. The file is made if it is not there.
//! - Claude Code: `vendor::claude_off`, or `vendor::claude_on` for a kept
//!   server. A declared server asked to be on is on already.
//! - Claude Code, in one project: `apply::set_member` puts the server's name
//!   in, or takes it out of, `projects[<real path>].disabledMcpServers`.
//! - Codex, in one project: `codex_project::set_override` on the repo's
//!   `.codex/config.toml` (made, with its folder, when absent), a second check
//!   that nothing but the stub differs (`only_the_stub_differs`), then
//!   `apply::safe_replace`. Git must not track the file and Codex must trust
//!   the repo; the context says so first (`NeedsTrust`, `RepoFileTracked`).
//! - Gemini CLI, in one project: `gemini_project::set_excluded` on the repo's
//!   `.gemini/settings.json` (`mcp.excluded`; made, with its folder, only to
//!   turn a server off), checked by `only_the_exclusion_differs`, then
//!   `apply::safe_replace`. Same git, link and home-folder refusals as Codex;
//!   the repo must be in `trustedFolders.json`, else every item reads
//!   `NeedsTrust`.
//!
//! A switch that would change nothing writes nothing and has no receipt.
//!
//! # Adding, removing and copying
//!
//! Three more verbs, each behind the engine's row in
//! `registry::ENTRY_WRITES` (a host with no row is `NoEntryWrite`). The path
//! is the row's `file`, resolved as discovery resolves it, and never anything
//! the webview sends; a server to remove or copy comes by key, as above.
//!
//! | Verb | Claude Code | Codex, Gemini CLI, Antigravity CLI |
//! |---|---|---|
//! | `add_for` | `vendor::claude_add`, `cmd:` receipt | `edit::entries::add_server`, `apply::safe_replace`, `file:` receipt (the file is made when absent; its folder never is) |
//! | `remove_for` | `vendor::claude_remove`, `cmd:` receipt | `edit::entries::remove_server`, `apply::safe_replace`, `file:` receipt |
//! | `copy_for` | the source's references, and its non-secret literals file to file, through the add path | same |
//!
//! In a repository (`add_at`, `remove_at`, the engine's `Project` row) the file
//! is the repo's own and git must not track it: `refuse_if_tracked` asks
//! `refused_files` about the resolved target before every add, remove and Undo.
//! Hanger makes the repo's engine folder (`.codex/`) when it is absent, because
//! the user asked for that file; `NO_FOLDER` is about an engine not installed at
//! user scope. Undoing a creation removes the file and leaves that empty folder.
//!
//! Gemini CLI's state file is not touched on a remove: a stale key there is
//! harmless. A copy's literal values are merged into the rendered entry here,
//! after `render`, so they never enter a `NewServer` or a reply.
//!
//! # Receipt ids
//!
//! What a switch hands back for its Undo, and what `undo_for` takes:
//!
//! - `file:<uuid>`: an `apply::Receipt`. Undo is `apply::undo`, allowed only
//!   for a file this engine's own switch writes: a config file it declares a
//!   flag-switched server in, Gemini CLI's state file, `~/.claude.json` for
//!   Claude Code's per-project list, or Codex's or Gemini CLI's project file when the Undo
//!   comes with the project it was written for (and git does not track that
//!   file by then: `ReadOnly`, nothing written). The Undo has a receipt of
//!   its own.
//! - `cmd:<uuid>`: an add or remove made through Claude Code's own command.
//!   Undo runs the receipt's reverse (`vendor::claude_reverse`), for
//!   Claude Code only. `file:` also takes a file an `ENTRY_WRITES` row
//!   names, a file `add_for` made included.
//! - `kept:<uuid>`: a server `vendor` is keeping. Undo switches it back on.
//! - `restored:<name>`: a kept server that was switched back on. Undo
//!   switches the user-scope server of that name off again, by the same path
//!   and the same checks as any other switch-off.
//!
//! Anything else is `NotUndoable`.
//!
//! # What a reply holds
//!
//! `SwitchReply` is the engine's context, rebuilt after the switch, and a
//! receipt id. `SwitchFailure` is a closed set of codes with no payload: the
//! sentences `edit`, `apply` and `vendor` attach to their errors stop here,
//! and so does everything a config file holds and everything a command
//! prints. The webview turns a code into words.
//!
//! # Known limits
//!
//! - Discovery reads a file once and the switch reads it again. A file that
//!   stops declaring the server in between is `NotFound`, and one that can no
//!   longer be read is `Unparseable`; both are found before anything is
//!   written.
//! - `only_the_flag_differs` compares the two texts as parsed data, so a
//!   change to a comment or to spacing passes it. `edit`'s own tests cover
//!   those. A TOML file holding a `nan` never passes: `nan` is not equal to
//!   itself.
//! - With no `claude` on the search path, a `kept:` Undo is `CliNotFound`
//!   whether or not its id is a kept server's.
//! - `measure_for` asks one server at a time and waits for each, so an engine
//!   with many servers that do not answer takes that many probe timeouts.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::agents::engine_base;
use crate::domain::RegistrationKey;
use crate::mcp::dialect::strip_jsonc;
use crate::mcp::discover::{
    discover_machine_at, discover_repo, discover_repo_ancestors, engine_display_name, home_base_for, DiscoveryResult,
    Registration,
};
use crate::mcp::findings::{launch_pairs, secret_findings, unpinned_finding, ConfigFinding};
use crate::mcp::registry::{
    host_by_id, project_switch_for, switch_for, Dialect, EntryRow, ProjectSwitchKind, ScopeTier, SwitchKind,
    ENTRY_WRITES, PROJECT_SWITCHES, SOURCES, SWITCHES,
};
use crate::mcp::switch::apply::{self, ApplyError, Format, KeyEdit};
use crate::mcp::switch::context::{
    self, is_askable, ContextItem, EngineContext, ItemState, Measured, ProjectSeen,
};
use crate::mcp::switch::project::{codex_file, codex_trusts, gemini_file, gemini_trusts, refused_files, KnownProject};
use crate::mcp::switch::edit::entries::{self, EntryEditError};
use crate::mcp::switch::edit::{self, codex_project, gemini_project, EditError};
use crate::mcp::switch::entry::{self, EntryError, Launch, Literals, NewServer};
use crate::mcp::switch::vendor::{self, StashedServer, SwitchError};

/// The folders a switch reads and writes.
#[derive(Debug, Clone)]
pub struct SwitchPlaces {
    /// `scanner::get_home_dir()` in production.
    pub home: PathBuf,
    /// The filesystem root that system-wide config is read under: `/` in
    /// production. `discover_machine_at`'s second argument.
    pub system: PathBuf,
    /// `<app data dir>/switch/backups`: `apply`'s copies and receipts.
    pub backups: PathBuf,
    /// `<app data dir>/switch/stash`: the servers `vendor` is keeping.
    pub stash: PathBuf,
    /// `<app data dir>/commands`: the receipts of writes made through an
    /// engine's own command (`apply::command_receipts_dir`).
    pub commands: PathBuf,
    /// The app data dir the two folders above sit under: where Recent changes
    /// finds the command receipts (`commands`).
    pub data_dir: PathBuf,
}

impl SwitchPlaces {
    /// The app data dir `under` was given.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// The places with Hanger's folders under `data_dir`: `switch/backups`,
    /// `switch/stash` and `commands`.
    pub fn under(home: PathBuf, system: PathBuf, data_dir: &Path) -> SwitchPlaces {
        let switch = data_dir.join("switch");
        SwitchPlaces {
            home,
            system,
            backups: switch.join("backups"),
            stash: switch.join("stash"),
            commands: apply::command_receipts_dir(data_dir),
            data_dir: data_dir.to_path_buf(),
        }
    }
}

/// Claude Code's own command, as the user's terminal would find it.
#[derive(Debug, Clone)]
pub struct ClaudeCli {
    /// `None`: no `claude` is on the search path.
    pub program: Option<PathBuf>,
    /// The `PATH` the command is run with.
    pub path_env: String,
}

/// What a switch or an Undo hands back.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SwitchReply {
    /// The engine's context, built after the switch.
    pub context: EngineContext,
    /// What `undo_for` takes to undo this. `None`: nothing was changed.
    pub receipt_id: Option<String>,
    /// Whether there is anything to undo. `true` exactly when `receipt_id`
    /// is there.
    pub undoable: bool,
}

/// A server Hanger is keeping while it is switched off for Claude Code.
///
/// Declared in no config file, so it is not a registration: it is in no row
/// of the MCP servers list and in none of the list's counts. It is reported
/// beside the list instead (`kept_off_for`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeptOffServer {
    /// `"stash:<id>"`: what `set_mcp_server_enabled` takes to switch it back
    /// on.
    pub key: String,
    pub name: String,
    /// The host whose `registry::SWITCHES` row is `SwitchKind::ClaudeCli`.
    pub engine_id: String,
    /// The registry's display name for that host.
    pub engine_name: String,
    /// `StashedServer::transport`, already sanitised.
    pub transport: String,
    /// When it was switched off.
    pub at_ms: i64,
    /// Whether a config file on this machine still declares a server of this
    /// name for any engine, so the MCP servers list already has a row for
    /// it. Worked out here so the webview never filters the list to find out.
    pub also_declared: bool,
}

/// Every server Hanger is keeping switched off, with its figures.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeptOff {
    /// Newest first, as `vendor::claude_stashed` lists them.
    pub servers: Vec<KeptOffServer>,
    /// `servers.len()`.
    pub count: usize,
    /// How many have `also_declared == false`: the names the MCP servers
    /// list has no row for at all.
    pub only_kept_count: usize,
}

/// Why a switch, or an Undo, did not happen.
///
/// A code and nothing else. No variant carries a path, text from a file, a
/// parser's message or anything a command printed, so none of those can
/// reach the webview through a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchFailure {
    /// The key names no server Hanger found, or the server is gone from its
    /// file.
    NotFound,
    /// The key is another engine's.
    WrongEngine,
    /// Hanger shows this server and does not switch it.
    ReadOnly,
    /// The file that would be changed cannot be read or does not parse.
    Unparseable,
    /// The file is not as Hanger read it. Nothing was written.
    ChangedSinceRead,
    /// The change, or the copy kept before it, could not be written.
    WriteFailed,
    /// What was read back does not confirm the change. It may or may not
    /// have been made.
    NotVerified,
    /// Claude Code would not hand this server back unchanged, so it was not
    /// removed.
    WouldNotComeBack,
    /// No `claude` is on the search path.
    CliNotFound,
    /// Claude Code's command did not make the change.
    CliFailed,
    /// A server of that name is declared again. Nothing was run.
    AlreadyThere,
    /// The receipt is not one of this engine's, or what it records can no
    /// longer be taken back.
    NotUndoable,
    /// The server's name cannot be handed to a command.
    NameRefused,
    /// No `registry::ENTRY_WRITES` row says Hanger may write this engine's
    /// entries.
    NoEntryWrite,
    /// The entry holds a variable reference and the engine's row does not
    /// confirm that it expands one.
    RefsUnconfirmed,
    /// Codex's `env_vars` cannot rename: the key must be the variable.
    EnvRenameUnsupported,
    /// A URL entry the engine's row does not confirm.
    UrlUnconfirmed,
    /// Hanger writes no `sse` URL to Codex (the engine's own CLI stores one as streamable HTTP).
    UrlTransportUnsupported,
    /// A literal secret in the launch arguments or URL, or in a copied
    /// value. Nothing was written.
    SecretInEntry,
    /// Kept for the "drop every literal" alternative to round 44 Q8. Nothing
    /// returns it while Q8's default stands: a copy carries non-secret
    /// literals file to file.
    SourceHasValues,
    /// The entry's shape is not one that can be written (env on a URL server,
    /// headers on a command server).
    LaunchMismatch,
    /// A URL with a user name or password in it.
    UrlHasCredentials,
    /// A URL with a query or a fragment, either of which can carry a credential.
    UrlHasQuery,
    /// A repository add or remove for an engine that does not trust the
    /// repository: it would not read the file, so nothing was written.
    NeedsTrust,
    /// A `${input:id}` reference, which only VS Code resolves (it asks the person when it runs).
    InputReference,
    /// A variable name that is not a shell variable's spelling.
    VarRefused,
    /// A `Bearer` header on anything but `Authorization`.
    BearerNotAuthorization,
    /// An env key or a header name that is empty or not spelt as one.
    KeyRefused,
    /// A field of the entry is over its cap.
    InputTooLarge,
}

impl SwitchFailure {
    /// The code as the webview receives it: the variant in snake_case, which
    /// is also how it serialises.
    pub fn code(self) -> &'static str {
        match self {
            SwitchFailure::NotFound => "not_found",
            SwitchFailure::WrongEngine => "wrong_engine",
            SwitchFailure::ReadOnly => "read_only",
            SwitchFailure::Unparseable => "unparseable",
            SwitchFailure::ChangedSinceRead => "changed_since_read",
            SwitchFailure::WriteFailed => "write_failed",
            SwitchFailure::NotVerified => "not_verified",
            SwitchFailure::WouldNotComeBack => "would_not_come_back",
            SwitchFailure::CliNotFound => "cli_not_found",
            SwitchFailure::CliFailed => "cli_failed",
            SwitchFailure::AlreadyThere => "already_there",
            SwitchFailure::NotUndoable => "not_undoable",
            SwitchFailure::NameRefused => "name_refused",
            SwitchFailure::NoEntryWrite => "no_entry_write",
            SwitchFailure::RefsUnconfirmed => "refs_unconfirmed",
            SwitchFailure::EnvRenameUnsupported => "env_rename_unsupported",
            SwitchFailure::UrlUnconfirmed => "url_unconfirmed",
            SwitchFailure::UrlTransportUnsupported => "url_transport_unsupported",
            SwitchFailure::SecretInEntry => "secret_in_entry",
            SwitchFailure::SourceHasValues => "source_has_values",
            SwitchFailure::LaunchMismatch => "launch_mismatch",
            SwitchFailure::UrlHasCredentials => "url_has_credentials",
            SwitchFailure::UrlHasQuery => "url_has_query",
            SwitchFailure::NeedsTrust => "needs_trust",
            SwitchFailure::InputReference => "input_reference",
            SwitchFailure::VarRefused => "var_refused",
            SwitchFailure::BearerNotAuthorization => "bearer_not_authorization",
            SwitchFailure::KeyRefused => "key_refused",
            SwitchFailure::InputTooLarge => "input_too_large",
        }
    }
}

// Each of the three is matched in full, with no catch-all arm: a variant
// added to `edit`, `apply` or `vendor` does not compile here until it has
// been given a code.

impl From<EditError> for SwitchFailure {
    fn from(error: EditError) -> Self {
        match error {
            EditError::NotFound => SwitchFailure::NotFound,
            EditError::Unparseable(_) => SwitchFailure::Unparseable,
            // Declared where no flag was confirmed: shown, and not switched.
            EditError::UnsupportedDialect => SwitchFailure::ReadOnly,
        }
    }
}

impl From<ApplyError> for SwitchFailure {
    fn from(error: ApplyError) -> Self {
        match error {
            ApplyError::ChangedSinceRead => SwitchFailure::ChangedSinceRead,
            ApplyError::Backup(_) | ApplyError::Write(_) => SwitchFailure::WriteFailed,
            // The file may or may not hold the new text: `apply` puts the
            // original back where it can, and says so only in its sentence.
            ApplyError::Verify(_) => SwitchFailure::NotVerified,
            ApplyError::NotUndoable(_) => SwitchFailure::NotUndoable,
        }
    }
}

impl From<SwitchError> for SwitchFailure {
    fn from(error: SwitchError) -> Self {
        match error {
            SwitchError::NotFound => SwitchFailure::NotFound,
            SwitchError::NameRefused => SwitchFailure::NameRefused,
            SwitchError::CliFailed => SwitchFailure::CliFailed,
            SwitchError::NotVerified => SwitchFailure::NotVerified,
            SwitchError::StashFailed(_) => SwitchFailure::WriteFailed,
            SwitchError::AlreadyThere => SwitchFailure::AlreadyThere,
            SwitchError::WouldNotComeBack => SwitchFailure::WouldNotComeBack,
        }
    }
}

impl From<EntryError> for SwitchFailure {
    fn from(error: EntryError) -> Self {
        match error {
            EntryError::NameRefused => SwitchFailure::NameRefused,
            EntryError::VarRefused => SwitchFailure::VarRefused,
            EntryError::BearerNotAuthorization => SwitchFailure::BearerNotAuthorization,
            EntryError::EnvRenameUnsupported => SwitchFailure::EnvRenameUnsupported,
            EntryError::UrlUnconfirmed => SwitchFailure::UrlUnconfirmed,
            EntryError::UrlTransportUnsupported => SwitchFailure::UrlTransportUnsupported,
            EntryError::SourceHasValues => SwitchFailure::SourceHasValues,
            EntryError::SecretInEntry => SwitchFailure::SecretInEntry,
            EntryError::UrlHasCredentials => SwitchFailure::UrlHasCredentials,
            EntryError::UrlHasQuery => SwitchFailure::UrlHasQuery,
            EntryError::UnsupportedHost => SwitchFailure::NoEntryWrite,
            EntryError::LaunchMismatch => SwitchFailure::LaunchMismatch,
            EntryError::InputReference => SwitchFailure::InputReference,
            EntryError::KeyRefused => SwitchFailure::KeyRefused,
            EntryError::InputTooLarge => SwitchFailure::InputTooLarge,
        }
    }
}

impl From<EntryEditError> for SwitchFailure {
    fn from(error: EntryEditError) -> Self {
        match error {
            EntryEditError::AlreadyThere => SwitchFailure::AlreadyThere,
            EntryEditError::NotFound => SwitchFailure::NotFound,
            EntryEditError::Unparseable(_) => SwitchFailure::Unparseable,
            EntryEditError::UnsupportedDialect => SwitchFailure::ReadOnly,
        }
    }
}

/// Which item a switch means: one of the engine's machine-wide servers, or
/// one in a linked repository's context. A key is checked against the
/// context of the target it comes with, never the other.
#[derive(Debug, Clone, Copy)]
pub enum Target<'a> {
    Machine { key: &'a str },
    InProject { project: &'a KnownProject, key: &'a str },
}

impl Target<'_> {
    fn key(&self) -> &str {
        match self {
            Target::Machine { key } | Target::InProject { key, .. } => key,
        }
    }
}

/// The one thing a test replaces: what happens between Hanger working out a
/// file's new text and writing it. `set_enabled_for` passes a hook that does
/// nothing.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Seams<'a> {
    pub before_write: &'a (dyn Fn() + Sync),
}

const FILE: &str = "file:";
const KEPT: &str = "kept:";
const RESTORED: &str = "restored:";
const CMD: &str = "cmd:";

/// Gemini CLI's folder under the home, and its state file inside it.
const GEMINI_FOLDER: &str = ".gemini";
const GEMINI_STATE_FILE: &str = "mcp-server-enablement.json";
/// The file Claude Code keeps its user-scope servers in.
const CLAUDE_CONFIG: &str = ".claude.json";
/// Codex's folder under the home, and its config inside it.
const CODEX_FOLDER: &str = ".codex";
const CODEX_CONFIG: &str = "config.toml";
/// Gemini CLI's settings and trust files, inside `GEMINI_FOLDER`.
const GEMINI_SETTINGS: &str = "settings.json";
const GEMINI_TRUSTED_FOLDERS: &str = "trustedFolders.json";

/// One engine's context: its servers, which are on, and what the probe cache
/// says the switched-on ones cost.
///
/// `probe_of` is `context::engine_context`'s: a launch's cache key to what
/// the probe cache holds for it. `cached_measure` is the one production
/// passes. Nothing is started.
pub fn context_for<P>(places: &SwitchPlaces, engine_id: &str, probe_of: P) -> EngineContext
where
    P: FnMut(&str) -> Option<Measured>,
{
    context_of(&look(places), engine_id, probe_of)
}

/// Every engine's context, from one discovery pass: what one `context_for`
/// per engine would give, for each engine that has an item.
///
/// The engines are every host the machine pass finds a registration of for,
/// local-scope ones aside, in the order discovery first saw each; then, if
/// it is not listed already, the engine switched through `claude` when
/// Hanger is keeping a server for it. Any other host's context has no items,
/// and is left out. `probe_of` is asked as `context_for` asks it.
pub fn contexts_for<P>(places: &SwitchPlaces, mut probe_of: P) -> Vec<EngineContext>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let seen = look(places);
    let regs = seen.discovered.registrations.iter().filter(|reg| reg.tier != ScopeTier::Local);
    let engines = engines_with_items(regs, !seen.stashed.is_empty());
    engines.into_iter().map(|engine_id| context_of(&seen, engine_id, &mut probe_of)).collect()
}

/// The hosts the registrations name, in the order each first appears; then,
/// if it is not listed already and Hanger keeps a server, the engine switched
/// through `claude`.
fn engines_with_items<'a>(regs: impl Iterator<Item = &'a Registration>, has_kept: bool) -> Vec<&'static str> {
    let mut engines: Vec<&'static str> = Vec::new();
    for reg in regs {
        if host_by_id(reg.host_id).is_some() && !engines.contains(&reg.host_id) {
            engines.push(reg.host_id);
        }
    }
    if has_kept {
        let keeper = SWITCHES.iter().find(|row| row.kind == SwitchKind::ClaudeCli).map(|row| row.host_id);
        if let Some(keeper) = keeper.filter(|id| !engines.contains(id)) {
            engines.push(keeper);
        }
    }
    engines
}

/// What `context_in` and `contexts_in` read once for one project.
struct ProjectLook {
    seen: Seen,
    /// The repo's own files, then the `.mcp.json` of the folders between it
    /// and the home.
    repo: DiscoveryResult,
    real_path: String,
    claude_json: String,
    /// Hosts whose own config says they read this repo's files.
    trusted_by: Vec<&'static str>,
    /// The project files git tracks, or git could not be asked about.
    refused: Vec<PathBuf>,
}

/// The engine's project file (Codex's or Gemini CLI's) when Hanger cannot
/// vouch for it: git tracks it or could not be asked, a link sends the write
/// elsewhere, or it is the machine's own file (the project is the home
/// folder). Empty for an engine whose project switch is not a file.
async fn project_file_refused(places: &SwitchPlaces, engine_id: &str, real: &Path) -> Vec<PathBuf> {
    let (file, machine) = match project_file_kind(engine_id) {
        Some(ProjectSwitchKind::CodexProjectFile) => {
            (codex_file(real), engine_base(&places.home, CODEX_FOLDER).join(CODEX_CONFIG))
        }
        Some(ProjectSwitchKind::GeminiProjectExcluded) => {
            (gemini_file(real), engine_base(&places.home, GEMINI_FOLDER).join(GEMINI_SETTINGS))
        }
        _ => return Vec::new(),
    };
    if real_path(&file) == real_path(&machine) {
        return vec![file];
    }
    refused_files(real, &[file]).await
}

/// The kind of project switch that writes a file in the repo, if the engine has one.
fn project_file_kind(engine_id: &str) -> Option<ProjectSwitchKind> {
    PROJECT_SWITCHES
        .iter()
        .find(|row| row.host_id == engine_id && row.kind != ProjectSwitchKind::ClaudeProjectList)
        .map(|row| row.kind)
}

/// Whether the engine reads this repository's own file: Codex and Gemini do
/// only in a folder they trust; any other engine is not asked.
fn engine_trusts(places: &SwitchPlaces, engine_id: &str, project: &KnownProject) -> bool {
    let real = project.real_path();
    match engine_id {
        "codex" => {
            let config = fs::read_to_string(engine_base(&places.home, CODEX_FOLDER).join(CODEX_CONFIG)).ok();
            codex_trusts(config.as_deref(), real)
        }
        "gemini" => {
            let folders = fs::read_to_string(engine_base(&places.home, GEMINI_FOLDER).join(GEMINI_TRUSTED_FOLDERS)).ok();
            gemini_trusts(folders.as_deref(), real)
        }
        _ => true,
    }
}

/// `async` because the git check waits on a child process.
async fn project_look(places: &SwitchPlaces, project: &KnownProject) -> ProjectLook {
    let real = project.real_path();
    // The ancestor walk compares path prefixes, so the home must be spelled
    // as the real path is: through a symlink it would walk nothing.
    let home = fs::canonicalize(&places.home).unwrap_or_else(|_| places.home.clone());
    let mut repo = discover_repo(real);
    repo.registrations.extend(discover_repo_ancestors(real, &home).registrations);
    let mut trusted_by = Vec::new();
    let mut refused = Vec::new();
    for (host, kind) in [("codex", ProjectSwitchKind::CodexProjectFile), ("gemini", ProjectSwitchKind::GeminiProjectExcluded)] {
        if !project_switch_in(host, kind) {
            continue;
        }
        refused.extend(project_file_refused(places, host, real).await);
        let trusted = engine_trusts(places, host, project);
        if trusted {
            trusted_by.push(host);
        }
    }
    ProjectLook {
        seen: look(places),
        repo,
        real_path: real.to_string_lossy().into_owned(),
        claude_json: engine_base(&places.home, CLAUDE_CONFIG).to_string_lossy().into_owned(),
        trusted_by,
        refused,
    }
}

fn project_context_of<P>(view: &ProjectLook, engine_id: &str, probe_of: P) -> EngineContext
where
    P: FnMut(&str) -> Option<Measured>,
{
    let project = ProjectSeen {
        real_path: &view.real_path,
        discovered: &view.repo,
        claude_json: &view.claude_json,
        trusted_by: &view.trusted_by,
        refused_files: &view.refused,
    };
    context::engine_context_in(
        engine_id,
        &view.seen.discovered,
        &project,
        &view.seen.stashed,
        view.seen.gemini_state.for_the_fold(),
        |path| fs::read_to_string(path).ok(),
        probe_of,
    )
}

/// One engine's context in one linked repository. `async` because the check
/// that asks git waits on it.
pub async fn context_in<P>(
    places: &SwitchPlaces,
    engine_id: &str,
    project: &KnownProject,
    probe_of: P,
) -> EngineContext
where
    P: FnMut(&str) -> Option<Measured>,
{
    project_context_of(&project_look(places, project).await, engine_id, probe_of)
}

/// Every engine's context in one linked repository: the engines with an item
/// there, in the order `contexts_for` gives them.
pub async fn contexts_in<P>(places: &SwitchPlaces, project: &KnownProject, mut probe_of: P) -> Vec<EngineContext>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let view = project_look(places, project).await;
    let in_project = |reg: &&Registration| {
        reg.tier != ScopeTier::Local || reg.server.project_root.as_deref() == Some(view.real_path.as_str())
    };
    let regs = view.seen.discovered.registrations.iter().filter(in_project).chain(view.repo.registrations.iter());
    let engines = engines_with_items(regs, !view.seen.stashed.is_empty());
    engines.into_iter().map(|engine_id| project_context_of(&view, engine_id, &mut probe_of)).collect()
}

/// What the probe cache holds for one launch, as a context wants it. `None`:
/// nobody has asked that server yet.
pub fn cached_measure(db_path: &Path, launch_key: &str) -> Option<Measured> {
    measured(crate::preferences::get_probe_result(db_path, launch_key).ok().flatten()?)
}

/// `cached_measure` on a connection the caller holds.
pub fn cached_measure_on(conn: &rusqlite::Connection, launch_key: &str) -> Option<Measured> {
    measured(crate::preferences::get_probe_result_on(conn, launch_key).ok().flatten()?)
}

fn measured(cached: crate::preferences::CachedProbe) -> Option<Measured> {
    let cost = crate::mcp::probe::tool_cost(&cached.result);
    Some(Measured { estimated_tokens: cost.estimated_tokens, tool_count: cost.tool_count })
}

/// Whether the engine is switched through `claude`, so that a caller can
/// leave the search path alone for every engine that is not.
pub fn uses_claude_cli(engine_id: &str) -> bool {
    context::is_switched_by(engine_id, SwitchKind::ClaudeCli)
}

/// Every server Hanger is keeping switched off, for the MCP servers list to
/// show beside its rows.
///
/// A kept server is declared in no file, so it is no registration: it is not
/// in `servers::group_servers`'s rows or in any count `scanner::count_assets`
/// makes, and this adds it to neither. `also_declared` is worked out over the
/// population that list is built from, the machine pass without
/// `ScopeTier::Local` (`lib.rs::machine_wide`), matching names trimmed and
/// nothing else, as `group_servers` groups them.
///
/// Reads the stash and the machine pass's config files. Writes nothing and
/// starts nothing. With no engine switched by `SwitchKind::ClaudeCli` in
/// `registry::SWITCHES`, nothing is reported.
pub fn kept_off_for(places: &SwitchPlaces) -> KeptOff {
    let Some(engine_id) = SWITCHES.iter().find(|row| row.kind == SwitchKind::ClaudeCli).map(|row| row.host_id) else {
        return KeptOff { servers: Vec::new(), count: 0, only_kept_count: 0 };
    };
    let discovered = discover_machine_at(&places.home, &places.system);
    let listed: HashSet<&str> = discovered
        .registrations
        .iter()
        .filter(|reg| reg.tier != ScopeTier::Local)
        .map(|reg| reg.server.name.trim())
        .collect();
    let engine_name = engine_display_name(engine_id);
    let servers: Vec<KeptOffServer> = vendor::claude_stashed(&places.stash)
        .into_iter()
        .map(|kept| KeptOffServer {
            key: format!("{}{}", context::STASH_KEY, kept.id),
            also_declared: listed.contains(kept.name.trim()),
            name: kept.name,
            engine_id: engine_id.to_string(),
            engine_name: engine_name.clone(),
            transport: kept.transport,
            at_ms: kept.at_ms,
        })
        .collect();
    let only_kept_count = servers.iter().filter(|kept| !kept.also_declared).count();
    KeptOff { count: servers.len(), only_kept_count, servers }
}

/// Switch one server off or on for one engine.
///
/// `key` is a `ContextItem::key` from this engine's context. See "A key is
/// not a path" in the module doc for what is refused.
pub async fn set_enabled_for<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    key: &str,
    enabled: bool,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    set_enabled_at(places, cli, engine_id, Target::Machine { key }, enabled, probe_of).await
}

/// `set_enabled_for`, with the moment before the write supplied.
#[doc(hidden)]
pub async fn set_enabled_with<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    key: &str,
    enabled: bool,
    probe_of: P,
    seams: Seams<'_>,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    set_enabled_at_with(places, cli, engine_id, Target::Machine { key }, enabled, probe_of, seams).await
}

/// Switch one server, for the machine or in one project. For a project the
/// reply's context is that project's.
pub async fn set_enabled_at<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    target: Target<'_>,
    enabled: bool,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    set_enabled_at_with(places, cli, engine_id, target, enabled, probe_of, Seams { before_write: &|| {} }).await
}

/// `set_enabled_at`, with the moment before the write supplied.
#[doc(hidden)]
pub async fn set_enabled_at_with<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    target: Target<'_>,
    enabled: bool,
    probe_of: P,
    seams: Seams<'_>,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let receipt_id = switch(places, cli, engine_id, target, enabled, seams).await?;
    Ok(SwitchReply {
        context: reply_context(places, engine_id, target_project(&target), probe_of).await,
        undoable: receipt_id.is_some(),
        receipt_id,
    })
}

fn target_project<'a>(target: &Target<'a>) -> Option<&'a KnownProject> {
    match target {
        Target::Machine { .. } => None,
        Target::InProject { project, .. } => Some(project),
    }
}

async fn reply_context<P>(places: &SwitchPlaces, engine_id: &str, project: Option<&KnownProject>, probe_of: P) -> EngineContext
where
    P: FnMut(&str) -> Option<Measured>,
{
    match project {
        Some(project) => context_in(places, engine_id, project, probe_of).await,
        None => context_for(places, engine_id, probe_of),
    }
}

/// Take back one switch, by the receipt id its reply carried.
///
/// The reply's own receipt id undoes the Undo.
pub async fn undo_for<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    receipt_id: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    undo_at(places, cli, engine_id, None, receipt_id, probe_of).await
}

/// `undo_for`, with the reply's context the project's when there is one.
pub async fn undo_at<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    receipt_id: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    undo_at_with(ENTRY_WRITES, places, cli, engine_id, project, receipt_id, probe_of).await
}

/// `undo_for`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn undo_for_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    receipt_id: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    undo_at_with(rows, places, cli, engine_id, None, receipt_id, probe_of).await
}

#[doc(hidden)]
pub async fn undo_at_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    receipt_id: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    // An id that is not this engine's, or names nothing, is one answer
    // whatever the function underneath calls it.
    let not_found_is_not_undoable = |failure: SwitchFailure| match failure {
        SwitchFailure::NotFound => SwitchFailure::NotUndoable,
        other => other,
    };

    let next = if let Some(id) = receipt_id.strip_prefix(FILE) {
        undo_file(rows, places, engine_id, project, id).await?
    } else if receipt_id.starts_with(CMD) {
        // An add or remove made through Claude Code's own command.
        if !uses_claude_cli(engine_id) {
            return Err(SwitchFailure::NotUndoable);
        }
        let program = cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
        let receipt = apply::load_command(&places.commands, receipt_id).ok_or(SwitchFailure::NotUndoable)?;
        let config = engine_base(&places.home, CLAUDE_CONFIG);
        let again = vendor::claude_reverse(&config, &receipt, &places.stash, &places.commands, program, &cli.path_env)
            .await
            .map_err(|error| not_found_is_not_undoable(error.into()))?;
        again.id
    } else if let Some(stash_id) = receipt_id.strip_prefix(KEPT) {
        if !uses_claude_cli(engine_id) {
            return Err(SwitchFailure::NotUndoable);
        }
        let program = cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
        let config = engine_base(&places.home, CLAUDE_CONFIG);
        let kept = vendor::claude_on(&config, stash_id, &places.stash, program, &cli.path_env)
            .await
            .map_err(|error| not_found_is_not_undoable(error.into()))?;
        format!("{RESTORED}{}", kept.name)
    } else if let Some(name) = receipt_id.strip_prefix(RESTORED) {
        // Off again, for the server of that name this engine declares where
        // its command reaches. From there on it is a switch like any other.
        let key = {
            let seen = look(places);
            let found = declared(&seen, engine_id)
                .find(|reg| reg.server.name == name && kind_of(reg) == Some(SwitchKind::ClaudeCli))
                .map(key_of);
            found.ok_or(SwitchFailure::NotUndoable)?
        };
        switch(places, cli, engine_id, Target::Machine { key: &key }, false, Seams { before_write: &|| {} })
            .await
            .map_err(not_found_is_not_undoable)?
            .ok_or(SwitchFailure::NotUndoable)?
    } else {
        return Err(SwitchFailure::NotUndoable);
    };

    Ok(SwitchReply {
        context: reply_context(places, engine_id, project, probe_of).await,
        receipt_id: Some(next),
        undoable: true,
    })
}

/// Ask each of the engine's switched-on servers what it provides, one at a
/// time, and hand back the context those answers make.
///
/// A server is asked only if it is on, declared in a file (a kept server is
/// off), and can be asked anything at all (`context::is_askable`). A
/// server that is off is never started. Each is asked through
/// `crate::probe_and_index`, which is `cached_probe` and its two rules: a
/// server with a fresh answer in the store is not started again, and a
/// server that is already running is not started a second time.
pub async fn measure_for(places: &SwitchPlaces, engine_id: &str, db_path: &Path, now_ms: i64) -> EngineContext {
    let seen = look(places);
    let context = context_of(&seen, engine_id, |_| None);
    let on: HashSet<&str> = context
        .items
        .iter()
        .filter(|item| item.state == ItemState::On)
        .map(|item| item.key.as_str())
        .collect();
    for reg in declared(&seen, engine_id) {
        let key = key_of(reg);
        if on.contains(key.as_str()) && is_askable(reg) {
            // `running: false` is the caller's guess, and `cached_probe`
            // checks the process table itself before it believes it.
            crate::probe_and_index(db_path, &key, reg, false, false, now_ms).await;
        }
    }
    context_for(places, engine_id, |launch| cached_measure(db_path, launch))
}

/// Whether `after` is `before` with nothing changed but one server's
/// `enabled` and `disabled` keys.
///
/// The check made between `edit::set_enabled` and the write. Both texts are
/// parsed as data, with serde_json or the `toml` crate and not with the
/// editors' own parsers; the two keys are taken out of that one server's
/// entry in each; and what is left has to be equal. A text that does not
/// parse, a server that is in neither, and a dialect that is not switched by
/// a flag all fail it.
#[doc(hidden)]
pub fn only_the_flag_differs(before: &str, after: &str, dialect: Dialect, name: &str) -> bool {
    let Some((format, servers)) = layout(dialect) else { return false };
    match format {
        Format::Toml => {
            let rest = |text: &str| -> Option<toml::Table> {
                let mut file: toml::Table = toml::from_str(text).ok()?;
                let entry = file.get_mut(servers)?.as_table_mut()?.get_mut(name)?.as_table_mut()?;
                entry.remove("enabled");
                entry.remove("disabled");
                Some(file)
            };
            matches!((rest(before), rest(after)), (Some(before), Some(after)) if before == after)
        }
        Format::Jsonc | Format::StrictJson => {
            let rest = |text: &str| -> Option<serde_json::Value> {
                let mut file: serde_json::Value = serde_json::from_str(&strip_jsonc(text)).ok()?;
                let entry = file.get_mut(servers)?.get_mut(name)?.as_object_mut()?;
                entry.remove("enabled");
                entry.remove("disabled");
                Some(file)
            };
            matches!((rest(before), rest(after)), (Some(before), Some(after)) if before == after)
        }
    }
}

/// Whether two texts of a Codex project file differ at most in the stub:
/// `mcp_servers.<name>.enabled`, and the table or parent that holds only it.
/// Compared as parsed data, apart from `edit`'s own work.
fn only_the_stub_differs(before: &str, after: &str, name: &str) -> bool {
    let rest = |text: &str| -> Option<toml::Table> {
        let mut file: toml::Table = toml::from_str(text).ok()?;
        if let Some(servers) = file.get_mut("mcp_servers").and_then(|s| s.as_table_mut()) {
            if let Some(entry) = servers.get_mut(name).and_then(|e| e.as_table_mut()) {
                entry.remove("enabled");
                if entry.is_empty() {
                    servers.remove(name);
                }
            }
            if servers.is_empty() {
                file.remove("mcp_servers");
            }
        }
        Some(file)
    };
    matches!((rest(before), rest(after)), (Some(before), Some(after)) if before == after)
}

/// Whether two texts of a Gemini project file differ at most in `name`'s place
/// in `mcp.excluded`, and the list or `mcp` object that holds only it.
/// Compared as parsed data, apart from `edit`'s own work.
fn only_the_exclusion_differs(before: &str, after: &str, name: &str) -> bool {
    let rest = |text: &str| -> Option<serde_json::Value> {
        let mut file: serde_json::Value = serde_json::from_str(&strip_jsonc(text)).ok()?;
        if let Some(mcp) = file.get_mut("mcp").and_then(|m| m.as_object_mut()) {
            if let Some(list) = mcp.get_mut("excluded").and_then(|l| l.as_array_mut()) {
                list.retain(|entry| entry.as_str() != Some(name));
                if list.is_empty() {
                    mcp.remove("excluded");
                }
            }
            if mcp.is_empty() {
                file.as_object_mut()?.remove("mcp");
            }
        }
        Some(file)
    };
    matches!((rest(before), rest(after)), (Some(before), Some(after)) if before == after)
}

/// What a flag-switched dialect's file has to parse as, and the key its
/// servers live under.
///
/// `edit` has a table of its own for the same dialects. This one is kept
/// apart from it on purpose: `only_the_flag_differs` checks the editor's
/// work, and would check nothing if it looked where the editor told it to.
fn layout(dialect: Dialect) -> Option<(Format, &'static str)> {
    match dialect {
        Dialect::CodexToml => Some((Format::Toml, "mcp_servers")),
        Dialect::McpServers => Some((Format::Jsonc, "mcpServers")),
        Dialect::VsCodeServers => Some((Format::Jsonc, "servers")),
        Dialect::OpenCodeMcp => Some((Format::Jsonc, "mcp")),
        Dialect::ZedContextServers => Some((Format::Jsonc, "context_servers")),
        Dialect::AmpSettingsKey => Some((Format::Jsonc, "amp.mcpServers")),
        Dialect::ClaudeJson | Dialect::ClaudeAiConnectors | Dialect::Unsupported => None,
    }
}

/// Everything `context::engine_context` is handed, read once.
pub(crate) struct Seen {
    discovered: DiscoveryResult,
    stashed: Vec<StashedServer>,
    gemini_state: StateFile,
}

/// Gemini CLI's state file, as it was found.
enum StateFile {
    /// Not there, which Gemini reads as every server on.
    Absent,
    Text(String),
    /// There, and not readable as text.
    Unreadable,
}

impl StateFile {
    fn read(path: &Path) -> StateFile {
        match fs::read_to_string(path) {
            Ok(text) => StateFile::Text(text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => StateFile::Absent,
            Err(_) => StateFile::Unreadable,
        }
    }

    /// What the fold is handed. It has two ways to hear about the file: no
    /// text, which it reads as every server on, and a text. A file that is
    /// there and cannot be read is handed over as the empty text, which is
    /// not JSON, so its servers lose their switch (`FileUnparseable`) and
    /// are not shown as on by a file nobody could read.
    fn for_the_fold(&self) -> Option<&str> {
        match self {
            StateFile::Absent => None,
            StateFile::Text(text) => Some(text),
            StateFile::Unreadable => Some(""),
        }
    }
}

pub(crate) fn look(places: &SwitchPlaces) -> Seen {
    Seen {
        discovered: discover_machine_at(&places.home, &places.system),
        stashed: vendor::claude_stashed(&places.stash),
        gemini_state: StateFile::read(&gemini_state_file(&places.home)),
    }
}

fn context_of<P>(seen: &Seen, engine_id: &str, probe_of: P) -> EngineContext
where
    P: FnMut(&str) -> Option<Measured>,
{
    context::engine_context(
        engine_id,
        &seen.discovered,
        &seen.stashed,
        seen.gemini_state.for_the_fold(),
        |path| fs::read_to_string(path).ok(),
        probe_of,
    )
}

/// Gemini CLI's state file. Its folder is resolved the way discovery
/// resolves the folder of `.gemini/settings.json`: `discover::home_base_for`
/// hands a source's first segment to `agents::engine_base`. No variable in
/// `agents::CONFIG_DIR_ENVS` relocates `.gemini` today, so this is the home's
/// own `.gemini`.
fn gemini_state_file(home: &Path) -> PathBuf {
    engine_base(home, GEMINI_FOLDER).join(GEMINI_STATE_FILE)
}

/// The engine's registrations that are items of its context: every one but
/// the local-scope ones, as `context::engine_context` takes them.
fn declared<'a>(seen: &'a Seen, engine_id: &'a str) -> impl Iterator<Item = &'a Registration> {
    seen.discovered
        .registrations
        .iter()
        .filter(move |reg| reg.host_id == engine_id && reg.tier != ScopeTier::Local)
}

/// A registration's key, as `context::engine_context` gives its item.
fn key_of(reg: &Registration) -> String {
    RegistrationKey::new(&reg.config_path, &reg.server.name).to_string()
}

fn kind_of(reg: &Registration) -> Option<SwitchKind> {
    switch_for(reg.host_id, reg.tier).map(|row| row.kind)
}

/// Whether a key that is none of this engine's is one of another's: a server
/// another host declares, or a kept server asked for under an engine that
/// keeps none.
fn is_another_engines(seen: &Seen, engine_id: &str, key: &str) -> bool {
    let declared_elsewhere = seen
        .discovered
        .registrations
        .iter()
        .any(|reg| reg.host_id != engine_id && reg.tier != ScopeTier::Local && key_of(reg) == key);
    let kept_for_another = !uses_claude_cli(engine_id)
        && key
            .strip_prefix(context::STASH_KEY)
            .is_some_and(|id| seen.stashed.iter().any(|kept| kept.id == id));
    declared_elsewhere || kept_for_another
}

/// Switch one server in the engine's own per-project settings file (Codex's or
/// Gemini CLI's). `edit` gives the next text, or `None` when the server is
/// already so; `check` says the edit touched only the one server.
#[allow(clippy::too_many_arguments)]
async fn write_project_file(
    places: &SwitchPlaces,
    engine_id: &str,
    real: &Path,
    path: &Path,
    format: Format,
    what: &str,
    seams: Seams<'_>,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, SwitchFailure>,
    check: impl FnOnce(Option<&str>, &str) -> bool,
) -> Result<Option<String>, SwitchFailure> {
    // Defence in depth: the context said so already, a moment ago.
    if !project_file_refused(places, engine_id, real).await.is_empty() {
        return Err(SwitchFailure::ReadOnly);
    }
    let body = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return Err(SwitchFailure::Unparseable),
    };
    // An editor refusal (inline servers, unparseable text) writes nothing.
    let Some(next) = edit(body.as_deref())? else { return Ok(None) };
    if next == body.as_deref().unwrap_or("") {
        return Ok(None);
    }
    if !check(body.as_deref(), &next) {
        return Err(SwitchFailure::WriteFailed);
    }
    let folder = path.parent().ok_or(SwitchFailure::WriteFailed)?;
    if !folder.is_dir() {
        fs::create_dir(folder).map_err(|_| SwitchFailure::WriteFailed)?;
    }
    (seams.before_write)();
    let receipt = apply::safe_replace(path, body.as_deref(), &next, format, &places.backups, what)?;
    Ok(Some(format!("{FILE}{}", receipt.id)))
}

/// The switch itself. `Some` is the receipt id of what was changed; `None`
/// means the server was already as asked, and nothing was written or run.
async fn switch(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    target: Target<'_>,
    enabled: bool,
    seams: Seams<'_>,
) -> Result<Option<String>, SwitchFailure> {
    let key = target.key();
    // The trust boundary: the key has to be one the context of the target's
    // own place holds for this engine.
    let (seen, context, repo) = match target {
        Target::Machine { .. } => {
            let seen = look(places);
            let context = context_of(&seen, engine_id, |_| None);
            (seen, context, Vec::new())
        }
        Target::InProject { project, .. } => {
            let view = project_look(places, project).await;
            let context = project_context_of(&view, engine_id, |_| None);
            (view.seen, context, view.repo.registrations)
        }
    };
    let items: Vec<&ContextItem> = context.items.iter().filter(|item| item.key == key).collect();
    if items.is_empty() {
        return Err(if is_another_engines(&seen, engine_id, key) {
            SwitchFailure::WrongEngine
        } else {
            SwitchFailure::NotFound
        });
    }
    // A User and a Local server of one name share a key, and the list is by
    // name, so the User item is the one to judge and to switch.
    let mut judged: Vec<&&ContextItem> = items.iter().filter(|item| item.tier != "local").collect();
    if judged.is_empty() {
        judged = items.iter().collect();
    }
    if judged.iter().any(|item| item.read_only.is_some()) {
        return Err(SwitchFailure::ReadOnly);
    }

    if let Some(stash_id) = key.strip_prefix(context::STASH_KEY) {
        // A kept server is off, and declared in no file: there is nothing to
        // remove, and its kept copy is the only one there is.
        if !enabled {
            return Err(SwitchFailure::ReadOnly);
        }
        let program = cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
        let config = engine_base(&places.home, CLAUDE_CONFIG);
        let kept = vendor::claude_on(&config, stash_id, &places.stash, program, &cli.path_env).await?;
        return Ok(Some(format!("{RESTORED}{}", kept.name)));
    }

    // The registration behind the item. Its path is discovery's own.
    // In a project, the repo's own files are registrations too.
    let in_repo = repo.iter().filter(|reg| reg.host_id == engine_id);
    let reg = declared(&seen, engine_id).chain(in_repo).find(|reg| key_of(reg) == key).ok_or(SwitchFailure::NotFound)?;
    let name = reg.server.name.as_str();
    // For the receipt: ids, never anything from the file, the project's path
    // included.
    let what = format!(
        "{engine_id} · {name} · {}{}",
        if enabled { "on" } else { "off" },
        if matches!(target, Target::InProject { .. }) { " · in project" } else { "" }
    );

    if let Target::InProject { project, .. } = target {
        let row = project_switch_for(reg.host_id, reg.tier).ok_or(SwitchFailure::ReadOnly)?;
        return match row.kind {
            ProjectSwitchKind::ClaudeProjectList => {
                let edit = KeyEdit {
                    key_path: vec![
                        "projects".to_string(),
                        project.real_path().to_string_lossy().into_owned(),
                        "disabledMcpServers".to_string(),
                    ],
                    member: name.to_string(),
                    present: !enabled,
                };
                let written =
                    apply::set_member_with(Path::new(&reg.config_path), &edit, &places.backups, &what, seams.before_write)?;
                Ok(written.map(|written| format!("{FILE}{}", written.receipt.id)))
            }
            ProjectSwitchKind::CodexProjectFile => {
                let path = codex_file(project.real_path());
                let edit = |body: Option<&str>| Ok(Some(codex_project::set_override(body, name, !enabled)?));
                let check = |body: Option<&str>, next: &str| only_the_stub_differs(body.unwrap_or(""), next, name);
                // shortcut: the folder is made here and never removed, so an Undo leaves an empty `.codex/`.
                // Remove it on Undo if that proves to bother anyone.
                write_project_file(places, engine_id, project.real_path(), &path, Format::Toml, &what, seams, edit, check).await
            }
            ProjectSwitchKind::GeminiProjectExcluded => {
                let path = gemini_file(project.real_path());
                let edit = |body: Option<&str>| {
                    // The editor would make `{}` for an "on" with no file; on is already so, and Hanger creates a file only to turn a server off.
                    if body.is_none() && enabled {
                        return Ok(None);
                    }
                    Ok(Some(gemini_project::set_excluded(body, name, !enabled)?))
                };
                let check = |body: Option<&str>, next: &str| only_the_exclusion_differs(body.unwrap_or("{}"), next, name);
                // shortcut: the folder is made here and never removed, so an Undo leaves an empty `.gemini/`.
                write_project_file(places, engine_id, project.real_path(), &path, Format::Jsonc, &what, seams, edit, check).await
            }
        };
    }
    let kind = kind_of(reg).ok_or(SwitchFailure::ReadOnly)?;

    match kind {
        SwitchKind::EnabledKey | SwitchKind::DisabledKey => {
            let dialect = context::dialect_of(reg.host_id, reg.tier).ok_or(SwitchFailure::ReadOnly)?;
            let (format, _) = layout(dialect).ok_or(SwitchFailure::ReadOnly)?;
            let path = Path::new(&reg.config_path);
            let body = fs::read_to_string(path).map_err(|_| SwitchFailure::Unparseable)?;
            // An on straight after Hanger's own off puts back what the off
            // replaced, so an entry that had no key gets none. Any edit since
            // sends it down the ordinary path, which writes the key.
            let before_off = enabled
                .then(|| apply::replaced_if_untouched(path, &body, &format!("{engine_id} · {name} · off"), &places.backups))
                .flatten()
                .filter(|before| matches!(edit::read_flag(before, dialect, kind, name), Ok(None | Some(true))));
            let next = match before_off {
                Some(before) => before,
                None => edit::set_enabled(&body, dialect, kind, name, enabled)?,
            };
            if next == body {
                return Ok(None);
            }
            if !only_the_flag_differs(&body, &next, dialect, name) {
                return Err(SwitchFailure::WriteFailed);
            }
            (seams.before_write)();
            let receipt = apply::safe_replace(path, Some(&body), &next, format, &places.backups, &what)?;
            Ok(Some(format!("{FILE}{}", receipt.id)))
        }
        SwitchKind::GeminiEnablementFile => {
            let path = gemini_state_file(&places.home);
            let body = match StateFile::read(&path) {
                StateFile::Absent => None,
                StateFile::Text(text) => Some(text),
                StateFile::Unreadable => return Err(SwitchFailure::Unparseable),
            };
            let next = edit::gemini_set_enabled(body.as_deref(), name, enabled)?;
            // With no file every server is on, so an on has nothing to
            // write: the `{}` the editor hands back is not put on disk.
            let unchanged = match &body {
                Some(text) => *text == next,
                None => enabled,
            };
            if unchanged {
                return Ok(None);
            }
            (seams.before_write)();
            let receipt =
                apply::safe_replace(&path, body.as_deref(), &next, Format::StrictJson, &places.backups, &what)?;
            Ok(Some(format!("{FILE}{}", receipt.id)))
        }
        SwitchKind::ClaudeCli => {
            // Claude Code is switched off by removal, so a server it still
            // declares is on.
            if enabled {
                return Ok(None);
            }
            let program = cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
            let config = Path::new(&reg.config_path);
            let kept = vendor::claude_off(config, name, &places.stash, program, &cli.path_env).await?;
            Ok(Some(format!("{KEPT}{}", kept.id)))
        }
    }
}

// --- Adding, removing and copying a server ---------------------------------

/// The row that lets Hanger write this engine's entries: Claude Code's is at
/// user scope (its own command writes), every other engine's at global.
pub(crate) fn entry_row<'r>(rows: &'r [EntryRow], engine_id: &str) -> Option<&'r EntryRow> {
    let tier = if uses_claude_cli(engine_id) { ScopeTier::User } else { ScopeTier::Global };
    rows.iter().find(|row| row.host_id == engine_id && row.tier == tier)
}

/// One engine the add form can offer, from `add_targets`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddTarget {
    pub engine_id: String,
    pub engine_name: String,
    /// `McpHost::engine_key`: the id's underscored database spelling.
    pub engine_key: String,
    /// An `ENTRY_WRITES` row writes this engine's entries at the machine.
    pub can_add: bool,
    /// Its `Project` row exists, so an add can go in a repository.
    pub can_add_in_project: bool,
    /// Asked of a repository only: git tracks this engine's file there, or
    /// Hanger can't confirm it is safe to write (`refuse_if_tracked`'s own
    /// answer). `false` for the machine and for an engine with no `Project` row.
    pub repo_file_tracked: bool,
}

/// Where in an add a refusal is found (docs/plans/2026-12-01-add-server-redesign.md, 4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddStage {
    /// `plan_add` and `entry::check`: no I/O, depends only on the entry, the scope and the static table.
    Pure,
    /// `plan_add_io`: reads config files and trust lists, runs `git`, looks up the CLI; runs no engine, writes nothing.
    Io,
    /// Only the write itself: a command run or a file written. A verdict never says these.
    Exec,
    /// Pressing Undo on a row.
    Undo,
}

impl SwitchFailure {
    /// The stage of an add that can refuse with this code, or `None` when no add or Undo returns it.
    /// An exhaustive match with no catch-all arm: a variant added to the enum does not compile until
    /// someone says which stage it belongs to, and `ADD_CODES` must then list it.
    pub fn add_stage(self) -> Option<AddStage> {
        use AddStage::{Exec, Io, Pure, Undo};
        match self {
            SwitchFailure::NameRefused
            | SwitchFailure::KeyRefused
            | SwitchFailure::VarRefused
            | SwitchFailure::SecretInEntry
            | SwitchFailure::BearerNotAuthorization
            | SwitchFailure::LaunchMismatch
            | SwitchFailure::InputTooLarge
            | SwitchFailure::InputReference
            | SwitchFailure::UrlHasCredentials
            | SwitchFailure::UrlHasQuery
            | SwitchFailure::NoEntryWrite
            | SwitchFailure::EnvRenameUnsupported
            | SwitchFailure::RefsUnconfirmed
            | SwitchFailure::UrlUnconfirmed
            | SwitchFailure::UrlTransportUnsupported => Some(Pure),
            // `not_found`: the repository is not linked, which the command wrapper answers before this.
            SwitchFailure::NeedsTrust
            | SwitchFailure::ReadOnly
            | SwitchFailure::CliNotFound
            | SwitchFailure::AlreadyThere
            | SwitchFailure::Unparseable
            | SwitchFailure::NotFound => Some(Io),
            SwitchFailure::WouldNotComeBack
            | SwitchFailure::CliFailed
            | SwitchFailure::NotVerified
            | SwitchFailure::ChangedSinceRead
            | SwitchFailure::WriteFailed => Some(Exec),
            SwitchFailure::NotUndoable => Some(Undo),
            // Returned by no add and no Undo: a key that is another engine's, and a kept source's values.
            SwitchFailure::WrongEngine | SwitchFailure::SourceHasValues => None,
        }
    }
}

/// The codes `add_stage` gives a stage, in the order of the plan's table (4.5). The add screen's
/// `ADD_LINES` has one string for each and none for any other; the Vitest reads this block as text.
pub const ADD_CODES: [&str; 27] = [
    "name_refused",
    "key_refused",
    "var_refused",
    "secret_in_entry",
    "bearer_not_authorization",
    "launch_mismatch",
    "input_too_large",
    "input_reference",
    "url_has_credentials",
    "url_has_query",
    "no_entry_write",
    "env_rename_unsupported",
    "refs_unconfirmed",
    "url_unconfirmed",
    "url_transport_unsupported",
    "needs_trust",
    "read_only",
    "cli_not_found",
    "already_there",
    "unparseable",
    "not_found",
    "would_not_come_back",
    "cli_failed",
    "not_verified",
    "changed_since_read",
    "write_failed",
    "not_undoable",
];

/// What `plan_add` settles with no I/O: the engine's row and the entry as the engine spells it, before a
/// copy's literals are merged in (the caller merges them: `write_new` the real values, `dry_add` their keys).
#[doc(hidden)]
pub struct Planned<'r> {
    pub row: &'r EntryRow,
    pub rendered: serde_json::Value,
}

/// What `plan_add_io` read: the file the entry goes in, its text, and the text it would have after. `next`
/// is set for a machine-scope file engine only: a repository's file is read again by `write_project_file`
/// inside its own edit (so `plan_add_io` judges it and the writer keeps its own read), and Claude Code's
/// own command writes its file.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct PlannedIo {
    pub target: Option<(PathBuf, Dialect)>,
    pub body: Option<String>,
    pub next: Option<String>,
}

/// The pure half of an add, in `write_new`'s order: `entry::check`, `literals_fit`, the engine's row
/// (`NoEntryWrite`), `entry::render`, what the row confirms (`RefsUnconfirmed`, `UrlUnconfirmed`) and
/// `entry::refuse_new_launch`. No I/O. `write_new`, `dry_add` and `check_for_add` all call it, so the
/// card's verdict and the writer's refusal cannot come from two copies of these checks.
#[doc(hidden)]
pub fn plan_add<'r>(
    rows: &'r [EntryRow],
    engine_id: &str,
    project: Option<&KnownProject>,
    server: &NewServer,
    literals: &Literals,
) -> Result<Planned<'r>, SwitchFailure> {
    entry::check(server)?;
    literals_fit(server, literals)?;
    let row = entry_row_for(rows, engine_id, project).ok_or(SwitchFailure::NoEntryWrite)?;
    let rendered = entry::render(engine_id, server)?;
    if (!server.env.is_empty() && !row.env_refs) || (!server.headers.is_empty() && !row.header_refs) {
        return Err(SwitchFailure::RefsUnconfirmed);
    }
    if matches!(server.launch, Launch::Url { .. }) && !row.urls {
        return Err(SwitchFailure::UrlUnconfirmed);
    }
    entry::refuse_new_launch(&server.launch)?;
    Ok(Planned { row, rendered })
}

/// The half of an add that reads, in `write_new`'s order: for a repository the target, the engine's trust,
/// git, and the file judged in memory (`unparseable`, `already_there`); for Claude Code the command's
/// presence and the name check `claude_add` makes; for a machine file engine the file read and the entry
/// added in memory. It never runs `claude`, never writes, and starts no engine. `planned.rendered` is the
/// entry as the writer will write it, a copy's literals merged in.
///
/// What it cannot know, and leaves to the write: Claude Code's pre-flight (`WouldNotComeBack`), `CliFailed`,
/// a `.claude.json` that exists and cannot be read (`NotVerified`), `ChangedSinceRead` and `WriteFailed`.
#[doc(hidden)]
pub async fn plan_add_io(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    planned: &Planned<'_>,
    server: &NewServer,
) -> Result<PlannedIo, SwitchFailure> {
    if let Some(project) = project {
        let (path, dialect) = entry_target_in(project, planned.row).ok_or(SwitchFailure::NoEntryWrite)?;
        if !engine_trusts(places, engine_id, project) {
            return Err(SwitchFailure::NeedsTrust);
        }
        refuse_if_tracked(project, &path).await?;
        // The writer's own defence in depth (it also refuses the machine's own file), asked here so the
        // verdict and the write agree when the repository is the home folder.
        if !project_file_refused(places, engine_id, project.real_path()).await.is_empty() {
            return Err(SwitchFailure::ReadOnly);
        }
        let body = read_body(&path)?;
        entries::add_server(body.as_deref(), dialect, &server.name, &planned.rendered)?;
        return Ok(PlannedIo { target: Some((path, dialect)), body, next: None });
    }
    if uses_claude_cli(engine_id) {
        cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
        let config = engine_base(&places.home, CLAUDE_CONFIG);
        if vendor::user_entry(&config, &server.name).is_some() {
            return Err(SwitchFailure::AlreadyThere);
        }
        return Ok(PlannedIo::default());
    }
    let (path, dialect) = entry_target(places, planned.row).ok_or(SwitchFailure::NoEntryWrite)?;
    let body = read_body(&path)?;
    let next = entries::add_server(body.as_deref(), dialect, &server.name, &planned.rendered)?;
    Ok(PlannedIo { target: Some((path, dialect)), body, next: Some(next) })
}

/// One field of a `NewServer` the judge refuses, with the code. The field is a fixed spelling and an index
/// (`entry::FieldError`), never text the person sent.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldProblem {
    pub field: String,
    pub code: SwitchFailure,
}

/// What one engine does with the entry at the scope, as the writer would answer it before running anything.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Take {
    Ok,
    Limit { code: SwitchFailure },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EngineVerdict {
    pub engine_id: String,
    pub take: Take,
    /// A warning for a row that is `Ok`, never a refusal: `None` on a limited row.
    pub note: Option<VerdictNote>,
}

/// What an engine will do with an entry it takes, that the person may not expect. Not a `SwitchFailure`:
/// nothing is refused, so it is no add code and is not in `ADD_CODES` (`NOTE_CODES` is its own list, which
/// the Vitest holds `NOTE_LINES` to).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictNote {
    /// The command or an argument holds `${NAME}` or `$NAME`, and this engine replaces it with the value
    /// of a variable when it starts the server (`registry::substitutes_in_launch`).
    VariableSubstituted,
}

/// The codes of `VerdictNote`, in order. `NOTE_LINES` in switchCopy.ts has one string for each and none
/// for any other.
pub const NOTE_CODES: [&str; 1] = ["variable_substituted"];

/// The note for `engine_id` and an entry that engine would take. Pure: it reads the entry and the
/// engine's measured behaviour only.
pub fn verdict_note(engine_id: &str, server: &NewServer) -> Option<VerdictNote> {
    let refs = entry::launch_refs(server);
    let replaced = (refs.braced && crate::mcp::registry::substitutes_in_launch(engine_id, false))
        || (refs.bare && crate::mcp::registry::substitutes_in_launch(engine_id, true));
    replaced.then_some(VerdictNote::VariableSubstituted)
}

/// The judge's answer for a parsed entry. Codes, field names and engine ids only: nothing the person sent
/// comes back.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewServerCheck {
    pub fields: Vec<FieldProblem>,
    pub findings: Vec<ConfigFinding>,
    pub engines: Vec<EngineVerdict>,
}

/// A finding as the reply may carry it. `key` is the flag, the query parameter or the argument a secret
/// was found under, which is text the person sent, so it is replaced by the kind of place it was: a
/// positional `arg`, the URL's `userinfo` or `url-username`, a runner's own name (the unpinned-package
/// finding's, from a fixed set), and `launch` for any flag or query key.
fn safe_finding(mut finding: ConfigFinding) -> ConfigFinding {
    if !matches!(finding.key.as_str(), "arg" | "userinfo" | "url-username" | "npx" | "uvx" | "bunx" | "pnpm") {
        finding.key = "launch".to_string();
    }
    finding
}

/// Judge `server` for each first-cut engine at the scope `project` names (`None`: the machine): each field
/// of the entry the judge refuses, what Hanger would raise in Needs review, and for each engine whether the
/// writer would take it or what stops it. The engines' answers are `plan_add` and `plan_add_io`, the same
/// two functions `write_new` calls, so they cannot differ from the write. It reads config files and
/// trust lists, looks up the engine's command and runs `git ls-files`; it writes nothing and runs no
/// engine, so what only a write can find (`WouldNotComeBack`, `CliFailed`, `NotVerified`, `ChangedSinceRead`,
/// `WriteFailed`) is not in a verdict. `copy_from` (a registration key) makes the copy's literals count, as
/// `add_copying` does; a source that is not there is its own refusal. Nothing the person sent is in the
/// answer: field names are fixed spellings and indexes, and a finding's key is a kind of place.
pub async fn check_for_add(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    project: Option<&KnownProject>,
    server: &NewServer,
    copy_from: Option<&str>,
) -> Result<NewServerCheck, SwitchFailure> {
    let literals = match copy_from {
        Some(key) => copy_source(places, key)?.1,
        None => Literals::default(),
    };
    let fields: Vec<FieldProblem> = entry::check_fields(server)
        .into_iter()
        .map(|problem| FieldProblem { field: problem.field, code: problem.error.into() })
        .collect();
    // An entry over a cap is read by nothing else (`entry::cap_problems`): no argument pairs, no regexes.
    let over = fields.iter().any(|p: &FieldProblem| p.code == SwitchFailure::InputTooLarge);
    let findings = if over { Vec::new() } else { check_entry(server).into_iter().map(safe_finding).collect() };
    let mut engines = Vec::with_capacity(ADD_ENGINES.len());
    for engine_id in ADD_ENGINES {
        let take = match plan_add(rows, engine_id, project, server, &literals) {
            Err(code) => Take::Limit { code },
            Ok(planned) => match plan_add_io(places, cli, engine_id, project, &planned, server).await {
                Ok(_) => Take::Ok,
                Err(code) => Take::Limit { code },
            },
        };
        let note = if take == Take::Ok { verdict_note(engine_id, server) } else { None };
        engines.push(EngineVerdict { engine_id: engine_id.to_string(), take, note });
    }
    Ok(NewServerCheck { fields, findings, engines })
}

/// The first-cut engines, in the order the add form lists them.
const ADD_ENGINES: [&str; 4] = ["claude-code", "codex", "gemini", "antigravity"];

/// The first-cut engines Hanger detects (`detected` is `scanner::get_global_agents`'s
/// ids, the set `get_mcp_coverage` counts against), each whether or not it
/// declares a server: an engine with an empty config can still be added to.
pub fn add_targets(detected: &HashSet<String>) -> Vec<AddTarget> {
    add_targets_with(ENTRY_WRITES, detected)
}

/// `add_targets`, with the engines' entry rows supplied.
#[doc(hidden)]
pub fn add_targets_with(rows: &[EntryRow], detected: &HashSet<String>) -> Vec<AddTarget> {
    ADD_ENGINES
        .iter()
        .filter(|id| detected.contains(**id))
        .map(|id| AddTarget {
            engine_id: id.to_string(),
            engine_name: engine_display_name(id),
            engine_key: id.replace('-', "_"),
            can_add: context::can_add_servers_with(rows, id),
            can_add_in_project: context::can_add_servers_in_with(rows, id),
            repo_file_tracked: false,
        })
        .collect()
}

/// The list for a repository path that did not resolve (not linked, store
/// failure). An engine that could write there stays offered, so the form still
/// answers; none reads as tracked, because Hanger did not ask git. The write
/// refuses with its own reason (`not_found`).
pub fn add_targets_unresolved(detected: &HashSet<String>) -> Vec<AddTarget> {
    add_targets_unresolved_with(ENTRY_WRITES, detected)
}

#[doc(hidden)]
pub fn add_targets_unresolved_with(rows: &[EntryRow], detected: &HashSet<String>) -> Vec<AddTarget> {
    add_targets_with(rows, detected)
}

/// `add_targets` for one repository: each engine with a `Project` row also
/// says whether an add there would be refused for a tracked file.
pub async fn add_targets_in(detected: &HashSet<String>, project: &KnownProject) -> Vec<AddTarget> {
    add_targets_in_with(ENTRY_WRITES, detected, project).await
}

/// `add_targets_in`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn add_targets_in_with(rows: &[EntryRow], detected: &HashSet<String>, project: &KnownProject) -> Vec<AddTarget> {
    let mut targets = add_targets_with(rows, detected);
    for target in &mut targets {
        let path = entry_row_for(rows, &target.engine_id, Some(project)).and_then(|row| entry_target_in(project, row));
        if let Some((path, _)) = path {
            target.repo_file_tracked = refuse_if_tracked(project, &path).await.is_err();
        }
    }
    targets
}

/// The row for a write at the machine (`None`) or in a repository
/// (`Some`: the engine's `Project` row; Claude Code has none, its project
/// scope being out of the vendor-command ruling).
fn entry_row_for<'r>(rows: &'r [EntryRow], engine_id: &str, project: Option<&KnownProject>) -> Option<&'r EntryRow> {
    match project {
        None => entry_row(rows, engine_id),
        Some(_) => rows.iter().find(|row| row.host_id == engine_id && row.tier == ScopeTier::Project),
    }
}

/// Git must not track the file a repository write is about to touch. Asked of
/// the resolved target itself, for every row, never of an engine's own path:
/// a host whose project switch Hanger does not write gets the same answer.
/// Fail-closed as `refused_files` is.
async fn refuse_if_tracked(project: &KnownProject, path: &Path) -> Result<(), SwitchFailure> {
    if refused_files(project.real_path(), &[path.to_path_buf()]).await.is_empty() {
        Ok(())
    } else {
        Err(SwitchFailure::ReadOnly)
    }
}

/// A `Project` row's file under the repository, and its dialect.
fn entry_target_in(project: &KnownProject, row: &EntryRow) -> Option<(PathBuf, Dialect)> {
    let rel = row.file?;
    let source = SOURCES.iter().find(|s| s.host_id == row.host_id && s.tier == row.tier && s.path == rel)?;
    Some((project.real_path().join(rel), source.dialect))
}

/// The file a row writes and the dialect it is in, resolved as discovery
/// resolves the same `SOURCES` path (`CODEX_HOME` and the like honoured).
/// `None` for a row with no file, or whose file is no `SOURCES` path.
fn entry_target(places: &SwitchPlaces, row: &EntryRow) -> Option<(PathBuf, Dialect)> {
    let rel = row.file?;
    let source = SOURCES.iter().find(|s| s.host_id == row.host_id && s.tier == row.tier && s.path == rel)?;
    let (base, rest) = home_base_for(&places.home, rel);
    let path = if rest.is_empty() { base } else { base.join(rest) };
    Some((path, source.dialect))
}

/// What a form's launch would put on a command line or in a URL, run through
/// the secret detector alone (what the scan would raise; the write refuses more, by `refuse_new_launch`).
fn launch_secrets(launch: &Launch) -> Vec<ConfigFinding> {
    let (args, url): (&[String], Option<&str>) = match launch {
        Launch::Command { args, .. } => (args, None),
        Launch::Url { url, .. } => (&[], Some(url)),
    };
    let pairs = launch_pairs(args, url);
    let mut found = secret_findings(pairs.iter().map(|(key, value)| (key.as_str(), value.as_str())));
    // A literal after docker's `-e` is a secret in an argument whatever the flag is called; the finding says
    // where it is and carries neither the variable's name nor its value.
    if let Launch::Command { command, args } = launch {
        if crate::mcp::findings::container_env_literal(command, args) {
            found.push(ConfigFinding { check: crate::mcp::findings::Check::PlaintextSecret, key: "arg".into(), pattern: "container-env-value".into() });
        }
    }
    found
}

/// What Hanger would warn about in this entry before it is written: an
/// unpinned package, and a secret in the arguments or URL. The form shows
/// these; `add_for` refuses the second.
pub fn check_entry(server: &NewServer) -> Vec<ConfigFinding> {
    let unpinned = match &server.launch {
        Launch::Command { command, args } => unpinned_finding(command, args),
        Launch::Url { .. } => None,
    };
    unpinned.into_iter().chain(launch_secrets(&server.launch)).collect()
}

/// The registration a key names for this engine, by the rules of "A key is
/// not a path": a key that is no item of its context is `WrongEngine` or
/// `NotFound`, and a kept server is `ReadOnly`.
fn registration_for<'a>(seen: &'a Seen, engine_id: &'a str, key: &str) -> Result<&'a Registration, SwitchFailure> {
    let context = context_of(seen, engine_id, |_| None);
    if !context.items.iter().any(|item| item.key == key) {
        return Err(if is_another_engines(seen, engine_id, key) { SwitchFailure::WrongEngine } else { SwitchFailure::NotFound });
    }
    if key.starts_with(context::STASH_KEY) {
        return Err(SwitchFailure::ReadOnly);
    }
    declared(seen, engine_id).find(|reg| key_of(reg) == key).ok_or(SwitchFailure::NotFound)
}

/// A server of this machine as a copy source: references as a `NewServer`
/// (named as the source is) and the literal values, which stay in the backend.
fn copy_source(places: &SwitchPlaces, from_key: &str) -> Result<(NewServer, Literals), SwitchFailure> {
    let seen = look(places);
    let reg = seen
        .discovered
        .registrations
        .iter()
        .filter(|reg| reg.tier != ScopeTier::Local)
        .find(|reg| key_of(reg) == from_key)
        .ok_or(SwitchFailure::NotFound)?;
    let path = Path::new(&reg.config_path);
    let name = &reg.server.name;
    let (entry, dialect) = if reg.host_id == "claude-code" && reg.tier == ScopeTier::User {
        (vendor::user_entry(path, name).ok_or(SwitchFailure::NotFound)?, Dialect::McpServers)
    } else {
        let dialect = context::dialect_of(reg.host_id, reg.tier).ok_or(SwitchFailure::ReadOnly)?;
        let body = fs::read_to_string(path).map_err(|_| SwitchFailure::Unparseable)?;
        (entries::entry_of(&body, dialect, name)?, dialect)
    };
    let mut server = entry::from_entry(&entry, dialect, reg.host_id)?;
    let literals = entry::literals_of(&entry, dialect, reg.host_id)?;
    server.name = name.clone();
    Ok((server, literals))
}

/// What the form is filled with to copy a server: its launch and its
/// references, and no value. `from_key` is a key of the machine pass.
pub fn entry_for_key(places: &SwitchPlaces, from_key: &str) -> Result<NewServer, SwitchFailure> {
    copy_source(places, from_key).map(|(server, _)| server)
}

/// A copy source as the form is filled from it: the launch and references, and
/// the NAMES of the literal values the copy would carry. Never a value.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EntryFill {
    pub server: NewServer,
    pub literal_keys: Vec<String>,
}

/// `entry_for_key`, with the names of the literals `add_copying` would carry.
pub fn entry_fill_for_key(places: &SwitchPlaces, from_key: &str) -> Result<EntryFill, SwitchFailure> {
    let (server, literals) = copy_source(places, from_key)?;
    let mut literal_keys: Vec<String> = literals.env.iter().chain(&literals.headers).map(|(key, _)| key.clone()).collect();
    literal_keys.sort();
    literal_keys.dedup();
    Ok(EntryFill { server, literal_keys })
}

/// Env values belong on a command server and header values on a URL one; the form may have switched
/// kinds since the source was read, and `entry::check` has only the references to go on.
fn literals_fit(server: &NewServer, literals: &Literals) -> Result<(), SwitchFailure> {
    let url = matches!(server.launch, Launch::Url { .. });
    if (url && !literals.env.is_empty()) || (!url && !literals.headers.is_empty()) {
        return Err(SwitchFailure::LaunchMismatch);
    }
    Ok(())
}

/// The source's literals, written into the engine's own spelling of the
/// rendered entry. Env goes in `env`; headers in `http_headers` for Codex and
/// `headers` for the rest.
fn merge_literals(host_id: &str, entry: &mut serde_json::Value, literals: &Literals) {
    let Some(object) = entry.as_object_mut() else { return };
    let headers = if host_id == "codex" { "http_headers" } else { "headers" };
    for (map_key, pairs) in [("env", &literals.env), (headers, &literals.headers)] {
        if pairs.is_empty() {
            continue;
        }
        let map = object.entry(map_key).or_insert_with(|| serde_json::json!({}));
        if let Some(map) = map.as_object_mut() {
            for (key, value) in pairs {
                // A reference the form holds under the same key wins over the source's literal.
                map.entry(key.clone()).or_insert_with(|| serde_json::json!(value));
            }
        }
    }
}

async fn entry_reply<P>(
    places: &SwitchPlaces,
    engine_id: &str,
    project: Option<&KnownProject>,
    receipt_id: String,
    probe_of: P,
) -> SwitchReply
where
    P: FnMut(&str) -> Option<Measured>,
{
    SwitchReply { context: reply_context(places, engine_id, project, probe_of).await, receipt_id: Some(receipt_id), undoable: true }
}

/// The file's text, or `None` when it is not there.
fn read_body(path: &Path) -> Result<Option<String>, SwitchFailure> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(SwitchFailure::Unparseable),
    }
}

fn entry_format(dialect: Dialect) -> Format {
    if dialect == Dialect::CodexToml {
        Format::Toml
    } else {
        Format::Jsonc
    }
}

/// Add a server to one engine, at the scope its `ENTRY_WRITES` row names.
///
/// The server holds references only (`NewServer`). Checked in this order, and
/// nothing is written before the last passes: `entry::check`, the engine's
/// row (`NoEntryWrite`), `entry::render`, what the row confirms (references,
/// URLs: `RefsUnconfirmed`, `UrlUnconfirmed`), and a secret in the launch
/// arguments or URL (`SecretInEntry`). Claude Code is written through its own
/// command and answers a `cmd:` receipt; every other engine through
/// `apply::safe_replace` and answers a `file:` one. A config folder that is
/// not there is `WriteFailed`: Hanger does not make an engine's folder.
pub async fn add_for<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    server: NewServer,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    add_at_with(ENTRY_WRITES, places, cli, engine_id, None, server, probe_of).await
}

/// `add_for`, in the repository `project` names when there is one: the file
/// is the engine's own in that repo, written only when git does not track it.
pub async fn add_at<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    server: NewServer,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    add_at_with(ENTRY_WRITES, places, cli, engine_id, project, server, probe_of).await
}

/// `add_for`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn add_for_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    server: NewServer,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    add_at_with(rows, places, cli, engine_id, None, server, probe_of).await
}

/// `add_at`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn add_at_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    server: NewServer,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    write_new(rows, places, cli, engine_id, project, server, Literals::default(), probe_of).await
}

/// `add_at`, carrying the non-secret literal values of the server `copy_from` names (a
/// registration key), as `copy_for` does: a person's copy equals a model's. The values
/// go file to file after `render`, so none is in the form or the reply; a literal the
/// detector flags is `SecretInEntry`.
pub async fn add_copying<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    server: NewServer,
    copy_from: Option<&str>,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    add_copying_with(ENTRY_WRITES, places, cli, engine_id, project, server, copy_from, probe_of).await
}

/// `add_copying`, with the engines' entry rows supplied.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub async fn add_copying_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    server: NewServer,
    copy_from: Option<&str>,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let literals = match copy_from {
        Some(key) => copy_source(places, key)?.1,
        None => Literals::default(),
    };
    write_new(rows, places, cli, engine_id, project, server, literals, probe_of).await
}

#[allow(clippy::too_many_arguments)]
async fn write_new<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    server: NewServer,
    literals: Literals,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let mut planned = plan_add(rows, engine_id, project, &server, &literals)?;
    // After `render`, so a value never enters a `NewServer` or a reply.
    merge_literals(engine_id, &mut planned.rendered, &literals);
    let io = plan_add_io(places, cli, engine_id, project, &planned, &server).await?;
    let rendered = &planned.rendered;

    let receipt_id = if let Some(project) = project {
        let (path, dialect) = io.target.ok_or(SwitchFailure::NoEntryWrite)?;
        let what = format!("{engine_id} · {} · add · in project", server.name);
        let edit = |body: Option<&str>| Ok(Some(entries::add_server(body, dialect, &server.name, rendered)?));
        let receipt = write_project_file(
            places, engine_id, project.real_path(), &path, entry_format(dialect), &what,
            Seams { before_write: &|| {} }, edit, |_, _| true,
        )
        .await?;
        receipt.ok_or(SwitchFailure::WriteFailed)?
    } else if uses_claude_cli(engine_id) {
        let program = cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
        let config = engine_base(&places.home, CLAUDE_CONFIG);
        let text = serde_json::to_string(rendered).map_err(|_| SwitchFailure::WriteFailed)?;
        let receipt =
            vendor::claude_add(&config, &server.name, &text, &places.stash, &places.commands, program, &cli.path_env)
                .await?;
        receipt.id
    } else {
        let (path, dialect) = io.target.ok_or(SwitchFailure::NoEntryWrite)?;
        let next = io.next.ok_or(SwitchFailure::WriteFailed)?;
        let what = format!("{engine_id} · {} · add", server.name);
        let receipt =
            apply::safe_replace(&path, io.body.as_deref(), &next, entry_format(dialect), &places.backups, &what)?;
        format!("{FILE}{}", receipt.id)
    };
    Ok(entry_reply(places, engine_id, project, receipt_id, probe_of).await)
}

/// Remove a server from one engine by the key of its context, as a switch
/// takes one ("A key is not a path"). Every declaration of the name in the
/// engine's file goes. Gemini CLI's state file is not touched: a stale key
/// there is harmless.
pub async fn remove_for<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    key: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    remove_at_with(ENTRY_WRITES, places, cli, engine_id, None, key, probe_of).await
}

/// `remove_for`, in the repository `project` names when there is one: the key
/// is one of that repository's context, and its file is never one git tracks.
pub async fn remove_at<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    key: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    remove_at_with(ENTRY_WRITES, places, cli, engine_id, project, key, probe_of).await
}

/// `remove_for`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn remove_for_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    key: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    remove_at_with(rows, places, cli, engine_id, None, key, probe_of).await
}

/// `remove_at`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn remove_at_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    project: Option<&KnownProject>,
    key: &str,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let row = entry_row_for(rows, engine_id, project).ok_or(SwitchFailure::NoEntryWrite)?;
    if let Some(project) = project {
        if !engine_trusts(places, engine_id, project) {
            return Err(SwitchFailure::NeedsTrust);
        }
        let view = project_look(places, project).await;
        let context = project_context_of(&view, engine_id, |_| None);
        if !context.items.iter().any(|item| item.key == key) {
            return Err(if is_another_engines(&view.seen, engine_id, key) { SwitchFailure::WrongEngine } else { SwitchFailure::NotFound });
        }
        let reg = view.repo.registrations.iter().find(|reg| reg.host_id == engine_id && key_of(reg) == key).ok_or(SwitchFailure::NotFound)?;
        let (path, dialect) = entry_target_in(project, row).ok_or(SwitchFailure::NoEntryWrite)?;
        if real_path(Path::new(&reg.config_path)) != real_path(&path) {
            return Err(SwitchFailure::ReadOnly);
        }
        refuse_if_tracked(project, &path).await?;
        let name = reg.server.name.as_str();
        let what = format!("{engine_id} · {name} · remove · in project");
        let edit = |body: Option<&str>| Ok(Some(entries::remove_server(body.ok_or(SwitchFailure::NotFound)?, dialect, name)?));
        let receipt = write_project_file(
            places, engine_id, project.real_path(), &path, entry_format(dialect), &what,
            Seams { before_write: &|| {} }, edit, |_, _| true,
        )
        .await?;
        let receipt_id = receipt.ok_or(SwitchFailure::WriteFailed)?;
        return Ok(entry_reply(places, engine_id, Some(project), receipt_id, probe_of).await);
    }
    let seen = look(places);
    let reg = registration_for(&seen, engine_id, key)?;
    let name = reg.server.name.as_str();
    let receipt_id = if uses_claude_cli(engine_id) {
        if kind_of(reg) != Some(SwitchKind::ClaudeCli) {
            return Err(SwitchFailure::ReadOnly);
        }
        let program = cli.program.as_deref().ok_or(SwitchFailure::CliNotFound)?;
        let receipt = vendor::claude_remove(
            Path::new(&reg.config_path),
            name,
            &places.stash,
            &places.commands,
            program,
            &cli.path_env,
        )
        .await?;
        receipt.id
    } else {
        let (path, dialect) = entry_target(places, row).ok_or(SwitchFailure::NoEntryWrite)?;
        // Only the file the row writes: a server declared elsewhere is shown, not removed.
        if real_path(Path::new(&reg.config_path)) != real_path(&path) {
            return Err(SwitchFailure::ReadOnly);
        }
        let body = read_body(&path)?.ok_or(SwitchFailure::NotFound)?;
        let next = entries::remove_server(&body, dialect, name)?;
        let what = format!("{engine_id} · {name} · remove");
        let receipt = apply::safe_replace(&path, Some(&body), &next, entry_format(dialect), &places.backups, &what)?;
        format!("{FILE}{}", receipt.id)
    };
    Ok(entry_reply(places, engine_id, None, receipt_id, probe_of).await)
}

/// Copy one server of the machine to another engine, by the source's key.
/// `name` is the new name; with none the source's own. The source's
/// references are rewritten in the target's spelling, and its non-secret
/// literal env and header values go file to file (round 44 Q8): a literal the
/// detector flags is `SecretInEntry`. Everything `add_for` checks is checked.
pub async fn copy_for<P>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    from_key: &str,
    name: Option<String>,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    copy_for_with(ENTRY_WRITES, places, cli, engine_id, from_key, name, probe_of).await
}

/// `copy_for`, with the engines' entry rows supplied.
#[doc(hidden)]
pub async fn copy_for_with<P>(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    engine_id: &str,
    from_key: &str,
    name: Option<String>,
    probe_of: P,
) -> Result<SwitchReply, SwitchFailure>
where
    P: FnMut(&str) -> Option<Measured>,
{
    let (mut server, literals) = copy_source(places, from_key)?;
    if let Some(name) = name {
        server.name = name;
    }
    write_new(rows, places, cli, engine_id, None, server, literals, probe_of).await
}

/// What an add would do at the machine, worked out and not written: the new
/// entry's name, the file it lands in, and that file's text before and after.
/// Claude Code's own command writes, so its "after" is the entry as JSON, the
/// text the command is handed, and its "before" is empty.
#[doc(hidden)]
pub struct DryAdd {
    pub name: String,
    pub path: PathBuf,
    pub texts: Option<(String, String)>,
}

/// `write_new`'s checks and edit, stopping before the write. Every literal
/// value is replaced by its key, so no value is in what this returns.
#[doc(hidden)]
pub fn dry_add(rows: &[EntryRow], places: &SwitchPlaces, engine_id: &str, server: &NewServer, literals: &Literals) -> Result<DryAdd, SwitchFailure> {
    let Planned { row, mut rendered } = plan_add(rows, engine_id, None, server, literals)?;
    let by_key = |pairs: &[(String, String)]| pairs.iter().map(|(key, _)| (key.clone(), key.clone())).collect();
    merge_literals(engine_id, &mut rendered, &Literals { env: by_key(&literals.env), headers: by_key(&literals.headers) });
    if uses_claude_cli(engine_id) {
        let text = serde_json::to_string_pretty(&rendered).map_err(|_| SwitchFailure::WriteFailed)?;
        return Ok(DryAdd { name: server.name.clone(), path: engine_base(&places.home, CLAUDE_CONFIG), texts: Some((String::new(), text)) });
    }
    let (path, dialect) = entry_target(places, row).ok_or(SwitchFailure::NoEntryWrite)?;
    let body = read_body(&path)?;
    let next = entries::add_server(body.as_deref(), dialect, &server.name, &rendered)?;
    Ok(DryAdd { name: server.name.clone(), path, texts: Some((body.unwrap_or_default(), next)) })
}

/// `dry_add` for a copy of the machine's server `from_key`.
pub(crate) fn dry_copy(places: &SwitchPlaces, engine_id: &str, from_key: &str) -> Result<DryAdd, SwitchFailure> {
    let (server, literals) = copy_source(places, from_key)?;
    dry_add(ENTRY_WRITES, places, engine_id, &server, &literals)
}

/// The file a remove from `engine_id` edits (Claude Code's is `.claude.json`,
/// which its own command edits).
pub(crate) fn entry_path(places: &SwitchPlaces, engine_id: &str) -> Option<PathBuf> {
    let row = entry_row(ENTRY_WRITES, engine_id)?;
    if uses_claude_cli(engine_id) {
        return Some(engine_base(&places.home, CLAUDE_CONFIG));
    }
    entry_target(places, row).map(|(path, _)| path)
}

/// Undo one `apply` receipt, if the file it names is one this engine's
/// switch writes.
async fn undo_file(
    rows: &[EntryRow],
    places: &SwitchPlaces,
    engine_id: &str,
    project: Option<&KnownProject>,
    id: &str,
) -> Result<String, SwitchFailure> {
    let receipt = apply::latest_receipts(&places.backups)
        .into_iter()
        .find(|receipt| receipt.id == id)
        .ok_or(SwitchFailure::NotUndoable)?;
    let seen = look(places);
    let recorded = PathBuf::from(&receipt.path);
    // A project file is reached only with the project it was written for.
    let project_file = project.zip(project_file_kind(engine_id)).and_then(|(project, kind)| match kind {
        ProjectSwitchKind::CodexProjectFile => Some((project, real_path(&codex_file(project.real_path())))),
        ProjectSwitchKind::GeminiProjectExcluded => Some((project, real_path(&gemini_file(project.real_path())))),
        ProjectSwitchKind::ClaudeProjectList => None,
    });
    let is_project_file = project_file.as_ref().is_some_and(|(_, file)| *file == recorded);
    let is_entry_file = entry_row(rows, engine_id)
        .and_then(|row| entry_target(places, row))
        .is_some_and(|(path, _)| real_path(&path) == recorded);
    // The file an add or remove wrote in the repository, by the engine's `Project` row.
    let entry_in_project = project
        .and_then(|project| {
            let (path, _) = entry_target_in(project, entry_row_for(rows, engine_id, Some(project))?)?;
            Some((project, path))
        })
        .filter(|(_, path)| real_path(path) == recorded);
    if !is_project_file && !is_entry_file && entry_in_project.is_none() && !written_for(places, &seen, engine_id).contains(&recorded) {
        return Err(SwitchFailure::NotUndoable);
    }
    // The user may have committed the file since Hanger wrote it; Hanger never rewrites or deletes that.
    if let Some((project, _)) = project_file.filter(|_| is_project_file) {
        if !project_file_refused(places, engine_id, project.real_path()).await.is_empty() {
            return Err(SwitchFailure::ReadOnly);
        }
    }
    if let Some((project, path)) = &entry_in_project {
        refuse_if_tracked(project, path).await?;
    }
    let undone = apply::undo(id, &places.backups)?;
    Ok(format!("{FILE}{}", undone.id))
}

/// The files a switch of this engine's writes, with links resolved as a
/// receipt records them: each config file it declares a flag-switched server
/// in, Gemini CLI's state file for the engine switched through it, and
/// `.claude.json` for Claude Code, whose per-project list is edited there.
pub(crate) fn written_for(places: &SwitchPlaces, seen: &Seen, engine_id: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = declared(seen, engine_id)
        .filter(|reg| matches!(kind_of(reg), Some(SwitchKind::EnabledKey | SwitchKind::DisabledKey)))
        .map(|reg| real_path(Path::new(&reg.config_path)))
        .collect();
    if context::is_switched_by(engine_id, SwitchKind::GeminiEnablementFile) {
        files.push(real_path(&gemini_state_file(&places.home)));
    }
    if project_switch_in(engine_id, ProjectSwitchKind::ClaudeProjectList) {
        files.push(real_path(&engine_base(&places.home, CLAUDE_CONFIG)));
    }
    files
}

fn project_switch_in(engine_id: &str, kind: ProjectSwitchKind) -> bool {
    PROJECT_SWITCHES.iter().any(|row| row.host_id == engine_id && row.kind == kind)
}

/// A path with its links resolved. A file that is not there (a state file an
/// Undo removed) is resolved through its folder, as `apply` resolves a file
/// it is about to create.
fn real_path(path: &Path) -> PathBuf {
    if let Ok(real) = fs::canonicalize(path) {
        return real;
    }
    match (path.parent().and_then(|folder| fs::canonicalize(folder).ok()), path.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => path.to_path_buf(),
    }
}
