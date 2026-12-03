//! The usage store: migration 9, the read gate, the batch commit and Clear.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use tauri_app_lib::preferences::{PreferencesStore, STORE_VERSION};
use tauri_app_lib::usage::store::{
    clear_history, commit_batch, may_read, open_writer, sources, Commit, SourceRow, CLEARED_KEY, COUNTING_KEY,
};
use tauri_app_lib::usage::{Call, Engine, Kind};

/// A store with nothing stored, as on a first launch.
fn bare_store() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("hanger.db");
    PreferencesStore::new(&db).unwrap();
    (dir, db)
}

/// A store with onboarding finished and nothing else stored.
fn fresh_store() -> (tempfile::TempDir, PathBuf) {
    let (dir, db) = bare_store();
    pref(&db, "onboarding_complete", "true");
    (dir, db)
}

fn pref(db: &Path, key: &str, value: &str) {
    PreferencesStore::new(db).unwrap().set_preference(key, value).unwrap();
}

fn call(id: &str, ts_ms: i64) -> Call {
    Call {
        call_id: id.to_string(),
        ts_ms,
        kind: Kind::Mcp,
        name: "demo".to_string(),
        tool: Some("search".to_string()),
        in_subagent: true,
        folder: Some("/work/demo".to_string()),
    }
}

const ROW: SourceRow = SourceRow { dev: 1, inode: 2, offset: 300, size: 400, mtime_ns: 500, skipped: 6 };

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

fn commit(conn: &mut Connection, path_hash: &str, session: &str, calls: &[Call]) -> Commit {
    commit_batch(conn, Engine::ClaudeCode, path_hash, session, calls, &ROW).unwrap()
}

fn columns(conn: &Connection, table: &str) -> Vec<(String, String, bool, i64)> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})")).unwrap();
    let rows = stmt.query_map([], |r| Ok((r.get(1)?, r.get(2)?, r.get(3)?, r.get(5)?))).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn a_fresh_store_is_at_9_with_both_tables() {
    let (_dir, db) = fresh_store();
    let conn = Connection::open(&db).unwrap();
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!((version, STORE_VERSION), (9, 9));

    // (name, type, NOT NULL, position in the primary key)
    let col = |n: &str, t: &str, nn: bool, pk: i64| (n.to_string(), t.to_string(), nn, pk);
    assert_eq!(
        columns(&conn, "usage_event"),
        vec![
            col("engine", "TEXT", true, 1),
            col("call_id", "TEXT", true, 2),
            col("ts", "INTEGER", true, 0),
            col("kind", "TEXT", true, 0),
            col("name", "TEXT", true, 0),
            col("tool", "TEXT", false, 0),
            col("in_subagent", "INTEGER", true, 0),
            col("folder", "TEXT", false, 0),
            col("session_ref", "TEXT", true, 0),
        ]
    );
    assert_eq!(
        columns(&conn, "usage_source"),
        vec![
            col("engine", "TEXT", true, 1),
            col("path_hash", "TEXT", true, 2),
            col("dev", "INTEGER", true, 0),
            col("inode", "INTEGER", true, 0),
            col("offset", "INTEGER", true, 0),
            col("size", "INTEGER", true, 0),
            col("mtime_ns", "INTEGER", true, 0),
            col("skipped", "INTEGER", true, 0),
        ]
    );
}

#[test]
fn a_v8_store_migrates_without_losing_preferences() {
    let (_dir, db) = fresh_store();
    pref(&db, "theme", "dark");
    Connection::open(&db)
        .unwrap()
        .execute_batch("DROP TABLE IF EXISTS usage_event; DROP TABLE IF EXISTS usage_source; PRAGMA user_version = 8;")
        .unwrap();

    let store = PreferencesStore::new(&db).unwrap();

    assert_eq!(store.get_preference("theme").unwrap().as_deref(), Some("dark"));
    let conn = Connection::open(&db).unwrap();
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(version, 9);
    assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (0, 0));
}

