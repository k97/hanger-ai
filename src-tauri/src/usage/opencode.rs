//! OpenCode's skill and subagent calls, read from its database (`opencode.db`, SQLite) one `session_part` at a time.
//!
//! Ported from CodeBurn (MIT, Copyright (c) 2026 AgentSeal; THIRD-PARTY-NOTICES.md),
//! commit c69d597355e250accf6f4f94bdee428c2c82198a: src/providers/session-message.ts:121-130 (buildAssistantCall).
//!
//! Differs: it reads `session_part` and the `name` key, where CodeBurn reads `part` and the `tool` key; the skill is in
//! `input.id`; the subagent tool is `subagent`, named by `input.agent`; and no MCP call or token is read.
//! Every status counts, as a Claude Code `tool_use` counts whatever its result.
//!
//! Only the part's id, its time, the kind, the name, the session id, the session's folder and whether the session has a
//! parent leave a row. The store keeps the session id only as a hash, and the database's path only as a hash.

use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::Deserialize;
use serde_json::Value;

use super::store::{self, Commit, SourceRow};
use super::tail::{state_for_error, Root, RootReport, SourceState};
use super::{collect_at, BadLine, Call, Engine, Found, Kind, Parsed};
use crate::scanner::nearest_that_answers;

#[derive(Deserialize)]
struct Part {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    name: Option<String>,
    state: Option<State>,
}

#[derive(Deserialize)]
struct State {
    input: Option<Input>,
}

#[derive(Deserialize)]
struct Input {
    id: Option<Value>,
    agent: Option<Value>,
}

/// The call in one `session_part.data`, made at `ts_ms` in `folder`.
pub fn calls_in_part(data: &[u8], ts_ms: i64, in_subagent: bool, folder: Option<&str>) -> Result<Parsed, BadLine> {
    let part: Part = serde_json::from_slice(data).map_err(|_| BadLine)?;
    collect_at(tool_call(&part), Some(ts_ms), in_subagent, folder)
}

fn tool_call(part: &Part) -> Option<Found<'_>> {
    if part.kind.as_deref() != Some("tool") {
        return None;
    }
    let input = part.state.as_ref()?.input.as_ref()?;
    let (kind, name) = match part.name.as_deref()? {
        "skill" => (Kind::Skill, input.id.as_ref()?.as_str()?),
        "subagent" => (Kind::Agent, input.agent.as_ref()?.as_str()?),
        _ => return None,
    };
    Some(Found { kind, call_id: part.id.as_deref().unwrap_or(""), name, tool: None })
}

/// Rows stamped up to this long before the cursor are read again: `time_updated` is stamped before OpenCode's write
/// commits, and two OpenCode processes take the write lock in turn, so a row stamped earlier can land after a later one
/// was read. The store's (engine, call id) key absorbs the repeats.
pub const LOOKBACK_MS: i64 = 60_000;
const DB_FILE: &str = "opencode.db";
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

// shortcut: no index on time_updated, so each sweep scans session_part (16,558 rows here, 2026-12-07); add a rowid
// cursor if Task 9's timing is over budget.
// `json_extract` raises on malformed JSON and would fail the whole read; the CASE passes such a row over, in order.
const CALL_PARTS: &str = "SELECT p.session_id, p.data, p.time_created, p.time_updated, s.directory, s.parent_id IS NOT NULL
     FROM session_part p LEFT JOIN session_v2 s ON s.id = p.session_id
     WHERE p.type = 'tool' AND p.time_updated >= ?1
       AND CASE WHEN json_valid(p.data) THEN json_extract(p.data, '$.name') END IN ('skill', 'subagent')
     ORDER BY p.time_updated";

/// Read-only, and never checkpointed: OpenCode owns the file.
fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    db.busy_timeout(BUSY_TIMEOUT)?;
    Ok(db)
}

/// OpenCode holding a lock: not a refusal, and the next sweep tries again.
fn busy(e: &rusqlite::Error) -> bool {
    matches!(e.sqlite_error_code(), Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked))
}

fn refused(report: &mut RootReport, state: SourceState, path: &Path) {
    report.state = state;
    report.blocked = Some(nearest_that_answers(path).to_path_buf());
}

