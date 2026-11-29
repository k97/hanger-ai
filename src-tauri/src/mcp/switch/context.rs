//! What one engine loads: each MCP server it declares, whether that server is
//! switched on, whether Hanger can switch it, and what the switched-on ones
//! cost in context.
//!
//! `ops` is its only caller, for the commands `get_engine_context`,
//! `get_engine_contexts`, `set_mcp_server_enabled`, `undo_mcp_switch` and
//! `measure_engine_context`.
//!
//! A fold. It opens no file, no database and no process, and it logs
//! nothing: the registrations, the kept servers, Gemini CLI's state file, a
//! file reader and a probe-cache lookup are all handed in. The one thing it
//! reads for itself is the environment's home folder (`HOME`, then
//! `USERPROFILE`), inside `preferences::sanitise_path`.
//!
//! # What an item may hold
//!
//! A server's name, its tier, its file's sanitised path, and the key that
//! identifies it (the file's path and the name, as `RegistrationKey` joins
//! them). No command, no argument, no address and no env variable: an item
//! has no field for one. A file's text is read here to find one flag, and
//! none of it is kept.
//!
//! # Which servers are items
//!
//! The engine's registrations in the order discovery found them, without
//! `ScopeTier::Local`: a local-scope server is keyed to one repository, and
//! `lib.rs::machine_wide` leaves it out of every machine-wide surface for
//! that reason. A project context adds that repository's own files and the
//! local-scope servers keyed to its real path. After them, for an engine
//! switched by `SwitchKind::ClaudeCli`, each server Hanger is keeping while it is off, in the order given.
//!
//! # Why an item has no switch
//!
//! The first of these that holds:
//!
//! 1. the host is `claude-ai` → `RunsOnVendorServers`
//! 2. the file is under `.claude/plugins/marketplaces/` → `ManagedByPlugin`
//! 3. the file is a system-wide source → `ManagedByPolicy`
//! 4. `registry::switch_for` has no row for the host at this tier: with no
//!    row for the host at all → `EngineNotConfirmed`; otherwise
//!    `SwitchesByNameEverywhere` for an engine switched by name, and
//!    `PerProjectComesNext` for any other
//! 5. the engine's own mechanism could not be read: the file or the state
//!    file is unreadable or does not parse → `FileUnparseable`; the server is
//!    declared somewhere a flag was never confirmed for → `EngineNotConfirmed`
//!
//! A project context (`engine_context_in`) applies the machine's rules 1 to 3,
//! then, first that holds:
//!
//! - the machine mechanism has the server off, and the repo's own file does
//!   not turn it on (Codex: its project file's value wins, as Codex merges
//!   them) → `OffEverywhere`
//! - `registry::PROJECT_SWITCHES` has no row for the host → `NoPerProjectSwitch`
//! - the row does not cover the item's tier → the machine's own reason
//! - the row covers the tier and the engine is Codex or Gemini CLI: the repo
//!   is not trusted by its config (Gemini CLI then reads every item `Off`)
//!   → `NeedsTrust`; git tracks the project file or could not be asked →
//!   `RepoFileTracked`
//! - the row covers the tier and Claude Code has no list for this repo (no
//!   `.claude.json`, or no entry for it) → `NotOpenedHereYet`; a
//!   `.claude.json` that does not parse → `FileUnparseable`
//! - the machine mechanism could not be read → `FileUnparseable`
//!
//! Whether the item is on is worked out apart from that, from the mechanism
//! alone (`told`), so an item with no switch still says what the engine was
//! told.
//!
//! # Finding a registration's row in `SOURCES`
//!
//! A `Registration` carries a host, a tier and a path, and not the row it was
//! read through. Two things are needed from that row:
//!
//! - its dialect, to read a flag. Every row for one host at one tier names
//!   the same dialect today, so the host and tier settle it (`dialect_of`).
//!   Where they ever do not, the item is `EngineNotConfirmed`, not a guess.
//! - whether it is system-wide. The path is compared with the end of each
//!   `SystemAbsolute` row for that host and tier (`is_system_wide`): such a
//!   row is joined to a system root whole, so its path is always the end of
//!   the file's.
//!
//! Both rest on the registry staying as it is, and
//! `tests/mcp_switch_tests.rs` pins each
//! (`every_flag_switched_tier_is_declared_in_one_dialect`,
//! `no_system_wide_source_is_a_glob`).
//!
//! # Known limits
//!
//! - With `CLAUDE_CONFIG_DIR` set, the plugin folder is
//!   `$CLAUDE_CONFIG_DIR/plugins/marketplaces/`, which rule 2 does not
//!   recognise. Such a server is still read-only, as `PerProjectComesNext`.
//! - A server kept by Hanger and declared again by hand under the same name
//!   is two items: one on, one off.
//! - Two servers one engine declares with the same launch are two items,
//!   each showing the cost, and one cost in the budget. If one of the two is
//!   off, the budget still counts the launch once, for the one that is on.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::domain::RegistrationKey;
use crate::mcp::discover::{engine_display_name, DiscoveryResult, Registration};
use crate::mcp::probe::{cache_key, probe_launch, ProbeLaunch};
use crate::mcp::registry::{
    host_by_id, project_switch_for, switch_for, Dialect, EntryRow, ProjectSwitchKind, ScopeTier, SourceLocation, SwitchKind,
    ENTRY_WRITES, PROJECT_SWITCHES, SOURCES, SWITCHES,
};
use crate::mcp::dialect::strip_jsonc;
use crate::mcp::switch::edit::{self, codex_project, gemini_project, EditError};
use crate::mcp::switch::project::{codex_file, gemini_file};
use crate::mcp::switch::vendor::StashedServer;
use crate::preferences::sanitise_path;

