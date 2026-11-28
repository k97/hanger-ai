//! Profiles (the UI says "presets"): a named file under `<app data>/profiles/`
//! that holds which switchable MCP servers are on or off, for every engine
//! Hanger can switch. Names and booleans only, never a launch, an argument or
//! an environment value.
//!
//! `shortcut: load records are never swept; add a 30-day sweep if <data>/profile-loads grows past a few hundred files.`

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::mcp::registry::SWITCHES;
use crate::mcp::switch::context::{EngineContext, ItemState, Measured, ReadOnlyReason};
use crate::mcp::switch::ops::{self, ClaudeCli, SwitchPlaces};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileServer {
    pub engine_id: String,
    pub name: String,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub version: u32,
    pub name: String,
    pub saved_at_ms: i64,
    pub servers: Vec<ProfileServer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileSummary {
    pub name: String,
    pub saved_at_ms: i64,
    pub server_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileError {
    NameRefused,
    AlreadyThere,
    NotFound,
    Unreadable,
    WriteFailed,
}

impl ProfileError {
    pub fn code(self) -> &'static str {
        match self {
            ProfileError::NameRefused => "name_refused",
            ProfileError::AlreadyThere => "already_there",
            ProfileError::NotFound => "not_found",
            ProfileError::Unreadable => "unreadable",
            ProfileError::WriteFailed => "write_failed",
        }
    }
}

/// `<data>/profiles`.
pub fn profiles_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profiles")
}

/// `^[A-Za-z0-9][A-Za-z0-9 ._-]{0,63}$`.
fn name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-'))
}

fn file_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.json"))
}

fn engine_rank(engine_id: &str) -> usize {
    SWITCHES.iter().position(|row| row.host_id == engine_id).unwrap_or(SWITCHES.len())
}

/// The fixed order: engines by their index in `SWITCHES`, any other after them by id, then names by byte.
fn order<'a>(engine_id: &'a str, name: &'a str) -> (usize, &'a str, &'a str) {
    (engine_rank(engine_id), engine_id, name)
}

/// The servers a profile holds: every item of `contexts` that is not
/// project-tier and that Hanger can switch (kept servers included, as off),
/// one per `(engine_id, name)`, the first in context order. Engines come by
/// their index in `SWITCHES`, any other after them by id, then names by byte.
pub fn servers_of(contexts: &[EngineContext]) -> Vec<ProfileServer> {
    let mut servers: Vec<ProfileServer> = Vec::new();
    for context in contexts {
        for item in context.items.iter().filter(|item| item.tier != "project" && item.read_only.is_none()) {
            if !servers.iter().any(|s| s.engine_id == context.engine_id && s.name == item.name) {
                servers.push(ProfileServer { engine_id: context.engine_id.clone(), name: item.name.clone(), on: item.state == ItemState::On });
            }
        }
    }
    servers.sort_by(|a, b| order(&a.engine_id, &a.name).cmp(&order(&b.engine_id, &b.name)));
    servers
}

/// Save the machine's switchable servers as `<dir>/<name>.json`.
///
/// A name that differs from a saved one only in case is the same profile
/// whatever the volume does; with `replace` it is written under the spelling
/// already saved, so a case-insensitive volume cannot lose the file.
pub fn save(places: &SwitchPlaces, dir: &Path, name: &str, replace: bool, now_ms: i64) -> Result<ProfileSummary, ProfileError> {
    if !name_ok(name) {
        return Err(ProfileError::NameRefused);
    }
    if !dir.is_absolute() {
        return Err(ProfileError::WriteFailed);
    }
    let name = match list(dir).into_iter().find(|saved| saved.name.eq_ignore_ascii_case(name)) {
        Some(_) if !replace => return Err(ProfileError::AlreadyThere),
        Some(saved) => saved.name,
        None => name.to_string(),
    };

    let servers = servers_of(&ops::contexts_for(places, |_| None));

    let summary = ProfileSummary { name: name.clone(), saved_at_ms: now_ms, server_count: servers.len() };
    let profile = Profile { version: 1, name: name.clone(), saved_at_ms: now_ms, servers };
    let bytes = serde_json::to_vec_pretty(&profile).map_err(|_| ProfileError::WriteFailed)?;
    write_private(dir, &file_of(dir, &name), &bytes).map_err(|_| ProfileError::WriteFailed)?;
    Ok(summary)
}

