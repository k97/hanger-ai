//! A change an engine asked for and the user has not yet decided: one
//! `<uuid>.json` per proposal, 0600 in a 0700 folder. The record holds ids and
//! keys Hanger resolved, never text a client wrote.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::mcp::findings::is_exact_version;
use crate::mcp::registry::ENTRY_WRITES;
use crate::mcp::switch::context::{ContextItem, ItemState, STASH_KEY};
use crate::mcp::switch::ops::{context_for, contexts_for, dry_copy, entry_for_key, entry_row, SwitchFailure};
use crate::mcp_server::places::ServerPlaces;
use crate::profiles;
use crate::mcp_server::tools::{engine_context, measure, public_key, reach, scanned, Fresh, Refusal};
use crate::skill_source::pin::PinnedFile;
use crate::skill_source::records;
use crate::skill_switch::ops::{install_slot, is_store_name, kept_for, switch_info_for, SkillSwitchFailure};

use crate::skill_switch::keep::is_id;

/// A waiting proposal older than this reads `Expired`.
pub const EXPIRES_AFTER_MS: i64 = 600_000;
/// Unexpired waiting proposals the folder may hold (enforced by the filing tool).
pub const MAX_WAITING: usize = 5;
/// `sweep` removes proposals older than this, whatever their status.
pub const FORGET_AFTER_MS: i64 = 86_400_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    /// A UUID v4.
    pub id: String,
    pub at_ms: i64,
    /// An engine id from a fixed table, never client text.
    pub asked_by: Option<String>,
    pub ask: Ask,
    pub status: Status,
}

/// `key` is the resolved key: `skill:<name>` for a skill going off,
/// `kept-skill:<uuid>` for one coming back on. `of` is a proposal id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum Ask {
    Server { engine_id: String, key: String, enabled: bool },
    Skill { key: String, enabled: bool },
    Undo { of: String },
    /// `profile` is a saved profile's name, as `profiles::list` spells it.
    ApplyProfile { profile: String, everything_else_off: bool },
    /// Copy the server `from_key` names (a real key, not a public id) to `engine_id`.
    Add { engine_id: String, from_key: String },
    Remove { engine_id: String, key: String },
    /// `registry_name` and `version` are the Registry's own identifiers; the entry is fetched at approval.
    AddFromRegistry { engine_id: String, registry_name: String, version: String },
    /// A read outside an agent run's scope: `id` is the engine id or the asset path Hanger resolved.
    Read { tool: ReadTool, id: String },
    /// Install one skill folder of a public repository (round 61 answer 5, plan 2026-12-01 4.4). It holds what Hanger
    /// resolved and nothing a stranger wrote: the repository as GitHub confirmed it, the commit Hanger read from its
    /// default branch, the folder's tree and each file's blob hash, the staging folder's name, and the query the
    /// person's own words made. `update_of` is the install record this replaces, set only by the person's own Update
    /// button; an Agent's install never carries one.
    InstallSkill {
        repo: String,
        repo_id: u64,
        commit: String,
        folder: String,
        tree_sha: String,
        /// `<hash>-<uuid>`: the folder under `<data dir>/staging` that holds the verified bytes.
        staging: String,
        /// The store folder's name.
        name: String,
        files: Vec<PinnedFile>,
        found_by: Option<String>,
        update_of: Option<String>,
    },
}

/// The read tools an agent run may ask the person to allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadTool {
    EngineContext,
    Reach,
}

/// Waiting proposals one agent run may hold; the filing note in `strings::AGENT_WAITING_FULL` quotes it.
pub const MAX_WAITING_PER_RUN: usize = 2;

/// `Expired` is derived on read and never written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Waiting,
    Applied {
        receipt_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped_at: Option<String>,
    },
    Undone { receipt_id: Option<String> },
    Declined,
    Expired,
    Failed { code: String },
}

fn file_name(id: &str) -> String {
    format!("{id}.json")
}