/// Whether the engine will load a server.
///
/// `On` means "declared, and not switched off by a mechanism Hanger has
/// confirmed". A host with no confirmed switch has no way to be told a server
/// is off, so its declared servers are `On`, whatever keys their entries
/// carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    On,
    Off,
}

/// Why Hanger shows a server's state and offers no switch for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadOnlyReason {
    /// Nothing has confirmed a way to switch this engine's servers, or this
    /// server is declared where the confirmed way does not reach.
    EngineNotConfirmed,
    /// The engine has a switch, and not at this server's tier.
    PerProjectComesNext,
    /// The engine is switched by server name alone, so a switch here would
    /// reach every server of that name (ruling 18 in the plan).
    SwitchesByNameEverywhere,
    ManagedByPlugin,
    ManagedByPolicy,
    /// A Claude.ai connector: nothing on this machine starts it.
    RunsOnVendorServers,
    /// The file that says whether the server is on cannot be read, does not
    /// parse, or no longer declares the server.
    FileUnparseable,
    /// The engine has no switch for one project, so this server cannot be
    /// turned off for this repository alone.
    NoPerProjectSwitch,
    /// The engine's machine-wide setting has the server off, so a project
    /// switch has nothing to change.
    OffEverywhere,
    /// Claude Code has not opened this repository, so it has no list to edit.
    NotOpenedHereYet,
    /// Codex and Gemini CLI read the repo's file only for a folder they
    /// trust; Gemini CLI also turns every server off in one it doesn't.
    NeedsTrust,
    /// The repo's own file is tracked by git, so a switch would change the
    /// team's file. Also: Hanger cannot vouch for the file at all (git could
    /// not be asked, a link sends the write elsewhere, or it is the machine's
    /// own file because the project is the home folder).
    RepoFileTracked,
}

/// One server, as one engine has it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContextItem {
    /// `RegistrationKey::new(config_path, name)` as a string, or
    /// `"stash:<id>"` for a Claude Code server Hanger is keeping.
    pub key: String,
    pub name: String,
    /// `ScopeTier` in snake_case: `"global"`, `"user"` or `"project"`.
    /// `"local"` arrives only in a project context, for a server pinned to
    /// that repository.
    pub tier: String,
    /// Through `preferences::sanitise_path`. Empty for a kept server, which
    /// is declared in no file.
    pub config_path: String,
    pub state: ItemState,
    /// `None`: Hanger can switch it.
    pub read_only: Option<ReadOnlyReason>,
    /// `None`: not measured.
    pub estimated_tokens: Option<u64>,
    /// `None`: not measured.
    pub tool_count: Option<usize>,
}

