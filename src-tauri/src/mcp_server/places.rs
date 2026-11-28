//! Where Hanger keeps its own files, spelled once for the app and its server.
//!
//! The app asks Tauri for its data directory; the server runs before Tauri
//! starts and has no `AppHandle`, so it spells the macOS path itself from the
//! bundle id. `mcp_server_tests.rs` pins the id against `tauri.conf.json`.

use std::path::{Path, PathBuf};

use crate::mcp::switch::ops::SwitchPlaces;
use crate::skill_switch::ops::SkillPlaces;

/// `tauri.conf.json`'s `identifier`.
pub const BUNDLE_ID: &str = "com.rkarthik.hanger";

/// Hanger's data directory on macOS: `<home>/Library/Application Support/<BUNDLE_ID>`.
pub fn data_dir_for(home: &Path) -> PathBuf {
    home.join("Library").join("Application Support").join(BUNDLE_ID)
}

/// Every place the server reads.
#[derive(Debug, Clone)]
pub struct ServerPlaces {
    pub home: PathBuf,
    /// Hanger's data directory: where `profiles` and `profile-loads` live.
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub switch: SwitchPlaces,
    pub skills: SkillPlaces,
    /// Where change proposals wait for the user (`proposals.rs`).
    pub proposals: PathBuf,
    /// One folder per agent run, holding its scope and the ids it filed (`agent.rs`).
    pub agent_runs: PathBuf,
    /// The official MCP Registry's base URL; tests point it at a local stub.
    pub registry_base: String,
}

/// `<data_dir>/mcp/proposals`.
pub fn proposals_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("mcp").join("proposals")
}

/// The places under `home`, reading system-wide config under `system`. A
/// parameter so that tests never read the real `/Library`.
pub fn server_places_at(home: &Path, system: &Path) -> ServerPlaces {
    server_places_in(home, system, &data_dir_for(home))
}

/// As `server_places_at`, with the data directory given rather than spelled.
pub fn server_places_in(home: &Path, system: &Path, data_dir: &Path) -> ServerPlaces {
    let skills = SkillPlaces::under(home.to_path_buf(), data_dir);
    ServerPlaces {
        home: home.to_path_buf(),
        data_dir: data_dir.to_path_buf(),
        db_path: skills.db_path.clone(),
        switch: SwitchPlaces::under(home.to_path_buf(), system.to_path_buf(), data_dir),
        skills,
        proposals: proposals_dir(data_dir),
        agent_runs: data_dir.join("agent").join("runs"),
        registry_base: crate::mcp::official_registry::REGISTRY_BASE.to_string(),
    }
}

/// The places under `home`, reading system-wide config under `/`.
pub fn server_places(home: &Path) -> ServerPlaces {
    server_places_at(home, Path::new("/"))
}