/// Writes `<id>.json` through a temp file in `dir` and a rename. Refuses a relative `dir`.
pub fn save(dir: &Path, p: &Proposal) -> io::Result<()> {
    if !dir.is_absolute() || !is_id(&p.id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let temp = dir.join(format!(".{}.tmp", p.id));
    let written = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(&serde_json::to_vec(p).map_err(io::Error::other)?)?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&temp, dir.join(file_name(&p.id))));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

fn read(dir: &Path, id: &str, now_ms: i64) -> Option<Proposal> {
    let mut p: Proposal = serde_json::from_slice(&fs::read(dir.join(file_name(id))).ok()?).ok()?;
    if p.status == Status::Waiting && now_ms - p.at_ms > EXPIRES_AFTER_MS {
        p.status = Status::Expired;
    }
    Some(p)
}

/// `None` unless `id` is a canonical uuid; no filesystem call is made before that.
pub fn load(dir: &Path, id: &str, now_ms: i64) -> Option<Proposal> {
    is_id(id).then(|| read(dir, id, now_ms)).flatten()
}

fn ids(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_string))
        .filter(|stem| is_id(stem))
        .collect()
}

/// Unexpired `Waiting` proposals, oldest first. Skips files that don't parse.
pub fn waiting(dir: &Path, now_ms: i64) -> Vec<Proposal> {
    let mut found: Vec<Proposal> = ids(dir)
        .iter()
        .filter_map(|id| read(dir, id, now_ms))
        .filter(|p| p.status == Status::Waiting)
        .collect();
    found.sort_by_key(|p| p.at_ms);
    found
}

/// Removes proposals older than `FORGET_AFTER_MS`, whatever their status.
pub fn sweep(dir: &Path, now_ms: i64) {
    for id in ids(dir) {
        if read(dir, &id, now_ms).is_some_and(|p| now_ms - p.at_ms > FORGET_AFTER_MS) {
            let _ = fs::remove_file(dir.join(file_name(&id)));
        }
    }
}

/// The engine id for a client's self-reported name, from a table of names
/// that have been measured (research section 3: Claude Code 2.1.332). Any
/// other name is `None`: the name is the client's own word, so it is never
/// recorded as given.
pub fn engine_of_client(name: &str) -> Option<&'static str> {
    [("claude-code", "claude-code")].iter().find(|(n, _)| *n == name).map(|(_, id)| *id)
}

/// The asker recorded on every proposal filed in agent mode. The server sets it from
/// `--agent`, never from the client's own text.
pub const AGENT_ASKER: &str = "hanger-agent";

/// The asker recorded on a proposal the person filed with their own button (an Update). It is Hanger's own constant, set by the
/// command and never taken from a client: an engine's id or the Agent's cannot be this.
pub const PERSON_ASKER: &str = "hanger-person";

#[derive(Debug, Clone, Serialize)]
pub struct Filed {
    pub id: String,
    pub expires_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProposalState {
    pub id: String,
    /// `Status`'s tag.
    pub state: String,
    pub failure_code: Option<String>,
    pub undoable: bool,
}

/// Saves `ask` as a new waiting proposal, unless five already wait.
fn file(p: &ServerPlaces, ask: Ask, asked_by: Option<&str>, as_of_ms: i64, now_ms: i64) -> Result<Fresh<Filed>, Refusal> {
    if waiting(&p.proposals, now_ms).len() >= MAX_WAITING {
        return Err(Refusal::QueueFull);
    }
    let id = uuid::Uuid::new_v4().to_string();
    let proposal = Proposal { id: id.clone(), at_ms: now_ms, asked_by: asked_by.map(str::to_string), ask, status: Status::Waiting };
    save(&p.proposals, &proposal).map_err(|_| Refusal::NotSaved)?;
    Ok(Fresh { as_of_ms, result: Filed { id, expires_at_ms: now_ms + EXPIRES_AFTER_MS } })
}

/// The one item of `engine_id`'s context whose public key is `key`.
fn resolve(p: &ServerPlaces, conn: &rusqlite::Connection, engine_id: &str, key: &str) -> Result<ContextItem, Refusal> {
    let mut matches: Vec<_> =
        context_for(&p.switch, engine_id, measure(conn)).items.into_iter().filter(|i| public_key(&i.key) == key).collect();
    match matches.len() {
        0 => Err(Refusal::NotFound),
        1 => Ok(matches.remove(0)),
        _ => Err(Refusal::Ambiguous),
    }
}

pub fn propose_server(
    p: &ServerPlaces,
    engine_id: &str,
    key: &str,
    enabled: bool,
    asked_by: Option<&'static str>,
    now_ms: i64,
) -> Result<Fresh<Filed>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    let item = resolve(p, &conn, engine_id, key)?;
    if item.read_only.is_some() {
        return Err(Refusal::ReadOnly);
    }
    if (item.state == ItemState::On) == enabled {
        return Err(Refusal::AlreadySo);
    }
    file(p, Ask::Server { engine_id: engine_id.to_string(), key: item.key, enabled }, asked_by, as_of_ms, now_ms)
}

