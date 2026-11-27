//! Previews: Hanger's own statement of each waiting proposal, built fresh
//! from its reading of the files on every call and never stored. Only the app
//! calls this; the server never does. Nothing here prints or touches Tauri:
//! the places and the clock are parameters.
//!
//! A change is shown as the lines Hanger would write, the command it would
//! run, or a word for it. A changed line that holds anything but the flag and
//! the server's name is never shown (`is_withheld`), so a secret on the same
//! line as the flag does not cross IPC.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use similar::{ChangeTag, TextDiff};

use crate::agents::engine_base;
use crate::domain::RegistrationKey;
use crate::mcp::discover::{discover_machine_at, engine_display_name};
use crate::mcp::registry::{switch_for, ScopeTier, SwitchKind};
use crate::mcp::switch::apply::{latest_receipts, sha256_hex};
use crate::mcp::switch::context::{dialect_of, ItemState, STASH_KEY};
use crate::mcp::switch::edit;
use crate::mcp::switch::ops::{context_for, look, only_the_flag_differs, written_for, SwitchFailure};
use crate::mcp::switch::vendor::{claude_stashed, is_refused};
use crate::mcp_server::places::ServerPlaces;
use crate::mcp_server::proposals::{load, sweep, waiting, Ask, Proposal, Status, EXPIRES_AFTER_MS};
use crate::mcp_server::tools::public_name;
use crate::preferences::sanitise_path;
use crate::skill_switch::ops::{is_store_name, kept_for, switch_info_for, SkillSwitchFailure};

