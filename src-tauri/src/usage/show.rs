//! The read side: what one asset's Usage section says. Everything is read from the store and from values handed in,
//! the home folder and the clock included, so a test can use a temp home.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::names::{self, KnownServer};
use super::store::{cleared_ms, counting_from_stored, pref, COUNTING_KEY, FIRST_READ_KEY};
use super::tail::SourceState;
use super::worker::Observed;
use super::{Engine, Kind};
use crate::annotations::AssetAnnotation;
use crate::domain::RegistrationKey;
use crate::mcp::registry::{host_by_id, SourceLocation, SOURCES};
use crate::scanner::get_engine_key;

const WINDOW_MS: i64 = 30 * 86_400_000;
/// The engines Hanger counts calls of: Claude Code's and Codex's session files, and OpenCode's database.
const ENGINES: [Engine; 3] = [Engine::ClaudeCode, Engine::Codex, Engine::OpenCode];
/// The key of the host whose servers are Claude.ai connectors (`McpHost::engine_key` of `claude-ai`).
const CONNECTOR_KEY: &str = "claude_ai";
const PLUGIN_DIR: &str = "plugins/marketplaces/";

/// `engines.key` for a recorded engine: the one mapping from `Engine::id()`.
fn key_of(engine: Engine) -> &'static str {
    get_engine_key(engine.id()).unwrap_or(engine.id())
}

fn display_name(engine: Engine) -> String {
    host_by_id(engine.id()).map_or(engine.id(), |h| h.display_name).to_string()
}

/// The engines whose session folders the last sweep read without a refusal. With nothing observed (before a launch's
/// first sweep, or after one that failed), none: a folder blocked since the last launch must not read as "No calls".
pub fn counted_now(observed: &Observed) -> Vec<Engine> {
    ENGINES
        .into_iter()
        .filter(|&engine| {
            let mut states = observed.0.iter().filter(|r| r.engine == engine).map(|r| r.state);
            states.clone().any(|s| s == SourceState::Readable)
                && !states.any(|s| matches!(s, SourceState::BlockedByMacos | SourceState::NotReadable))
        })
        .collect()
}

/// One machine registration, with its host as an `engines.key`. Not sent to the webview: it holds a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerRegistration {
    pub name: String,
    pub engine_key: String,
    pub engine_name: String,
    pub config_path: String,
}

pub fn server_registrations(found: &[crate::mcp::discover::Registration]) -> Vec<ServerRegistration> {
    found
        .iter()
        .map(|r| {
            // `discover_machine` yields only `SOURCES` hosts; an unknown one keeps its id rather than being dropped.
            let (engine_key, engine_name) =
                host_by_id(r.host_id).map_or((r.host_id.replace('-', "_"), r.host_id.to_string()), |h| (h.engine_key(), h.display_name.to_string()));
            ServerRegistration { name: r.server.name.clone(), engine_key, engine_name, config_path: r.config_path.clone() }
        })
        .collect()
}

pub struct ShowInput<'a> {
    pub observed: &'a Observed,
    pub annotations: &'a [AssetAnnotation],
    pub registrations: &'a [ServerRegistration],
    pub home: &'a Path,
    pub now_ms: i64,
}

fn column(conn: &Connection, sql: &str) -> rusqlite::Result<Vec<String>> {
    conn.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
}

/// Canonical target to the names of the links that reach it: every link directly inside the folders
/// `skill_switch::links::link_places` searches, and every `links.dest_path` that is a link. One that does not resolve
/// is skipped.
pub fn link_names(conn: &Connection, home: &Path) -> rusqlite::Result<HashMap<PathBuf, Vec<String>>> {
    let projects: Vec<PathBuf> =
        column(conn, "SELECT abs_path FROM roots WHERE kind = 'project'")?.into_iter().map(PathBuf::from).collect();
    let mut links: Vec<PathBuf> = column(conn, "SELECT dest_path FROM links")?.into_iter().map(PathBuf::from).collect();
    for place in crate::skill_switch::links::link_places(home, &home.join(".agents/skills"), &projects) {
        links.extend(fs::read_dir(place).into_iter().flatten().flatten().map(|e| e.path()));
    }
    let mut names: HashMap<PathBuf, Vec<String>> = HashMap::new();
    for link in links {
        let is_link = fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink());
        let (true, Some(name), Ok(target)) = (is_link, link.file_name(), fs::canonicalize(&link)) else { continue };
        let name = name.to_string_lossy().into_owned();
        let held = names.entry(target).or_default();
        if !held.contains(&name) {
            held.push(name);
        }
    }
    Ok(names)
}

