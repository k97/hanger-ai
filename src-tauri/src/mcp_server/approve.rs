//! Previews: Hanger's own statement of each waiting proposal, built fresh
//! from its reading of the files on every call and never stored; and the
//! decision on one, applied through the app's own switch code. Only the app
//! calls this; the server never does. Nothing here prints or touches Tauri:
//! the places, the `claude` command and the clock are parameters.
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

use crate::agents::{agents_reading_shared_dir, engine_base};
use crate::domain::RegistrationKey;
use crate::mcp::discover::{discover_machine_at, engine_display_name};
use crate::mcp::registry::{switch_for, ScopeTier, SwitchKind, ENTRY_WRITES};
use crate::mcp::switch::apply::{latest_receipts, sha256_hex};
use crate::mcp::switch::context::{dialect_of, ItemState, STASH_KEY};
use crate::mcp::switch::edit;
use crate::mcp::official_registry;
use crate::mcp::switch::entry::NewServer;
use crate::mcp::switch::ops::{self as switch_ops, context_for, look, only_the_flag_differs, uses_claude_cli, written_for, ClaudeCli, DryAdd, SwitchFailure};
use crate::mcp::switch::vendor::{claude_stashed, is_refused};
use crate::mcp_server::places::ServerPlaces;
use crate::mcp_server::proposals::{load, save, sweep, waiting, Ask, AGENT_ASKER, PERSON_ASKER, Proposal, ReadTool, Status, EXPIRES_AFTER_MS};
use crate::agent::answer::clean_text;
use crate::mcp_server::tools::{self, public_key, public_name};
use crate::preferences::sanitise_path;
use crate::profiles;
use crate::skill_source::{self, view::{self, StagedView}};
use crate::skill_switch::ops::{self as skill_ops, is_store_name, kept_for, switch_info_for, SkillSwitchFailure};

pub use crate::skill_source::view::{FileKind, FileText, InstallFile};

/// How the card names Hanger's own agent as the asker (`proposals::AGENT_ASKER`). The
/// web side keeps the same words for a read that carries no asker (`proposalCopy.ts`).
const AGENT_ASKER_NAME: &str = "Hanger's Agent";
/// What a proposal the person filed themselves says it was asked by (new string, awaiting Karthik's sign-off).
const PERSON_ASKER_NAME: &str = "You";

/// Which way an add or remove moves an entry. A copy is an add.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryVerb {
    Add,
    Remove,
}

/// One waiting proposal, as Hanger states it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    pub id: String,
    pub at_ms: i64,
    pub expires_at_ms: i64,
    /// The engine's display name, or `AGENT_ASKER_NAME`.
    pub asked_by: Option<String>,
    pub undo: bool,
    /// An add or remove, on its forward card and on its Undo's; absent for every other ask.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<EntryVerb>,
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
    /// `profile` is the saved profile's name; the counts are the plan's, from the backend.
    Profile { profile: String, change_count: usize, skipped_count: usize },
    /// `engine_id` is set for `engine_context` only.
    Read { tool: ReadTool, engine_id: Option<String> },
    /// One skill folder going into the global store. `engines` are those that read that folder in place, by their display names.
    SkillInstall { name: String, repo: String, commit_short: String, engines: Vec<String> },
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
    /// An install, from the staged folder: every count is Hanger's, and the files' text is not here (`install_file` reads it).
    InstallSkill { files: Vec<InstallFile>, file_count: usize, total_bytes: u64, runs_code_count: usize, binary_count: usize, flags: Vec<InstallFlag>, query: Option<String> },
}

/// What the card says about an install beyond its files.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InstallFlag {
    /// `SKILL.md` carries `github-*` keys: Hanger ignores them (`flags::skill_facts` says what it matches).
    PresetKeys { keys: Vec<String> },
    /// `SKILL.md`'s `name:` is not the folder's name.
    NameDiffers { name: String },
    /// `SKILL.md`'s `name:` is an installed skill's name.
    NameTaken { name: String },
    /// The folder holds other skills, each with its own `SKILL.md`.
    NestedSkills { count: usize },
    /// This replaces the person's copy of a skill Hanger installed (an Update). `changes` marks every file of both folders against
    /// the install record; `local_changes` is true when the folder in the store is no longer what that record installed (read now).
    Update { changes: Vec<FileChange>, local_changes: bool },
}

/// How one file of an Update stands against the install record it replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    /// In the new folder, not in the record.
    New,
    /// In both, with another blob or another mode.
    Changed,
    /// In the record, not in the new folder.
    Removed,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileChange {
    /// Through `clean_text`: a record's paths came from a repository.
    pub path: String,
    pub status: ChangeStatus,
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
/// Hanger it can be stale until the next `invalidate_previews`. A switch's
/// approval does not rely on it: it re-runs the switch, with the switch's own
/// checks. An Add, Remove or AddFromRegistry does use it: `shown_holds`
/// compares a fresh preview with this cached one and answers
/// `changed_since_read` when they differ or none is cached.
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
        asked_by: w.asked_by.as_deref().map(|id| match id {
            AGENT_ASKER => AGENT_ASKER_NAME.to_string(),
            PERSON_ASKER => PERSON_ASKER_NAME.to_string(),
            _ => engine_display_name(id),
        }),
        id: w.id,
        at_ms: w.at_ms,
        undo,
        entry: entry_verb(p, &w.ask, now_ms),
        name: public_name(&name),
        to,
        target,
        change,
    }
}

