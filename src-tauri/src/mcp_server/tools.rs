//! The server's five read tools, as plain functions over `ServerPlaces`.
//!
//! Each returns data and a code, never prose: the strings an engine sees are
//! the handler's (plan, Gate G1). Every tool opens the store read-only and
//! checks `last_scan_ms` before anything else, so nothing is read before a
//! scan has finished; every query runs under `with_read_deadline`. What
//! leaves: names (through `public_name`), kinds, states, counts, Hanger's own
//! reasons, and paths through `sanitise_path`. Never a launch command, an
//! argument, an env name or value, file text, or a parser's message.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::annotations::{asset_annotations_on, AssetAnnotation};
use crate::domain::{AssetCounts, RegistrationKey};
use crate::mcp::switch::context::{EngineContext, Measured};
use crate::mcp::switch::ops::{cached_measure_on, context_for, contexts_for};
use crate::mcp_server::places::ServerPlaces;
use crate::preferences::sanitise_path;
use crate::scanner::{count_assets_on, get_global_agents, Grouping};
use crate::search::search_on;
use crate::store_read::{last_scan_ms, open_read_only, with_read_deadline, StoreUnavailable, READ_DEADLINE};

/// Why a tool did not answer. A code and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    NotScannedYet,
    OtherVersion,
    Busy,
    Unreadable,
    NotFound,
    BadArgument,
    SlowDown,
    Ambiguous,
    ReadOnly,
    AlreadySo,
    QueueFull,
    /// An agent run already has `MAX_WAITING_PER_RUN` proposals waiting.
    WaitingFull,
    NotUndoable,
    NotSaved,
    /// A preset every one of whose entries Hanger skips.
    NoneSwitchable,
    /// A copy source holding a secret in plain text.
    SecretInEntry,
    /// An engine Hanger does not add or remove servers for.
    NoEntryWrite,
    NotExactVersion,
    /// An add the target engine can never take as the source stands: each is the `SwitchFailure` of the same code.
    UrlHasCredentials,
    UrlHasQuery,
    LaunchMismatch,
    RefsUnconfirmed,
    UrlUnconfirmed,
    /// A copy source holding a `${input:...}` reference, which only VS Code resolves.
    InputReference,
    /// An install whose folder name is already in the store, in Hanger's keep or in an install record.
    AlreadyThere,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotScannedYet => "not_scanned_yet",
            Self::OtherVersion => "other_version",
            Self::Busy => "busy",
            Self::Unreadable => "unreadable",
            Self::NotFound => "not_found",
            Self::BadArgument => "bad_argument",
            Self::SlowDown => "slow_down",
            Self::Ambiguous => "ambiguous",
            Self::ReadOnly => "read_only",
            Self::AlreadySo => "already_so",
            Self::QueueFull => "queue_full",
            Self::WaitingFull => "waiting_full",
            Self::NotUndoable => "not_undoable",
            Self::NotSaved => "not_saved",
            Self::SecretInEntry => "secret_in_entry",
            Self::NoEntryWrite => "no_entry_write",
            Self::NotExactVersion => "not_exact_version",
            Self::UrlHasCredentials => "url_has_credentials",
            Self::UrlHasQuery => "url_has_query",
            Self::LaunchMismatch => "launch_mismatch",
            Self::RefsUnconfirmed => "refs_unconfirmed",
            Self::UrlUnconfirmed => "url_unconfirmed",
            Self::InputReference => "input_reference",
            Self::AlreadyThere => "already_there",
            Self::NoneSwitchable => "none_switchable",
        }
    }
}

impl From<StoreUnavailable> for Refusal {
    fn from(e: StoreUnavailable) -> Self {
        match e {
            StoreUnavailable::NotScannedYet => Self::NotScannedYet,
            StoreUnavailable::OtherVersion => Self::OtherVersion,
            StoreUnavailable::Busy => Self::Busy,
            StoreUnavailable::Unreadable => Self::Unreadable,
        }
    }
}

