//! The read side: what one asset's Usage section says. Everything is read from the store and from values handed in,
//! the home folder and the clock included, so a test can use a temp home.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::names::{self, KnownServer};
use super::store::{cleared_ms, counting_from_stored, pref, COUNTING_KEY, FIRST_READ_KEY};
use super::tail::SourceState;
use super::worker::Observed;
use super::{Engine, Kind};
use crate::annotations::AssetAnnotation;
use crate::mcp::registry::{host_by_id, SourceLocation, SOURCES};
use crate::scanner::get_engine_key;

const WINDOW_MS: i64 = 30 * 86_400_000;
/// The engines Hanger reads session files of.
const ENGINES: [Engine; 2] = [Engine::ClaudeCode, Engine::Codex];
/// The key of the host whose servers are Claude.ai connectors (`McpHost::engine_key` of `claude-ai`).
const CONNECTOR_KEY: &str = "claude_ai";
const PLUGIN_DIR: &str = "plugins/marketplaces/";

/// `engines.key` for a recorded engine: the one mapping from `Engine::id()`.
fn key_of(engine: Engine) -> &'static str {
    get_engine_key(engine.id()).unwrap_or(engine.id())
}

/// The engines whose session folders the last sweep read without a refusal. With nothing observed yet, both.
pub fn counted_now(observed: &Observed) -> Vec<Engine> {
    if observed.0.is_empty() {
        return ENGINES.to_vec();
    }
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

/// Skills, typed commands and subagents are counted in Claude Code only; servers in both.
fn counts(engine: Engine, of: Of) -> bool {
    engine == Engine::ClaudeCode || of == Of::Server
}

/// What a call must say to stand for the asset: "One matching rule".
enum Matcher {
    Skill(Vec<String>),
    Subagent(String),
    Server { known: Vec<KnownServer>, at: usize },
}

impl Matcher {
    fn matches(&self, engine: Engine, kind: &str, name: &str, tool: Option<&str>) -> bool {
        match self {
            Matcher::Skill(aliases) => {
                (kind == Kind::Skill.id() || kind == Kind::Typed.id()) && names::skill_match(name, aliases)
            }
            Matcher::Subagent(own) => kind == Kind::Agent.id() && name == own,
            Matcher::Server { known, at } => {
                kind == Kind::Mcp.id()
                    && match engine {
                        Engine::ClaudeCode => names::claude_mcp_servers(name, tool.unwrap_or(""), known),
                        Engine::Codex => names::codex_mcp_servers(name, known),
                    }
                    .contains(at)
            }
        }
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
    let mut loaders = Vec::new();
    for (engine_id, abs_path) in rows {
        if let Some(engine) = engine_id.and_then(|id| engines.get(&id)) {
            loaders.push(engine.clone());
            continue;
        }
        let config = abs_path.split_once(':').map_or(abs_path.as_str(), |(path, _)| path);
        loaders.extend(
            SOURCES
                .iter()
                .filter(|s| s.location == SourceLocation::RepoRelative && config.ends_with(&format!("/{}", s.path)))
                .filter_map(|s| host_by_id(s.host_id))
                .map(|h| (h.engine_key(), h.display_name.to_string())),
        );
    }
    Ok(loaders)
}

struct AssetRow {
    category: String,
    name: String,
    engine_id: Option<i64>,
    root_engine_id: Option<i64>,
    root_kind: String,
}

/// An engine as a line names it: its `engines.key` and its display name.
type Named = (String, String);

/// What `target` is, how a call names it, and which engines load it. `None`: no such asset, or a rule.
fn subject(conn: &Connection, input: &ShowInput, target: &UsageTarget) -> rusqlite::Result<Option<(Of, Matcher, Vec<Named>)>> {
    let engines: HashMap<i64, Named> = conn
        .prepare("SELECT id, key, display_name FROM engines")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    match target {
        UsageTarget::Server { name } => server_subject(conn, input, name, &engines),
        UsageTarget::Asset { path } => asset_subject(conn, input, path, &engines),
    }
}

fn asset_subject(
    conn: &Connection,
    input: &ShowInput,
    path: &str,
    engines: &HashMap<i64, Named>,
) -> rusqlite::Result<Option<(Of, Matcher, Vec<Named>)>> {
    let rows: Vec<AssetRow> = conn
        .prepare(
            "SELECT a.category, a.name, a.engine_id, r.engine_id, r.kind FROM assets a JOIN roots r ON r.id = a.root_id
             WHERE a.abs_path = ?1 ORDER BY a.id",
        )?
        .query_map([path], |r| {
            Ok(AssetRow { category: r.get(0)?, name: r.get(1)?, engine_id: r.get(2)?, root_engine_id: r.get(3)?, root_kind: r.get(4)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let Some(first) = rows.first() else { return Ok(None) };
    let of = match first.category.as_str() {
        "skill" => Of::Skill,
        "subagent" => Of::Subagent,
        // A tool row stands for its server.
        "tool" => return server_subject(conn, input, &first.name, engines),
        _ => return Ok(None),
    };
    let engine = |id: Option<i64>| id.and_then(|id| engines.get(&id)).cloned();
    // "Loaders of a global asset", then the two kinds of project asset.
    let loaders: Vec<Named> = if first.root_kind != "project" {
        let reached = input.annotations.iter().filter(|a| a.asset_path == path).flat_map(|a| &a.reach).filter(|r| r.reached);
        let own = rows.iter().flat_map(|r| [engine(r.engine_id), engine(r.root_engine_id)]).flatten();
        reached.map(|r| (r.engine_key.clone(), r.engine_name.clone())).chain(own).collect()
    } else if Path::new(path).components().any(|c| c.as_os_str() == ".agents") {
        crate::agents::agents_reading_shared_dir()
            .into_iter()
            .filter_map(|c| get_engine_key(c.id).map(|key| (key.to_string(), c.name.to_string())))
            .collect()
    } else {
        rows.iter().filter_map(|r| engine(r.engine_id).or_else(|| engine(r.root_engine_id))).collect()
    };
    let matcher = if of == Of::Skill {
        let links = link_names(conn, input.home)?;
        let own = links.get(Path::new(path)).map_or(&[][..], Vec::as_slice);
        Matcher::Skill(names::skill_aliases(&first.name, Path::new(path), own))
    } else {
        Matcher::Subagent(first.name.clone())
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
    let mut loaders: Vec<Named> = input
        .registrations
        .iter()
        .filter(|r| r.name == server)
        .map(|r| (r.engine_key.clone(), r.engine_name.clone()))
        .collect();
    loaders.extend(project_tool_loaders(conn, server, engines)?);
    Ok(Some((Of::Server, Matcher::Server { known, at }, loaders)))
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

fn tally(conn: &Connection, matcher: &Matcher, since: i64) -> rusqlite::Result<Tally> {
    let mut stmt = conn.prepare("SELECT engine, kind, name, tool, ts, folder, session_ref FROM usage_event WHERE ts >= ?1")?;
    let mut rows = stmt.query(params![since])?;
    let mut t = Tally::default();
    while let Some(r) = rows.next()? {
        let (engine, kind, name, tool): (String, String, String, Option<String>) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let Some(recorded) = ENGINES.into_iter().find(|e| e.id() == engine) else { continue };
        if !matcher.matches(recorded, &kind, &name, tool.as_deref()) {
            continue;
        }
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

/// Whether a subagent file's `skills:` names this skill.
fn preloaded(conn: &Connection, aliases: &[String]) -> rusqlite::Result<bool> {
    Ok(column(conn, "SELECT abs_path FROM assets WHERE category = 'subagent'")?.iter().any(|path| {
        fs::read_to_string(path).is_ok_and(|content| names::preloaded_skills(&content).iter().any(|s| names::skill_match(s, aliases)))
    }))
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
    let callers = callers.map(|e| (key_of(e).to_string(), host_by_id(e.id()).map_or(e.id(), |h| h.display_name).to_string()));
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
        Matcher::Skill(aliases) => preloaded(conn, aliases)?,
        _ => false,
    };
    Ok(Some(AssetUsage::Counted { since_ms, calls, engines: lines, preloaded }))
}