/// The verb of an add or remove; an Undo's card carries the verb of the ask it takes back.
fn entry_verb(p: &ServerPlaces, ask: &Ask, now_ms: i64) -> Option<EntryVerb> {
    match ask {
        Ask::Add { .. } | Ask::AddFromRegistry { .. } => Some(EntryVerb::Add),
        Ask::Remove { .. } => Some(EntryVerb::Remove),
        Ask::Undo { of } => load(&p.proposals, of, now_ms).and_then(|undone| entry_verb(p, &undone.ask, now_ms)),
        _ => None,
    }
}

/// What a reach read is named on the card: the store's own name for the asset (the app names
/// assets, not paths), else a name read off the id when the store has no such row.
fn reach_name(p: &ServerPlaces, id: &str) -> String {
    let stored = tools::scanned(p).ok().and_then(|(conn, _)| {
        let annotations = tools::read(&conn, crate::annotations::asset_annotations_on).ok()?;
        let found = tools::named_by(&annotations, id).into_iter().next()?;
        conn.query_row("SELECT name FROM assets WHERE abs_path = ?1", [&found.asset_path], |r| r.get::<_, String>(0)).ok()
    });
    stored.unwrap_or_else(|| path_name(id))
}

/// The fallback: a registration key's server name, else the last folder or file name. A subagent's
/// `.md` is its file, not its name; a skill's `SKILL.md` stands for its folder.
fn path_name(id: &str) -> String {
    if let Some((path, name)) = id.split_once(':') {
        if (path.starts_with('/') || path.starts_with('~')) && !name.contains('/') {
            return name.to_string();
        }
    }
    let mut parts = id.rsplit('/');
    let mut base = parts.next().unwrap_or(id);
    if base == "SKILL.md" {
        base = parts.next().unwrap_or(base);
    }
    match base.strip_suffix(".md") {
        Some(stem) if id.contains("/agents/") => stem.to_string(),
        _ => base.to_string(),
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
        Ask::Add { engine_id, from_key } => {
            let fallback = from_key.split_once(':').map_or("", |(_, name)| name);
            let (name, path, change) = added(fallback, switch_ops::dry_copy(&p.switch, engine_id, from_key));
            (name, None, server_target(engine_id, &path), change)
        }
        Ask::AddFromRegistry { engine_id, registry_name, version } => {
            let dry = fetch_entry(p, registry_name, version)
                .and_then(|server| switch_ops::dry_add(ENTRY_WRITES, &p.switch, engine_id, &server, &Default::default()).map_err(|f| f.code().to_string()));
            let (name, path, change) = match dry {
                Ok(dry) => added("", Ok(dry)),
                // The Registry name's suggested key: `propose_registry_add` took only its own shape.
                Err(code) => (official_registry::suggested_name(registry_name), String::new(), unavailable(&code)),
            };
            (name, None, server_target(engine_id, &path), change)
        }
        Ask::Remove { engine_id, key } => {
            let (name, path, change) = removal(p, engine_id, key);
            (name, None, server_target(engine_id, &path), change)
        }
        Ask::ApplyProfile { profile, everything_else_off } => {
            let (name, target, change) = profile_plan(p, profile, *everything_else_off);
            (name, None, target, change)
        }
        Ask::Read { tool: ReadTool::EngineContext, id } => (engine_display_name(id), None, PreviewTarget::Read { tool: ReadTool::EngineContext, engine_id: Some(id.clone()) }, Change::Nothing),
        Ask::Read { tool: ReadTool::Reach, id } => {
            (reach_name(p, id), None, PreviewTarget::Read { tool: ReadTool::Reach, engine_id: None }, Change::Nothing)
        }
        // Filing refuses an Undo of an Undo.
        Ask::Undo { .. } => unknown(SwitchFailure::NotUndoable.code()),
        Ask::InstallSkill { .. } => install_card(p, ask),
    }
}

/// Write an approved install into the global store: the staged bytes, re-hashed. The receipt's id, or the code it stopped at.
/// An Update (`update_of`) replaces the folder of the install it names, through the swap (`skill_source::swap`), and only when
/// the person's own command filed it.
fn install_skill(p: &ServerPlaces, found: &Proposal, now_ms: i64) -> Result<Option<String>, String> {
    let Ask::InstallSkill { repo, repo_id, commit, folder, tree_sha, staging, name, files, found_by, update_of } = &found.ask else {
        return Err(NOT_UNDOABLE.into());
    };
    let request = skill_source::install::Request {
        repo,
        repo_id: *repo_id,
        commit,
        folder,
        tree_sha,
        staging,
        name,
        files,
        found_by: found_by.as_deref(),
    };
    match update_of {
        None => skill_source::install::install(&p.skills, &p.data_dir, &request, now_ms).map(|done| done.receipt_id).map_err(|error| error.code().to_string()),
        Some(_) if found.asked_by.as_deref() != Some(PERSON_ASKER) => Err(NOT_UNDOABLE.into()),
        Some(old) => skill_source::swap::update(&p.skills, &p.data_dir, old, &request, now_ms).map(|done| done.receipt_id).map_err(|error| error.code().to_string()),
    }
}