/// A reply and when the scan it reflects finished.
#[derive(Debug, Clone, Serialize)]
pub struct Fresh<T> {
    pub as_of_ms: i64,
    pub result: T,
}

const NAME_CAP: usize = 128;

/// A name fit to leave the process: each control character (newlines
/// included) becomes one space, and anything over 128 characters is cut to
/// 127 and `…`. Names are frontmatter or config text, so untrusted.
pub fn public_name(name: &str) -> String {
    let flat: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if flat.chars().count() <= NAME_CAP {
        return flat;
    }
    let mut cut: String = flat.chars().take(NAME_CAP - 1).collect();
    cut.push('…');
    cut
}

/// `sanitise_path` for anything that is a path; a value that is not one
/// (`"global"`, a `stash:` key) is left as it is.
fn public_path(value: &str) -> String {
    if value.starts_with('/') {
        sanitise_path(value)
    } else {
        value.to_string()
    }
}

/// A path, or a registration key (`config_path:name`, `RegistrationKey::new`),
/// fit to leave: the path through `public_path`, the server name after the
/// first `:` (the split `annotations.rs` makes) through `public_name`.
// shortcut: two names in one config sharing their first 127 characters share one id, and `reach` answers for the first; disambiguate if a real config ever does that.
pub fn public_key(value: &str) -> String {
    match value.split_once(':') {
        Some((path, name)) if path.starts_with('/') => {
            RegistrationKey::new(&public_path(path), &public_name(name)).as_str().to_string()
        }
        _ => public_path(value),
    }
}

/// The store, open read-only, and when its last scan finished.
pub(crate) fn scanned(p: &ServerPlaces) -> Result<(Connection, i64), Refusal> {
    let conn = open_read_only(&p.db_path)?;
    let as_of_ms = with_read_deadline(&conn, READ_DEADLINE, last_scan_ms)?.ok_or(Refusal::NotScannedYet)?;
    Ok((conn, as_of_ms))
}