fn writes_entries(engine_id: &str) -> Result<(), Refusal> {
    entry_row(ENTRY_WRITES, engine_id).map(|_| ()).ok_or(Refusal::NoEntryWrite)
}

/// Copy a server of this machine to `engine_id`. `from_key` may name any engine's server.
pub fn propose_add(
    p: &ServerPlaces,
    engine_id: &str,
    from_key: &str,
    asked_by: Option<&'static str>,
    now_ms: i64,
) -> Result<Fresh<Filed>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    writes_entries(engine_id)?;
    // One file can serve two engines, so the same real key may come up twice.
    let mut keys: Vec<String> = contexts_for(&p.switch, measure(&conn))
        .into_iter()
        .flat_map(|c| c.items)
        .filter(|i| public_key(&i.key) == from_key && !i.key.starts_with(STASH_KEY))
        .map(|i| i.key)
        .collect();
    keys.sort();
    keys.dedup();
    let key = match keys.len() {
        0 => return Err(Refusal::NotFound),
        1 => keys.remove(0),
        _ => return Err(Refusal::Ambiguous),
    };
    // Reads the source, runs the secret check, then works the add out against the target as the card will show it:
    // what the target can never take is refused here, with its own code, and files nothing.
    let own = |failure: SwitchFailure| match failure {
        SwitchFailure::SecretInEntry => Some(Refusal::SecretInEntry),
        SwitchFailure::ReadOnly => Some(Refusal::ReadOnly),
        SwitchFailure::UrlHasCredentials => Some(Refusal::UrlHasCredentials),
        SwitchFailure::UrlHasQuery => Some(Refusal::UrlHasQuery),
        SwitchFailure::LaunchMismatch => Some(Refusal::LaunchMismatch),
        SwitchFailure::RefsUnconfirmed => Some(Refusal::RefsUnconfirmed),
        SwitchFailure::UrlUnconfirmed => Some(Refusal::UrlUnconfirmed),
        SwitchFailure::InputReference => Some(Refusal::InputReference),
        _ => None,
    };
    entry_for_key(&p.switch, &key).map_err(|failure| own(failure).unwrap_or(Refusal::NotFound))?;
    if let Some(refusal) = dry_copy(&p.switch, engine_id, &key).err().and_then(own) {
        return Err(refusal);
    }
    file(p, Ask::Add { engine_id: engine_id.to_string(), from_key: key }, asked_by, as_of_ms, now_ms)
}

pub fn propose_remove(
    p: &ServerPlaces,
    engine_id: &str,
    key: &str,
    asked_by: Option<&'static str>,
    now_ms: i64,
) -> Result<Fresh<Filed>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    writes_entries(engine_id)?;
    let item = resolve(p, &conn, engine_id, key)?;
    if item.read_only.is_some() || item.key.starts_with(STASH_KEY) {
        return Err(Refusal::ReadOnly);
    }
    file(p, Ask::Remove { engine_id: engine_id.to_string(), key: item.key }, asked_by, as_of_ms, now_ms)
}