/// The install card, built from the proposal and the staged folder on this disk: no network, so a poll stays fast and a
/// flaky connection cannot read as a changed card. Anything it cannot read says so (`staging_changed`), and is never approved past.
fn install_card(p: &ServerPlaces, ask: &Ask) -> Said {
    let Ask::InstallSkill { repo, commit, staging, name, files, found_by, update_of, .. } = ask else { return unknown(NOT_UNDOABLE) };
    let one_line = |text: &str| clean_text(&text.replace('\n', " ")).trim().to_string();
    let target = PreviewTarget::SkillInstall {
        name: one_line(name),
        repo: one_line(repo),
        commit_short: one_line(&commit.chars().take(12).collect::<String>()),
        engines: agents_reading_shared_dir().iter().map(|c| c.name.to_string()).collect(),
    };
    // An Update names the install it replaces, which must still be the current one; the card is for that folder in the store.
    let replaced = match update_of {
        None => None,
        Some(id) => match skill_source::records::current_records(&skill_source::records::records_dir(&p.data_dir)).into_iter().find(|r| &r.id == id) {
            Some(record) => Some(record),
            None => return (name.clone(), None, target, unavailable(NOT_UNDOABLE)),
        },
    };
    if replaced.is_some() && !fs::symlink_metadata(p.skills.store.join(name)).is_ok_and(|m| m.is_dir()) {
        return (name.clone(), None, target, unavailable("not_in_store"));
    }
    let change = match view::view(&p.data_dir, staging, files) {
        Err(code) => unavailable(code),
        Ok(staged) => Change::InstallSkill {
            file_count: staged.files.len(),
            total_bytes: staged.files.iter().map(|f| f.size).sum(),
            runs_code_count: staged.files.iter().filter(|f| f.runs_code).count(),
            binary_count: staged.files.iter().filter(|f| f.kind == FileKind::Binary).count(),
            flags: install_flags(p, name, &staged, replaced.as_ref().map(|record| (record, files.as_slice()))),
            query: found_by.as_deref().map(one_line),
            files: staged.files,
        },
    };
    (name.clone(), None, target, change)
}

/// How each file of the new folder, and of the record, stands: the new folder's files in their order, then the record's that it lacks.
fn file_changes(record: &skill_source::records::InstallRecord, files: &[skill_source::pin::PinnedFile]) -> Vec<FileChange> {
    let shown = |path: &str| clean_text(&path.replace('\n', " ")).trim().to_string();
    let had: std::collections::HashMap<&str, (&str, &str)> = record.files.iter().map(|f| (f.path.as_str(), (f.blob_sha.as_str(), f.mode.as_str()))).collect();
    let mut changes: Vec<FileChange> = files
        .iter()
        .map(|f| {
            let status = match had.get(f.path.as_str()) {
                None => ChangeStatus::New,
                Some(&(blob, mode)) if blob == f.blob_sha && mode == f.mode => ChangeStatus::Unchanged,
                Some(_) => ChangeStatus::Changed,
            };
            FileChange { path: shown(&f.path), status }
        })
        .collect();
    let mut gone: Vec<&str> = record.files.iter().map(|f| f.path.as_str()).filter(|p| !files.iter().any(|f| f.path == *p)).collect();
    gone.sort_unstable();
    changes.extend(gone.into_iter().map(|path| FileChange { path: shown(path), status: ChangeStatus::Removed }));
    changes
}

/// The lines under the file list: for an Update, which files change and whether the folder in the store was changed by hand; preset
/// `github-*` keys, a `name:` that is not the folder's or is an installed skill's, and how many other skills the folder holds.
fn install_flags(p: &ServerPlaces, folder_name: &str, staged: &StagedView, replaced: Option<(&skill_source::records::InstallRecord, &[skill_source::pin::PinnedFile])>) -> Vec<InstallFlag> {
    let mut flags = Vec::new();
    if let Some((record, files)) = replaced {
        let local_changes = crate::skill_switch::tree::fingerprint(&p.skills.store.join(folder_name)).ok().as_deref() != Some(record.fingerprint.as_str());
        flags.push(InstallFlag::Update { changes: file_changes(record, files), local_changes });
    }
    if !staged.facts.preset_gh_keys.is_empty() {
        flags.push(InstallFlag::PresetKeys { keys: staged.facts.preset_gh_keys.clone() });
    }
    if let Some(name) = &staged.facts.frontmatter_name {
        if name != folder_name {
            flags.push(InstallFlag::NameDiffers { name: name.clone() });
        }
        // An Update's own name is the installed skill's: that is not a collision.
        let own = replaced.is_some() && name == folder_name;
        let taken = !own
            && tools::scanned(p).ok().is_some_and(|(conn, _)| {
                conn.query_row("SELECT count(*) FROM assets WHERE category = 'skill' AND name = ?1", [name], |r| r.get::<_, i64>(0)).unwrap_or(0) > 0
            });
        if taken {
            flags.push(InstallFlag::NameTaken { name: name.clone() });
        }
    }
    let nested = staged.files.iter().filter(|f| f.path != "SKILL.md" && f.path.rsplit('/').next() == Some("SKILL.md")).count();
    if nested > 0 {
        flags.push(InstallFlag::NestedSkills { count: nested });
    }
    flags
}

