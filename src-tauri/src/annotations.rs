//! Per-asset shell annotations: mechanism, engine reach, and the
//! "beyond the store" note (dispatch item 8, rulings 2026-08-15).
//!
//! Everything here is derived at read time — links from the links table
//! judged against the live filesystem through domain::resolve_state, reach
//! from the engine roots' own top-level symlinks exactly as the link map
//! derives it. Nothing is cached and no state column exists to invalidate
//! (CLAUDE.md, Invariants). The note's count is computed here because the
//! frontend renders counts and never computes them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;

use crate::domain::{resolve_state, HydratedLink, LinkState, Mechanism};

#[derive(Debug, Clone, Serialize)]
pub struct EngineReach {
    pub engine_id: i64,
    pub engine_key: String,
    pub engine_name: String,
    pub reached: bool,
    /// The root-level symlink the engine reads through, when reached via one.
    pub via_root: Option<String>,
    /// Where that symlink resolves — the store carrying the asset.
    pub via_store: Option<String>,
    /// "root_not_linked" | "format" when not reached.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BeyondNote {
    /// "projects" | "copies" | "drifted" | "broken" | "ancestor_reach"
    pub kind: String,
    /// Backend-owned count of destinations behind the note. For
    /// "ancestor_reach" this is the number of projects the config reaches.
    pub count: i64,
    /// Destination root labels, for the cell text and its tooltip.
    pub places: Vec<String>,
    /// How many of `count` actually use this config — `reached - shadowed`,
    /// computed here because the rendered string is "Reaches 2 of 3 projects"
    /// and subtracting in the frontend would derive a count there
    /// (`invariants.md`). `None` for every kind except "ancestor_reach", and
    /// deliberately a separate field rather than an overload of `places`,
    /// which means something else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub using_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssetAnnotation {
    pub asset_path: String,
    /// "symlink" | "copy" | "drift" | "broken" | "none" — glyph precedence
    /// broken > drift > symlink > copy > none.
    pub mechanism: String,
    pub reach: Vec<EngineReach>,
    pub beyond: Option<BeyondNote>,
}

struct RootRow {
    id: i64,
    kind: String,
    engine_id: Option<i64>,
    label: String,
    path: String,
}

struct EngineRow {
    id: i64,
    key: String,
    name: String,
}

struct AssetRow {
    id: i64,
    root_id: i64,
    engine_id: Option<i64>,
    category: String,
    name: String,
    abs_path: String,
}

struct LinkRow {
    mechanism: Mechanism,
    state: LinkState,
    dest_label: String,
}

fn path_under(candidate: &str, root: &str) -> bool {
    Path::new(candidate).starts_with(root)
}

/// Whether this engine reads the vendor-neutral `.agents/` convention.
///
/// The reach half of spec §4.4, and the only consumer of the
/// `reads_agents_dir` flag: ownership is answered by `engine_for_path`, reach
/// is answered here, and they must not be confused. `engines.key` is the
/// stored form of an `AGENT_CONFIGS` id, so the flag is looked up through the
/// same mapping the scanner writes rows with rather than a second table of
/// ids kept in step by hand.
fn reads_shared_dir(engine_key: &str) -> bool {
    crate::agents::agents_reading_shared_dir()
        .iter()
        .any(|config| crate::scanner::get_engine_key(config.id) == Some(engine_key))
}

/// Annotate every asset under an engine_global root. Project-scoped assets
/// are not annotated here; the repo pane keeps its own columns by ruling.
pub fn asset_annotations(db_path: &Path) -> Result<Vec<AssetAnnotation>, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    asset_annotations_on(&conn)
}

