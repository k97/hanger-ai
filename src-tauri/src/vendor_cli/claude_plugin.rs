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

use super::gh_skill::valid_repo;
use super::{prepare_receipts, record, run, safe_arg, Cli, VendorFailure, WRITES};
use crate::mcp::switch::apply::ReverseProgram;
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
    let marketplaces = marketplaces_with(claude, timeout).await?;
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

/// The marketplaces `claude plugin marketplace list` reports.
async fn marketplaces_with(claude: &Cli, timeout: Duration) -> Result<Vec<Marketplace>, VendorFailure> {
    let out = run(claude, &["plugin", "marketplace", "list", "--json"], timeout).await?;
    let market_rows: Vec<MarketplaceRow> = serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)?;
    Ok(market_rows
        .into_iter()
        .map(|m| {
            let place = match m.source.as_str() {
                "github" => m.repo,
                "git" => m.url.map(without_userinfo),
                "directory" => m.path,
                _ => None,
            };
            Marketplace { source: place.unwrap_or(m.source), name: m.name }
        })
        .collect())
}

/// `https://user:token@host/x` -> `https://host/x`: a credential must not cross IPC.
fn without_userinfo(url: String) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url };
    let end = rest.find('/').unwrap_or(rest.len());
    match rest[..end].rfind('@') {
        Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
        None => url,
    }
}

// ---- writes ----

const WRITE_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginVerb {
    Install,
    Uninstall,
    Update,
    Enable,
    Disable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PluginChange {
    pub receipt_id: Option<String>,
    pub undoable: bool,
    /// False when nothing changed: an update that found nothing newer, or a
    /// plugin already in the state asked for.
    pub changed: bool,
    pub plugins: Plugins,
}

/// `[A-Za-z0-9_.-]+`, not starting with `-` (it would read as a flag).
fn valid_word(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// `name@marketplace`, each part a [`valid_word`].
fn valid_id(s: &str) -> bool {
    matches!(s.split_once('@'), Some((a, b)) if valid_word(a) && valid_word(b))
}

/// What `marketplace add` takes: `owner/repo`, or an `https://` URL.
fn valid_source(s: &str) -> bool {
    // An `@` in the authority is userinfo (`user:token@host`): a credential would reach a receipt and Recent changes.
    let no_userinfo = |u: &str| !u["https://".len()..].split('/').next().unwrap_or("").contains('@');
    valid_repo(s) || (s.starts_with("https://") && safe_arg(s) && !s.chars().any(char::is_whitespace) && no_userinfo(s))
}

/// The writes Hanger runs, and so the only reverses it accepts back: `parse`
/// takes an argv only if it is exactly what [`Write::argv`] builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Write {
    Install(String),
    Uninstall(String),
    Update(String),
    Enable(String),
    Disable(String),
    Add(String),
    Remove(String),
}

impl Write {
    fn valid(&self) -> bool {
        match self {
            Write::Install(s) | Write::Uninstall(s) | Write::Update(s) | Write::Enable(s) | Write::Disable(s) => valid_id(s),
            Write::Add(s) => valid_source(s),
            Write::Remove(s) => valid_word(s),
        }
    }

    pub(crate) fn argv(&self) -> Vec<String> {
        let (head, tail): (&[&str], &[&str]) = match self {
            Write::Install(_) => (&["plugin", "install"], &[]),
            Write::Uninstall(_) => (&["plugin", "uninstall"], &["--keep-data"]),
            Write::Update(_) => (&["plugin", "update"], &[]),
            Write::Enable(_) => (&["plugin", "enable"], &[]),
            Write::Disable(_) => (&["plugin", "disable"], &[]),
            Write::Add(_) => (&["plugin", "marketplace", "add"], &[]),
            Write::Remove(_) => (&["plugin", "marketplace", "remove"], &[]),
        };
        let (Write::Install(v) | Write::Uninstall(v) | Write::Update(v) | Write::Enable(v) | Write::Disable(v) | Write::Add(v) | Write::Remove(v)) = self;
        head.iter().copied().chain([v.as_str(), "--scope", "user"]).chain(tail.iter().copied()).chain(["--json"]).map(String::from).collect()
    }

    /// The reverse a person can take back: every write but an update.
    /// Intent: `reverse_args[0] == "mcp"` is not one of these; P3 adds that arm.
    pub(crate) fn parse_reverse(args: &[String]) -> Option<Write> {
        let n = if args.get(1).map(String::as_str) == Some("marketplace") { 3 } else { 2 };
        let value = args.get(n)?.clone();
        let candidate = match args.get(..n)?.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["plugin", "install"] => Write::Install(value),
            ["plugin", "uninstall"] => Write::Uninstall(value),
            ["plugin", "enable"] => Write::Enable(value),
            ["plugin", "disable"] => Write::Disable(value),
            ["plugin", "marketplace", "add"] => Write::Add(value),
            ["plugin", "marketplace", "remove"] => Write::Remove(value),
            _ => return None,
        };
        (candidate.valid() && candidate.argv() == args).then_some(candidate)
    }

    fn timeout(&self) -> Duration {
        match self {
            Write::Install(_) | Write::Update(_) | Write::Add(_) => WRITE_TIMEOUT,
            _ => TIMEOUT,
        }
    }

    /// The receipt's `what`: "claude-code · <verb> · <name>".
    fn what(&self) -> String {
        let (verb, name) = match self {
            Write::Install(v) => ("install", v),
            Write::Uninstall(v) => ("uninstall", v),
            Write::Update(v) => ("update", v),
            Write::Enable(v) => ("enable", v),
            Write::Disable(v) => ("disable", v),
            Write::Add(v) => ("marketplace-add", v),
            Write::Remove(v) => ("marketplace-remove", v),
        };
        format!("claude-code · {verb} · {name}")
    }
}