/// One file of a waiting install, for the card: `Err` is a code (`not_found`, `not_waiting`, `staging_changed`, `binary`).
/// Only a waiting proposal answers, and only for a path the proposal lists, so nothing else on disk is reachable by it.
/// The webview's command; nothing the Agent runs calls it.
pub fn install_file(p: &ServerPlaces, proposal_id: &str, path: &str, full: bool, now_ms: i64) -> Result<FileText, String> {
    let found = load(&p.proposals, proposal_id, now_ms).ok_or("not_found")?;
    let Ask::InstallSkill { staging, files, .. } = &found.ask else { return Err("not_found".into()) };
    if found.status != Status::Waiting {
        return Err("not_waiting".into());
    }
    let file = files.iter().find(|f| f.path == path).ok_or("not_found")?;
    view::read_text(&p.data_dir, staging, file, full).map_err(str::to_string)
}

/// The name, the file and the change of an add that `dry` worked out. A file
/// host shows the lines its file gains; Claude Code, whose command takes the
/// entry on stdin, shows the entry's own lines. The lines hold no value: `dry_add` put each literal's
/// key where its value was. A deleted line that is more than punctuation (a
/// file written on one line) withholds the change, since that line holds
/// whatever the file already held.
fn added(fallback: &str, dry: Result<DryAdd, SwitchFailure>) -> (String, String, Change) {
    let dry = match dry {
        Ok(dry) => dry,
        Err(failure) => return (fallback.to_string(), String::new(), unavailable(failure.code())),
    };
    let path = dry.path.to_string_lossy().into_owned();
    let change = match &dry.texts {
        None => Change::Withheld,
        Some((before, after)) => gained(before, after),
    };
    (dry.name, path, change)
}

fn gained(before: &str, after: &str) -> Change {
    let mut lines = Vec::new();
    for change in TextDiff::from_lines(before, after).iter_all_changes() {
        let line = change.value().trim_end_matches(['\n', '\r']);
        match change.tag() {
            ChangeTag::Equal => {}
            ChangeTag::Insert => lines.push(format!("+ {line}")),
            ChangeTag::Delete if line.chars().all(|c| c.is_ascii_whitespace() || "{}[],".contains(c)) => lines.push(format!("- {line}")),
            ChangeTag::Delete => return Change::Withheld,
        }
    }
    if lines.is_empty() {
        Change::Nothing
    } else {
        Change::Lines { lines }
    }
}

/// A remove's name, file and change. The removed lines may hold a secret, so
/// a file host says only the name and the file.
fn removal(p: &ServerPlaces, engine_id: &str, key: &str) -> (String, String, Change) {
    let fallback = key.split_once(':').map_or("", |(_, name)| name).to_string();
    let path = switch_ops::entry_path(&p.switch, engine_id).map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let context = context_for(&p.switch, engine_id, |_| None);
    let Some(item) = context.items.iter().find(|item| item.key == key) else {
        return (fallback, path, unavailable(SwitchFailure::NotFound.code()));
    };
    if item.read_only.is_some() || key.starts_with(STASH_KEY) {
        return (item.name.clone(), path, unavailable(SwitchFailure::ReadOnly.code()));
    }
    let change = if uses_claude_cli(engine_id) { remove(&item.name) } else { Change::Withheld };
    (item.name.clone(), path, change)
}

/// The Registry's record at an exact version, as an entry. A thread of its own
/// because a preview is built on a thread that may already be in a runtime.
/// `Err` is a refusal's or an error's code.
fn fetch_entry(p: &ServerPlaces, registry_name: &str, version: &str) -> Result<NewServer, String> {
    let (base, name, version) = (p.registry_base.clone(), registry_name.to_string(), version.to_string());
    let unreachable = || official_registry::RegistryError::Unreachable.code().to_string();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| unreachable())?;
        match runtime.block_on(official_registry::entry(&base, &name, &version)) {
            Ok(Ok(server)) => Ok(server),
            Ok(Err(refusal)) => Err(refusal.code().to_string()),
            Err(error) => Err(error.code().to_string()),
        }
    })
    .join()
    .unwrap_or_else(|_| Err(unreachable()))
}

