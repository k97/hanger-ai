//! The usage tables of the main store: the gate on reading, one commit per batch of lines, and Clear.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;

use super::{Call, Engine};

/// "true" or "false"; unset is on.
pub const COUNTING_KEY: &str = "usage_counting";
/// When history was last cleared, in unix ms: no call older than this is written again.
pub const CLEARED_KEY: &str = "usage_cleared_ms";
/// "true" once a sweep has finished with the gate open; unset until then.
pub const FIRST_READ_KEY: &str = "usage_first_read_done";
/// "true" once onboarding is finished, written by the webview; anything else, unset included, is not finished.
const ONBOARDING_KEY: &str = "onboarding_complete";

pub fn counting_from_stored(stored: Option<String>) -> bool {
    stored.is_none_or(|v| v == "true")
}

pub(crate) fn pref(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM preferences WHERE key = ?1", [key], |r| r.get(0)).optional()
}

/// Whether session files may be read: onboarding is finished, and counting is on, which it is until it is stored off.
/// An error is a store that could not be asked, which is not the person saying no.
pub fn reading_allowed(conn: &Connection) -> rusqlite::Result<bool> {
    let onboarded = pref(conn, ONBOARDING_KEY)?.as_deref() == Some("true");
    Ok(onboarded && counting_from_stored(pref(conn, COUNTING_KEY)?))
}

/// `reading_allowed`, with a store that cannot be asked saying no.
pub fn may_read(conn: &Connection) -> bool {
    reading_allowed(conn).unwrap_or(false)
}

/// A connection for the usage writer, on a store `init_db` has already migrated.
pub fn open_writer(db: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(db)?;
    conn.busy_timeout(Duration::from_secs(30))?;
    Ok(conn)
}

/// What the screens ask before they draw: whether counting is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UsageState {
    pub counting: bool,
}

/// An error is a store that could not be asked: it must not read as counting turned off.
pub fn usage_state(db: &Path) -> rusqlite::Result<UsageState> {
    let conn = open_writer(db)?;
    Ok(UsageState { counting: counting_from_stored(pref(&conn, COUNTING_KEY)?) })
}

/// How far one session file has been read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceRow {
    pub dev: u64,
    pub inode: u64,
    pub offset: u64,
    pub size: i64,
    pub mtime_ns: i64,
    pub skipped: u64,
}

/// Every file's row, keyed by (engine id, path hash).
pub fn sources(conn: &Connection) -> rusqlite::Result<HashMap<(String, String), SourceRow>> {
    let mut stmt = conn.prepare("SELECT engine, path_hash, dev, inode, offset, size, mtime_ns, skipped FROM usage_source")?;
    let rows = stmt.query_map([], |r| {
        let row = SourceRow {
            dev: r.get::<_, i64>(2)? as u64,
            inode: r.get::<_, i64>(3)? as u64,
            offset: r.get(4)?,
            size: r.get(5)?,
            mtime_ns: r.get(6)?,
            skipped: r.get(7)?,
        };
        Ok(((r.get(0)?, r.get(1)?), row))
    })?;
    rows.collect()
}

/// The Clear cutoff. A value that does not parse is an error: reading it as 0 would bring cleared calls back.
pub(crate) fn cleared_ms(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    pref(conn, CLEARED_KEY)?
        .map(|v| v.parse().map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))))
        .transpose()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit {
    Written,
    Refused,
}

/// Writes one file's calls and how far it was read, together or not at all.
pub fn commit_batch(
    conn: &mut Connection,
    engine: Engine,
    path_hash: &str,
    session_ref: &str,
    calls: &[Call],
    row: &SourceRow,
) -> rusqlite::Result<Commit> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Asked again inside the write lock, so Turn off wins over a batch already read.
    if !reading_allowed(&tx)? {
        return Ok(Commit::Refused);
    }
    let cutoff = cleared_ms(&tx)?.unwrap_or(0);
    {
        // OR IGNORE: the first file to claim a call id keeps it.
        let mut insert = tx.prepare_cached(
            "INSERT OR IGNORE INTO usage_event (engine, call_id, ts, kind, name, tool, in_subagent, folder, session_ref)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for c in calls.iter().filter(|c| c.ts_ms >= cutoff) {
            insert.execute(params![
                engine.id(), c.call_id, c.ts_ms, c.kind.id(), c.name, c.tool, c.in_subagent, c.folder, session_ref
            ])?;
        }
    }
    // dev and inode only identify a file, so they are stored bit for bit: SQLite integers are signed.
    tx.execute(
        "INSERT OR REPLACE INTO usage_source (engine, path_hash, dev, inode, offset, size, mtime_ns, skipped)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![engine.id(), path_hash, row.dev as i64, row.inode as i64, row.offset, row.size, row.mtime_ns, row.skipped],
    )?;
    tx.commit()?;
    Ok(Commit::Written)
}

/// Deletes every counted call. The file rows stay, so nothing already read is read again, and the cutoff
/// keeps a session that replays its history into a new file from bringing cleared calls back. The cutoff never moves
/// back, so a clock set back cannot let a cleared call in; one that does not parse is replaced.
pub fn clear_history(conn: &mut Connection, now_ms: i64) -> rusqlite::Result<()> {
    // Without this a delete only marks the pages free, and the cleared names stay readable in the file.
    conn.pragma_update(None, "secure_delete", "ON")?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute("DELETE FROM usage_event", [])?;
    let cutoff = cleared_ms(&tx).ok().flatten().map_or(now_ms, |c| c.max(now_ms));
    tx.execute("INSERT OR REPLACE INTO preferences (key, value) VALUES (?1, ?2)", params![CLEARED_KEY, cutoff.to_string()])?;
    tx.commit()
}