/// `asset_annotations` on a connection the caller holds. Every row it needs
/// is read, and every statement dropped, before the first filesystem call,
/// so a reader in another process holds no lock while files are read.
pub fn asset_annotations_on(conn: &Connection) -> Result<Vec<AssetAnnotation>, String> {

    let roots: Vec<RootRow> = {
        let mut stmt = conn
            .prepare("SELECT id, kind, engine_id, label, abs_path FROM roots ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows: Vec<RootRow> = stmt
            .query_map([], |r| {
                Ok(RootRow {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    engine_id: r.get(2)?,
                    label: r.get(3)?,
                    path: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        rows
    };

    let engines: Vec<EngineRow> = {
        let mut stmt = conn
            .prepare("SELECT id, key, display_name FROM engines ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows: Vec<EngineRow> = stmt
            .query_map([], |r| {
                Ok(EngineRow { id: r.get(0)?, key: r.get(1)?, name: r.get(2)? })
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        rows
    };

    let assets: Vec<AssetRow> = {
        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.root_id, a.engine_id, a.category, a.name, a.abs_path
                 FROM assets a JOIN roots r ON r.id = a.root_id
                 WHERE r.kind = 'engine_global'
                 ORDER BY a.id",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<AssetRow> = stmt
            .query_map([], |r| {
                Ok(AssetRow {
                    id: r.get(0)?,
                    root_id: r.get(1)?,
                    engine_id: r.get(2)?,
                    category: r.get(3)?,
                    name: r.get(4)?,
                    abs_path: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        rows
    };

    let mut links_by_asset = stored_links(conn)?;

    // Every engine's key, by id, captured before the reach-tiles filter below
    // narrows `engines` to the ones with a directory root or the shared-dir
    // convention. An account-level connector owns neither (its "root" is a
    // breadcrumb file, `ClaudeAiConnectors` in `mcp/registry.rs`), so it would
    // already be filtered out of that narrowed list -- this lookup has to
    // come from the unfiltered rows or the Task 2 exclusion below could never
    // find it.
    let engine_key_by_id: BTreeMap<i64, String> =
        engines.iter().map(|e| (e.id, e.key.clone())).collect();

    // Two ways an engine has a reach question worth asking. Either its global
    // root is a directory, so it can hold a root link — a registry entry with
    // no root, or a config-file root like ~/.claude.json, cannot (the same
    // boundary the link map draws when it skips file roots). Or it reads the
    // shared `.agents/` convention, which needs no link at all: it reads the
    // store where the store is.
    //
    // The second clause is Zed's only way in. It owns no directory by
    // design, so it is detected by ~/.config/zed/settings.json and has a
    // config-file root — and the directory test alone filtered it out of the
    // tiles entirely, leaving an engine the spec says appears throughout the
    // UI appearing nowhere in it (§4.4, §5).
    //
    // Everyone else is noise in the tiles, not an unlinked engine.
    let engines: Vec<EngineRow> = engines
        .into_iter()
        .filter(|e| {
            reads_shared_dir(&e.key)
                || roots.iter().any(|r| {
                    r.kind == "engine_global"
                        && r.engine_id == Some(e.id)
                        && Path::new(&r.path).is_dir()
                })
        })
        .collect();

    let store_roots: Vec<&RootRow> = roots
        .iter()
        .filter(|r| r.kind == "engine_global" && r.engine_id.is_none())
        .collect();

    // ---- Engine reachability, from the filesystem at read time — the same
    // walk the link map does: each engine root's top-level symlinks that
    // resolve under a store root. An engine may link several stores, so
    // every pair is kept, with where the link resolves so a row can be matched to the
    // link that actually carries it. (engine id → [(link path, store root id, resolved)])
    let mut engine_links: BTreeMap<i64, Vec<(String, i64, String)>> = BTreeMap::new();
    for engine_root in roots
        .iter()
        .filter(|r| r.kind == "engine_global" && r.engine_id.is_some())
    {
        let Ok(entries) = fs::read_dir(&engine_root.path) else {
            continue; // a file root or unreadable dir has no top level
        };
        let mut entry_paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        entry_paths.sort();
        for entry in entry_paths {
            let is_link = entry
                .symlink_metadata()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if !is_link {
                continue;
            }
            let Ok(resolved) = fs::canonicalize(&entry) else {
                continue;
            };
            let resolved = resolved.to_string_lossy().to_string();
            for store_root in &store_roots {
                if path_under(&resolved, &store_root.path) {
                    engine_links
                        .entry(engine_root.engine_id.unwrap())
                        .or_default()
                        .push((entry.to_string_lossy().to_string(), store_root.id, resolved.clone()));
                    break;
                }
            }
        }
    }

    let root_by_id: BTreeMap<i64, &RootRow> = roots.iter().map(|r| (r.id, r)).collect();

    // ---- Project reachability through directory links, from the
    // filesystem at read time (ruled 2026-08-15). Real deployments mount
    // whole store directories — <repo>/.claude/skills → ~/.agents/skills —
    // so no per-asset link row exists or needs to. Each project's
    // conventional engine dirs are read for top-level symlinks resolving
    // under a store root; an asset beneath such a target is in that
    // project. (project label, resolved target dir) pairs.
    const PROJECT_MOUNT_DIRS: [&str; 4] = [".claude", ".agents", ".gemini", ".codex"];
    let mut project_mounts: Vec<(String, String)> = Vec::new();
    for project in roots.iter().filter(|r| r.kind == "project") {
        for mount_dir in PROJECT_MOUNT_DIRS {
            let dir = Path::new(&project.path).join(mount_dir);
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut entry_paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            entry_paths.sort();
            for entry in entry_paths {
                let is_link = entry
                    .symlink_metadata()
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false);
                if !is_link {
                    continue;
                }
                let Ok(resolved) = fs::canonicalize(&entry) else {
                    continue;
                };
                let resolved = resolved.to_string_lossy().to_string();
                if store_roots.iter().any(|s| path_under(&resolved, &s.path)) {
                    project_mounts.push((project.label.clone(), resolved));
                }
            }
        }
    }

    // Where the shared convention store is on this machine, in the same
    // canonical form the roots table holds. Read once: it is a filesystem
    // question, not a per-asset one.
    let shared_store = crate::scanner::shared_agents_dir()
        .to_string_lossy()
        .to_string();

    // Project roots for ancestor-reach, from the same `roots` query already
    // read above (`roots.iter().filter(kind == "project")`, the identical
    // filter `project_mounts` uses a few lines up) — not a second SQL query.
    let project_root_paths: Vec<PathBuf> = roots
        .iter()
        .filter(|r| r.kind == "project")
        .map(|r| PathBuf::from(&r.path))
        .collect();
    let home = crate::scanner::get_home_dir();

    let mut out = Vec::with_capacity(assets.len());
    for asset in &assets {
        let links = judge_links(links_by_asset.remove(&asset.id).unwrap_or_default());
        let dir_places: Vec<String> = {
            let mut places: Vec<String> = project_mounts
                .iter()
                .filter(|(_, target)| path_under(&asset.abs_path, target))
                .map(|(label, _)| label.clone())
                .collect();
            places.sort();
            places.dedup();
            places
        };
        let mechanism = mechanism_word(&links, !dir_places.is_empty());
        // Account-level connectors (claude_ai's `claudeAiMcpEverConnected`
        // breadcrumb, `ClaudeAiConnectors` in `mcp/registry.rs`) "run on
        // Anthropic's servers, so no config file describes them and nothing
        // local can be started" -- there is no repository tree under them to
        // reach, so "Reaches N projects" would just be false. Checked by
        // KIND (the engine), not by name, so a future account-level host
        // inherits the same exclusion rather than needing to be added to a
        // denylist of one. The asset's own `engine_id` is the primary
        // signal; the root's is the fallback for a row that does not carry
        // one itself.
        let asset_engine_key = asset
            .engine_id
            .or_else(|| root_by_id.get(&asset.root_id).and_then(|r| r.engine_id))
            .and_then(|eid| engine_key_by_id.get(&eid))
            .map(String::as_str);
        let is_account_level_connector = asset_engine_key == Some("claude_ai");

        let mut beyond = beyond_note(&links, &dir_places);
        if beyond.is_none() && asset.category == "tool" && !is_account_level_connector {
            // Tool assets are keyed as "config_path:server_name"
            // (`preferences.rs`'s `upsert_asset`, scope == "global"); split
            // off the config path the same way that canonicalisation does.
            let config_path = asset.abs_path.split_once(':').map(|(p, _)| p).unwrap_or(&asset.abs_path);
            let ar = ancestor_reach(Path::new(config_path), &asset.name, &project_root_paths, &home);
            if ar.reached > 0 {
                beyond = Some(BeyondNote {
                    kind: "ancestor_reach".into(),
                    count: ar.reached,
                    places: vec![],
                    using_count: Some(ar.reached - ar.shadowed),
                });
            }
        }
        let reach = engine_reach(asset, &engines, &engine_links, &root_by_id, &shared_store);
        out.push(AssetAnnotation {
            asset_path: asset.abs_path.clone(),
            mechanism: mechanism.to_string(),
            reach,
            beyond,
        });
    }
    Ok(out)
}

/// The link rows of every asset under an engine_global root, by asset id,
/// each asset's in link-id order, with the destination root's label.
fn stored_links(conn: &Connection) -> Result<BTreeMap<i64, Vec<(HydratedLink, String)>>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT l.id, l.dest_root_id, l.dest_path, l.mechanism, l.source_hash,
                    l.dest_hash, l.created_at, l.last_verified_at, r.label,
                    l.asset_id, a.abs_path
             FROM links l
             JOIN roots r ON r.id = l.dest_root_id
             JOIN assets a ON a.id = l.asset_id
             JOIN roots ar ON ar.id = a.root_id
             WHERE ar.kind = 'engine_global'
             ORDER BY l.asset_id, l.id",
        )
        .map_err(|e| e.to_string())?;

    let mut out: BTreeMap<i64, Vec<(HydratedLink, String)>> = BTreeMap::new();
    let rows = stmt
        .query_map([], |r| {
            let mechanism: String = r.get(3)?;
            Ok((mechanism, HydratedLink {
                id: r.get(0)?,
                asset_id: r.get(9)?,
                dest_root_id: r.get(1)?,
                source_path: r.get(10)?,
                dest_path: r.get(2)?,
                mechanism: Mechanism::Symlink, // patched below from the string
                source_hash: r.get(4)?,
                dest_hash: r.get(5)?,
                created_at: r.get(6)?,
                last_verified_at: r.get(7)?,
            }, r.get::<_, String>(8)?))
        })
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|(mech_str, mut link, label)| {
            // A link row carrying an unknown mechanism is a warning
            // elsewhere, never a value here.
            link.mechanism = match mech_str.as_str() {
                "symlink" => Mechanism::Symlink,
                "copy" => Mechanism::Copy,
                "tracked_copy" => Mechanism::TrackedCopy,
                _ => return None,
            };
            Some((link, label))
        });
    for (link, label) in rows {
        out.entry(link.asset_id).or_default().push((link, label));
    }
    Ok(out)
}

/// One asset's link rows, each judged against the live filesystem.
fn judge_links(raw: Vec<(HydratedLink, String)>) -> Vec<LinkRow> {
    // Hash the source lazily: only copy mechanisms compare hashes, and the
    // hash is of the file as it is right now — read time, not scan time.
    let mut source_hash_now: Option<Option<String>> = None;
    let mut out = Vec::with_capacity(raw.len());
    for (link, dest_label) in raw {
        let dest = Path::new(&link.dest_path);
        let dest_exists = dest.exists() || dest.is_symlink();
        let symlink_target = fs::read_link(dest).ok();
        let hash_now = if matches!(link.mechanism, Mechanism::Copy | Mechanism::TrackedCopy) {
            source_hash_now
                .get_or_insert_with(|| {
                    let src = Path::new(&link.source_path);
                    let file = if src.is_dir() { src.join("SKILL.md") } else { src.to_path_buf() };
                    fs::read(file).ok().map(|c| blake3::hash(&c).to_hex().to_string())
                })
                .clone()
        } else {
            None
        };
        let state = resolve_state(&link, hash_now.as_deref(), dest_exists, symlink_target.as_deref());
        out.push(LinkRow { mechanism: link.mechanism.clone(), state, dest_label });
    }
    out
}

/// Glyph precedence: broken > drift > symlink > copy > none. Foreign — a
/// destination someone edited out from under the mechanism — renders as
/// drift, the same judgement the review pane already makes. A directory
/// link one level up counts as travelling by symlink.
fn mechanism_word(links: &[LinkRow], dir_linked: bool) -> &'static str {
    if links.is_empty() && !dir_linked {
        return "none";
    }
    if links.iter().any(|l| l.state == LinkState::Broken) {
        return "broken";
    }
    if links
        .iter()
        .any(|l| matches!(l.state, LinkState::Drifted | LinkState::Foreign))
    {
        return "drift";
    }
    if dir_linked || links.iter().any(|l| l.mechanism == Mechanism::Symlink) {
        return "symlink";
    }
    "copy"
}

/// How far an ancestor `.mcp.json` reaches, and where it is overridden.
///
/// Derived on every read, never stored: `docs/harness.md` — "Nothing about
/// reach is cached… a stored verdict would be wrong more often than right."
/// A repo cloned under the ancestor tomorrow joins the count with no rescan.
///
/// `reached` counts `roots WHERE kind = 'project'` — directories the user
/// has added to Hanger — never repositories on disk. A user with thirty
/// repos under an ancestor directory and three added to Hanger gets
/// `reached: 3` for a config that actually reaches thirty; this function has
/// no way to see the other twenty-seven, and does not claim to. The rendered
/// copy ("Reaches N projects") stays as-is — Karthik's ruling, 2026-08-29 —
/// so read this count as an audit of a config's blast radius among the
/// projects Hanger already knows about, not a census of every repository it
/// could reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AncestorReach {
    pub reached: i64,
    pub shadowed: i64,
}

/// Projects below `config_path`'s directory, and how many override it.
///
/// Shadowing is per SERVER NAME: a project whose own `.mcp.json` declares a
/// different server still inherits this one. Claude Code connects once using
/// the higher-precedence (repo) definition when the names collide.
pub fn ancestor_reach(
    config_path: &Path,
    server_name: &str,
    project_roots: &[PathBuf],
    home: &Path,
) -> AncestorReach {
    let Some(anchor) = config_path.parent() else {
        return AncestorReach { reached: 0, shadowed: 0 };
    };
    // Both the anchor and the project root must sit under home. Checking
    // only the root leaves an anchor above home (e.g. anchor = /Users,
    // home = /Users/alice) satisfying root.starts_with(anchor) for every
    // project under /Users, which the contract forbids.
    if !anchor.starts_with(home) {
        return AncestorReach { reached: 0, shadowed: 0 };
    }
    let mut reached = 0i64;
    let mut shadowed = 0i64;
    for root in project_roots {
        // Strict ancestor: a config does not reach the directory it sits in.
        if root == anchor || !root.starts_with(anchor) || !root.starts_with(home) {
            continue;
        }
        reached += 1;
        if declares(&root.join(".mcp.json"), server_name) {
            shadowed += 1;
        }
    }
    AncestorReach { reached, shadowed }
}

/// Whether a `.mcp.json` declares `server_name`.
///
/// Parsed through the same dialect the registry declares for `.mcp.json`
/// (`McpServers`) rather than by hand — a bespoke JSON walk here would drift
/// from the parser the scan uses.
fn declares(path: &Path, server_name: &str) -> bool {
    let Ok(body) = std::fs::read_to_string(path) else {
        return false;
    };
    crate::mcp::dialect::parse(
        &body,
        crate::mcp::registry::Dialect::McpServers,
        crate::mcp::registry::ScopeTier::Project,
    )
    .map(|servers| servers.iter().any(|s| s.name == server_name))
    .unwrap_or(false)
}

fn beyond_note(links: &[LinkRow], dir_places: &[String]) -> Option<BeyondNote> {
    if links.is_empty() && dir_places.is_empty() {
        return None;
    }
    let places_of = |pred: &dyn Fn(&LinkRow) -> bool| -> Vec<String> {
        let mut places: Vec<String> = links.iter().filter(|l| pred(l)).map(|l| l.dest_label.clone()).collect();
        places.sort();
        places.dedup();
        places
    };

    let broken = places_of(&|l: &LinkRow| l.state == LinkState::Broken);
    if !broken.is_empty() {
        return Some(BeyondNote { kind: "broken".into(), count: broken.len() as i64, places: broken, using_count: None });
    }
    let drifted = places_of(&|l: &LinkRow| matches!(l.state, LinkState::Drifted | LinkState::Foreign));
    if !drifted.is_empty() {
        return Some(BeyondNote { kind: "drifted".into(), count: drifted.len() as i64, places: drifted, using_count: None });
    }
    let mut all = places_of(&|_| true);
    all.extend(dir_places.iter().cloned());
    all.sort();
    all.dedup();
    let kind = if !dir_places.is_empty() || links.iter().any(|l| l.mechanism == Mechanism::Symlink) {
        "projects"
    } else {
        "copies"
    };
    Some(BeyondNote { kind: kind.into(), count: all.len() as i64, places: all, using_count: None })
}

fn engine_reach(
    asset: &AssetRow,
    engines: &[EngineRow],
    engine_links: &BTreeMap<i64, Vec<(String, i64, String)>>,
    root_by_id: &BTreeMap<i64, &RootRow>,
    shared_store: &str,
) -> Vec<EngineReach> {
    let asset_root = root_by_id.get(&asset.root_id);
    // Is this asset in the vendor-neutral store? Asked of the root the asset
    // was filed under, not of its filename: the root row is what the walk
    // decided, and on a machine where ~/.agents is a symlink into a synced
    // folder the asset's own canonical path has no `.agents` component left
    // in it to look for.
    let in_shared_store = asset_root
        .map(|r| r.engine_id.is_none() && (r.path == shared_store || path_under(&r.path, shared_store)))
        .unwrap_or(false);
    engines
        .iter()
        .map(|engine| {
            // An engine-specific format outranks the root question: an
            // engine that cannot read the file does not reach it however
            // many roots are linked.
            if let Some(owner) = asset.engine_id {
                if owner != engine.id {
                    return EngineReach {
                        engine_id: engine.id,
                        engine_key: engine.key.clone(),
                        engine_name: engine.name.clone(),
                        reached: false,
                        via_root: None,
                        via_store: None,
                        reason: Some("format".into()),
                    };
                }
            }

            // An asset living directly in an engine's own root: that engine
            // reads it in place; every other engine has no path to it.
            if let Some(root) = asset_root {
                if let Some(root_engine) = root.engine_id {
                    let reached = root_engine == engine.id;
                    return EngineReach {
                        engine_id: engine.id,
                        engine_key: engine.key.clone(),
                        engine_name: engine.name.clone(),
                        reached,
                        via_root: None,
                        via_store: None,
                        reason: if reached { None } else { Some("root_not_linked".into()) },
                    };
                }
            }

            // A store asset: reached when one of the engine's root symlinks
            // resolves to a path the asset lives under. Sharing the store is not
            // enough: ~/.claude/CLAUDE.md resolves into the same ~/.agents as
            // ~/.claude/skills, and named as a skill's route it is wrong.
            let into_this_store = engine_links.get(&engine.id).and_then(|pairs| {
                pairs
                    .iter()
                    .find(|(_, store_root_id, resolved)| {
                        Some(*store_root_id) == asset_root.map(|r| r.id) && path_under(&asset.abs_path, resolved)
                    })
            });
            match into_this_store {
                Some((link_path, _, _)) => EngineReach {
                    engine_id: engine.id,
                    engine_key: engine.key.clone(),
                    engine_name: engine.name.clone(),
                    reached: true,
                    via_root: Some(link_path.clone()),
                    via_store: asset_root.map(|r| r.path.clone()),
                    reason: None,
                },
                // No link, and none needed: the shared `.agents/` store is
                // read where it lies by every agent that adopts the
                // convention. Amp's skills *are* ~/.agents/skills, and Zed
                // has no root to link with. Demanding a symlink here told
                // those users their agent could not read what it reads
                // (spec §4.4 — this is the reach half, and it is a different
                // question from ownership, which still says nobody owns it).
                // No `via_root`, deliberately: there is no link to name.
                None if in_shared_store && reads_shared_dir(&engine.key) => EngineReach {
                    engine_id: engine.id,
                    engine_key: engine.key.clone(),
                    engine_name: engine.name.clone(),
                    reached: true,
                    via_root: None,
                    via_store: asset_root.map(|r| r.path.clone()),
                    reason: None,
                },
                None => EngineReach {
                    engine_id: engine.id,
                    engine_key: engine.key.clone(),
                    engine_name: engine.name.clone(),
                    reached: false,
                    via_root: None,
                    via_store: None,
                    reason: Some("root_not_linked".into()),
                },
            }
        })
        .collect()
}
