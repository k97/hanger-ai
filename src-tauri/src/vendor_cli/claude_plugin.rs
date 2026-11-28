//! `claude plugin`: the plugins and marketplaces Claude Code has at user
//! scope, with the paths a person would open (a plugin's hooks file, the
//! cache folder). Read side only; Hanger never writes those files.
//!
//! `claude plugin list` itself rewrites `~/.claude.json`, so nothing calls
//! this on scan: the pane reads it when opened. Codes only, and no logging
//! of arguments or output.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{run, Cli, VendorFailure};
use crate::agents::engine_base;

const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plugin {
    pub id: String,
    pub version: String,
    pub enabled: bool,
    pub needs_setup: bool,
    pub hooks_file: Option<String>,
}

/// `source` is where the marketplace lives, which is what a person recognises
/// and what a re-add takes: the repo (`owner/name`) for GitHub, the URL for
/// git, the path for a directory, else the CLI's own type word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marketplace {
    pub name: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plugins {
    pub installed: bool,
    pub plugins: Vec<Plugin>,
    pub count: usize,
    pub marketplaces: Vec<Marketplace>,
    pub marketplace_count: usize,
    pub cache_dir: Option<String>,
}

#[derive(Deserialize)]
struct PluginRow {
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    enabled: bool,
    #[serde(rename = "installPath", default)]
    install_path: Option<String>,
    #[serde(rename = "hasUserConfig", default)]
    has_user_config: bool,
}

#[derive(Deserialize)]
struct MarketplaceRow {
    name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    repo: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

/// No program is `Ok` with `installed: false` and nothing listed; a run that
/// fails or prints something unreadable is `Err`, never an empty list.
pub async fn plugins(claude: &Cli, home: &Path) -> Result<Plugins, VendorFailure> {
    plugins_with(claude, home, TIMEOUT).await
}

#[doc(hidden)]
pub async fn plugins_with(claude: &Cli, home: &Path, timeout: Duration) -> Result<Plugins, VendorFailure> {
    if claude.program.is_none() {
        return Ok(Plugins { installed: false, plugins: Vec::new(), count: 0, marketplaces: Vec::new(), marketplace_count: 0, cache_dir: None });
    }
    let out = run(claude, &["plugin", "list", "--json"], timeout).await?;
    let rows: Vec<PluginRow> = serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)?;
    let out = run(claude, &["plugin", "marketplace", "list", "--json"], timeout).await?;
    let market_rows: Vec<MarketplaceRow> = serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)?;

    let plugins: Vec<Plugin> = rows
        .into_iter()
        // Built-ins ship inside Claude Code; there is nothing to manage.
        .filter(|r| r.scope == "user" && !r.id.ends_with("@builtin"))
        .map(|r| Plugin {
            hooks_file: r
                .install_path
                .map(|p| Path::new(&p).join("hooks/hooks.json"))
                .filter(|f| f.is_file())
                .map(|f| f.to_string_lossy().into_owned()),
            id: r.id,
            version: r.version,
            enabled: r.enabled,
            needs_setup: r.has_user_config,
        })
        .collect();
    let marketplaces: Vec<Marketplace> = market_rows
        .into_iter()
        .map(|m| {
            let place = match m.source.as_str() {
                "github" => m.repo,
                "git" => m.url,
                "directory" => m.path,
                _ => None,
            };
            Marketplace { source: place.unwrap_or(m.source), name: m.name }
        })
        .collect();
    let cache = engine_base(home, ".claude").join("plugins/cache");
    Ok(Plugins {
        installed: true,
        count: plugins.len(),
        marketplace_count: marketplaces.len(),
        plugins,
        marketplaces,
        cache_dir: cache.is_dir().then(|| cache.to_string_lossy().into_owned()),
    })
}
