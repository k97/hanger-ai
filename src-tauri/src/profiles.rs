//! Profiles (the UI says "presets"): a named file under `<app data>/profiles/`
//! that holds which switchable MCP servers are on or off, for every engine
//! Hanger can switch. Names and booleans only, never a launch, an argument or
//! an environment value.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::mcp::registry::SWITCHES;
use crate::mcp::switch::context::{EngineContext, ItemState};
use crate::mcp::switch::ops::{self, SwitchPlaces};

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
    servers.sort_by(|a, b| (engine_rank(&a.engine_id), &a.engine_id, &a.name).cmp(&(engine_rank(&b.engine_id), &b.engine_id, &b.name)));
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
