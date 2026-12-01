//! One reading of every engine CLI: is it installed, which version, how it was
//! installed, whether it is signed in, whether a newer one is published, and
//! whether its settings file opens. Everything comes from running the CLI's
//! own `--version` and sign-in command and from the cached npm answer.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::auth::{auth_text, parse_auth, AuthState};
use super::clis::{EngineCli, LatestSource, ENGINE_CLIS};
use super::install::{claude_channel, install_method, update_command, Channel, InstallMethod};
use super::latest::LatestCache;
use super::resolve::resolve_in;
use super::run::{run_capture_inheriting, run_capture_both_inheriting};
use super::settings::{settings_for, SettingsFile};
use super::version::{is_newer, parse_version};
use crate::agents::{engine_base, AGENT_CONFIGS};

#[derive(Debug, Clone, serde::Serialize)]
pub struct EngineStatus {
    pub engine_id: String,
    pub engine_name: String,
    pub installed: bool,
    pub version: Option<String>,
    /// `None` when not installed.
    pub install_method: Option<InstallMethod>,
    pub channel: Channel,
    pub latest: Option<String>,
    pub checked_at_ms: Option<i64>,
    pub update_available: bool,
    /// `None` whenever `update_available` is false.
    pub update_command: Option<String>,
    pub auth: AuthState,
    pub settings: Vec<SettingsFile>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EngineStatusReply {
    pub engines: Vec<EngineStatus>,
    pub checks_on: bool,
}

/// The installed rows that have an npm package: what the daily check asks about.
pub fn check_targets(path_env: &str) -> Vec<(&'static str, &'static str)> {
    ENGINE_CLIS
        .iter()
        .filter_map(|c| match c.latest {
            LatestSource::Npm(pkg) if resolve_in(c.bin, path_env).is_some() => Some((c.engine_id, pkg)),
            _ => None,
        })
        .collect()
}

/// Every row at once, and within a row the version and sign-in commands at
/// once, so one stuck CLI costs one `timeout`.
pub async fn gather<F: Fn(&str) -> Option<LatestCache>>(
    home: &Path,
    path_env: &str,
    timeout: Duration,
    cache: F,
) -> Vec<EngineStatus> {
    let mut set = tokio::task::JoinSet::new();
    for (i, cli) in ENGINE_CLIS.iter().enumerate() {
        let (home, path_env, cached) = (home.to_path_buf(), path_env.to_string(), cache(cli.engine_id));
        set.spawn(async move { (i, row(cli, &home, &path_env, timeout, cached).await) });
    }
    let mut rows = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(r) => rows.push(r),
            Err(_) => log::warn!("an engine status probe stopped before it answered"),
        }
    }
    // One entry per row, in table order: a probe that died reads as not installed.
    ENGINE_CLIS
        .iter()
        .enumerate()
        .map(|(i, cli)| match rows.iter().position(|(j, _)| *j == i) {
            Some(at) => rows.swap_remove(at).1,
            None => unanswered(cli, home),
        })
        .collect()
}

fn unanswered(cli: &EngineCli, home: &Path) -> EngineStatus {
    EngineStatus {
        engine_id: cli.engine_id.to_string(),
        engine_name: name_of(cli).to_string(),
        installed: false,
        version: None,
        install_method: None,
        channel: Channel::Latest,
        latest: None,
        checked_at_ms: None,
        update_available: false,
        update_command: None,
        auth: AuthState::NotReported,
        settings: settings_for(cli, home),
    }
}

fn name_of(cli: &EngineCli) -> &'static str {
    AGENT_CONFIGS.iter().find(|a| a.id == cli.engine_id).map_or(cli.engine_id, |a| a.name)
}

async fn row(cli: &'static EngineCli, home: &Path, path_env: &str, timeout: Duration, cached: Option<LatestCache>) -> EngineStatus {
    let resolved = resolve_in(cli.bin, path_env);
    let envs = [("PATH", path_env)];
    let (version, auth) = match &resolved {
        Some(bin) => tokio::join!(version_of(bin, &envs, timeout), auth_of(cli, bin, &envs, timeout)),
        None => (None, AuthState::NotReported),
    };
    let method = resolved.as_deref().map(|p| install_method(p, home));
    // `claude_channel` reads Claude Code's `autoUpdatesChannel`; no other row has one.
    let channel = match (&method, cli.engine_id) {
        (Some(m), "claude-code") => {
            let raw = std::fs::read_to_string(engine_base(home, ".claude").join("settings.json")).ok();
            claude_channel(m, raw.as_deref())
        }
        _ => Channel::Latest,
    };
    let latest = cached.as_ref().and_then(|c| match channel {
        Channel::Stable => c.stable.clone(),
        Channel::Latest => c.latest.clone(),
    });
    let update_available = matches!((&latest, &version), (Some(l), Some(v)) if is_newer(l, v) == Some(true));
    let update_command = match (&method, update_available) {
        (Some(m), true) => update_command(cli, m),
        _ => None,
    };
    EngineStatus {
        engine_id: cli.engine_id.to_string(),
        engine_name: name_of(cli).to_string(),
        installed: resolved.is_some(),
        version,
        install_method: method,
        channel,
        latest,
        checked_at_ms: cached.map(|c| c.checked_at_ms),
        update_available,
        update_command,
        auth,
        settings: settings_for(cli, home),
    }
}

async fn version_of(bin: &PathBuf, envs: &[(&str, &str)], timeout: Duration) -> Option<String> {
    let out = run_capture_inheriting(bin, &["--version"], None, envs, timeout).await?;
    out.ok.then(|| parse_version(&out.stdout)).flatten()
}

async fn auth_of(cli: &EngineCli, bin: &PathBuf, envs: &[(&str, &str)], timeout: Duration) -> AuthState {
    let Some((argv, probe)) = cli.auth else { return AuthState::NotReported };
    // A signed-out CLI may say so and exit non-zero, so `ok` is not consulted.
    // Codex prints its status on stderr, so both streams are kept; `auth_text` picks one.
    let out = run_capture_both_inheriting(bin, argv, None, envs, timeout).await;
    parse_auth(probe, out.as_ref().map(|o| auth_text(&o.stdout, &o.stderr)))
}