/// A 0600 temp file in `dir`, renamed over `target`; the temp file does not outlive a failure.
fn write_private(dir: &Path, target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let temp = dir.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut file| file.write_all(bytes).and_then(|_| file.sync_all()))
        .and_then(|_| fs::rename(&temp, target));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// Every saved profile that parses, by name. A file that does not parse, or
/// is not `<valid name>.json`, is skipped.
pub fn list(dir: &Path) -> Vec<ProfileSummary> {
    if !dir.is_absolute() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<ProfileSummary> = entries
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let name = file.strip_suffix(".json").filter(|n| name_ok(n))?;
            let profile = read(dir, name).ok()?;
            Some(ProfileSummary { name: name.to_string(), saved_at_ms: profile.saved_at_ms, server_count: profile.servers.len() })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn read(dir: &Path, name: &str) -> Result<Profile, ProfileError> {
    if !name_ok(name) {
        return Err(ProfileError::NameRefused);
    }
    let text = fs::read_to_string(file_of(dir, name)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ProfileError::NotFound,
        _ => ProfileError::Unreadable,
    })?;
    serde_json::from_str(&text).ok().filter(|profile: &Profile| profile.version == 1).ok_or(ProfileError::Unreadable)
}

pub fn delete(dir: &Path, name: &str) -> Result<(), ProfileError> {
    if !name_ok(name) {
        return Err(ProfileError::NameRefused);
    }
    if !dir.is_absolute() {
        return Err(ProfileError::WriteFailed);
    }
    fs::remove_file(file_of(dir, name)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ProfileError::NotFound,
        _ => ProfileError::WriteFailed,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlannedSwitch {
    pub engine_id: String,
    pub engine_name: String,
    pub key: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SkipReason {
    NotDeclared,
    ReadOnly { reason: ReadOnlyReason },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub engine_id: String,
    pub engine_name: String,
    pub name: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfilePlan {
    pub changes: Vec<PlannedSwitch>,
    pub skipped: Vec<Skipped>,
    pub change_count: usize,
    pub already_count: usize,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Landed {
    pub engine_id: String,
    pub engine_name: String,
    pub name: String,
    pub receipt_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoadFailure {
    pub engine_id: String,
    pub engine_name: String,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileLoad {
    /// "profile-load:<uuid>", or None when nothing landed.
    /// Also None when the record could not be written: `landed` still says what changed.
    pub load_id: Option<String>,
    pub landed: Vec<Landed>,
    pub failed: Option<LoadFailure>,
    pub not_attempted_count: usize,
    pub skipped: Vec<Skipped>,
    pub contexts: Vec<EngineContext>,
    /// `landed.len()`.
    pub landed_count: usize,
    /// `skipped.len()`.
    pub skipped_count: usize,
}

/// `<data>/profile-loads/<uuid>.json`: what one load, or one Undo of a load, changed.
#[derive(Serialize, Deserialize)]
struct LoadRecord {
    id: String,
    at_ms: i64,
    profile: String,
    landed: Vec<Landed>,
}

const LOAD: &str = "profile-load:";

/// `<data>/profile-loads`.
pub fn loads_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profile-loads")
}

/// What loading `profile` over `contexts` would change. Pure.
///
/// Project-tier items are ignored. An entry repeated by `(engine_id, name)`
/// counts once, the first. Each entry reaches every item of its
/// engine with its name: a read-only one is skipped with its reason, one
/// already in the saved state is counted in `already_count`, any other is a
/// change. An entry no item matches is `NotDeclared`. With
/// `everything_else_off`, every other switchable item that is on is switched
/// off; no server is ever added.
pub fn plan(profile: &Profile, contexts: &[EngineContext], everything_else_off: bool) -> ProfilePlan {
    let mut changes: Vec<PlannedSwitch> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let mut already_count = 0;
    let named = |engine_id: &str, name: &str| profile.servers.iter().any(|s| s.engine_id == engine_id && s.name == name);

    for (index, entry) in profile.servers.iter().enumerate() {
        if profile.servers[..index].iter().any(|s| s.engine_id == entry.engine_id && s.name == entry.name) {
            continue;
        }
        let mut declared = false;
        for context in contexts.iter().filter(|c| c.engine_id == entry.engine_id) {
            for item in context.items.iter().filter(|i| i.tier != "project" && i.name == entry.name) {
                declared = true;
                if let Some(reason) = item.read_only {
                    skipped.push(Skipped { engine_id: entry.engine_id.clone(), engine_name: context.engine_name.clone(), name: entry.name.clone(), reason: SkipReason::ReadOnly { reason } });
                } else if (item.state == ItemState::On) == entry.on {
                    already_count += 1;
                } else {
                    changes.push(PlannedSwitch { engine_id: entry.engine_id.clone(), engine_name: context.engine_name.clone(), key: item.key.clone(), name: entry.name.clone(), enabled: entry.on });
                }
            }
        }
        if !declared {
            let engine_name = contexts.iter().find(|c| c.engine_id == entry.engine_id).map_or_else(|| crate::mcp::discover::engine_display_name(&entry.engine_id), |c| c.engine_name.clone());
            skipped.push(Skipped { engine_id: entry.engine_id.clone(), engine_name, name: entry.name.clone(), reason: SkipReason::NotDeclared });
        }
    }

    if everything_else_off {
        for context in contexts {
            let rest = context.items.iter().filter(|i| i.tier != "project" && i.read_only.is_none() && i.state == ItemState::On && !named(&context.engine_id, &i.name));
            for item in rest {
                changes.push(PlannedSwitch { engine_id: context.engine_id.clone(), engine_name: context.engine_name.clone(), key: item.key.clone(), name: item.name.clone(), enabled: false });
            }
        }
    }

    changes.sort_by(|a, b| (order(&a.engine_id, &a.name), &a.key).cmp(&(order(&b.engine_id, &b.name), &b.key)));
    skipped.sort_by(|a, b| order(&a.engine_id, &a.name).cmp(&order(&b.engine_id, &b.name)));
    ProfilePlan { change_count: changes.len(), already_count, skipped_count: skipped.len(), changes, skipped }
}

/// What loading the saved profile `name` would change on this machine now.
pub fn preview(places: &SwitchPlaces, dir: &Path, name: &str, everything_else_off: bool) -> Result<ProfilePlan, ProfileError> {
    let profile = read(dir, name)?;
    Ok(plan(&profile, &ops::contexts_for(places, |_| None), everything_else_off))
}

/// Load the saved profile `name`: plan it again now (a preview is not
/// trusted), then run its changes one at a time through
/// `ops::set_enabled_for`, stopping at the first that fails. What landed is
/// written to a load record in `loads`, so one `undo_load` takes it all back.
/// A failed switch is `failed`, not `Err`.
pub async fn load<P: FnMut(&str) -> Option<Measured>>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    dir: &Path,
    loads: &Path,
    name: &str,
    everything_else_off: bool,
    probe_of: P,
) -> Result<ProfileLoad, ProfileError> {
    let profile = read(dir, name)?;
    let planned = plan(&profile, &ops::contexts_for(places, |_| None), everything_else_off);
    let switches = planned.changes.iter().map(|c| Step { engine_id: &c.engine_id, engine_name: &c.engine_name, name: &c.name, key: &c.key, enabled: Some(c.enabled) });
    Ok(run(places, cli, loads, &profile.name, switches.collect(), planned.skipped, probe_of).await)
}

/// Take back a load, or the Undo of one, by its `load_id`: each landed
/// switch through `ops::undo_for`, last first, stopping at the first that
/// fails. The receipts this makes form a load record of their own, so the
/// Undo can itself be undone.
pub async fn undo_load<P: FnMut(&str) -> Option<Measured>>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    loads: &Path,
    load_id: &str,
    probe_of: P,
) -> Result<ProfileLoad, ProfileError> {
    let record = read_load(loads, load_id).ok_or(ProfileError::NotFound)?;
    let steps = record.landed.iter().rev().map(|l| Step { engine_id: &l.engine_id, engine_name: &l.engine_name, name: &l.name, key: &l.receipt_id, enabled: None });
    Ok(run(places, cli, loads, &record.profile, steps.collect(), Vec::new(), probe_of).await)
}

/// One switch (`enabled` Some, `key` an item key) or one Undo (`enabled` None, `key` a receipt id).
struct Step<'a> {
    engine_id: &'a str,
    engine_name: &'a str,
    name: &'a str,
    key: &'a str,
    enabled: Option<bool>,
}

async fn run<P: FnMut(&str) -> Option<Measured>>(
    places: &SwitchPlaces,
    cli: &ClaudeCli,
    loads: &Path,
    profile: &str,
    steps: Vec<Step<'_>>,
    skipped: Vec<Skipped>,
    probe_of: P,
) -> ProfileLoad {
    let mut landed: Vec<Landed> = Vec::new();
    let mut failed = None;
    let mut not_attempted_count = 0;
    for (index, step) in steps.iter().enumerate() {
        let reply = match step.enabled {
            Some(enabled) => ops::set_enabled_for(places, cli, step.engine_id, step.key, enabled, |_| None).await,
            None => ops::undo_for(places, cli, step.engine_id, step.key, |_| None).await,
        };
        match reply {
            Ok(reply) => landed.extend(reply.receipt_id.map(|receipt_id| Landed {
                engine_id: step.engine_id.to_string(),
                engine_name: step.engine_name.to_string(),
                name: step.name.to_string(),
                receipt_id,
            })),
            Err(failure) => {
                failed = Some(LoadFailure { engine_id: step.engine_id.to_string(), engine_name: step.engine_name.to_string(), name: step.name.to_string(), code: failure.code().to_string() });
                not_attempted_count = steps.len() - index - 1;
                break;
            }
        }
    }
    let load_id = if landed.is_empty() { None } else { write_load(loads, profile, &landed) };
    ProfileLoad { load_id, landed_count: landed.len(), skipped_count: skipped.len(), landed, failed, not_attempted_count, skipped, contexts: ops::contexts_for(places, probe_of) }
}

fn write_load(loads: &Path, profile: &str, landed: &[Landed]) -> Option<String> {
    if !loads.is_absolute() {
        return None;
    }
    let uuid = uuid::Uuid::new_v4();
    let at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let record = LoadRecord { id: format!("{LOAD}{uuid}"), at_ms, profile: profile.to_string(), landed: landed.to_vec() };
    let bytes = serde_json::to_vec_pretty(&record).ok()?;
    write_private(loads, &loads.join(format!("{uuid}.json")), &bytes).ok()?;
    Some(record.id)
}

/// What the load `load_id` landed, in the order it landed. `None` for an id that is no record.
pub fn landed_of(loads: &Path, load_id: &str) -> Option<Vec<Landed>> {
    read_load(loads, load_id).map(|record| record.landed)
}

/// The record `load_id` names. Only `profile-load:` and a uuid in its
/// canonical lowercase hyphenated form is looked up; anything else touches no file.
fn read_load(loads: &Path, load_id: &str) -> Option<LoadRecord> {
    let id = load_id.strip_prefix(LOAD)?;
    let uuid = uuid::Uuid::parse_str(id).ok()?;
    if uuid.to_string() != id || !loads.is_absolute() {
        return None;
    }
    let record: LoadRecord = serde_json::from_slice(&fs::read(loads.join(format!("{uuid}.json"))).ok()?).ok()?;
    (record.id == load_id).then_some(record)
}