/// One engine's servers and the budget they add up to. Every figure is
/// counted here: the webview renders them and derives none (`invariants.md`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EngineContext {
    pub engine_id: String,
    /// The key the asset annotations use for this engine (`engines.key`,
    /// `McpHost::engine_key`): `"claude_code"` where `engine_id` is
    /// `"claude-code"`. The webview matches a context to an annotation's
    /// `engine_key` on this, exactly. `None` for an id that is not in
    /// `registry::HOSTS`.
    pub engine_key: Option<String>,
    /// The registry's display name, or the id where the registry has none.
    pub engine_name: String,
    /// When a switch takes effect, as observed per engine (engine matrix,
    /// "When a change applies"). `None` for an engine not yet measured, and
    /// always `None` in a project context.
    pub applies: Option<String>,
    /// Whether the engine is switched by server name alone
    /// (`SwitchKind::GeminiEnablementFile`), so one switch covers every
    /// server it declares under that name. Lets the webview say so without
    /// comparing an engine id.
    pub switches_by_name: bool,
    /// Whether an `ENTRY_WRITES` row lets Hanger add, copy and remove this
    /// engine's servers. The webview disables the engine's choice in the add
    /// form without it, and compares no id. In a repository's context it is
    /// whether a `Project` row exists for the engine.
    pub can_add_servers: bool,
    /// Whether a `Project` row lets Hanger add servers to this engine's own
    /// file in a repository. Engine-level, in every context: it asks nothing
    /// of what a repository holds, so the add form can offer an engine that
    /// has no server there yet.
    pub can_add_servers_in_project: bool,
    pub items: Vec<ContextItem>,
    /// Items that are on. `on_count + off_count` is `items.len()`.
    pub on_count: usize,
    pub off_count: usize,
    /// Items that are on and measured: the "12 of 15 measured" pair, with
    /// `on_count`.
    pub measured_on_count: usize,
    /// The estimates of the items that are on and measured, summed, with a
    /// launch the engine declares in two files counted once: the engine
    /// describes it to the model once.
    /// MCP servers only.
    pub on_tokens_measured: u64,
    /// The headline's figure where the engine has a skills estimate to add:
    /// `on_tokens_measured` plus that estimate, summed here
    /// (`skill_budget::fold_skills`). Absent when there is none, which is every
    /// engine but Claude Code and every project context, so the key is not
    /// sent and the headline is the MCP servers alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with_skills: Option<WithSkills>,
}

/// An engine's MCP figure with its skills estimate added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct WithSkills {
    pub tokens: u64,
    /// The skills part is the uncapped sum, an upper bound
    /// (`SkillBudget::at_most`).
    pub at_most: bool,
}

/// What a cached probe says about one launch. The caller builds it from
/// `preferences::get_probe_result` and `probe::tool_cost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measured {
    pub estimated_tokens: u64,
    pub tool_count: usize,
}

/// The `registry::HOSTS` id of Claude.ai, whose connectors run on Anthropic's
/// servers.
const CLAUDE_AI: &str = "claude-ai";
/// Where Claude Code keeps the servers its plugins bring, as the `SOURCES`
/// row spells it.
const PLUGIN_FOLDER: &str = "/.claude/plugins/marketplaces/";
/// How a kept server's key starts. What follows is `StashedServer::id`.
pub(crate) const STASH_KEY: &str = "stash:";

/// One engine's context.
///
/// - `discovered`: machine-level discovery. Registrations of other hosts are
///   passed over.
/// - `stashed`: `vendor::claude_stashed`'s list. Used only for an engine
///   switched by `SwitchKind::ClaudeCli`.
/// - `gemini_state`: the text of `~/.gemini/mcp-server-enablement.json`,
///   `None` where that file does not exist. Used only for an engine switched
///   by `SwitchKind::GeminiEnablementFile`.
/// - `read_file`: a registration's `config_path` to that file's text, `None`
///   if it cannot be read. Asked only for a server switched by a key in its
///   own file.
/// - `probe_of`: a launch's `probe::cache_key` to what the probe cache holds
///   for it. Asked once for each launch, and never for a server that could
///   not be asked anything (`is_askable`): every Claude.ai
///   connector on a machine shares one key, and whatever sits under it is no
///   connector's answer.
///
/// An id that is not in `registry::HOSTS` gives an empty context named for
/// the id.
pub fn engine_context<R, P>(
    host_id: &str,
    discovered: &DiscoveryResult,
    stashed: &[StashedServer],
    gemini_state: Option<&str>,
    read_file: R,
    probe_of: P,
) -> EngineContext
where
    R: Fn(&str) -> Option<String>,
    P: FnMut(&str) -> Option<Measured>,
{
    let mut tally = Tally::new(probe_of);
    let mut items: Vec<ContextItem> = Vec::new();
    if host_by_id(host_id).is_some() {
        let declared = discovered
            .registrations
            .iter()
            .filter(|reg| reg.host_id == host_id && reg.tier != ScopeTier::Local);
        for reg in declared {
            let (state, fault) = told(reg, gemini_state, &read_file);
            items.push(tally.item(reg, state, standing_reason(reg).or(fault)));
        }
        items.extend(kept_items(host_id, stashed, None));
    }
    assemble(host_id, items, tally.tokens, applies_for(host_id), can_add_servers_with(ENTRY_WRITES, host_id))
}