#[test]
fn nothing_is_written_with_counting_off() {
    // Counting unset is on.
    let cases: [(Option<&str>, Commit); 3] =
        [(None, Commit::Written), (Some("true"), Commit::Written), (Some("false"), Commit::Refused)];
    for (counting, expected) in cases {
        let (_dir, db) = fresh_store();
        if let Some(v) = counting {
            pref(&db, COUNTING_KEY, v);
        }
        let mut conn = open_writer(&db).unwrap();
        let wrote = expected == Commit::Written;

        assert_eq!(may_read(&conn), wrote, "may_read: counting={counting:?}");
        assert_eq!(commit(&mut conn, "p", "s", &[call("c1", 1000)]), expected, "counting={counting:?}");
        let rows = i64::from(wrote);
        assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (rows, rows));
    }
}

#[test]
fn nothing_is_written_before_onboarding_is_finished() {
    // (onboarding_complete, usage_counting)
    for (onboarding, counting) in [(None, None), (None, Some("true")), (Some("false"), None)] {
        let (_dir, db) = bare_store();
        if let Some(v) = onboarding {
            pref(&db, "onboarding_complete", v);
        }
        if let Some(v) = counting {
            pref(&db, COUNTING_KEY, v);
        }
        let mut conn = open_writer(&db).unwrap();
        let case = format!("onboarding={onboarding:?} counting={counting:?}");

        assert!(!may_read(&conn), "may_read: {case}");
        assert_eq!(commit(&mut conn, "p", "s", &[call("c1", 1000)]), Commit::Refused, "{case}");
        assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (0, 0), "{case}");
    }
}

#[test]
fn a_call_id_is_counted_once_across_files() {
    let (_dir, db) = fresh_store();
    let mut conn = open_writer(&db).unwrap();

    commit(&mut conn, "first", "s1", &[call("c1", 1000)]);
    commit(&mut conn, "second", "s2", &[call("c1", 1000)]);

    assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (1, 2));
    let row: (String, String, i64, String, String, Option<String>, bool, Option<String>, String) = conn
        .query_row(
            "SELECT engine, call_id, ts, kind, name, tool, in_subagent, folder, session_ref FROM usage_event",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )
        .unwrap();
    let s = str::to_string;
    assert_eq!(row, (s("claude-code"), s("c1"), 1000, s("mcp"), s("demo"), Some(s("search")), true, Some(s("/work/demo")), s("s1")));
}

#[test]
fn clear_keeps_offsets_and_cleared_calls_stay_cleared() {
    let (_dir, db) = fresh_store();
    let mut conn = open_writer(&db).unwrap();
    commit(&mut conn, "first", "s1", &[call("c1", 1000)]);

    clear_history(&mut conn, 2000).unwrap();

    assert_eq!(count(&conn, "usage_event"), 0);
    let key = ("claude-code".to_string(), "first".to_string());
    assert_eq!(sources(&conn).unwrap().get(&key), Some(&ROW));
    let store = PreferencesStore::new(&db).unwrap();
    assert_eq!(store.get_preference(CLEARED_KEY).unwrap().as_deref(), Some("2000"));

    // A resumed session replays its history into a new file.
    assert_eq!(commit(&mut conn, "resumed", "s2", &[call("c1", 1000)]), Commit::Written);
    assert_eq!(count(&conn, "usage_event"), 0);

    commit(&mut conn, "resumed", "s2", &[call("c2", 3000)]);
    assert_eq!(count(&conn, "usage_event"), 1);
}