/// The Registry's own spelling: reverse DNS and a path, like `io.github.x/y`.
/// Anything else, a sentence or a URL included, is not a name.
fn is_registry_name(name: &str) -> bool {
    static SHAPE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]*(/[A-Za-z0-9][A-Za-z0-9._-]*)+$").expect("static pattern")
    });
    name.len() <= 200 && SHAPE.is_match(name)
}

/// The Registry's record is fetched at approval, not here: nothing in a filing touches the network.
pub fn propose_registry_add(
    p: &ServerPlaces,
    engine_id: &str,
    registry_name: &str,
    version: &str,
    asked_by: Option<&'static str>,
    now_ms: i64,
) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    if !is_exact_version(version) {
        return Err(Refusal::NotExactVersion);
    }
    // `bad_argument` reads as find_assets' argument line, so a bad name is not found.
    if !is_registry_name(registry_name) {
        return Err(Refusal::NotFound);
    }
    writes_entries(engine_id)?;
    let ask = Ask::AddFromRegistry { engine_id: engine_id.to_string(), registry_name: registry_name.to_string(), version: version.to_string() };
    file(p, ask, asked_by, as_of_ms, now_ms)
}

/// Files nothing unless the read tool's own lookup answers for `id`; the stored id is Hanger's spelling of it.
pub fn propose_read(p: &ServerPlaces, tool: ReadTool, id: &str, asked_by: Option<&'static str>, now_ms: i64) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    let id = match tool {
        ReadTool::EngineContext => engine_context(p, id)?.result.engine_id,
        ReadTool::Reach => reach(p, id)?.result.asset_path,
    };
    file(p, Ask::Read { tool, id }, asked_by, as_of_ms, now_ms)
}

pub fn propose_skill(
    p: &ServerPlaces,
    asset_id: &str,
    enabled: bool,
    asked_by: Option<&'static str>,
    now_ms: i64,
) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    let rest = asset_id.strip_prefix("~/").ok_or(Refusal::NotFound)?;
    if Path::new(rest).components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(Refusal::NotFound);
    }
    // The store's own spelling, one folder deep: the id `find_assets` gave.
    let store = p.skills.store.strip_prefix(&p.home).map_err(|_| Refusal::NotFound)?;
    let name = Path::new(rest).strip_prefix(store).ok().and_then(Path::to_str).filter(|n| is_store_name(n)).ok_or(Refusal::NotFound)?;
    let found = switch_info_for(&p.skills, &p.home.join(rest));
    let key = if !enabled {
        let info = found.ok_or(Refusal::NotFound)?;
        if info.read_only.is_some() {
            return Err(Refusal::ReadOnly);
        }
        info.key
    } else {
        if found.is_some() {
            return Err(Refusal::AlreadySo);
        }
        let kept = kept_for(&p.skills);
        let mut matches = kept.skills.iter().filter(|k| k.name == name && !k.interrupted && !k.back_in_store);
        match (matches.next(), matches.next()) {
            (None, _) => return Err(Refusal::NotFound),
            (Some(k), None) => k.key.clone(),
            _ => return Err(Refusal::Ambiguous),
        }
    };
    file(p, Ask::Skill { key, enabled }, asked_by, as_of_ms, now_ms)
}

pub fn propose_profile(
    p: &ServerPlaces,
    profile: &str,
    everything_else_off: bool,
    asked_by: Option<&'static str>,
    now_ms: i64,
) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    let dir = profiles::profiles_dir(&p.data_dir);
    // Byte for byte: the name is looked up on disk only after `list` has spelled it.
    let name = profiles::list(&dir).into_iter().map(|s| s.name).find(|n| n == profile).ok_or(Refusal::NotFound)?;
    let plan = profiles::preview(&p.switch, &dir, &name, everything_else_off).map_err(|_| Refusal::NotFound)?;
    if plan.change_count == 0 {
        return Err(if plan.skipped_count > 0 && plan.already_count == 0 { Refusal::NoneSwitchable } else { Refusal::AlreadySo });
    }
    file(p, Ask::ApplyProfile { profile: name, everything_else_off }, asked_by, as_of_ms, now_ms)
}