/// One linked repository as an engine's context sees it: the discovery pass
/// over the repo's own files, and what is known about the repo itself.
pub struct ProjectSeen<'a> {
    /// The repository's real path, which Claude Code keys its lists by.
    pub real_path: &'a str,
    /// The repo's own files and the `.mcp.json` of the folders above it.
    pub discovered: &'a DiscoveryResult,
    /// Claude Code's own `.claude.json`, where its per-project lists live.
    pub claude_json: &'a str,
    /// Hosts that trust this repo's config (`NeedsTrust` for one not here).
    pub trusted_by: &'a [&'static str],
    /// Repo files a switch must not edit: tracked by git, or git could not be
    /// asked (`RepoFileTracked`).
    pub refused_files: &'a [PathBuf],
}

/// One engine's context in one project: the machine's servers, the repo's own
/// files, and the local-scope servers keyed to the repo's real path, each
/// with what this project says about it. See "Why an item has no switch".
///
/// `machine` and the other arguments are as `engine_context` takes them.
/// Claude Code's per-project lists are read from `project.claude_json`
/// through `read_file`, whether or not any registration came from that file.
pub fn engine_context_in<R, P>(
    host_id: &str,
    machine: &DiscoveryResult,
    project: &ProjectSeen,
    stashed: &[StashedServer],
    gemini_state: Option<&str>,
    read_file: R,
    probe_of: P,
) -> EngineContext
where
    R: Fn(&str) -> Option<String>,
    P: FnMut(&str) -> Option<Measured>,
{
    let mut tally = Tally::new(probe_of);
    let mut items: Vec<ContextItem> = Vec::new();
    if host_by_id(host_id).is_some() {
        fn on_host<'a>(host_id: &str, found: &'a DiscoveryResult) -> Vec<&'a Registration> {
            found.registrations.iter().filter(|reg| reg.host_id == host_id).collect()
        }
        let machine_regs = on_host(host_id, machine);
        let keyed_here = |reg: &Registration| {
            reg.tier == ScopeTier::Local && reg.server.project_root.as_deref() == Some(project.real_path)
        };
        let mut ordered: Vec<&Registration> =
            machine_regs.iter().copied().filter(|reg| reg.tier != ScopeTier::Local).collect();
        ordered.extend(on_host(host_id, project.discovered));
        ordered.extend(machine_regs.iter().copied().filter(|reg| keyed_here(reg)));
        let lists = ClaudeLists::new(project.real_path, project.claude_json, &read_file);
        let real = Path::new(project.real_path);
        let own_file = PROJECT_SWITCHES.iter().find(|row| row.host_id == host_id).and_then(|row| match row.kind {
            ProjectSwitchKind::CodexProjectFile => Some(codex_file(real)),
            ProjectSwitchKind::GeminiProjectExcluded => Some(gemini_file(real)),
            ProjectSwitchKind::ClaudeProjectList => None,
        });
        let body = own_file.as_deref().and_then(Path::to_str).and_then(&read_file);
        let seen_file = ProjectFileSeen { file: own_file.as_deref(), body };
        for reg in ordered {
            let (state, fault) = told(reg, gemini_state, &read_file);
            let (state, reason) = in_project(reg, state, fault, &lists, project, &seen_file);
            items.push(tally.item(reg, state, reason));
        }
        items.extend(kept_items(host_id, stashed, Some(ReadOnlyReason::OffEverywhere)));
    }
    assemble(host_id, items, tally.tokens, None, can_add_servers_in_with(ENTRY_WRITES, host_id))
}

/// The engine's per-repo file (Codex's or Gemini CLI's) as the fold sees it.
struct ProjectFileSeen<'a> {
    file: Option<&'a Path>,
    /// `None`: absent or unreadable, which `read_file` cannot tell apart.
    body: Option<String>,
}