/// The deepest repository that holds `folder`. Compared as paths and never resolved: that can raise a macOS prompt.
pub fn repo_of<'a>(folder: &str, repos: &'a [String]) -> Option<&'a str> {
    repos
        .iter()
        .filter(|r| Path::new(folder).starts_with(r))
        .max_by_key(|r| Path::new(r).components().count())
        .map(String::as_str)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UsageTarget {
    Asset { path: String },
    Server { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AssetUsage {
    Off,
    NotReadYet,
    NoCallsHeld { engines: Vec<String> },
    Counted { since_ms: Option<i64>, calls: Option<CallFigures>, engines: Vec<EngineLine>, preloaded: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CallFigures {
    pub total: i64,
    /// Every call not typed as a command.
    pub by_model: i64,
    pub typed: i64,
    pub sessions: i64,
    /// Servers only.
    pub tools_called: Option<i64>,
    pub tool_count: Option<i64>,
    pub last: Option<LastCall>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LastCall {
    pub ts_ms: i64,
    /// The label of the repository the call was made in.
    pub repo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EngineLine {
    pub engine_key: String,
    pub name: String,
    pub calls: Option<i64>,
    pub counts_kind: bool,
    pub since_ms: Option<i64>,
    pub nothing_held: bool,
    pub unread: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Skill,
    Subagent,
    Server,
}

/// Claude Code counts every kind, typed commands included; Codex counts servers; OpenCode skills and subagents.
fn counts(engine: Engine, of: Of) -> bool {
    match engine {
        Engine::ClaudeCode => true,
        Engine::Codex => of == Of::Server,
        Engine::OpenCode => of != Of::Server,
    }
}

/// What a call must say to stand for the asset: "One matching rule".
enum Matcher {
    Skill(Vec<String>),
    /// The stored name, the name the file gives now and the file's stem: each matched exactly.
    Subagent(Vec<String>),
    Server { known: Vec<KnownServer>, at: usize },
}

impl Matcher {
    fn matches(&self, engine: Engine, kind: &str, name: &str, tool: Option<&str>) -> bool {
        match self {
            Matcher::Skill(aliases) => {
                (kind == Kind::Skill.id() || kind == Kind::Typed.id()) && names::skill_match(name, aliases)
            }
            Matcher::Subagent(names) => kind == Kind::Agent.id() && names.iter().any(|n| n == name),
            Matcher::Server { known, at } => server_hits(engine, kind, name, tool, known).contains(at),
        }
    }
}

/// The indexes in `known` of the servers a call by `engine` stands for: an MCP tool call, or a typed MCP prompt
/// (`/mcp__<server>__<prompt>`, recorded as a typed command), which is split the way a tool call is.
fn server_hits(engine: Engine, kind: &str, name: &str, tool: Option<&str>, known: &[KnownServer]) -> Vec<usize> {
    let split = if kind == Kind::Mcp.id() {
        Some((name, tool.unwrap_or("")))
    } else if kind == Kind::Typed.id() {
        name.strip_prefix("mcp__").and_then(|n| n.split_once("__"))
    } else {
        None
    };
    let Some((server, tool)) = split else { return Vec::new() };
    match engine {
        Engine::ClaudeCode => names::claude_mcp_servers(server, tool, known),
        Engine::Codex => names::codex_mcp_servers(server, known),
        Engine::OpenCode => Vec::new(),
    }
}

/// One per distinct name over the registrations and the store's tool rows ("Known server names").
fn known_servers(conn: &Connection, regs: &[ServerRegistration]) -> rusqlite::Result<Vec<KnownServer>> {
    let rows: Vec<(String, String)> = conn
        .prepare("SELECT name, abs_path FROM assets WHERE category = 'tool' AND parse_status = 'ok'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let claude = key_of(Engine::ClaudeCode);
    let mut known: Vec<KnownServer> = Vec::new();
    let found = regs
        .iter()
        .map(|r| (&r.name, r.engine_key == CONNECTOR_KEY, r.engine_key == claude && r.config_path.contains(PLUGIN_DIR)))
        .chain(rows.iter().map(|(name, path)| (name, false, path.contains(PLUGIN_DIR))));
    for (name, connector, plugin) in found {
        match known.iter_mut().find(|k| &k.name == name) {
            Some(k) => {
                k.connector |= connector;
                k.plugin |= plugin;
            }
            None => known.push(KnownServer { name: name.clone(), connector, plugin }),
        }
    }
    Ok(known)
}

/// The engines that load a project tool row ("Loaders of a project tool row").
fn project_tool_loaders(conn: &Connection, server: &str, engines: &HashMap<i64, Named>) -> rusqlite::Result<Vec<Named>> {
    let rows: Vec<(Option<i64>, String)> = conn
        .prepare(
            "SELECT a.engine_id, a.abs_path FROM assets a JOIN roots r ON r.id = a.root_id
             WHERE a.category = 'tool' AND a.name = ?1 AND r.kind = 'project'",
        )?
        .query_map([server], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows.iter().flat_map(|(engine_id, abs_path)| tool_row_loaders(*engine_id, abs_path, engines)).collect())
}

/// One tool row's loaders: its engine, else the hosts that read a repository file of its config file's name.
fn tool_row_loaders(engine_id: Option<i64>, abs_path: &str, engines: &HashMap<i64, Named>) -> Vec<Named> {
    if let Some(engine) = engine_id.and_then(|id| engines.get(&id)) {
        return vec![engine.clone()];
    }
    let config = abs_path.split_once(':').map_or(abs_path, |(path, _)| path);
    SOURCES
        .iter()
        .filter(|s| s.location == SourceLocation::RepoRelative && config.ends_with(&format!("/{}", s.path)))
        .filter_map(|s| host_by_id(s.host_id))
        .map(|h| (h.engine_key(), h.display_name.to_string()))
        .collect()
}

struct AssetRow {
    abs_path: String,
    category: String,
    name: String,
    engine_id: Option<i64>,
    root_engine_id: Option<i64>,
    root_kind: String,
    scope: String,
    parse_status: String,
    first_seen: i64,
}

/// Asset rows with their root, filtered and ordered by `tail`.
fn asset_rows(conn: &Connection, tail: &str, args: impl rusqlite::Params) -> rusqlite::Result<Vec<AssetRow>> {
    conn.prepare(&format!(
        "SELECT a.abs_path, a.category, a.name, a.engine_id, r.engine_id, r.kind, a.scope, a.parse_status, a.first_seen
         FROM assets a JOIN roots r ON r.id = a.root_id {tail}"
    ))?
    .query_map(args, |r| {
        Ok(AssetRow {
            abs_path: r.get(0)?,
            category: r.get(1)?,
            name: r.get(2)?,
            engine_id: r.get(3)?,
            root_engine_id: r.get(4)?,
            root_kind: r.get(5)?,
            scope: r.get(6)?,
            parse_status: r.get(7)?,
            first_seen: r.get(8)?,
        })
    })?
    .collect()
}

/// An engine as a line names it: its `engines.key` and its display name.
type Named = (String, String);

fn engine_names(conn: &Connection) -> rusqlite::Result<HashMap<i64, Named>> {
    conn.prepare("SELECT id, key, display_name FROM engines")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect()
}

/// What `target` is, how a call names it, and which engines load it. `None`: no such asset, or a rule.
fn subject(conn: &Connection, input: &ShowInput, target: &UsageTarget) -> rusqlite::Result<Option<(Of, Matcher, Vec<Named>)>> {
    let engines = engine_names(conn)?;
    match target {
        UsageTarget::Server { name } => server_subject(conn, input, name, &engines),
        UsageTarget::Asset { path } => asset_subject(conn, input, path, &engines),
    }
}

/// The engines that load a skill or subagent, from every row of its path: "Loaders of a global asset", then the
/// two kinds of project asset. A global row a project walk moved under a repository's root gets both: loaders are
/// only ever added.
fn loaders_of(input: &ShowInput, path: &str, rows: &[AssetRow], engines: &HashMap<i64, Named>) -> Vec<Named> {
    let engine = |id: Option<i64>| id.and_then(|id| engines.get(&id)).cloned();
    let under_project = rows[0].root_kind == "project";
    let mut loaders: Vec<Named> = Vec::new();
    if !under_project || rows.iter().any(|r| r.scope == "global") {
        let reached = input.annotations.iter().filter(|a| a.asset_path == path).flat_map(|a| &a.reach).filter(|r| r.reached);
        let own = rows.iter().flat_map(|r| [engine(r.engine_id), engine(r.root_engine_id)]).flatten();
        loaders.extend(reached.map(|r| (r.engine_key.clone(), r.engine_name.clone())).chain(own));
    }
    if under_project {
        if Path::new(path).components().any(|c| c.as_os_str() == ".agents") {
            loaders.extend(
                crate::agents::agents_reading_shared_dir()
                    .into_iter()
                    .filter_map(|c| get_engine_key(c.id).map(|key| (key.to_string(), c.name.to_string()))),
            );
        } else {
            loaders.extend(rows.iter().filter_map(|r| engine(r.engine_id).or_else(|| engine(r.root_engine_id))));
        }
    }
    loaders
}

/// The `name` its file gives now: the stored name is the one first seen, and stays after a rename or a repair.
fn current_name(file: &Path) -> Option<String> {
    fs::read_to_string(file).ok().as_deref().and_then(names::frontmatter_name)
}

/// A skill's matcher: its stored name, its folder's name, its `SKILL.md`'s name now and the names of the links that
/// reach it.
fn skill_matcher(name: &str, path: &str, links: &HashMap<PathBuf, Vec<String>>) -> Matcher {
    // A row stored under a linked folder is looked up by its resolved path too: that can only add aliases.
    let linked = links.get(Path::new(path)).or_else(|| fs::canonicalize(path).ok().and_then(|c| links.get(&c)));
    let mut more: Vec<String> = linked.cloned().unwrap_or_default();
    more.extend(current_name(&Path::new(path).join("SKILL.md")));
    Matcher::Skill(names::skill_aliases(name, Path::new(path), &more))
}

fn subagent_matcher(name: &str, path: &str) -> Matcher {
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned());
    Matcher::Subagent(std::iter::once(name.to_string()).chain(current_name(Path::new(path))).chain(stem).collect())
}

fn asset_subject(
    conn: &Connection,
    input: &ShowInput,
    path: &str,
    engines: &HashMap<i64, Named>,
) -> rusqlite::Result<Option<(Of, Matcher, Vec<Named>)>> {
    let rows = asset_rows(conn, "WHERE a.abs_path = ?1 ORDER BY a.id", [path])?;
    let Some(first) = rows.first() else { return Ok(None) };
    let of = match first.category.as_str() {
        "skill" => Of::Skill,
        "subagent" => Of::Subagent,
        // A tool row stands for its server.
        "tool" => return server_subject(conn, input, &first.name, engines),
        _ => return Ok(None),
    };
    let loaders = loaders_of(input, path, &rows, engines);
    let matcher = match of {
        Of::Skill => skill_matcher(&first.name, path, &link_names(conn, input.home)?),
        _ => subagent_matcher(&first.name, path),
    };
    Ok(Some((of, matcher, loaders)))
}

/// A server exists when a registration or a tool row holds its name. Its loaders are its registrations' hosts and
/// the loaders of its project tool rows.
fn server_subject(
    conn: &Connection,
    input: &ShowInput,
    server: &str,
    engines: &HashMap<i64, Named>,
) -> rusqlite::Result<Option<(Of, Matcher, Vec<Named>)>> {
    let known = known_servers(conn, input.registrations)?;
    let Some(at) = known.iter().position(|k| k.name == server) else { return Ok(None) };
    let loaders = server_loaders(conn, input, server, engines)?;
    Ok(Some((Of::Server, Matcher::Server { known, at }, loaders)))
}

fn server_loaders(conn: &Connection, input: &ShowInput, server: &str, engines: &HashMap<i64, Named>) -> rusqlite::Result<Vec<Named>> {
    let mut loaders: Vec<Named> = input
        .registrations
        .iter()
        .filter(|r| r.name == server)
        .map(|r| (r.engine_key.clone(), r.engine_name.clone()))
        .collect();
    loaders.extend(project_tool_loaders(conn, server, engines)?);
    Ok(loaders)
}

/// An engine's `held_since`: the later of its oldest held call and the Clear; either alone; none without both.
fn held_since(conn: &Connection) -> rusqlite::Result<HashMap<String, i64>> {
    let cleared = cleared_ms(conn)?;
    let oldest: HashMap<String, i64> = conn
        .prepare("SELECT engine, MIN(ts) FROM usage_event GROUP BY engine")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ENGINES
        .into_iter()
        .filter_map(|e| {
            let since = match (oldest.get(e.id()).copied(), cleared) {
                (Some(a), Some(b)) => a.max(b),
                (a, b) => a.or(b)?,
            };
            Some((e.id().to_string(), since))
        })
        .collect())
}

/// The calls in the window that match, tallied.
#[derive(Default)]
struct Tally {
    per_engine: HashMap<String, i64>,
    total: i64,
    typed: i64,
    sessions: HashSet<String>,
    tools: HashSet<String>,
    last: Option<(i64, Option<String>)>,
}

/// A call as "One matching rule" reads it: engine, kind, name and tool.
type CallKey = (String, String, String, Option<String>);

fn tally(conn: &Connection, matcher: &Matcher, since: i64) -> rusqlite::Result<Tally> {
    let mut stmt = conn.prepare("SELECT engine, kind, name, tool, ts, folder, session_ref FROM usage_event WHERE ts >= ?1")?;
    let mut rows = stmt.query(params![since])?;
    let mut t = Tally::default();
    // The window repeats a few distinct calls many times: each is matched once.
    let mut matched: HashMap<CallKey, bool> = HashMap::new();
    while let Some(r) = rows.next()? {
        let key: CallKey = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let hit = match matched.get(&key) {
            Some(&hit) => hit,
            None => {
                let (engine, kind, name, tool) = &key;
                let hit = ENGINES.into_iter().find(|e| e.id() == engine).is_some_and(|e| matcher.matches(e, kind, name, tool.as_deref()));
                matched.insert(key.clone(), hit);
                hit
            }
        };
        if !hit {
            continue;
        }
        let (engine, kind, _, tool) = key;
        let ts: i64 = r.get(4)?;
        *t.per_engine.entry(engine).or_default() += 1;
        t.total += 1;
        t.typed += i64::from(kind == Kind::Typed.id());
        t.sessions.insert(r.get(6)?);
        t.tools.extend(tool);
        if t.last.as_ref().is_none_or(|(at, _)| ts > *at) {
            t.last = Some((ts, r.get(5)?));
        }
    }
    Ok(t)
}

/// Every name a subagent file's `skills:` field preloads.
fn preloads(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    Ok(column(conn, "SELECT abs_path FROM assets WHERE category = 'subagent'")?
        .iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .flat_map(|content| names::preloaded_skills(&content))
        .collect())
}

/// One asset's Usage section. `tool_count` is the server's, from the probe cache. `None`: no such asset, or a rule.
pub fn asset_usage(
    conn: &Connection,
    input: &ShowInput,
    target: &UsageTarget,
    tool_count: Option<usize>,
) -> rusqlite::Result<Option<AssetUsage>> {
    let Some((of, matcher, loaders)) = subject(conn, input, target)? else { return Ok(None) };
    if !counting_from_stored(pref(conn, COUNTING_KEY)?) {
        return Ok(Some(AssetUsage::Off));
    }
    if pref(conn, FIRST_READ_KEY)?.is_none() {
        return Ok(Some(AssetUsage::NotReadYet));
    }
    let window = input.now_ms - WINDOW_MS;
    let t = tally(conn, &matcher, window)?;
    let held = held_since(conn)?;
    let now = counted_now(input.observed);

    // The loaders, then any engine with a matching call; one line per key.
    let mut keyed: Vec<Named> = Vec::new();
    let callers = ENGINES.into_iter().filter(|e| t.per_engine.contains_key(e.id()));
    let callers = callers.map(|e| (key_of(e).to_string(), display_name(e)));
    for (key, name) in loaders.into_iter().chain(callers) {
        if !keyed.iter().any(|(k, _)| *k == key) {
            keyed.push((key, name));
        }
    }

    let mut starts: Vec<Option<i64>> = Vec::new();
    let mut lines: Vec<EngineLine> = keyed
        .into_iter()
        .map(|(engine_key, name)| {
            let engine = ENGINES.into_iter().find(|&e| key_of(e) == engine_key);
            let counts_kind = engine.is_some_and(|e| counts(e, of));
            let read_now = engine.is_some_and(|e| now.contains(&e));
            let live = counts_kind && read_now;
            let since = engine.and_then(|e| held.get(e.id()).copied());
            let calls = engine.and_then(|e| t.per_engine.get(e.id()).copied()).unwrap_or(0);
            let figure = counts_kind && (calls > 0 || (live && since.is_some()));
            starts.push(figure.then(|| since.map_or(window, |s| s.max(window))));
            EngineLine {
                engine_key,
                name,
                calls: figure.then_some(calls),
                counts_kind,
                since_ms: None,
                nothing_held: live && since.is_none(),
                unread: figure && !read_now,
            }
        })
        .collect();

    let since_ms = starts.iter().flatten().min().copied();
    for (line, start) in lines.iter_mut().zip(&starts) {
        line.since_ms = start.filter(|s| Some(*s) > since_ms);
    }
    if since_ms.is_none() && lines.iter().any(|l| l.nothing_held) {
        let engines = lines.into_iter().filter(|l| l.nothing_held).map(|l| l.name).collect();
        return Ok(Some(AssetUsage::NoCallsHeld { engines }));
    }

    let repos: Vec<(String, String)> = conn
        .prepare("SELECT abs_path, label FROM roots WHERE kind = 'project'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let paths: Vec<String> = repos.iter().map(|(p, _)| p.clone()).collect();
    let calls = since_ms.map(|_| CallFigures {
        total: t.total,
        by_model: t.total - t.typed,
        typed: t.typed,
        sessions: t.sessions.len() as i64,
        tools_called: (of == Of::Server).then_some(t.tools.len() as i64),
        tool_count: tool_count.map(|n| n as i64),
        last: t.last.as_ref().map(|(ts_ms, folder)| LastCall {
            ts_ms: *ts_ms,
            repo: folder
                .as_deref()
                .and_then(|f| repo_of(f, &paths))
                .and_then(|p| repos.iter().find(|(path, _)| path == p))
                .map(|(_, label)| label.clone()),
        }),
    });
    let preloaded = match &matcher {
        Matcher::Skill(aliases) => preloads(conn)?.iter().any(|s| names::skill_match(s, aliases)),
        _ => false,
    };
    Ok(Some(AssetUsage::Counted { since_ms, calls, engines: lines, preloaded }))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UnusedAssets {
    Off,
    Pending,
    Blocked,
    ShortHistory { held_since_ms: Option<i64> },
    Ready(UnusedReady),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UnusedReady {
    pub since_ms: i64,
    pub paths: Vec<String>,
    pub server_names: Vec<String>,
    pub registrations: Vec<String>,
    pub figures: UnusedFigures,
    pub tabs: UnusedTabs,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UnusedFigures {
    pub total: i64,
    pub skills: i64,
    pub servers: i64,
    pub registrations: i64,
    pub subagents: i64,
}

/// What the line under the chip says, tab by tab, keyed as `UnusedFigures` is; both MCP views read `servers`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UnusedTabs {
    pub total: UnusedTab,
    pub skills: UnusedTab,
    pub servers: UnusedTab,
    pub subagents: UnusedTab,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UnusedTab {
    pub engines: Vec<String>,
    pub not_shown: NotShown,
    /// The listed rows' loaders Hanger does not count for their kind, and those rows' names. `None`: no such loader.
    pub also: Option<AlsoLoads>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NotShown {
    pub uncounted: i64,
    pub waiting: i64,
    pub newer: i64,
}

/// An asset's date: its file's creation time where macOS gives one, else when Hanger first saw it.
pub fn dated_ms(created: Option<SystemTime>, first_seen_ms: i64) -> i64 {
    created.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(first_seen_ms, |d| d.as_millis() as i64)
}

/// Why an asset that exists, had no call and no preload, is or is not on the list. The first that applies wins.
enum Verdict {
    /// With the display names of its loaders that do not count its kind.
    Listed(Vec<String>),
    Uncounted,
    Unloaded,
    Waiting,
    Newer,
}

/// The global skills, MCP servers and subagents the counted engines never called in 30 days ("What 'unused' rests on").
pub fn unused_assets(conn: &Connection, input: &ShowInput) -> rusqlite::Result<UnusedAssets> {
    if !counting_from_stored(pref(conn, COUNTING_KEY)?) {
        return Ok(UnusedAssets::Off);
    }
    if input.observed.0.is_empty() || pref(conn, FIRST_READ_KEY)?.is_none() {
        return Ok(UnusedAssets::Pending);
    }
    let now = counted_now(input.observed);
    if now.is_empty() {
        let refused = input.observed.0.iter().any(|r| matches!(r.state, SourceState::BlockedByMacos | SourceState::NotReadable));
        return Ok(if refused { UnusedAssets::Blocked } else { UnusedAssets::ShortHistory { held_since_ms: None } });
    }
    let since = input.now_ms - WINDOW_MS;
    let held = held_since(conn)?;
    // Counted now and held 30 days: the only engines whose silence means anything.
    let ready: Vec<Engine> = now.iter().copied().filter(|e| held.get(e.id()).is_some_and(|&s| s <= since)).collect();
    if ready.is_empty() {
        let earliest = now.iter().filter_map(|e| held.get(e.id())).min().copied();
        // An engine read before and blocked now holds older calls: a date here would contradict Details.
        let older_elsewhere =
            ENGINES.iter().filter(|e| !now.contains(e)).filter_map(|e| held.get(e.id())).any(|&s| earliest.is_some_and(|m| s < m));
        return Ok(UnusedAssets::ShortHistory { held_since_ms: earliest.filter(|_| !older_elsewhere) });
    }

    // Listed when every loader that counts the kind is ready and silent (the 2026-12-07 ruling); the others are named.
    let verdict = |of: Of, loaders: &[Named], dated: i64| {
        let mut counting: Vec<Engine> = Vec::new();
        let mut uncounted: Vec<String> = Vec::new();
        for (key, name) in loaders {
            match ENGINES.into_iter().find(|&e| key_of(e) == key).filter(|&e| counts(e, of)) {
                Some(e) => counting.push(e),
                None if !uncounted.contains(name) => uncounted.push(name.clone()),
                None => {}
            }
        }
        if loaders.is_empty() {
            Verdict::Unloaded
        } else if counting.is_empty() {
            Verdict::Uncounted
        } else if counting.iter().any(|e| !ready.contains(e)) {
            Verdict::Waiting
        } else if dated > since {
            Verdict::Newer
        } else {
            Verdict::Listed(uncounted)
        }
    };
    let mut r = UnusedReady { since_ms: since, ..Default::default() };
    let count_not_shown = |v: &Verdict, of: Of, name: &str, tabs: &mut UnusedTabs| {
        let kind = match of {
            Of::Skill => &mut tabs.skills,
            Of::Server => &mut tabs.servers,
            Of::Subagent => &mut tabs.subagents,
        };
        for tab in [&mut tabs.total, kind] {
            match v {
                Verdict::Listed(uncounted) if !uncounted.is_empty() => {
                    let also = tab.also.get_or_insert_with(|| AlsoLoads { engines: Vec::new(), names: Vec::new() });
                    also.names.push(name.to_string());
                    for engine in uncounted {
                        if !also.engines.contains(engine) {
                            also.engines.push(engine.clone());
                        }
                    }
                }
                Verdict::Listed(_) | Verdict::Unloaded => {}
                Verdict::Uncounted => tab.not_shown.uncounted += 1,
                Verdict::Waiting => tab.not_shown.waiting += 1,
                Verdict::Newer => tab.not_shown.newer += 1,
            }
        }
    };

    // Every distinct call in the window, read once: what "One matching rule" is applied to.
    let calls: Vec<(Engine, String, String, Option<String>)> = conn
        .prepare("SELECT DISTINCT engine, kind, name, tool FROM usage_event WHERE ts >= ?1")?
        .query_map([since], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .filter_map(|row| row.map(|(e, k, n, t)| ENGINES.into_iter().find(|x| x.id() == e).map(|e| (e, k, n, t))).transpose())
        .collect::<rusqlite::Result<_>>()?;
    let engines = engine_names(conn)?;
    let links = link_names(conn, input.home)?;
    let preloads = preloads(conn)?;

    let rows = asset_rows(conn, "WHERE a.category IN ('skill', 'subagent') ORDER BY a.abs_path, a.id", [])?;
    for group in rows.chunk_by(|a, b| a.abs_path == b.abs_path) {
        // A failed row is named by its file, which no call can match: the name comes from an ok row, as on the card.
        let Some(first) = group.iter().find(|r| r.scope == "global" && r.parse_status == "ok") else { continue };
        let path = &first.abs_path;
        let (of, file, matcher) = if first.category == "skill" {
            (Of::Skill, Path::new(path).join("SKILL.md"), skill_matcher(&first.name, path, &links))
        } else {
            (Of::Subagent, PathBuf::from(path), subagent_matcher(&first.name, path))
        };
        // Reaping is off, so a row can outlive its file.
        let Some(meta) = fs::metadata(&file).ok().filter(|m| m.is_file()) else { continue };
        if calls.iter().any(|(e, kind, name, tool)| matcher.matches(*e, kind, name, tool.as_deref())) {
            continue;
        }
        if let Matcher::Skill(aliases) = &matcher {
            if preloads.iter().any(|s| names::skill_match(s, aliases)) {
                continue;
            }
        }
        let first_seen = group.iter().map(|r| r.first_seen).min().unwrap_or(first.first_seen);
        let v = verdict(of, &loaders_of(input, path, group, &engines), dated_ms(meta.created().ok(), first_seen));
        if matches!(v, Verdict::Listed(_)) {
            r.paths.push(path.clone());
            if of == Of::Skill {
                r.figures.skills += 1;
            } else {
                r.figures.subagents += 1;
            }
        }
        count_not_shown(&v, of, &first.name, &mut r.tabs);
    }

    let known = known_servers(conn, input.registrations)?;
    let used: HashSet<usize> =
        calls.iter().flat_map(|(e, kind, name, tool)| server_hits(*e, kind, name, tool.as_deref(), &known)).collect();
    let servers: Vec<(String, i64)> = conn
        .prepare(
            "SELECT name, MIN(first_seen) FROM assets WHERE category = 'tool' AND scope = 'global' AND parse_status = 'ok'
             GROUP BY name ORDER BY name",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (name, first_seen) in servers {
        if !input.registrations.iter().any(|reg| reg.name == name) {
            continue;
        }
        if known.iter().position(|k| k.name == name).is_some_and(|i| used.contains(&i)) {
            continue;
        }
        let v = verdict(Of::Server, &server_loaders(conn, input, &name, &engines)?, first_seen);
        count_not_shown(&v, Of::Server, &name, &mut r.tabs);
        if matches!(v, Verdict::Listed(_)) {
            for reg in input.registrations.iter().filter(|reg| reg.name == name) {
                let key = RegistrationKey::new(&reg.config_path, &reg.name).as_str().to_string();
                if !r.registrations.contains(&key) {
                    r.registrations.push(key);
                }
            }
            r.server_names.push(name);
        }
    }

    r.figures.servers = r.server_names.len() as i64;
    r.figures.registrations = r.registrations.len() as i64;
    r.figures.total = r.figures.skills + r.figures.servers + r.figures.subagents;

    // A kind's tab names the ready engines that count it; All, those that count a kind with something listed.
    let counting = |kinds: &[Of]| -> Vec<String> {
        ready.iter().filter(|&&e| kinds.iter().any(|&of| counts(e, of))).map(|&e| display_name(e)).collect()
    };
    let listed: Vec<Of> = [(Of::Skill, r.figures.skills), (Of::Server, r.figures.servers), (Of::Subagent, r.figures.subagents)]
        .into_iter()
        .filter_map(|(of, n)| (n > 0).then_some(of))
        .collect();
    r.tabs.total.engines = counting(&listed);
    r.tabs.skills.engines = counting(&[Of::Skill]);
    r.tabs.servers.engines = counting(&[Of::Server]);
    r.tabs.subagents.engines = counting(&[Of::Subagent]);
    Ok(UnusedAssets::Ready(r))
}

/// A repository card's "Its assets, called here" section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoUsage {
    pub since_ms: i64,
    pub later: Vec<EngineSince>,
    pub nothing_held: Vec<String>,
    /// Engines among the rows' counted loaders and callers that Hanger does not read now (`counted_now`).
    pub unread: Vec<String>,
    pub rows: Vec<RepoRow>,
    pub also: Option<AlsoLoads>,
    /// Another linked repository's path is inside this one's.
    pub nested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EngineSince {
    pub name: String,
    pub since_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoRow {
    pub name: String,
    pub calls: i64,
}

/// Engines Hanger does not count for a row's kind, and the rows they load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlsoLoads {
    pub engines: Vec<String>,
    pub names: Vec<String>,
}

/// One row the card can show, before the cut to four.
struct HereRow {
    name: String,
    calls: i64,
    /// Its loaders Hanger counts for the kind, and the engines of its calls here.
    engines: Vec<Engine>,
    /// Its loaders Hanger does not count for the kind, by display name.
    uncounted: Vec<String>,
}

/// The repository card's section: `root`'s own skills, subagents and servers, and the calls made in it in 30 days.
/// An asset is its own when `repo_of` its file's folder is `root`, whatever its root or scope. `None`: counting is off,
/// the first read is unfinished, or there is no row to show.
pub fn repo_usage(conn: &Connection, input: &ShowInput, root: &str) -> rusqlite::Result<Option<RepoUsage>> {
    if !counting_from_stored(pref(conn, COUNTING_KEY)?) || pref(conn, FIRST_READ_KEY)?.is_none() {
        return Ok(None);
    }
    let repos = column(conn, "SELECT abs_path FROM roots WHERE kind = 'project'")?;
    let ours = |file: &Path| file.parent().is_some_and(|f| repo_of(&f.to_string_lossy(), &repos) == Some(root));
    let window = input.now_ms - WINDOW_MS;
    // The window's distinct calls whose working folder is in this repository and in no repository linked inside it,
    // each with how many times it was made: a call is matched once, not once per time.
    let mut calls: Vec<(Engine, String, String, Option<String>, i64)> = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT engine, kind, name, tool, folder, COUNT(*) FROM usage_event WHERE ts >= ?1 AND folder IS NOT NULL
         GROUP BY engine, kind, name, tool, folder",
    )?;
    let mut rows = stmt.query([window])?;
    while let Some(r) = rows.next()? {
        let (engine, folder): (String, String) = (r.get(0)?, r.get(4)?);
        let Some(engine) = ENGINES.into_iter().find(|e| e.id() == engine) else { continue };
        if repo_of(&folder, &repos) == Some(root) {
            calls.push((engine, r.get(1)?, r.get(2)?, r.get(3)?, r.get(5)?));
        }
    }
    let engines = engine_names(conn)?;
    let now = counted_now(input.observed);
    let held = held_since(conn)?;

    let here_row = |of: Of, name: &str, loaders: &[Named], callers: Vec<(Engine, i64)>| {
        let calls = callers.iter().map(|&(_, n)| n).sum();
        let mut row = HereRow { name: name.to_string(), calls, engines: Vec::new(), uncounted: Vec::new() };
        for (key, display) in loaders {
            match ENGINES.into_iter().find(|&e| key_of(e) == key).filter(|&e| counts(e, of)) {
                Some(e) => row.engines.push(e),
                None => row.uncounted.push(display.clone()),
            }
        }
        let counted = row.engines.clone();
        row.engines.extend(callers.into_iter().map(|(e, _)| e));
        // "No calls" only where every counted loader is read now and one holds history.
        let shown = row.calls > 0
            || (counted.iter().all(|e| now.contains(e)) && counted.iter().any(|e| held.contains_key(e.id())));
        (!counted.is_empty() && shown).then_some(row)
    };
    let mut shown: Vec<HereRow> = Vec::new();

    let links = link_names(conn, input.home)?;
    let assets = asset_rows(conn, "WHERE a.category IN ('skill', 'subagent') ORDER BY a.abs_path, a.id", [])?;
    for group in assets.chunk_by(|a, b| a.abs_path == b.abs_path) {
        let Some(first) = group.iter().find(|r| r.parse_status == "ok") else { continue };
        let path = &first.abs_path;
        let skill = first.category == "skill";
        let file = if skill { Path::new(path).join("SKILL.md") } else { PathBuf::from(path) };
        // Another repository's asset needs no matcher.
        if !ours(&file) || !file.is_file() {
            continue;
        }
        let (of, matcher) =
            if skill { (Of::Skill, skill_matcher(&first.name, path, &links)) } else { (Of::Subagent, subagent_matcher(&first.name, path)) };
        let callers =
            calls.iter().filter(|(e, k, n, t, _)| matcher.matches(*e, k, n, t.as_deref())).map(|c| (c.0, c.4)).collect();
        shown.extend(here_row(of, &first.name, &loaders_of(input, path, group, &engines), callers));
    }

    // A server is one row however many of this repository's files declare it; its loaders are those files' hosts.
    let known = known_servers(conn, input.registrations)?;
    let hits: Vec<Vec<usize>> = calls.iter().map(|(e, k, n, t, _)| server_hits(*e, k, n, t.as_deref(), &known)).collect();
    let tools = asset_rows(conn, "WHERE a.category = 'tool' AND a.parse_status = 'ok' ORDER BY a.name, a.id", [])?;
    for group in tools.chunk_by(|a, b| a.name == b.name) {
        let name = &group[0].name;
        let loaders: Vec<Named> = group
            .iter()
            .filter(|r| {
                let file = r.abs_path.strip_suffix(&format!(":{name}")).unwrap_or(&r.abs_path);
                ours(Path::new(file)) && Path::new(file).is_file()
            })
            .flat_map(|r| tool_row_loaders(r.engine_id, &r.abs_path, &engines))
            .collect();
        // No file of this repository declares it: no loader, so `here_row` shows nothing.
        let Some(at) = known.iter().position(|k| &k.name == name) else { continue };
        let callers = calls.iter().zip(&hits).filter(|(_, h)| h.contains(&at)).map(|(c, _)| (c.0, c.4)).collect();
        shown.extend(here_row(Of::Server, name, &loaders, callers));
    }

    shown.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.name.cmp(&b.name)));
    shown.truncate(4);
    if shown.is_empty() {
        return Ok(None);
    }

    // Dates, over the four rows' counted loaders and the engines of their calls ("Window, per engine").
    let dated: Vec<Engine> = ENGINES.into_iter().filter(|e| shown.iter().any(|r| r.engines.contains(e))).collect();
    let starts: Vec<(Engine, i64)> =
        dated.iter().filter_map(|&e| held.get(e.id()).map(|&s| (e, s.max(window)))).collect();
    let since_ms = starts.iter().map(|&(_, s)| s).min().unwrap_or(window);
    let later = starts.iter().filter(|&&(_, s)| s > since_ms).map(|&(e, s)| EngineSince { name: display_name(e), since_ms: s }).collect();
    let nothing_held =
        dated.iter().filter(|e| now.contains(e) && !held.contains_key(e.id())).map(|&e| display_name(e)).collect();

    let mut also = AlsoLoads { engines: Vec::new(), names: Vec::new() };
    for row in shown.iter().filter(|r| !r.uncounted.is_empty()) {
        also.names.push(row.name.clone());
        for engine in &row.uncounted {
            if !also.engines.contains(engine) {
                also.engines.push(engine.clone());
            }
        }
    }

    Ok(Some(RepoUsage {
        since_ms,
        later,
        nothing_held,
        unread: dated.iter().filter(|e| !now.contains(e)).map(|&e| display_name(e)).collect(),
        rows: shown.into_iter().map(|r| RepoRow { name: r.name, calls: r.calls }).collect(),
        also: (!also.names.is_empty()).then_some(also),
        nested: repos.iter().any(|r| r != root && Path::new(r).starts_with(root)),
    }))
}