/// An io error on the database file: a refusal is reported, an absent file is not.
fn failed(report: &mut RootReport, e: &io::Error, path: &Path) {
    match state_for_error(Some(e)) {
        SourceState::Missing => {}
        state => refused(report, state, path),
    }
}

/// What the sweep's listing says of OpenCode's database: `Readable` once it opens and holds `session_part`, `Missing`
/// without either. A lock held by OpenCode is `Readable`.
pub fn list_db(root: &Root) -> RootReport {
    let mut report = RootReport { engine: root.engine, dir: root.dir.clone(), state: SourceState::Missing, blocked: None };
    let path = root.dir.join(DB_FILE);
    // Probed by hand first: SQLite's own open error carries no io error to tell a macOS refusal from a plain one.
    if let Err(e) = File::open(&path) {
        failed(&mut report, &e, &path);
        return report;
    }
    let parts = open(&path).and_then(|db| {
        db.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'session_part')", [], |r| r.get(0))
    });
    match parts {
        Ok(true) => report.state = SourceState::Readable,
        // An OpenCode that keeps its parts elsewhere: nothing to read, which is not a refusal.
        Ok(false) => {}
        Err(e) if busy(&e) => report.state = SourceState::Readable,
        Err(_) => refused(&mut report, SourceState::NotReadable, &path),
    }
    report
}

/// What one read of the database found: calls by session, in the order first seen.
#[derive(Default)]
struct PartsRead {
    sessions: Vec<(String, Vec<Call>)>,
    /// The largest `time_updated` read, never below the cursor.
    last: i64,
    skipped: u64,
}

/// One read transaction over OpenCode's database, closed before anything is written to Hanger's.
fn read_parts(path: &Path, cursor: i64) -> rusqlite::Result<PartsRead> {
    let db = open(path)?;
    let mut stmt = db.prepare(CALL_PARTS)?;
    let mut rows = stmt.query([(cursor - LOOKBACK_MS).max(0)])?;
    let mut read = PartsRead { last: cursor, ..Default::default() };
    while let Some(r) = rows.next()? {
        let (session, created, updated): (String, i64, i64) = (r.get(0)?, r.get(2)?, r.get(3)?);
        let (folder, in_subagent): (Option<String>, bool) = (r.get(4)?, r.get(5)?);
        let data = r.get_ref(1)?.as_bytes().map_err(|_| BadLine);
        let parsed = data.and_then(|data| calls_in_part(data, created, in_subagent, folder.as_deref()));
        // A row read by an earlier sweep is not counted as skipped again.
        let new = updated > cursor;
        read.last = read.last.max(updated);
        match parsed {
            Ok(Parsed { calls, rejected }) => {
                read.skipped += if new { u64::from(rejected) } else { 0 };
                if calls.is_empty() {
                    continue;
                }
                match read.sessions.iter_mut().find(|(s, _)| *s == session) {
                    Some((_, held)) => held.extend(calls),
                    None => read.sessions.push((session, calls)),
                }
            }
            Err(BadLine) => read.skipped += u64::from(new),
        }
    }
    Ok(read)
}