/// What a project says about one registration: its state, and why Hanger
/// offers no switch for it. See "Why an item has no switch".
fn in_project<R>(
    reg: &Registration,
    machine_state: ItemState,
    machine_fault: Option<ReadOnlyReason>,
    lists: &ClaudeLists<R>,
    project: &ProjectSeen,
    own_file: &ProjectFileSeen,
) -> (ItemState, Option<ReadOnlyReason>)
where
    R: Fn(&str) -> Option<String>,
{
    if let Some(managed) = managed_reason(reg) {
        return (machine_state, Some(managed));
    }
    let row = project_switch_for(reg.host_id, reg.tier);
    let kind = row.map(|row| row.kind);
    let by_codex = kind == Some(ProjectSwitchKind::CodexProjectFile);
    let by_gemini = kind == Some(ProjectSwitchKind::GeminiProjectExcluded);
    let by_file = by_codex || by_gemini;
    // A repo-declared server's own flag is the project's value, not a machine setting.
    let machine_state = if by_codex && reg.tier != ScopeTier::Global { ItemState::On } else { machine_state };
    // `Some(true)` is "on in this repo", `Some(false)` "off in this repo".
    let own_read = if by_codex {
        Some(codex_project::override_of(own_file.body.as_deref(), &reg.server.name))
    } else if by_gemini {
        Some(gemini_project::is_excluded(own_file.body.as_deref(), &reg.server.name).map(|out| out.then_some(false)))
    } else {
        None
    };
    let (own, own_fault) = match own_read {
        Some(Ok(value)) => (value, None),
        Some(Err(_)) => (None, Some(ReadOnlyReason::FileUnparseable)),
        None => (None, None),
    };
    if machine_state == ItemState::Off && own != Some(true) {
        return (ItemState::Off, Some(ReadOnlyReason::OffEverywhere));
    }
    let standing = if !PROJECT_SWITCHES.iter().any(|row| row.host_id == reg.host_id) {
        Some(ReadOnlyReason::NoPerProjectSwitch)
    } else if row.is_none() {
        standing_reason(reg)
    } else if by_file && !project.trusted_by.contains(&reg.host_id) {
        Some(ReadOnlyReason::NeedsTrust)
    } else if by_file && project.refused_files.iter().any(|file| Some(file.as_path()) == own_file.file) {
        Some(ReadOnlyReason::RepoFileTracked)
    } else {
        // `NotOpenedHereYet` comes from `lists`.
        None
    };
    let (listed_state, listed) = lists.state_of(reg);
    let mut state = if by_file { own.map_or(machine_state, |on| if on { ItemState::On } else { ItemState::Off }) } else { listed_state };
    // Gemini shows every server Disabled in a folder it does not trust, user-level ones too.
    if by_gemini && standing == Some(ReadOnlyReason::NeedsTrust) {
        state = ItemState::Off;
    }
    (state, standing.or(machine_fault).or(own_fault).or(listed))
}

/// What `~/.claude.json` says about one project.
enum Opened {
    /// No file to read.
    NoFile,
    /// A file that does not parse.
    Unparseable,
    /// `None`: no entry for the project, so Claude Code has not opened it.
    Entry(Option<Lists>),
}

/// The two lists of one project's entry that Hanger reads.
struct Lists {
    /// `disabledMcpServers`: by name, for user and local scope.
    disabled: Vec<String>,
    /// `disabledMcpjsonServers`: the `.mcp.json` servers the user rejected.
    rejected: Vec<String>,
}

/// Claude Code's per-project lists in `~/.claude.json`, for one project. The
/// file is read and parsed once, the first time an item needs it.
struct ClaudeLists<'a, R> {
    real_path: &'a str,
    path: &'a str,
    read_file: &'a R,
    opened: OnceCell<Opened>,
}

impl<'a, R: Fn(&str) -> Option<String>> ClaudeLists<'a, R> {
    fn new(real_path: &'a str, path: &'a str, read_file: &'a R) -> Self {
        ClaudeLists { real_path, path, read_file, opened: OnceCell::new() }
    }

    fn open(&self) -> Opened {
        // An unreadable file reads as absent: `read_file` cannot tell them apart.
        let Some(body) = (self.read_file)(self.path) else { return Opened::NoFile };
        let Ok(root) = serde_json::from_str::<serde_json::Value>(&strip_jsonc(&body)) else {
            return Opened::Unparseable;
        };
        let names = |entry: &serde_json::Value, list: &str| -> Vec<String> {
            let items = entry.get(list).and_then(|l| l.as_array());
            items.into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect()
        };
        let entry = root.pointer(&format!("/projects/{}", escape_pointer(self.real_path)));
        Opened::Entry(entry.map(|e| Lists { disabled: names(e, "disabledMcpServers"), rejected: names(e, "disabledMcpjsonServers") }))
    }