/// `forward` for an Undo's card. An add or remove is described from what was
/// stored and where its file is, with no re-read of the source and no network.
fn stored(p: &ServerPlaces, ask: &Ask) -> Said {
    let (engine_id, name) = match ask {
        Ask::Add { engine_id, from_key } => (engine_id, from_key.split_once(':').map_or("", |(_, name)| name).to_string()),
        Ask::Remove { engine_id, key } => (engine_id, key.split_once(':').map_or("", |(_, name)| name).to_string()),
        Ask::AddFromRegistry { engine_id, registry_name, .. } => (engine_id, official_registry::suggested_name(registry_name)),
        _ => return forward(p, ask),
    };
    let path = switch_ops::entry_path(&p.switch, engine_id).map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    (name, None, server_target(engine_id, &path), Change::Nothing)
}

fn profile_target(profile: &str, change_count: usize, skipped_count: usize) -> PreviewTarget {
    PreviewTarget::Profile { profile: public_name(profile), change_count, skipped_count }
}

/// A profile's name, target and change: one line per switch it would make,
/// `<engine> · <server> · on|off`. Only names, never a config value.
fn profile_plan(p: &ServerPlaces, profile: &str, everything_else_off: bool) -> (String, PreviewTarget, Change) {
    match profiles::preview(&p.switch, &profiles::profiles_dir(&p.data_dir), profile, everything_else_off) {
        Err(error) => (profile.to_string(), profile_target(profile, 0, 0), unavailable(error.code())),
        Ok(plan) => {
            let target = profile_target(profile, plan.change_count, plan.skipped_count);
            let lines: Vec<String> = plan
                .changes
                .iter()
                .map(|c| format!("{} · {} · {}", c.engine_name, public_name(&c.name), if c.enabled { "on" } else { "off" }))
                .collect();
            let change = if lines.is_empty() { Change::Nothing } else { Change::Lines { lines } };
            (profile.to_string(), target, change)
        }
    }
}