/// One read under the deadline. The readers' own error text is dropped.
pub(crate) fn read<T, E>(conn: &Connection, f: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, Refusal> {
    Ok(with_read_deadline(conn, READ_DEADLINE, |c| f(c).map_err(|_| StoreUnavailable::Unreadable))?)
}

/// The probe cache, one launch at a time, each lookup under the deadline.
pub(crate) fn measure(conn: &Connection) -> impl FnMut(&str) -> Option<Measured> + '_ {
    move |key| read(conn, |c| Ok::<_, ()>(cached_measure_on(c, key))).ok().flatten()
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectedEngine {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpSummary {
    pub engine_id: String,
    pub engine_name: String,
    pub on_count: usize,
    pub off_count: usize,
    pub measured_on_count: usize,
    pub on_tokens_measured: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Engines {
    /// The engines found on this machine (`scanner::get_global_agents`).
    pub detected: Vec<DetectedEngine>,
    /// Each engine that declares MCP servers. Its own id space, not joined
    /// to `detected`.
    pub mcp: Vec<McpSummary>,
    /// The store's counts, per registration.
    pub totals: AssetCounts,
}

pub fn list_engines(p: &ServerPlaces) -> Result<Fresh<Engines>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    let totals = read(&conn, |c| count_assets_on(c, None, Grouping::PerRegistration))?;
    let detected = get_global_agents()
        .into_iter()
        .map(|a| DetectedEngine { id: a.id, name: public_name(&a.name) })
        .collect();
    let mcp = contexts_for(&p.switch, measure(&conn))
        .into_iter()
        .map(|c| McpSummary {
            engine_id: c.engine_id,
            engine_name: public_name(&c.engine_name),
            on_count: c.on_count,
            off_count: c.off_count,
            measured_on_count: c.measured_on_count,
            on_tokens_measured: c.on_tokens_measured,
        })
        .collect();
    Ok(Fresh { as_of_ms, result: Engines { detected, mcp, totals } })
}

pub fn engine_context(p: &ServerPlaces, engine_id: &str) -> Result<Fresh<EngineContext>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    let mut context = context_for(&p.switch, engine_id, measure(&conn));
    if context.items.is_empty() {
        return Err(Refusal::NotFound);
    }
    context.engine_name = public_name(&context.engine_name);
    for item in &mut context.items {
        item.key = public_key(&item.key);
        item.config_path = public_path(&item.config_path);
        item.name = public_name(&item.name);
    }
    Ok(Fresh { as_of_ms, result: context })
}

#[derive(Debug, Clone, Serialize)]
pub struct FoundAsset {
    pub kind: String,
    pub id: String,
    pub path: String,
    pub name: String,
    pub server: Option<String>,
    pub place: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FoundAssets {
    pub assets: Vec<FoundAsset>,
    pub total: usize,
}

fn found_asset(h: crate::search::SearchHit) -> FoundAsset {
    FoundAsset {
        kind: h.kind,
        id: public_key(&h.id),
        path: public_path(&h.path),
        name: public_name(&h.name),
        server: h.server.as_deref().map(public_name),
        place: public_path(&h.place),
    }
}

pub fn find_assets(p: &ServerPlaces, query: &str, limit: usize) -> Result<Fresh<FoundAssets>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    if !(1..=50).contains(&limit) {
        return Err(Refusal::BadArgument);
    }
    let found = read(&conn, |c| search_on(c, query, limit))?;
    let assets = found.hits.into_iter().map(found_asset).collect();
    Ok(Fresh { as_of_ms, result: FoundAssets { assets, total: found.total } })
}

/// A reply plus what an agent run's scope left out of it.
#[derive(Debug, Clone, Serialize)]
pub struct Scoped<T> {
    #[serde(flatten)]
    pub inner: T,
    pub outside_scope_count: usize,
}

/// `find_assets` for an agent run: only hits whose real id `keep` accepts, with `total` recounted over them.
// shortcut: the search is read at its 50-hit cap, so a query with more than 50 matches counts only the in-scope ones among those 50; page the search if a run ever needs more.
pub fn find_assets_in(p: &ServerPlaces, query: &str, limit: usize, keep: &dyn Fn(&str) -> bool) -> Result<Fresh<Scoped<FoundAssets>>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    if !(1..=50).contains(&limit) {
        return Err(Refusal::BadArgument);
    }
    let found = read(&conn, |c| search_on(c, query, 50))?;
    let seen = found.hits.len();
    let kept: Vec<_> = found.hits.into_iter().filter(|h| keep(&h.id)).collect();
    let outside_scope_count = seen - kept.len();
    let total = kept.len();
    let assets = kept.into_iter().take(limit).map(found_asset).collect();
    Ok(Fresh { as_of_ms, result: Scoped { inner: FoundAssets { assets, total }, outside_scope_count } })
}

#[derive(Debug, Clone, Serialize)]
pub struct ReachEngine {
    pub engine_key: String,
    pub engine_name: String,
    pub reached: bool,
    pub reason: Option<String>,
    pub via_root: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Beyond {
    pub kind: String,
    pub count: i64,
    pub using_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reach {
    pub asset_path: String,
    pub mechanism: String,
    pub engines: Vec<ReachEngine>,
    pub beyond: Option<Beyond>,
}

/// The annotations `asset_id` names. A path outside the home sanitises to its
/// basename, which many share, so a sanitised id matches only when it kept its folders.
pub(crate) fn named_by<'a>(annotations: &'a [AssetAnnotation], asset_id: &str) -> Vec<&'a AssetAnnotation> {
    let wanted = public_key(asset_id);
    annotations
        .iter()
        .filter(|a| {
            let public = public_key(&a.asset_path);
            a.asset_path == asset_id || (public.starts_with("~/") && public == wanted)
        })
        .collect()
}

/// The real paths `reach` would answer for under `asset_id`: more than one means two assets share the id.
pub(crate) fn reach_targets(p: &ServerPlaces, asset_id: &str) -> Result<Vec<String>, Refusal> {
    let (conn, _) = scanned(p)?;
    let annotations = read(&conn, asset_annotations_on)?;
    Ok(named_by(&annotations, asset_id).into_iter().map(|a| a.asset_path.clone()).collect())
}