/// Reads OpenCode's calls since the cursor and commits them a session at a time, asking `gate` before each commit (the
/// sweep passes `store::reading_allowed`). Only the last commit moves the cursor, so a read stopped between sessions
/// reads them all again. An `Err` is Hanger's store: a refusal of OpenCode's database goes into `report`.
// shortcut: a DB read shows no percent; size it if a first read of a large DB is slow.
pub fn read_db(
    conn: &mut Connection,
    root: &Root,
    report: &mut RootReport,
    gate: fn(&Connection) -> rusqlite::Result<bool>,
) -> rusqlite::Result<Commit> {
    let path = root.dir.join(DB_FILE);
    let meta = match fs::metadata(&path) {
        Ok(meta) => meta,
        Err(e) => {
            failed(report, &e, &path);
            return Ok(Commit::Written);
        }
    };
    let path_hash = blake3::hash(path.as_os_str().as_bytes()).to_hex().to_string();
    // Another file at the path is read from the start.
    let prior = store::sources(conn)?
        .remove(&(root.engine.id().to_string(), path_hash.clone()))
        .filter(|row| (row.dev, row.inode) == (meta.dev(), meta.ino()));
    let (cursor, skipped) = prior.map_or((0, 0), |row| (row.offset as i64, row.skipped));
    let mut read = match read_parts(&path, cursor) {
        Ok(read) => read,
        Err(e) if busy(&e) => return Ok(Commit::Written),
        Err(_) => {
            refused(report, SourceState::NotReadable, &path);
            return Ok(Commit::Written);
        }
    };
    let row = |offset: i64, skipped: u64| SourceRow {
        dev: meta.dev(),
        inode: meta.ino(),
        offset: offset as u64,
        size: meta.size() as i64,
        mtime_ns: meta.mtime().saturating_mul(1_000_000_000).saturating_add(meta.mtime_nsec()),
        skipped,
    };
    // At least one commit, so the cursor moves past rows that held no call.
    if read.sessions.is_empty() {
        read.sessions.push(Default::default());
    }
    let last = read.sessions.len() - 1;
    for (i, (session, calls)) in read.sessions.iter().enumerate() {
        let row = if i == last { row(read.last, skipped + read.skipped) } else { row(cursor, skipped) };
        if !gate(conn)? {
            return Ok(Commit::Refused);
        }
        if store::commit_batch(conn, root.engine, &path_hash, &session_ref(session), calls, &row)? == Commit::Refused {
            return Ok(Commit::Refused);
        }
    }
    Ok(Commit::Written)
}

/// Keyed as `tail` keys a session: the engine id, a NUL and the session's own id.
fn session_ref(session: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(Engine::OpenCode.id().as_bytes()).update(b"\0").update(session.as_bytes());
    hasher.finalize().to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use rusqlite::params;

    use crate::usage::Engine;

    // Here and not in tests/: only a gate that shuts between two sessions' commits shows which cursor the first one
    // wrote, and the store's own gate cannot be shut there.
    #[test]
    fn a_sweep_stopped_between_sessions_resumes_from_the_old_cursor() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("hanger.db");
        crate::preferences::PreferencesStore::new(&db).unwrap().set_preference("onboarding_complete", "true").unwrap();
        let root = Root { engine: Engine::OpenCode, dir: tmp.path().join("opencode") };
        std::fs::create_dir_all(&root.dir).unwrap();
        let oc = Connection::open(root.dir.join("opencode.db")).unwrap();
        oc.execute_batch(
            "CREATE TABLE session_v2 (id TEXT PRIMARY KEY, directory TEXT NOT NULL, parent_id TEXT);
             CREATE TABLE session_part (message_id TEXT NOT NULL, session_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
                 type TEXT NOT NULL, call_id TEXT, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL,
                 data TEXT NOT NULL);
             INSERT INTO session_v2 VALUES ('s1', '/w', NULL), ('s2', '/w', NULL);",
        )
        .unwrap();
        for (session, id, at) in [("s1", "t1", 1_000), ("s2", "t2", 2_000)] {
            let data = format!(r#"{{"type":"tool","id":"{id}","name":"skill","state":{{"input":{{"id":"grilling"}}}}}}"#);
            oc.execute("INSERT INTO session_part VALUES ('m', ?1, 0, 'tool', ?2, ?3, ?3, ?4)", params![session, id, at, data])
                .unwrap();
        }
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        fn open_once(_: &Connection) -> rusqlite::Result<bool> {
            Ok(ASKED.fetch_add(1, Ordering::SeqCst) == 0)
        }
        let stored = |conn: &Connection| {
            let ids: Vec<String> = conn
                .prepare("SELECT call_id FROM usage_event ORDER BY call_id")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            let cursors: Vec<i64> =
                conn.prepare("SELECT offset FROM usage_source").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
            (ids, cursors)
        };
        let mut conn = store::open_writer(&db).unwrap();
        let mut report = list_db(&root);

        assert_eq!(read_db(&mut conn, &root, &mut report, open_once).unwrap(), Commit::Refused);
        assert_eq!(stored(&conn), (vec!["t1".to_string()], vec![0]), "s1 is stored under the old cursor");

        assert_eq!(read_db(&mut conn, &root, &mut report, store::reading_allowed).unwrap(), Commit::Written);
        assert_eq!(stored(&conn), (vec!["t1".to_string(), "t2".to_string()], vec![2_000]));
    }
}