/// The Undo of a load: one line per switch the load record says landed.
/// A switch's earlier state is not in the record, so each says `put back`.
fn profile_undo(p: &ServerPlaces, profile: &str, status: &Status) -> Said {
    let landed = match status {
        Status::Applied { receipt_id: Some(receipt), .. } => profiles::landed_of(&profiles::loads_dir(&p.data_dir), receipt),
        _ => None,
    };
    match landed {
        None => (profile.to_string(), None, profile_target(profile, 0, 0), unavailable(SwitchFailure::NotUndoable.code())),
        Some(landed) => {
            let lines: Vec<String> = landed.iter().rev().map(|l| format!("{} · {} · put back", l.engine_name, public_name(&l.name))).collect();
            (profile.to_string(), None, profile_target(profile, lines.len(), 0), Change::Lines { lines })
        }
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
    if let Ask::ApplyProfile { profile, .. } = &undone.ask {
        return profile_undo(p, profile, &undone.status);
    }
    let (mut name, to, mut target, _) = stored(p, &undone.ask);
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
        // A file's lines are not shown (a remove's may hold a secret); `claude`'s reverse is its own command.
        Ask::Add { .. } | Ask::AddFromRegistry { .. } | Ask::Remove { .. } if receipt.starts_with("file:") => Change::Withheld,
        Ask::Add { .. } | Ask::AddFromRegistry { .. } if receipt.starts_with("cmd:") => remove(&name),
        Ask::Remove { .. } if receipt.starts_with("cmd:") => add_json(&name),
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

/// Held from a decision's first read of a proposal to its last save, so two
/// decisions on one proposal run one after the other: the second reads it
/// decided, and writes nothing.
static DECIDING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The engine a proposal switches a server for, following one `Undo { of }`.
/// `None` for a skill, and for a proposal that is not there. A profile load
/// answers `claude-code`: it may bring a kept Claude Code server back on, which
/// only `claude` can do, so the caller builds that engine's CLI.
pub fn engine_of(p: &ServerPlaces, id: &str, now_ms: i64) -> Option<String> {
    let mut ask = load(&p.proposals, id, now_ms)?.ask;
    if let Ask::Undo { of } = ask {
        ask = load(&p.proposals, &of, now_ms)?.ask;
    }
    match ask {
        Ask::Server { engine_id, .. } | Ask::Add { engine_id, .. } | Ask::Remove { engine_id, .. } | Ask::AddFromRegistry { engine_id, .. } => Some(engine_id),
        Ask::ApplyProfile { .. } => Some("claude-code".to_string()),
        _ => None,
    }
}

/// Approve or decline a waiting proposal. An approval runs the same switch
/// the app's own buttons run, with its own checks; an `Undo { of }` takes
/// back `of`'s receipt, and `of` then reads `Undone`.
///
/// `Err` is a code and nothing else: `not_found`, `expired`, `not_waiting`,
/// `not_undoable`, `not_saved` (the decision was made and could not be
/// recorded), or the switch's own code, which is also saved as `Failed`.
/// The proposal handed back carries a server key with the home as `~`.
///
/// `now` is read once, after the lock is taken, so a proposal that expires
/// while it waits behind another decision is refused.
pub async fn decide(
    p: &ServerPlaces,
    cli: &ClaudeCli,
    projects: &[PathBuf],
    id: &str,
    approve: bool,
    now: &(dyn Fn() -> i64 + Sync),
) -> Result<Proposal, String> {
    let _deciding = DECIDING.lock().await;
    let now_ms = now();
    let mut found = load(&p.proposals, id, now_ms).ok_or("not_found")?;
    match found.status {
        Status::Waiting => {}
        Status::Expired => return Err("expired".into()),
        _ => return Err("not_waiting".into()),
    }
    let mut stopped_at = None;
    let ran = match &found.ask {
        _ if !approve => Ok(None),
        Ask::Undo { of } => undo_proposal(p, cli, projects, of, now_ms).await,
        // Approving lets the run read; nothing outside the queue is written.
        Ask::Read { .. } => Ok(None),
        // The person approves what the preview showed: a preset re-saved since writes nothing.
        Ask::ApplyProfile { profile, everything_else_off } if shown_differs(p, &found, profile, *everything_else_off) => {
            Err(SwitchFailure::ChangedSinceRead.code().to_string())
        }
        Ask::ApplyProfile { profile, everything_else_off } => apply_profile(p, cli, profile, *everything_else_off).await.map(|(receipt, stopped)| {
            stopped_at = stopped;
            receipt
        }),
        ask @ (Ask::Add { .. } | Ask::Remove { .. } | Ask::AddFromRegistry { .. }) => match shown_holds(p, &found).await {
            Ok(()) => switch(p, cli, projects, ask).await,
            Err(code) => Err(code),
        },
        // The card is built again from the staged bytes, with no network, and the bytes are hashed again as they are written:
        // the lock is held for disk work only, never across a fetch.
        // An Update replaces the store's folder, so it takes the lock every other writer of the store holds (`gh skill update`, an Undo
        // or a Redo from Recent changes), before it reads the card again and until it has written. A new install adds a name and, as
        // before, does not.
        Ask::InstallSkill { update_of, .. } => {
            let _writes = if update_of.is_some() { Some(skill_source::swap::hold_store_writes().await) } else { None };
            match shown_holds(p, &found).await {
                Ok(()) => install_skill(p, &found, now_ms),
                Err(code) => Err(code),
            }
        }
        ask => switch(p, cli, projects, ask).await,
    };
    found.status = match &ran {
        _ if !approve => Status::Declined,
        Ok(receipt_id) => Status::Applied { receipt_id: receipt_id.clone(), stopped_at },
        Err(code) => Status::Failed { code: code.clone() },
    };
    let settled = settle(p, &found);
    // Decided, whichever way: the bytes staged for this proposal go, and no other proposal's.
    if let Ask::InstallSkill { staging, .. } = &found.ask {
        skill_source::fetch::discard(&p.data_dir, staging);
    }
    ran?;
    settled?;
    Ok(fit_to_leave(found))
}

/// The app's own Undo of an approved proposal, which then reads `Undone`,
/// so a model's later `propose_undo` of it is refused.
///
/// Anything but an applied, non-Undo proposal with a receipt is
/// `not_undoable`. A failure is the switch's code, and the proposal stays
/// `Applied`.
pub async fn undo_approved(
    p: &ServerPlaces,
    cli: &ClaudeCli,
    projects: &[PathBuf],
    id: &str,
    now_ms: i64,
) -> Result<Proposal, String> {
    let _deciding = DECIDING.lock().await;
    let mut found = load(&p.proposals, id, now_ms).ok_or(NOT_UNDOABLE)?;
    let receipt = receipt_of(&found).ok_or(NOT_UNDOABLE)?.to_string();
    let ran = take_back(p, cli, projects, &found.ask, &receipt).await;
    // A failed Undo may still have written.
    invalidate_previews();
    found.status = Status::Undone { receipt_id: ran? };
    settle(p, &found)?;
    Ok(fit_to_leave(found))
}

const NOT_UNDOABLE: &str = "not_undoable";

/// The receipt of an applied proposal that is not itself an Undo.
fn receipt_of(found: &Proposal) -> Option<&str> {
    match (&found.ask, &found.status) {
        (Ask::Undo { .. }, _) => None,
        (_, Status::Applied { receipt_id: Some(receipt), .. }) => Some(receipt),
        _ => None,
    }
}

/// Save the proposal, then forget every preview: whatever was decided may
/// have changed what one says.
fn settle(p: &ServerPlaces, proposal: &Proposal) -> Result<(), String> {
    let saved = save(&p.proposals, proposal);
    invalidate_previews();
    saved.map_err(|_| "not_saved".to_string())
}

/// The record as the webview may see it: a server key with the home as `~`.
fn fit_to_leave(mut proposal: Proposal) -> Proposal {
    match &mut proposal.ask {
        Ask::Server { key, .. } | Ask::Remove { key, .. } => *key = public_key(key),
        Ask::Add { from_key, .. } => *from_key = public_key(from_key),
        // The card carries the files; the record that crosses IPC does not.
        Ask::InstallSkill { files, .. } => files.clear(),
        _ => {}
    }
    proposal
}

/// The switch a forward ask names, as `lib.rs`'s commands run it. Its receipt.
async fn switch(p: &ServerPlaces, cli: &ClaudeCli, projects: &[PathBuf], ask: &Ask) -> Result<Option<String>, String> {
    match ask {
        Ask::Server { engine_id, key, enabled } => {
            switch_ops::set_enabled_for(&p.switch, cli, engine_id, key, *enabled, |k| switch_ops::cached_measure(&p.db_path, k))
                .await
                .map(|reply| reply.receipt_id)
                .map_err(|failure| failure.code().to_string())
        }
        Ask::Skill { key, enabled } => skill_ops::set_enabled_for(&p.skills, projects, key, *enabled)
            .map(|reply| reply.receipt_id)
            .map_err(|failure| failure.code().to_string()),
        Ask::Add { engine_id, from_key } => {
            switch_ops::copy_for(&p.switch, cli, engine_id, from_key, None, |k| switch_ops::cached_measure(&p.db_path, k))
                .await
                .map(|reply| reply.receipt_id)
                .map_err(|failure| failure.code().to_string())
        }
        Ask::Remove { engine_id, key } => {
            switch_ops::remove_for(&p.switch, cli, engine_id, key, |k| switch_ops::cached_measure(&p.db_path, k))
                .await
                .map(|reply| reply.receipt_id)
                .map_err(|failure| failure.code().to_string())
        }
        // The Registry is asked again now: a record that has turned deprecated since the filing is refused.
        Ask::AddFromRegistry { engine_id, registry_name, version } => {
            let server = match official_registry::entry(&p.registry_base, registry_name, version).await {
                Ok(Ok(server)) => server,
                Ok(Err(refusal)) => return Err(refusal.code().to_string()),
                Err(error) => return Err(error.code().to_string()),
            };
            switch_ops::add_for(&p.switch, cli, engine_id, server, |k| switch_ops::cached_measure(&p.db_path, k))
                .await
                .map(|reply| reply.receipt_id)
                .map_err(|failure| failure.code().to_string())
        }
        Ask::ApplyProfile { .. } => Err(NOT_UNDOABLE.into()),
        Ask::Undo { .. } | Ask::Read { .. } => Err(NOT_UNDOABLE.into()),
        // An install is applied by `install_skill`, which `decide` calls itself; it is never switched.
        Ask::InstallSkill { .. } => Err(NOT_UNDOABLE.into()),
    }
}

/// Whether the change Hanger would make now differs from the one a cached
/// preview of this proposal showed. Fails closed: with no cached preview (it
/// was cleared by a save, a decision or a switch, and the next poll has not
/// rebuilt it) nothing the person saw can be vouched for, so it differs.
fn shown_differs(p: &ServerPlaces, found: &Proposal, profile: &str, everything_else_off: bool) -> bool {
    let shown = previews().iter().find(|(seen, _)| seen.id == found.id).map(|(_, built)| built.change.clone());
    shown.is_none_or(|shown| shown != profile_plan(p, profile, everything_else_off).2)
}

/// An add, a remove or an install is applied only as the person saw it. The change is worked
/// out again now (an add's source re-read, the Registry asked again); one the
/// engine's code would refuse is refused with its code, and one that differs
/// from the cached preview, or has no cached preview, is `changed_since_read`.
/// A preview that said `Unavailable` is never approved past.
async fn shown_holds(p: &ServerPlaces, found: &Proposal) -> Result<(), String> {
    let fresh = match &found.ask {
        Ask::Add { engine_id, from_key } => {
            added(from_key.split_once(':').map_or("", |(_, name)| name), switch_ops::dry_copy(&p.switch, engine_id, from_key)).2
        }
        Ask::Remove { engine_id, key } => removal(p, engine_id, key).2,
        // The staged bytes read again, on this disk: a changed file is `staging_changed`, the card differing is `changed_since_read`.
        Ask::InstallSkill { .. } => install_card(p, &found.ask).3,
        Ask::AddFromRegistry { engine_id, registry_name, version } => match official_registry::entry(&p.registry_base, registry_name, version).await {
            Ok(Ok(server)) => added("", switch_ops::dry_add(ENTRY_WRITES, &p.switch, engine_id, &server, &Default::default())).2,
            Ok(Err(refusal)) => unavailable(refusal.code()),
            Err(error) => unavailable(error.code()),
        },
        _ => return Ok(()),
    };
    if let Change::Unavailable { code } = fresh {
        return Err(code);
    }
    let shown = previews().iter().find(|(seen, _)| seen.id == found.id).map(|(_, built)| built.change.clone());
    match shown {
        Some(Change::Unavailable { code }) => Err(code),
        Some(shown) if shown == fresh => Ok(()),
        _ => Err(SwitchFailure::ChangedSinceRead.code().to_string()),
    }
}

/// A profile load, as `lib.rs`'s `load_profile` runs it: the load's id, and
/// the code of the switch it stopped at. A load where nothing landed and one
/// failed is that failure's code.
async fn apply_profile(p: &ServerPlaces, cli: &ClaudeCli, profile: &str, everything_else_off: bool) -> Result<(Option<String>, Option<String>), String> {
    let dir = profiles::profiles_dir(&p.data_dir);
    let loads = profiles::loads_dir(&p.data_dir);
    let load = profiles::load(&p.switch, cli, &dir, &loads, profile, everything_else_off, |k| switch_ops::cached_measure(&p.db_path, k))
        .await
        .map_err(|error| error.code().to_string())?;
    let stopped = load.failed.map(|f| f.code);
    match (load.load_id, stopped) {
        (None, Some(code)) => Err(code),
        (load_id, stopped) => Ok((load_id, stopped)),
    }
}

/// The Undo of `ask`'s switch, by its receipt. The Undo's own receipt.
async fn take_back(p: &ServerPlaces, cli: &ClaudeCli, projects: &[PathBuf], ask: &Ask, receipt: &str) -> Result<Option<String>, String> {
    match ask {
        Ask::Server { engine_id, .. } | Ask::Add { engine_id, .. } | Ask::Remove { engine_id, .. } | Ask::AddFromRegistry { engine_id, .. } => {
            switch_ops::undo_for(&p.switch, cli, engine_id, receipt, |k| switch_ops::cached_measure(&p.db_path, k))
                .await
                .map(|reply| reply.receipt_id)
                .map_err(|failure| failure.code().to_string())
        }
        Ask::Skill { .. } => skill_ops::undo_for(&p.skills, projects, receipt)
            .map(|reply| reply.receipt_id)
            .map_err(|failure| failure.code().to_string()),
        Ask::ApplyProfile { .. } => {
            let loads = profiles::loads_dir(&p.data_dir);
            let undone = profiles::undo_load(&p.switch, cli, &loads, receipt, |k| switch_ops::cached_measure(&p.db_path, k))
                .await
                .map_err(|error| error.code().to_string())?;
            // A load taken back only in part is not taken back: the proposal stays applied.
            undone.failed.map_or(Ok(undone.load_id), |f| Err(f.code))
        }
        // The same lock the vendor Undo of this receipt holds: an install's or an Update's Undo moves folders in the store.
        Ask::InstallSkill { name, .. } => {
            let _writes = skill_source::swap::hold_store_writes().await;
            take_back_install(p, projects, name, receipt)
        }
        Ask::Undo { .. } | Ask::Read { .. } => Err(NOT_UNDOABLE.into()),
    }
}

/// An install's Undo: the folder moves aside into the backups and nothing is deleted. `receipt` is the install's `cmd:<record id>`;
/// the record must be of the skill this proposal names, so a saved proposal cannot aim an Undo at another skill.
fn take_back_install(p: &ServerPlaces, projects: &[PathBuf], name: &str, receipt: &str) -> Result<Option<String>, String> {
    let id = receipt.strip_prefix("cmd:").ok_or(NOT_UNDOABLE)?;
    let record = skill_source::records::load(&skill_source::records::records_dir(&p.data_dir), id).ok_or(NOT_UNDOABLE)?;
    if record.name != name {
        return Err(NOT_UNDOABLE.into());
    }
    match skill_source::undo::undo_install(&p.skills, &p.data_dir, projects, id) {
        // The band's reply carries no facts, so an Update whose folder was already gone says so by its code: the record is marked undone
        // and nothing was taken back, which "Took the update back" would not be true of.
        Ok(undone) if undone.already_gone && undone.update => Err("already_gone".to_string()),
        Ok(_) => Ok(None),
        Err(error) => Err(error.code().to_string()),
    }
}

/// An approved `Undo { of }`: take back `of`'s receipt, and save `of` as
/// `Undone`. The Undo's receipt.
async fn undo_proposal(p: &ServerPlaces, cli: &ClaudeCli, projects: &[PathBuf], of: &str, now_ms: i64) -> Result<Option<String>, String> {
    let mut undone = load(&p.proposals, of, now_ms).ok_or(NOT_UNDOABLE)?;
    let receipt = receipt_of(&undone).ok_or(NOT_UNDOABLE)?.to_string();
    let receipt_id = take_back(p, cli, projects, &undone.ask, &receipt).await?;
    undone.status = Status::Undone { receipt_id: receipt_id.clone() };
    settle(p, &undone)?;
    Ok(receipt_id)
}

#[cfg(test)]
mod read_name_tests {
    use super::path_name as reach_name;

    #[test]
    fn a_reach_read_is_named_for_the_asset_not_its_path() {
        assert_eq!(reach_name("/h/.claude/skills/demo-skill"), "demo-skill");
        assert_eq!(reach_name("/h/.claude/agents/demo-agent.md"), "demo-agent");
        assert_eq!(reach_name("/h/.claude/rules/style.md"), "style.md");
        assert_eq!(reach_name("/h/.claude.json:github"), "github");
        assert_eq!(reach_name("~/.agents/skills/demo"), "demo");
        assert_eq!(reach_name("/h/.agents/skills/a:b/demo"), "demo");
        assert_eq!(reach_name("/h/.agents/skills/demo/SKILL.md"), "demo");
    }
}