pub fn reach(p: &ServerPlaces, asset_id: &str) -> Result<Fresh<Reach>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    let annotations = read(&conn, asset_annotations_on)?;
    let found = named_by(&annotations, asset_id).into_iter().next().ok_or(Refusal::NotFound)?.clone();
    Ok(Fresh {
        as_of_ms,
        result: Reach {
            asset_path: public_key(&found.asset_path),
            mechanism: found.mechanism,
            engines: found
                .reach
                .into_iter()
                .map(|e| ReachEngine {
                    engine_key: e.engine_key,
                    engine_name: public_name(&e.engine_name),
                    reached: e.reached,
                    reason: e.reason,
                    via_root: e.via_root.as_deref().map(public_path),
                })
                .collect(),
            beyond: found.beyond.map(|b| Beyond { kind: b.kind, count: b.count, using_count: b.using_count }),
        },
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub category: String,
    pub name: String,
    pub path: String,
}

/// The field names carry each list's scope (plan, Decision 7).
#[derive(Debug, Clone, Serialize)]
pub struct Findings {
    pub broken_global: Vec<Finding>,
    pub drifted_global: Vec<Finding>,
    pub unparsed: Vec<Finding>,
    pub broken_global_count: usize,
    pub drifted_global_count: usize,
    pub unparsed_count: usize,
}

fn rows(conn: &Connection, sql: &str) -> rusqlite::Result<Vec<(String, String, String)>> {
    let mut stmt = conn.prepare(sql)?;
    let out = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect();
    out
}

pub fn findings(p: &ServerPlaces) -> Result<Fresh<Findings>, Refusal> {
    findings_in(p, &|_| true).map(|f| Fresh { as_of_ms: f.as_of_ms, result: f.result.inner })
}

/// `findings` for an agent run: only the assets whose real path `keep` accepts, each `*_count` recounted over what stays.
pub fn findings_in(p: &ServerPlaces, keep: &dyn Fn(&str) -> bool) -> Result<Fresh<Scoped<Findings>>, Refusal> {
    let (conn, as_of_ms) = scanned(p)?;
    let outside = std::cell::Cell::new(0usize);
    let kept = |path: &str| {
        let inside = keep(path);
        if !inside {
            outside.set(outside.get() + 1);
        }
        inside
    };
    let finding = |(category, name, path): (String, String, String)| Finding {
        category,
        name: public_name(&name),
        path: public_path(&path),
    };
    let unparsed: Vec<Finding> = read(&conn, |c| {
        rows(c, "SELECT category, name, abs_path FROM assets WHERE parse_status = 'failed' AND category != 'agent' ORDER BY abs_path")
    })?
    .into_iter()
    .filter(|(_, _, path)| kept(path))
    .map(finding)
    .collect();
    let named: HashMap<String, (String, String)> = read(&conn, |c| rows(c, "SELECT category, name, abs_path FROM assets"))?
        .into_iter()
        .map(|(category, name, path)| (path, (category, name)))
        .collect();
    let annotations = read(&conn, asset_annotations_on)?;
    let of_mechanism = |word: &str| -> Vec<Finding> {
        annotations
            .iter()
            .filter(|a| a.mechanism == word && kept(&a.asset_path))
            .map(|a| {
                let (category, name) = named.get(&a.asset_path).cloned().unwrap_or_default();
                finding((category, name, a.asset_path.clone()))
            })
            .collect()
    };
    let broken_global = of_mechanism("broken");
    let drifted_global = of_mechanism("drift");
    let inner = Findings {
        broken_global_count: broken_global.len(),
        drifted_global_count: drifted_global.len(),
        unparsed_count: unparsed.len(),
        broken_global,
        drifted_global,
        unparsed,
    };
    Ok(Fresh { as_of_ms, result: Scoped { inner, outside_scope_count: outside.get() } })
}
