//! How an engine's CLI was installed, which Claude Code release channel it
//! follows, and the command that updates it.

use std::path::{Component, Path};

use super::clis::{EngineCli, LatestSource};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InstallMethod {
    Native,
    Npm,
    Bun,
    Homebrew { name: String },
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Latest,
    Stable,
}

/// Classifies the file a terminal would run, after following symlinks.
pub fn install_method(resolved: &Path, home: &Path) -> InstallMethod {
    // A dangling path is classified as given.
    let real = resolved.canonicalize().unwrap_or_else(|_| resolved.to_path_buf());
    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    if real.starts_with(home.join(".local/share/claude")) {
        return InstallMethod::Native;
    }
    // Before node_modules: a Homebrew node formula keeps its package under Cellar.
    let parts: Vec<_> = real.components().filter_map(|c| match c {
        Component::Normal(s) => s.to_str(),
        _ => None,
    }).collect();
    if let Some(i) = parts.iter().position(|p| *p == "Caskroom" || *p == "Cellar") {
        if let Some(name) = parts.get(i + 1) {
            return InstallMethod::Homebrew { name: (*name).to_string() };
        }
    }
    let text = real.to_string_lossy();
    if text.contains("/.bun/install/global/") {
        InstallMethod::Bun
    } else if text.contains("/lib/node_modules/") {
        InstallMethod::Npm
    } else {
        InstallMethod::Other
    }
}

#[derive(serde::Deserialize)]
struct ChannelSetting {
    #[serde(rename = "autoUpdatesChannel")]
    channel: Option<String>,
}

pub fn claude_channel(method: &InstallMethod, user_settings_json: Option<&str>) -> Channel {
    match method {
        InstallMethod::Native => {
            // shortcut: managed settings and project files can also set the channel and are
            // not read; read them if a managed-install user reports a wrong badge.
            let setting = user_settings_json
                .and_then(|s| serde_json::from_str::<ChannelSetting>(s).ok())
                .and_then(|s| s.channel);
            if setting.as_deref() == Some("stable") { Channel::Stable } else { Channel::Latest }
        }
        InstallMethod::Homebrew { name } if !name.ends_with("@latest") => Channel::Stable,
        _ => Channel::Latest,
    }
}

pub fn update_command(cli: &EngineCli, method: &InstallMethod) -> Option<String> {
    if let Some(own) = cli.own_update {
        return Some(own.to_string());
    }
    let pkg = match cli.latest {
        LatestSource::Npm(p) => Some(p),
        LatestSource::None => None,
    };
    match method {
        InstallMethod::Native => (cli.engine_id == "claude-code").then(|| "claude update".to_string()),
        InstallMethod::Npm => pkg.map(|p| format!("npm install -g {p}@latest")),
        InstallMethod::Bun => pkg.map(|p| format!("bun add -g {p}@latest")),
        // shortcut: the latest version comes from npm, which can lead the formula, so this
        // may do nothing until the formula catches up; add a brew source if users report it.
        InstallMethod::Homebrew { name } => Some(format!("brew upgrade {name}")),
        InstallMethod::Other => None,
    }
}