/// One waiting proposal, as Hanger states it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    pub id: String,
    pub at_ms: i64,
    pub expires_at_ms: i64,
    /// The engine's display name.
    pub asked_by: Option<String>,
    pub undo: bool,
    /// Through `public_name`.
    pub name: String,
    /// `None` for a verb that is not on or off.
    pub to: Option<ItemState>,
    pub target: PreviewTarget,
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreviewTarget {
    /// `config_path` is the file the change lands in, sanitised.
    Server { engine_id: String, engine_name: String, config_path: String },
    Skill,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    /// The changed lines, each `- ` or `+ ` and the line.
    Lines { lines: Vec<String> },
    /// A changed line held more than the flag.
    Withheld,
    Command { argv: Vec<String> },
    MoveSkill,
    Nothing,
    Unavailable { code: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PendingProposals {
    pub proposals: Vec<Preview>,
    /// `proposals.len()`.
    pub count: usize,
}

/// Each waiting proposal's preview, kept against the proposal it was built
/// for: a proposal whose file changed in any field is built again. Holds only
/// what the last `pending` found waiting, so at most `MAX_WAITING`.
static PREVIEWS: Mutex<Vec<(Proposal, Preview)>> = Mutex::new(Vec::new());
/// Moved by `invalidate_previews`, so a build that started before it is not cached.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static BUILDS: AtomicUsize = AtomicUsize::new(0);

fn previews() -> MutexGuard<'static, Vec<(Proposal, Preview)>> {
    PREVIEWS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Forgets day-old proposals, then previews every waiting one, oldest first.
/// Never fails: a preview that cannot be built says why in its `change`.
///
/// The poll reads only the proposal files. A preview is built once per
/// proposal and then served from a cache, so after an edit made outside
/// Hanger it can be stale until the next `invalidate_previews`. Approval does
/// not rely on it: it re-runs the switch, with the switch's own checks.
pub fn pending(p: &ServerPlaces, now_ms: i64) -> PendingProposals {
    sweep(&p.proposals, now_ms);
    let found = waiting(&p.proposals, now_ms);
    let generation = GENERATION.load(Ordering::SeqCst);
    let cached = previews().clone();
    let proposals: Vec<Preview> = found
        .iter()
        .map(|w| match cached.iter().find(|(seen, _)| seen == w) {
            Some((_, built)) => built.clone(),
            None => {
                BUILDS.fetch_add(1, Ordering::SeqCst);
                preview(p, w.clone(), now_ms)
            }
        })
        .collect();
    let mut cache = previews();
    if GENERATION.load(Ordering::SeqCst) == generation {
        *cache = found.into_iter().zip(proposals.iter().cloned()).collect();
    }
    PendingProposals { count: proposals.len(), proposals }
}

/// Forget every cached preview. Called after anything that may change what
/// a preview says: a decision, an Undo, or a switch made in the app.
pub fn invalidate_previews() {
    let mut cache = previews();
    cache.clear();
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// How many previews have been built in this process.
#[doc(hidden)]
pub fn preview_builds() -> usize {
    BUILDS.load(Ordering::SeqCst)
}

/// Whether a changed line (without its `- `/`+ `) holds more than the flag.
///
/// Delete every occurrence of the server's name and of its lowercase form,
/// then of the six allowed words; what remains may hold only ASCII whitespace
/// and `{ } [ ] " : , = .`. An allowlist: anything else fails the line.
pub fn is_withheld(line: &str, server_name: &str) -> bool {
    let mut rest = line.replace(server_name, "").replace(&server_name.to_lowercase(), "");
    // `disabled` before `enabled`, which would leave its `dis`.
    for word in ["disabled", "enabled", "true", "false", "mcp_servers", "mcpServers"] {
        rest = rest.replace(word, "");
    }
    !rest.chars().all(|c| c.is_ascii_whitespace() || "{}[]\":,=.".contains(c))
}

/// A preview's name (raw), `to`, target and change.
type Said = (String, Option<ItemState>, PreviewTarget, Change);

fn preview(p: &ServerPlaces, w: Proposal, now_ms: i64) -> Preview {
    let undo = matches!(w.ask, Ask::Undo { .. });
    let (name, to, target, change) = match &w.ask {
        Ask::Undo { of } => undo_of(p, of, now_ms),
        ask => forward(p, ask),
    };
    Preview {
        expires_at_ms: w.at_ms + EXPIRES_AFTER_MS,
        asked_by: w.asked_by.as_deref().map(engine_display_name),
        id: w.id,
        at_ms: w.at_ms,
        undo,
        name: public_name(&name),
        to,
        target,
        change,
    }
}

fn unavailable(code: &str) -> Change {
    Change::Unavailable { code: code.to_string() }
}

fn state(enabled: bool) -> ItemState {
    if enabled {
        ItemState::On
    } else {
        ItemState::Off
    }
}

/// An ask Hanger cannot describe at all.
fn unknown(code: &str) -> Said {
    let target = PreviewTarget::Server { engine_id: String::new(), engine_name: String::new(), config_path: String::new() };
    (String::new(), None, target, unavailable(code))
}

fn server_target(engine_id: &str, path: &str) -> PreviewTarget {
    PreviewTarget::Server {
        engine_id: engine_id.to_string(),
        engine_name: engine_display_name(engine_id),
        config_path: if path.is_empty() { String::new() } else { sanitise_path(path) },
    }
}

fn forward(p: &ServerPlaces, ask: &Ask) -> Said {
    match ask {
        Ask::Server { engine_id, key, enabled } => {
            let (name, path, change) = server(p, engine_id, key, *enabled);
            (name, Some(state(*enabled)), server_target(engine_id, &path), change)
        }
        Ask::Skill { key, enabled } => {
            let (name, change) = skill(p, key, *enabled);
            (name, Some(state(*enabled)), PreviewTarget::Skill, change)
        }
        // Filing refuses an Undo of an Undo.
        Ask::Undo { .. } => unknown(SwitchFailure::NotUndoable.code()),
    }
}

/// The server's name, the file the change lands in (raw, empty for none),
/// and the change. The key is looked up as `ops` looks it up: an item of the
/// engine's context, then its registration in the machine pass.
fn server(p: &ServerPlaces, engine_id: &str, key: &str, enabled: bool) -> (String, String, Change) {
    let (key_path, key_name) = match key.split_once(':') {
        Some((path, name)) if path.starts_with('/') => (path, name),
        // A `stash:` key holds an id, not a name: never shown as one.
        _ => ("", ""),
    };
    let context = context_for(&p.switch, engine_id, |_| None);
    let items: Vec<_> = context.items.iter().filter(|item| item.key == key).collect();
    let Some(item) = items.first() else {
        return (key_name.to_string(), key_path.to_string(), unavailable(SwitchFailure::NotFound.code()));
    };
    let name = item.name.clone();
    if items.iter().any(|item| item.read_only.is_some()) {
        return (name, key_path.to_string(), unavailable(SwitchFailure::ReadOnly.code()));
    }
    if key.starts_with(STASH_KEY) {
        let claude_json = engine_base(&p.switch.home, ".claude.json").to_string_lossy().into_owned();
        // A kept server is off already; `ops` refuses it off.
        let change = if enabled { add_json(&name) } else { unavailable(SwitchFailure::ReadOnly.code()) };
        return (name, claude_json, change);
    }
    let discovered = discover_machine_at(&p.switch.home, &p.switch.system);
    let Some(reg) = discovered.registrations.iter().find(|reg| {
        reg.host_id == engine_id
            && reg.tier != ScopeTier::Local
            && RegistrationKey::new(&reg.config_path, &reg.server.name).as_str() == key
    }) else {
        return (name, key_path.to_string(), unavailable(SwitchFailure::NotFound.code()));
    };
    let Some(kind) = switch_for(reg.host_id, reg.tier).map(|row| row.kind) else {
        return (name, reg.config_path.clone(), unavailable(SwitchFailure::ReadOnly.code()));
    };
    match kind {
        SwitchKind::EnabledKey | SwitchKind::DisabledKey => {
            let change = flag_change(reg.host_id, reg.tier, Path::new(&reg.config_path), kind, &name, enabled);
            (name, reg.config_path.clone(), change)
        }
        SwitchKind::GeminiEnablementFile => {
            // shortcut: ops::gemini_state_file is private and P2 owns ops; this spelling is pinned by approving_previews_match_the_write, switch to ops's when it is exposed
            let path = engine_base(&p.switch.home, ".gemini").join("mcp-server-enablement.json");
            let change = gemini_change(&path, &name, enabled);
            (name, path.to_string_lossy().into_owned(), change)
        }
        // Claude Code is switched off by removal, so a declared server is on.
        SwitchKind::ClaudeCli => {
            let change = if enabled { Change::Nothing } else { remove(&name) };
            (name, reg.config_path.clone(), change)
        }
    }
}

fn flag_change(host_id: &str, tier: ScopeTier, path: &Path, kind: SwitchKind, name: &str, enabled: bool) -> Change {
    let Some(dialect) = dialect_of(host_id, tier) else { return unavailable(SwitchFailure::ReadOnly.code()) };
    let Ok(body) = fs::read_to_string(path) else { return unavailable(SwitchFailure::Unparseable.code()) };
    match edit::set_enabled(&body, dialect, kind, name, enabled) {
        Err(error) => unavailable(SwitchFailure::from(error).code()),
        Ok(next) if next == body => Change::Nothing,
        // `ops` makes this check before it writes, and refuses.
        Ok(next) if !only_the_flag_differs(&body, &next, dialect, name) => unavailable(SwitchFailure::WriteFailed.code()),
        Ok(next) => lines(&body, &next, name),
    }
}

fn gemini_change(path: &Path, name: &str, enabled: bool) -> Change {
    let body = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return unavailable(SwitchFailure::Unparseable.code()),
    };
    match edit::gemini_set_enabled(body.as_deref(), name, enabled) {
        Err(error) => unavailable(SwitchFailure::from(error).code()),
        // With no file every server is on, so an on writes nothing (as `ops`).
        Ok(_) if body.is_none() && enabled => Change::Nothing,
        Ok(next) => lines(body.as_deref().unwrap_or(""), &next, name),
    }
}

fn argv(name: &str, args: &[&str]) -> Change {
    if is_refused(name) {
        return unavailable(SwitchFailure::NameRefused.code());
    }
    Change::Command { argv: args.iter().map(|a| a.to_string()).collect() }
}

/// What `vendor::claude_off` runs. The name is untruncated: the one `claude` gets.
fn remove(name: &str) -> Change {
    argv(name, &["claude", "mcp", "remove", name, "--scope", "user"])
}

/// What `vendor::claude_on` runs. The kept entry goes on stdin and none of it is shown.
fn add_json(name: &str) -> Change {
    argv(name, &["claude", "mcp", "add-json", name, "-", "--scope", "user"])
}

/// The changed lines from `before` to `after`, or `Withheld` if any one
/// holds more than the flag. `Nothing` when the texts are the same.
fn lines(before: &str, after: &str, name: &str) -> Change {
    let mut lines = Vec::new();
    for change in TextDiff::from_lines(before, after).iter_all_changes() {
        let sign = match change.tag() {
            ChangeTag::Equal => continue,
            ChangeTag::Delete => "- ",
            ChangeTag::Insert => "+ ",
        };
        let line = change.value().trim_end_matches(['\n', '\r']);
        if is_withheld(line, name) {
            return Change::Withheld;
        }
        lines.push(format!("{sign}{line}"));
    }
    if lines.is_empty() {
        Change::Nothing
    } else {
        Change::Lines { lines }
    }
}

/// A skill's name and change, looked up as the skill switch looks it up.
fn skill(p: &ServerPlaces, key: &str, enabled: bool) -> (String, Change) {
    if let Some(kept) = kept_for(&p.skills).skills.into_iter().find(|kept| kept.key == key) {
        let change = if !enabled {
            Change::Nothing
        } else if kept.back_in_store {
            unavailable(SkillSwitchFailure::AlreadyThere.code())
        } else {
            Change::MoveSkill
        };
        return (kept.name, change);
    }
    let Some(name) = key.strip_prefix("skill:") else {
        return (String::new(), unavailable(SkillSwitchFailure::NotFound.code()));
    };
    let change = if enabled {
        Change::Nothing
    } else if !is_store_name(name) {
        unavailable(SkillSwitchFailure::NameRefused.code())
    } else {
        match switch_info_for(&p.skills, &p.skills.store.join(name)) {
            None => unavailable(SkillSwitchFailure::NotFound.code()),
            Some(info) if info.read_only.is_some() => unavailable(SkillSwitchFailure::ReadOnly.code()),
            Some(_) => Change::MoveSkill,
        }
    };
    (name.to_string(), change)
}

/// An Undo: the undone ask's name and target, the opposite `to`, and the
/// reverse of what its receipt records.
///
/// A restore removes the item its key named (a `stash:` file, a kept skill's
/// entry), so the name is then the receipt's `restored:<name>`, which is
/// also what the reverse acts on.
fn undo_of(p: &ServerPlaces, of: &str, now_ms: i64) -> Said {
    let not_undoable = || unavailable(SwitchFailure::NotUndoable.code());
    let Some(undone) = load(&p.proposals, of, now_ms) else { return unknown(SwitchFailure::NotUndoable.code()) };
    let (mut name, to, mut target, _) = forward(p, &undone.ask);
    let to = to.map(|to| if to == ItemState::On { ItemState::Off } else { ItemState::On });
    let Status::Applied { receipt_id: Some(receipt), .. } = &undone.status else {
        return (name, to, target, not_undoable());
    };
    if let Some(restored) = receipt.strip_prefix("restored:") {
        name = restored.to_string();
        // Only Claude Code's switch restores a server, into `.claude.json`.
        if let PreviewTarget::Server { config_path, .. } = &mut target {
            *config_path = sanitise_path(&engine_base(&p.switch.home, ".claude.json").to_string_lossy());
        }
    }
    let change = match &undone.ask {
        Ask::Server { engine_id, .. } => server_undo(p, engine_id, &name, receipt).unwrap_or_else(not_undoable),
        Ask::Skill { .. } if receipt.starts_with("kept:") || receipt.starts_with("restored:") => Change::MoveSkill,
        _ => not_undoable(),
    };
    (name, to, target, change)
}

/// The reverse of a server switch's receipt, as `ops::undo_for` takes it.
/// `None` where `undo_for` would refuse it (`not_undoable`).
fn server_undo(p: &ServerPlaces, engine_id: &str, name: &str, receipt: &str) -> Option<Change> {
    if let Some(id) = receipt.strip_prefix("file:") {
        let receipt = latest_receipts(&p.switch.backups).into_iter().find(|r| r.id == id)?;
        // `ops::undo_file`'s check: a file this engine's own switch writes.
        if !written_for(&p.switch, &look(&p.switch), engine_id).contains(&PathBuf::from(&receipt.path)) {
            return None;
        }
        // `apply::undo`'s checks: the file still holds exactly what the write
        // left (an absent file hashes to ""), and the backup is what was backed up.
        let current = match fs::read(&receipt.path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return None,
        };
        if current.as_deref().map(sha256_hex).unwrap_or_default() != receipt.after_sha256 {
            return None;
        }
        // No backup: the write created the file, and its Undo removes it.
        let before = match &receipt.backup_file {
            Some(file) => {
                let backup = fs::read(p.switch.backups.join(file)).ok()?;
                if sha256_hex(&backup) != receipt.before_sha256 {
                    return None;
                }
                String::from_utf8(backup).ok()?
            }
            None => String::new(),
        };
        return Some(lines(&String::from_utf8(current.unwrap_or_default()).ok()?, &before, name));
    }
    if let Some(stash_id) = receipt.strip_prefix("kept:") {
        let kept = claude_stashed(&p.switch.stash).into_iter().find(|kept| kept.id == stash_id)?;
        return Some(add_json(&kept.name));
    }
    receipt.strip_prefix("restored:").map(remove)
}