/// Whether `name` is free in the global store: nothing at its path, nothing of that name in Hanger's keep, and no
/// install record of a skill that is not undone. An Agent's install never overwrites (D18).
pub fn install_name_free(p: &ServerPlaces, name: &str) -> Result<(), Refusal> {
    match install_slot(&p.skills, name) {
        Ok(_) => {}
        Err(SkillSwitchFailure::NameRefused) => return Err(Refusal::BadArgument),
        Err(_) => return Err(Refusal::AlreadyThere),
    }
    if records::sources(&records::records_dir(&p.data_dir)).iter().any(|s| s.name == name) {
        return Err(Refusal::AlreadyThere);
    }
    Ok(())
}

/// Files an install the host tool has already pinned and staged. The network happened before this, in the Agent's own
/// process (`agent::host_tools`): nothing in a filing touches it, and no function the MCP child can reach does either.
/// Only an install of a new name: an ask with `update_of`, or any other verb, is refused.
pub fn propose_install(p: &ServerPlaces, ask: Ask, asked_by: Option<&'static str>, now_ms: i64) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    match &ask {
        Ask::InstallSkill { name, update_of: None, .. } => install_name_free(p, name)?,
        _ => return Err(Refusal::BadArgument),
    }
    file(p, ask, asked_by, as_of_ms, now_ms)
}

/// Files an Update the person asked for, pinned and staged by `skill_source::update`. It holds only what Hanger resolved: the ask must
/// name a current install record of this skill (`update_of`), in the repository, repository id and folder that record has. Only the
/// person's command calls it; the Agent's filing path (`propose_install`) refuses `update_of`.
pub fn propose_update(p: &ServerPlaces, ask: Ask, now_ms: i64) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    let Ask::InstallSkill { name, repo, repo_id, folder, update_of: Some(of), .. } = &ask else { return Err(Refusal::BadArgument) };
    let record = records::update_target(&records::records_dir(&p.data_dir), &p.skills.store, name).map_err(|_| Refusal::NotFound)?;
    if &record.id != of || !record.repo.eq_ignore_ascii_case(repo) || record.repo_id != *repo_id || &record.folder != folder {
        return Err(Refusal::BadArgument);
    }
    file(p, ask, Some(PERSON_ASKER), as_of_ms, now_ms)
}

pub fn propose_undo(p: &ServerPlaces, proposal_id: &str, asked_by: Option<&'static str>, now_ms: i64) -> Result<Fresh<Filed>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    let target = load(&p.proposals, proposal_id, now_ms).ok_or(Refusal::NotFound)?;
    match (&target.ask, &target.status) {
        (Ask::Undo { .. }, _) => return Err(Refusal::NotUndoable),
        (_, Status::Applied { receipt_id: Some(_), .. }) => {}
        _ => return Err(Refusal::NotUndoable),
    }
    file(p, Ask::Undo { of: target.id }, asked_by, as_of_ms, now_ms)
}

pub fn get_proposal(p: &ServerPlaces, proposal_id: &str, now_ms: i64) -> Result<Fresh<ProposalState>, Refusal> {
    let (_conn, as_of_ms) = scanned(p)?;
    let found = load(&p.proposals, proposal_id, now_ms).ok_or(Refusal::NotFound)?;
    let undoable = !matches!(found.ask, Ask::Undo { .. }) && matches!(found.status, Status::Applied { receipt_id: Some(_), .. });
    let failure_code = if let Status::Failed { code } = &found.status { Some(code.clone()) } else { None };
    let state = serde_json::to_value(&found.status).ok().and_then(|v| v["state"].as_str().map(str::to_string)).unwrap_or_default();
    Ok(Fresh { as_of_ms, result: ProposalState { id: found.id, state, failure_code, undoable } })
}