#[test]
fn clear_leaves_no_bytes_of_a_cleared_name_in_the_store_files() {
    const NAME: &str = "zebra-quince-lantern-server";
    let (dir, db) = fresh_store();
    let mut conn = open_writer(&db).unwrap();
    commit(&mut conn, "first", "s1", &[Call { name: NAME.to_string(), ..call("c1", 1000) }]);
    // The database file, and any journal or wal left beside it.
    let holding = || -> Vec<String> {
        std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| std::fs::read(path).unwrap().windows(NAME.len()).any(|w| w == NAME.as_bytes()))
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(holding(), [db.file_name().unwrap().to_string_lossy()]);

    clear_history(&mut conn, 2000).unwrap();

    assert_eq!(holding(), Vec::<String>::new());
}

#[test]
fn clear_never_moves_the_cutoff_back() {
    let (_dir, db) = fresh_store();
    let mut conn = open_writer(&db).unwrap();
    clear_history(&mut conn, 2000).unwrap();

    // The clock was set back before the second Clear.
    clear_history(&mut conn, 1500).unwrap();

    let store = PreferencesStore::new(&db).unwrap();
    assert_eq!(store.get_preference(CLEARED_KEY).unwrap().as_deref(), Some("2000"));
    assert_eq!(commit(&mut conn, "resumed", "s", &[call("c1", 1800)]), Commit::Written);
    assert_eq!(count(&conn, "usage_event"), 0);
}

#[test]
fn a_cutoff_that_does_not_parse_writes_nothing() {
    let (_dir, db) = fresh_store();
    pref(&db, CLEARED_KEY, "not a number");
    let mut conn = open_writer(&db).unwrap();

    assert!(commit_batch(&mut conn, Engine::ClaudeCode, "p", "s", &[call("c1", 1000)], &ROW).is_err());
    assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (0, 0));

    // Clear replaces it, so the store can be put right from Settings.
    clear_history(&mut conn, 2000).unwrap();
    assert_eq!(PreferencesStore::new(&db).unwrap().get_preference(CLEARED_KEY).unwrap().as_deref(), Some("2000"));
}

#[test]
fn turn_off_committed_while_a_batch_waits_for_the_lock_refuses_it() {
    let (_dir, db) = fresh_store();
    let mut other = Connection::open(&db).unwrap();
    let tx = other.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
    tx.execute("INSERT OR REPLACE INTO preferences (key, value) VALUES (?1, 'false')", [COUNTING_KEY]).unwrap();

    let writer_db = db.clone();
    let batch = std::thread::spawn(move || {
        let mut conn = open_writer(&writer_db).unwrap();
        commit_batch(&mut conn, Engine::ClaudeCode, "p", "s", &[call("c1", 1000)], &ROW).unwrap()
    });
    // Long enough for the batch to be waiting on the lock before Turn off commits.
    std::thread::sleep(std::time::Duration::from_millis(500));
    tx.commit().unwrap();

    assert_eq!(batch.join().unwrap(), Commit::Refused);
    let conn = Connection::open(&db).unwrap();
    assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (0, 0));
}

#[test]
fn a_device_or_inode_above_i64_max_reads_back_unchanged() {
    let (_dir, db) = fresh_store();
    let mut conn = open_writer(&db).unwrap();
    let row = SourceRow { dev: u64::MAX, inode: i64::MAX as u64 + 1, ..ROW };

    commit_batch(&mut conn, Engine::Codex, "p", "s", &[], &row).unwrap();

    assert_eq!(sources(&conn).unwrap().get(&("codex".to_string(), "p".to_string())), Some(&row));
}

#[test]
fn a_gate_the_store_cannot_read_is_an_error_not_a_refusal() {
    let (_dir, db) = fresh_store();
    let mut conn = open_writer(&db).unwrap();
    conn.execute_batch("DROP TABLE preferences").unwrap();

    assert!(!may_read(&conn), "may_read still fails closed");
    assert!(commit_batch(&mut conn, Engine::ClaudeCode, "p", "s", &[call("c1", 1000)], &ROW).is_err());
    assert_eq!((count(&conn, "usage_event"), count(&conn, "usage_source")), (0, 0));
}