    /// A Claude Code server's state in this project, and why the file that
    /// holds the list gives no answer where it does not. Other engines are on
    /// here. `disabledMcpServers` covers user and local scope alike; a
    /// project's `.mcp.json` server is judged by its own rejected list.
    fn state_of(&self, reg: &Registration) -> (ItemState, Option<ReadOnlyReason>) {
        let claude = is_switched_by(reg.host_id, SwitchKind::ClaudeCli);
        let rejected = match reg.tier {
            ScopeTier::User | ScopeTier::Local if claude => false,
            ScopeTier::Project if claude && reg.config_path.ends_with(".mcp.json") => true,
            _ => return (ItemState::On, None),
        };
        match self.opened.get_or_init(|| self.open()) {
            Opened::NoFile | Opened::Entry(None) => (ItemState::On, Some(ReadOnlyReason::NotOpenedHereYet)),
            Opened::Unparseable => (ItemState::On, Some(ReadOnlyReason::FileUnparseable)),
            Opened::Entry(Some(lists)) => {
                let names = if rejected { &lists.rejected } else { &lists.disabled };
                (if names.contains(&reg.server.name) { ItemState::Off } else { ItemState::On }, None)
            }
        }
    }
}

/// A JSON Pointer reference token: `~` and `/` are escaped, so a path with a
/// slash in it is one key.
fn escape_pointer(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The servers Hanger keeps off, as items. `reason` is why a project context
/// offers no switch for one.
fn kept_items(host_id: &str, stashed: &[StashedServer], reason: Option<ReadOnlyReason>) -> Vec<ContextItem> {
    if !is_switched_by(host_id, SwitchKind::ClaudeCli) {
        return Vec::new();
    }
    // A kept server is off, and Hanger's to switch back on. It has no cost:
    // `StashedServer` carries no launch to look one up by.
    stashed
        .iter()
        .map(|kept| ContextItem {
            key: format!("{STASH_KEY}{}", kept.id),
            name: kept.name.clone(),
            tier: tier_name(ScopeTier::User).to_string(),
            config_path: String::new(),
            state: ItemState::Off,
            read_only: reason,
            estimated_tokens: None,
            tool_count: None,
        })
        .collect()
}

/// Each launch asked once, and its cost counted once however many items
/// carry it.
struct Tally<P> {
    probe_of: P,
    answers: HashMap<String, Option<Measured>>,
    summed: HashSet<String>,
    tokens: u64,
}

impl<P: FnMut(&str) -> Option<Measured>> Tally<P> {
    fn new(probe_of: P) -> Self {
        Tally { probe_of, answers: HashMap::new(), summed: HashSet::new(), tokens: 0 }
    }

    fn item(&mut self, reg: &Registration, state: ItemState, read_only: Option<ReadOnlyReason>) -> ContextItem {
        let launch = is_askable(reg).then(|| launch_key(reg));
        let probe_of = &mut self.probe_of;
        let measured = launch
            .as_ref()
            .and_then(|key| *self.answers.entry(key.clone()).or_insert_with(|| probe_of(key)));
        if let (ItemState::On, Some(measured), Some(key)) = (state, measured, launch) {
            if self.summed.insert(key) {
                self.tokens += measured.estimated_tokens;
            }
        }
        ContextItem {
            key: RegistrationKey::new(&reg.config_path, &reg.server.name).to_string(),
            name: reg.server.name.clone(),
            tier: tier_name(reg.tier).to_string(),
            config_path: sanitise_path(&reg.config_path),
            state,
            read_only,
            estimated_tokens: measured.map(|m| m.estimated_tokens),
            tool_count: measured.map(|m| m.tool_count),
        }
    }
}

/// When a change to this engine's config takes effect, the slower of Hanger's
/// off and on. A fact about the engine's CLI, so it keys on the host alone.
fn applies_for(host_id: &str) -> Option<String> {
    let code = match host_id {
        // `claude-code 2.1.332`, `2026-11-28`, engine matrix → When a change applies
        "claude-code" => "next_session",
        // `codex-cli 0.172.0`, `2026-11-28`, engine matrix → When a change applies
        "codex" => "next_session",
        // `agy 1.5.18`, `2026-11-28`, engine matrix → When a change applies
        "antigravity" => "next_turn",
        // Gemini is unmeasured (needs sign-in); the other hosts were never run.
        _ => return None,
    };
    Some(code.to_string())
}

/// The one place an `EngineContext` is built, so the machine context and a
/// project context cannot disagree on what the counts mean. `applies` is
/// `applies_for(host)` for the machine and `None` for a project.
fn assemble(
    host_id: &str,
    items: Vec<ContextItem>,
    on_tokens_measured: u64,
    applies: Option<String>,
    can_add_servers: bool,
) -> EngineContext {
    let can_add_servers_in_project = can_add_servers_in_with(ENTRY_WRITES, host_id);
    let on = || items.iter().filter(|item| item.state == ItemState::On);
    let on_count = on().count();
    let measured_on_count = on().filter(|item| item.estimated_tokens.is_some()).count();
    EngineContext {
        engine_id: host_id.to_string(),
        engine_key: host_by_id(host_id).map(|host| host.engine_key()),
        engine_name: engine_display_name(host_id),
        applies,
        switches_by_name: is_switched_by(host_id, SwitchKind::GeminiEnablementFile),
        can_add_servers,
        can_add_servers_in_project,
        on_count,
        off_count: items.len() - on_count,
        measured_on_count,
        on_tokens_measured,
        with_skills: None,
        items,
    }
}

/// Whether `rows` has a `Project` row for `host_id`: what a repository's
/// context says about adding there, the lookup `ops` uses for a project add.
pub fn can_add_servers_in_with(rows: &[EntryRow], host_id: &str) -> bool {
    rows.iter().any(|row| row.host_id == host_id && row.tier == ScopeTier::Project)
}

/// Whether `rows` has the row that writes `host_id`'s entries: the lookup
/// `ops` uses for an add, so the context and the write cannot disagree.
pub fn can_add_servers_with(rows: &[EntryRow], host_id: &str) -> bool {
    super::ops::entry_row(rows, host_id).is_some()
}

/// Whether Hanger could ever ask this registration anything: the test
/// `McpServerDetail`'s `nothingToAsk` applies in the webview
/// (`isConnector || (command.trim().is_empty() && !isRemote)`), taken from
/// `probe_launch`'s own decision. A `Dial` always has an endpoint to
/// contact; a `Spawn` with an empty program has nothing to run, which is
/// exactly a Claude.ai connector.
pub(crate) fn is_askable(reg: &Registration) -> bool {
    match probe_launch(&reg.server.command, &reg.server.args, &reg.server.transport) {
        ProbeLaunch::Dial { .. } => true,
        ProbeLaunch::Spawn { program, .. } => !program.trim().is_empty(),
    }
}

/// `mcp::probe::cache_key` over one registration's own declaration: the
/// exact key `cached_probe` reads and writes for it.
pub(crate) fn launch_key(reg: &Registration) -> String {
    cache_key(
        &reg.server.command,
        &reg.server.args,
        &reg.server.env_keys,
        reg.server.project_root.as_deref(),
        &reg.server.transport,
    )
}

/// Rules 1 to 4 of the module doc: a reason that holds whatever the engine's
/// mechanism says.
fn standing_reason(reg: &Registration) -> Option<ReadOnlyReason> {
    if let Some(managed) = managed_reason(reg) {
        return Some(managed);
    }
    if switch_for(reg.host_id, reg.tier).is_some() {
        return None;
    }
    if !SWITCHES.iter().any(|row| row.host_id == reg.host_id) {
        return Some(ReadOnlyReason::EngineNotConfirmed);
    }
    if is_switched_by(reg.host_id, SwitchKind::GeminiEnablementFile) {
        return Some(ReadOnlyReason::SwitchesByNameEverywhere);
    }
    Some(ReadOnlyReason::PerProjectComesNext)
}

/// Rules 1 to 3: who runs or manages the server, which no setting changes.
fn managed_reason(reg: &Registration) -> Option<ReadOnlyReason> {
    if reg.host_id == CLAUDE_AI {
        return Some(ReadOnlyReason::RunsOnVendorServers);
    }
    if reg.config_path.contains(PLUGIN_FOLDER) {
        return Some(ReadOnlyReason::ManagedByPlugin);
    }
    if is_system_wide(reg) {
        return Some(ReadOnlyReason::ManagedByPolicy);
    }
    None
}

/// What the engine has been told about one server, by the mechanism Hanger
/// has confirmed for it: its state, and rule 5's reason where that mechanism
/// could not be read.
fn told<R>(
    reg: &Registration,
    gemini_state: Option<&str>,
    read_file: &R,
) -> (ItemState, Option<ReadOnlyReason>)
where
    R: Fn(&str) -> Option<String>,
{
    // An engine switched by name is switched at every tier at once, so its
    // state file speaks for a server whose own tier has no row.
    let kind = if is_switched_by(reg.host_id, SwitchKind::GeminiEnablementFile) {
        Some(SwitchKind::GeminiEnablementFile)
    } else {
        switch_for(reg.host_id, reg.tier).map(|row| row.kind)
    };
    match kind {
        Some(SwitchKind::GeminiEnablementFile) => {
            match edit::gemini_is_enabled(gemini_state, &reg.server.name) {
                Ok(true) => (ItemState::On, None),
                Ok(false) => (ItemState::Off, None),
                Err(_) => (ItemState::On, Some(ReadOnlyReason::FileUnparseable)),
            }
        }
        Some(kind @ (SwitchKind::EnabledKey | SwitchKind::DisabledKey)) => {
            flag(reg, kind, read_file)
        }
        // Claude Code is switched off by removal: a server it still declares
        // is on. And an engine with nothing confirmed at this tier cannot
        // have been told a server is off.
        Some(SwitchKind::ClaudeCli) | None => (ItemState::On, None),
    }
}

/// The state of a server switched by a key in its own declaration.
fn flag<R>(reg: &Registration, kind: SwitchKind, read_file: &R) -> (ItemState, Option<ReadOnlyReason>)
where
    R: Fn(&str) -> Option<String>,
{
    let Some(body) = read_file(&reg.config_path) else {
        return (ItemState::On, Some(ReadOnlyReason::FileUnparseable));
    };
    let Some(dialect) = dialect_of(reg.host_id, reg.tier) else {
        return (ItemState::On, Some(ReadOnlyReason::EngineNotConfirmed));
    };
    match edit::read_flag(&body, dialect, kind, &reg.server.name) {
        Ok(Some(false)) => (ItemState::Off, None),
        // No key is on, for every engine switched by a flag.
        Ok(Some(true) | None) => (ItemState::On, None),
        // Declared where the flag was never confirmed: a Codex server under
        // the legacy `tools` table.
        Err(EditError::UnsupportedDialect) => (ItemState::On, Some(ReadOnlyReason::EngineNotConfirmed)),
        // `NotFound`: discovery saw the server, and the editor reading the
        // file now cannot find it. The file is not the one discovery read, so
        // it is treated like one that does not parse.
        Err(EditError::Unparseable(_) | EditError::NotFound) => {
            (ItemState::On, Some(ReadOnlyReason::FileUnparseable))
        }
    }
}

/// Whether any of the engine's `SWITCHES` rows is of that kind.
pub(crate) fn is_switched_by(host_id: &str, kind: SwitchKind) -> bool {
    SWITCHES.iter().any(|row| row.host_id == host_id && row.kind == kind)
}

/// The dialect `host_id` declares servers in at `tier`, where every `SOURCES`
/// row for the pair agrees on one. See "Finding a registration's row" in the
/// module doc.
pub(crate) fn dialect_of(host_id: &str, tier: ScopeTier) -> Option<Dialect> {
    let mut rows = SOURCES.iter().filter(|source| source.host_id == host_id && source.tier == tier);
    let first = rows.next()?.dialect;
    rows.all(|source| source.dialect == first).then_some(first)
}

/// Whether the registration was read from a system-wide file: a managed
/// `managed-mcp.json`, or Gemini CLI's system settings.
fn is_system_wide(reg: &Registration) -> bool {
    let path = Path::new(&reg.config_path);
    SOURCES.iter().any(|source| {
        source.location == SourceLocation::SystemAbsolute
            && source.host_id == reg.host_id
            && source.tier == reg.tier
            && path.ends_with(source.path)
    })
}

fn tier_name(tier: ScopeTier) -> &'static str {
    match tier {
        ScopeTier::Global => "global",
        ScopeTier::User => "user",
        ScopeTier::Local => "local",
        ScopeTier::Project => "project",
    }
}