/// One write's result line. `shownCommand` is how the CLI says it refused
/// to run something without being asked.
#[derive(Deserialize)]
struct Done {
    outcome: String,
    #[serde(rename = "updateOutcome", default)]
    update_outcome: Option<String>,
    #[serde(rename = "shownCommand", default)]
    shown_command: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct ListedId {
    id: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    enabled: bool,
}

async fn listed_ids(claude: &Cli) -> Result<Vec<ListedId>, VendorFailure> {
    let out = run(claude, &["plugin", "list", "--json"], TIMEOUT).await?;
    serde_json::from_str(&out).map_err(|_| VendorFailure::Unparseable)
}

/// Run one write and record its receipt. The caller holds `WRITES`, has
/// validated the value, and has made the receipts folder. The receipt's
/// reverse is the write's mirror, so an Undo that runs through here records
/// the original write as its own reverse.
/// Returns the receipt id, whether it is undoable, and whether anything changed.
pub(crate) async fn apply(claude: &Cli, receipts: &Path, write: &Write) -> Result<(Option<String>, bool, bool), VendorFailure> {
    let (mut reverse, mut known_before, mut what) = (None, Vec::new(), write.what());
    match write {
        Write::Install(id) | Write::Uninstall(id) | Write::Update(id) | Write::Enable(id) | Write::Disable(id) => {
            let rows: Vec<ListedId> = listed_ids(claude).await?.into_iter().filter(|r| &r.id == id).collect();
            if !rows.is_empty() && rows.iter().all(|r| r.scope != "user") {
                return Err(VendorFailure::NotUserScope);
            }
            reverse = match write {
                Write::Install(_) => Some(Write::Uninstall(id.clone())),
                Write::Uninstall(_) => Some(Write::Install(id.clone())),
                Write::Enable(_) => Some(Write::Disable(id.clone())),
                Write::Disable(_) => Some(Write::Enable(id.clone())),
                _ => None,
            };
        }
        Write::Add(_) => known_before = marketplaces_with(claude, TIMEOUT).await?.into_iter().map(|m| m.name).collect(),
        Write::Remove(name) => {
            let suffix = format!("@{name}");
            if listed_ids(claude).await?.iter().any(|r| r.id.ends_with(&suffix)) {
                return Err(VendorFailure::MarketplaceInUse);
            }
            // Only a source `add` would take again can be put back; a directory cannot.
            reverse = marketplaces_with(claude, TIMEOUT)
                .await?
                .into_iter()
                .find(|m| &m.name == name)
                .map(|m| Write::Add(m.source))
                .filter(Write::valid);
        }
    }
    let out = run(claude, &write.argv().iter().map(String::as_str).collect::<Vec<_>>(), write.timeout()).await?;
    let done: Done = serde_json::from_str(out.trim()).map_err(|_| VendorFailure::Unparseable)?;
    if done.outcome != "ok" || done.shown_command.is_some() {
        return Err(VendorFailure::CliRefused);
    }
    if let Write::Add(_) = write {
        // The write has landed: a failed read of the list must not cost its receipt (empty reverse, then the read's code).
        let after = match marketplaces_with(claude, TIMEOUT).await {
            Ok(rows) => rows,
            Err(code) => {
                record(receipts, what, ReverseProgram::Claude, Vec::new());
                return Err(code);
            }
        };
        let fresh: Vec<&String> = after.iter().map(|m| &m.name).filter(|n| !known_before.contains(n)).collect();
        // The list difference is what changed on disk; the result line's own `marketplace` is informational.
        reverse = match fresh[..] {
            [name] => {
                what = format!("claude-code · marketplace-add · {name}");
                Some(Write::Remove(name.clone())).filter(Write::valid)
            }
            _ => None,
        };
    }
    let changed = done.update_outcome.as_deref() != Some("up_to_date");
    if matches!(write, Write::Update(_)) && !changed {
        return Ok((None, false, false));
    }
    let reverse_args = reverse.as_ref().map(Write::argv).unwrap_or_default();
    let undoable = !reverse_args.is_empty();
    let receipt_id = record(receipts, what, ReverseProgram::Claude, reverse_args);
    Ok((receipt_id.clone(), undoable && receipt_id.is_some(), true))
}

async fn write_and_reread(claude: &Cli, home: &Path, receipts: &Path, write: Write) -> Result<PluginChange, VendorFailure> {
    if !write.valid() {
        return Err(VendorFailure::RefusedValue);
    }
    prepare_receipts(receipts)?;
    // The check and the write share one hold of the lock, so a second writer
    // reads the list only after the first one's change has landed. The lock is
    // an in-process mutex: it orders this app's windows, not a second Hanger
    // process. Everything inside is bounded by the read and write timeouts.
    let done = {
        let _write = WRITES.lock().await;
        if already_so(claude, &write).await? { None } else { Some(apply(claude, receipts, &write).await?) }
    };
    let Some((receipt_id, undoable, changed)) = done else { return unchanged(claude, home).await };
    Ok(PluginChange { receipt_id, undoable, changed, plugins: plugins(claude, home).await? })
}

/// Whether a plugin is already in the state the write asks for: nothing to
/// run, and no receipt an Undo could turn against a plugin Hanger never
/// changed. An install of a plugin already at user scope is `AlreadyThere`.
/// The caller holds `WRITES`.
async fn already_so(claude: &Cli, write: &Write) -> Result<bool, VendorFailure> {
    let (Write::Install(id) | Write::Enable(id) | Write::Disable(id)) = write else { return Ok(false) };
    let user_row = listed_ids(claude).await?.into_iter().find(|r| &r.id == id && r.scope == "user");
    match (write, user_row) {
        (Write::Install(_), Some(_)) => Err(VendorFailure::AlreadyThere),
        (Write::Enable(_), Some(r)) => Ok(r.enabled),
        (Write::Disable(_), Some(r)) => Ok(!r.enabled),
        _ => Ok(false),
    }
}

/// Install, update, enable, disable or uninstall one user-scope plugin. An
/// id listed only at another scope is `NotUserScope`.
pub async fn change_plugin(claude: &Cli, home: &Path, receipts: &Path, verb: PluginVerb, id: &str) -> Result<PluginChange, VendorFailure> {
    let id = id.to_string();
    let write = match verb {
        PluginVerb::Install => Write::Install(id),
        PluginVerb::Uninstall => Write::Uninstall(id),
        PluginVerb::Update => Write::Update(id),
        PluginVerb::Enable => Write::Enable(id),
        PluginVerb::Disable => Write::Disable(id),
    };
    write_and_reread(claude, home, receipts, write).await
}

async fn unchanged(claude: &Cli, home: &Path) -> Result<PluginChange, VendorFailure> {
    Ok(PluginChange { receipt_id: None, undoable: false, changed: false, plugins: plugins(claude, home).await? })
}

pub async fn add_marketplace(claude: &Cli, home: &Path, receipts: &Path, source: &str) -> Result<PluginChange, VendorFailure> {
    write_and_reread(claude, home, receipts, Write::Add(source.to_string())).await
}

/// `MarketplaceInUse` while any installed plugin's id ends `@<name>`.
pub async fn remove_marketplace(claude: &Cli, home: &Path, receipts: &Path, name: &str) -> Result<PluginChange, VendorFailure> {
    write_and_reread(claude, home, receipts, Write::Remove(name.to_string())).await
}
