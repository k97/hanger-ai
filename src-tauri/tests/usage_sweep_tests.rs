//! The sweep over session folders: offsets, the line cap, the read gate, what a blocked folder reports, and that
//! nothing but names, ids, times, a subagent flag and a folder reaches the store.
//!
//! Every root is built by hand over a temp directory. Only `the_usage_roots_include_opencode` calls `tail::roots`, and it
//! sweeps nothing, so `CLAUDE_CONFIG_DIR` and `CODEX_HOME` cannot point a test at a real session folder.

use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::json;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::usage::store::{self, sources, Commit, SourceRow, CLEARED_KEY, COUNTING_KEY, FIRST_READ_KEY};
use tauri_app_lib::usage::tail::{self, Root, RootReport, SourceState, MAX_LINE};
use tauri_app_lib::usage::worker::Observed;
use tauri_app_lib::usage::show::{asset_usage, AssetUsage, ShowInput, UsageTarget};
use tauri_app_lib::usage::{opencode, permissions, Engine};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/usage/home");

struct Setup {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    db_dir: PathBuf,
    db: PathBuf,
}

/// A store with onboarding finished and nothing else stored, so counting is on, and an empty home beside it.
fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let db_dir = tmp.path().join("store");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&db_dir).unwrap();
    let db = db_dir.join("hanger.db");
    PreferencesStore::new(&db).unwrap().set_preference("onboarding_complete", "true").unwrap();
    Setup { _tmp: tmp, home, db_dir, db }
}

fn copy_fixture(home: &Path) {
    for entry in walkdir::WalkDir::new(FIXTURE) {
        let entry = entry.unwrap();
        let to = home.join(entry.path().strip_prefix(FIXTURE).unwrap());
        if entry.file_type().is_dir() {
            fs::create_dir_all(&to).unwrap();
        } else {
            fs::copy(entry.path(), &to).unwrap();
        }
    }
}

fn roots(home: &Path) -> Vec<Root> {
    vec![
        Root { engine: Engine::ClaudeCode, dir: home.join(".claude/projects") },
        Root { engine: Engine::Codex, dir: home.join(".codex/sessions") },
        Root { engine: Engine::Codex, dir: home.join(".codex/archived_sessions") },
    ]
}

fn claude_root(home: &Path) -> Vec<Root> {
    vec![Root { engine: Engine::ClaudeCode, dir: home.join(".claude/projects") }]
}

fn sweep(db: &Path, roots: &[Root]) -> (Commit, Vec<RootReport>) {
    let mut reports = Vec::new();
    let commit = tail::sweep(db, roots, &mut |r| reports.push(r)).unwrap();
    (commit, reports)
}

/// The last report each root gave.
fn last_reports(reports: &[RootReport]) -> Vec<RootReport> {
    let mut last: Vec<RootReport> = Vec::new();
    for r in reports {
        last.retain(|l| l.dir != r.dir);
        last.push(r.clone());
    }
    last
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    call_id: String,
    kind: String,
    name: String,
    in_subagent: bool,
    folder: Option<String>,
    session_ref: String,
}

fn rows(db: &Path) -> Vec<Row> {
    let conn = Connection::open(db).unwrap();
    let mut stmt =
        conn.prepare("SELECT call_id, kind, name, in_subagent, folder, session_ref FROM usage_event ORDER BY call_id").unwrap();
    let rows = stmt
        .query_map([], |r| {
            Ok(Row {
                call_id: r.get(0)?,
                kind: r.get(1)?,
                name: r.get(2)?,
                in_subagent: r.get(3)?,
                folder: r.get(4)?,
                session_ref: r.get(5)?,
            })
        })
        .unwrap();
    rows.map(Result::unwrap).collect()
}

fn row<'a>(rows: &'a [Row], id: &str) -> &'a Row {
    rows.iter().find(|r| r.call_id == id).unwrap_or_else(|| panic!("no row {id} in {rows:?}"))
}

fn ids(db: &Path) -> Vec<String> {
    rows(db).into_iter().map(|r| r.call_id).collect()
}

fn source_rows(db: &Path) -> Vec<SourceRow> {
    let mut all: Vec<SourceRow> = sources(&Connection::open(db).unwrap()).unwrap().into_values().collect();
    all.sort_by_key(|r| (r.dev, r.inode));
    all
}

fn count(db: &Path, table: &str) -> i64 {
    Connection::open(db).unwrap().query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

fn call_line(id: &str, ts: &str) -> String {
    json!({"type":"assistant","timestamp":ts,"cwd":"/work/demo","message":{"role":"assistant",
           "content":[{"type":"tool_use","id":id,"name":"mcp__demo__search","input":{"q":"x"}}]}})
    .to_string()
}

/// A call line padded to exactly `len` bytes, newline not included.
fn padded_call_line(id: &str, len: usize) -> String {
    let bare = json!({"type":"assistant","timestamp":"2026-11-01T10:00:00.000Z","message":{"content":[
        {"type":"tool_use","id":id,"name":"mcp__demo__search","input":{"pad":""}}]}})
    .to_string();
    let line = bare.replace(r#""pad":"""#, &format!(r#""pad":"{}""#, "a".repeat(len - bare.len())));
    assert_eq!(line.len(), len);
    line
}

fn session_file(home: &Path, name: &str) -> PathBuf {
    let dir = home.join(".claude/projects/-work-demo");
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn append(path: &Path, bytes: &[u8]) {
    fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(bytes).unwrap();
}

#[test]
fn the_fixture_home_counts_each_call_once() {
    let s = setup();
    copy_fixture(&s.home);

    let (commit, reports) = sweep(&s.db, &roots(&s.home));

    assert_eq!(commit, Commit::Written);
    let rows = rows(&s.db);
    let kinds = |k: &str| rows.iter().filter(|r| r.kind == k).count();
    assert_eq!((kinds("skill"), kinds("typed"), kinds("mcp"), kinds("agent")), (1, 1, 4, 1), "{rows:?}");
    let mut mcp: Vec<&str> = rows.iter().filter(|r| r.kind == "mcp").map(|r| r.call_id.as_str()).collect();
    mcp.sort();
    assert_eq!(mcp, ["c1", "c2", "t2", "t4"]);
    assert!(row(&rows, "t4").in_subagent);
    assert!(!row(&rows, "t2").in_subagent, "the session's own copy is read before its subagent's");
    assert_eq!(row(&rows, "t1").session_ref, row(&rows, "t4").session_ref);
    assert_ne!(row(&rows, "t1").session_ref, row(&rows, "c1").session_ref);
    assert_ne!(row(&rows, "c1").session_ref, row(&rows, "c2").session_ref);
    assert_eq!(row(&rows, "c1").folder.as_deref(), Some("/work/codex-demo"));
    assert_eq!(row(&rows, "t1").folder.as_deref(), Some("/work/demo"));

    let states: Vec<SourceState> = last_reports(&reports).into_iter().map(|r| r.state).collect();
    assert_eq!(states, [SourceState::Readable, SourceState::Readable, SourceState::Missing]);
    assert!(reports.iter().all(|r| r.blocked.is_none()));
}

#[test]
fn a_second_sweep_adds_nothing() {
    let s = setup();
    copy_fixture(&s.home);
    sweep(&s.db, &roots(&s.home));
    let (events, files) = (rows(&s.db), source_rows(&s.db));
    assert_eq!(files.len(), 4);
    // An unchanged file is not opened, so taking away read access changes nothing.
    let session = s.home.join(".claude/projects/-work-demo/s1.jsonl");
    let _restore = Restore(session.clone(), 0o644);
    fs::set_permissions(&session, fs::Permissions::from_mode(0o000)).unwrap();

    let (commit, reports) = sweep(&s.db, &roots(&s.home));

    assert_eq!(commit, Commit::Written);
    assert!(reports.iter().all(|r| r.blocked.is_none()), "{reports:?}");
    assert_eq!(rows(&s.db), events);
    assert_eq!(source_rows(&s.db), files);
}

#[test]
fn a_partial_last_line_waits_for_its_newline() {
    let s = setup();
    let file = session_file(&s.home, "s.jsonl");
    let first = json!({"type":"user","timestamp":"2026-11-01T10:00:00.000Z","message":{"content":"hello"}}).to_string() + "\n";
    let call = call_line("t1", "2026-11-01T10:00:01.000Z") + "\n";
    let (head, tail) = call.split_at(call.len() / 2);
    append(&file, first.as_bytes());
    append(&file, head.as_bytes());

    sweep(&s.db, &claude_root(&s.home));

    assert_eq!(count(&s.db, "usage_event"), 0);
    let read = source_rows(&s.db);
    assert_eq!((read[0].offset, read[0].skipped), (first.len() as u64, 0));

    append(&file, tail.as_bytes());
    sweep(&s.db, &claude_root(&s.home));

    assert_eq!(ids(&s.db), ["t1"]);
    let read = source_rows(&s.db);
    assert_eq!((read[0].offset, read[0].skipped), ((first.len() + call.len()) as u64, 0));
}

#[test]
fn truncation_and_a_new_inode_reread_from_zero_without_double_counting() {
    let s = setup();
    let file = session_file(&s.home, "s.jsonl");
    let lines = |ls: &[String]| ls.iter().map(|l| format!("{l}\n")).collect::<String>();
    fs::write(&file, lines(&[call_line("t1", "2026-11-01T10:00:00.000Z"), call_line("t2", "2026-11-01T10:00:01.000Z")])).unwrap();
    sweep(&s.db, &claude_root(&s.home));
    assert_eq!(ids(&s.db), ["t1", "t2"]);

    // Truncated in place, shorter than what was read: read again from 0.
    let shorter = lines(&[call_line("t3", "2026-11-01T10:00:02.000Z")]);
    assert!((shorter.len() as u64) < source_rows(&s.db)[0].offset);
    fs::write(&file, &shorter).unwrap();
    sweep(&s.db, &claude_root(&s.home));
    assert_eq!(ids(&s.db), ["t1", "t2", "t3"]);
    assert_eq!(source_rows(&s.db)[0].offset, shorter.len() as u64);

    // Replaced by a new file at least as long as what was read: a new inode is read from 0 too.
    let offset = source_rows(&s.db)[0].offset as usize;
    let replacement = format!(
        "{}\n{}{}",
        padded_call_line("t5", offset + 100),
        lines(&[call_line("t1", "2026-11-01T10:00:00.000Z")]),
        lines(&[call_line("t4", "2026-11-01T10:00:03.000Z")])
    );
    let staged = file.with_extension("new");
    fs::write(&staged, &replacement).unwrap();
    fs::rename(&staged, &file).unwrap();
    sweep(&s.db, &claude_root(&s.home));

    assert_eq!(ids(&s.db), ["t1", "t2", "t3", "t4", "t5"]);
    let read = source_rows(&s.db);
    assert_eq!((read.len(), read[0].offset, read[0].skipped), (1, replacement.len() as u64, 0));
}

#[test]
fn an_oversized_line_is_skipped_and_the_next_one_counts() {
    let s = setup();
    let file = session_file(&s.home, "s.jsonl");
    // Exactly at the cap is read; one byte over is not buffered.
    append(&file, format!("{}\n", padded_call_line("t-at-cap", MAX_LINE)).as_bytes());
    append(&file, format!("{}\n", padded_call_line("t-over", MAX_LINE + 1)).as_bytes());
    append(&file, format!("{}\n", call_line("t1", "2026-11-01T10:00:00.000Z")).as_bytes());

    sweep(&s.db, &claude_root(&s.home));

    assert_eq!(ids(&s.db), ["t-at-cap", "t1"]);
    let read = source_rows(&s.db);
    assert_eq!((read[0].skipped, read[0].offset), (1, fs::metadata(&file).unwrap().len()));

    // An oversized line still being written waits before it, and is not counted as skipped yet.
    let before = read[0].offset;
    append(&file, padded_call_line("t-growing", MAX_LINE + 1).as_bytes());
    sweep(&s.db, &claude_root(&s.home));
    let read = source_rows(&s.db);
    assert_eq!((read[0].skipped, read[0].offset), (1, before));

    append(&file, format!("\n{}\n", call_line("t2", "2026-11-01T10:00:01.000Z")).as_bytes());
    sweep(&s.db, &claude_root(&s.home));
    assert_eq!(ids(&s.db), ["t-at-cap", "t1", "t2"]);
    assert_eq!(source_rows(&s.db)[0].skipped, 2);
}

#[test]
fn with_counting_off_the_sweep_walks_and_stores_nothing() {
    let s = setup();
    copy_fixture(&s.home);
    PreferencesStore::new(&s.db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();

    let (commit, reports) = sweep(&s.db, &roots(&s.home));

    assert_eq!(commit, Commit::Refused);
    assert!(reports.is_empty(), "{reports:?}");
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

#[test]
fn with_counting_unset_the_sweep_reads() {
    let s = setup();
    copy_fixture(&s.home);

    let (commit, reports) = sweep(&s.db, &roots(&s.home));

    assert_eq!(commit, Commit::Written);
    assert!(!reports.is_empty());
    assert!(count(&s.db, "usage_event") > 0);
}

#[test]
fn before_onboarding_is_finished_the_sweep_walks_and_stores_nothing() {
    let s = setup();
    copy_fixture(&s.home);
    Connection::open(&s.db).unwrap().execute("DELETE FROM preferences WHERE key = 'onboarding_complete'", []).unwrap();

    let (commit, reports) = sweep(&s.db, &roots(&s.home));

    assert_eq!(commit, Commit::Refused);
    assert!(reports.is_empty(), "{reports:?}");
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));

    // The same folders are read once it is finished.
    PreferencesStore::new(&s.db).unwrap().set_preference("onboarding_complete", "true").unwrap();
    assert_eq!(sweep(&s.db, &roots(&s.home)).0, Commit::Written);
    assert!(count(&s.db, "usage_event") > 0);
}

#[test]
fn a_store_that_cannot_answer_is_an_error_and_walks_nothing() {
    let s = setup();
    copy_fixture(&s.home);
    Connection::open(&s.db).unwrap().execute_batch("DROP TABLE preferences").unwrap();
    let mut reports = Vec::new();

    let result = tail::sweep(&s.db, &roots(&s.home), &mut |r| reports.push(r));

    assert!(result.is_err(), "{result:?}");
    assert!(reports.is_empty());
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

#[test]
fn turning_off_between_files_stops_the_sweep() {
    let s = setup();
    copy_fixture(&s.home);
    // Opening this file would be reported, so a sweep that opened it before asking again would fire twice.
    let session = s.home.join(".claude/projects/-work-demo/s1.jsonl");
    let _restore = Restore(session.clone(), 0o644);
    fs::set_permissions(&session, fs::Permissions::from_mode(0o000)).unwrap();
    let db = s.db.clone();
    let mut fired = 0;

    let commit = tail::sweep(&s.db, &roots(&s.home), &mut |_| {
        fired += 1;
        PreferencesStore::new(&db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();
    })
    .unwrap();

    assert_eq!((commit, fired), (Commit::Refused, 1));
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

/// One root, so nothing is listed after it: only the check before a file is opened can stop this sweep. The test above
/// lists more roots, and the check before the next root's listing stops it first.
#[test]
fn turning_off_before_a_file_is_opened_stops_the_sweep() {
    let s = setup();
    copy_fixture(&s.home);
    // Opening this file would be reported, so a sweep that opened it before asking again would fire twice.
    let session = s.home.join(".claude/projects/-work-demo/s1.jsonl");
    let _restore = Restore(session.clone(), 0o644);
    fs::set_permissions(&session, fs::Permissions::from_mode(0o000)).unwrap();
    let db = s.db.clone();
    let mut fired = 0;

    let commit = tail::sweep(&s.db, &claude_root(&s.home), &mut |_| {
        fired += 1;
        PreferencesStore::new(&db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();
    })
    .unwrap();

    assert_eq!((commit, fired), (Commit::Refused, 1));
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

/// Sweeps with progress, keeping every (done, total) it was told.
fn sweep_told(db: &Path, roots: &[Root]) -> Vec<(u64, u64)> {
    let mut told = Vec::new();
    tail::sweep_with_progress(db, roots, &mut |_| {}, &mut |done, total| told.push((done, total))).unwrap();
    told
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

#[test]
fn a_first_read_sizes_every_root_before_it_starts() {
    let s = setup();
    copy_fixture(&s.home);
    let roots = roots(&s.home);
    let by_root: Vec<u64> = roots
        .iter()
        .map(|r| walkdir::WalkDir::new(&r.dir).into_iter().filter_map(Result::ok).filter(|e| e.path().extension() == Some("jsonl".as_ref())).map(|e| size(e.path())).sum())
        .collect();
    assert!(by_root[0] > 0 && by_root[1] > 0, "two roots hold files: {by_root:?}");
    let db = s.db.clone();
    let mut first = None;

    tail::sweep_with_progress(&s.db, &roots, &mut |_| {}, &mut |done, total| {
        // Told before anything is stored: every root listed, no file read.
        first.get_or_insert((done, total, count(&db, "usage_source")));
    })
    .unwrap();

    assert_eq!(first, Some((0, by_root.iter().sum(), 0)));
}

#[test]
fn a_resumed_first_read_starts_from_what_was_read_and_a_later_one_from_zero() {
    let s = setup();
    let line = |id: &str| format!("{}\n", call_line(id, "2026-11-01T10:00:00.000Z"));
    let a = session_file(&s.home, "a.jsonl");
    append(&a, line("t1").as_bytes());
    // `tail::sweep` leaves the first-read key unset: only the counting thread writes it.
    sweep(&s.db, &claude_root(&s.home));
    let read = size(&a);
    append(&a, line("t2").as_bytes());
    let b = session_file(&s.home, "b.jsonl");
    append(&b, line("t3").as_bytes());
    let total = size(&a) + size(&b);

    let told = sweep_told(&s.db, &claude_root(&s.home));

    assert_eq!((told.first(), told.last()), (Some(&(read, total)), Some(&(total, total))));

    PreferencesStore::new(&s.db).unwrap().set_preference(FIRST_READ_KEY, "true").unwrap();
    let t4 = line("t4");
    append(&a, t4.as_bytes());
    let pending = t4.len() as u64;

    let told = sweep_told(&s.db, &claude_root(&s.home));

    assert_eq!((told.first(), told.last()), (Some(&(0, pending)), Some(&(pending, pending))));
    assert_eq!(ids(&s.db), ["t1", "t2", "t3", "t4"]);
}

#[test]
fn a_long_file_is_told_as_it_is_read() {
    let s = setup();
    let a = session_file(&s.home, "a.jsonl");
    fs::write(&a, format!("{}\n", "p".repeat(4095)).repeat(768)).unwrap();
    let total = size(&a);

    let told = sweep_told(&s.db, &claude_root(&s.home));

    let within: Vec<u64> = told.iter().filter(|(done, _)| (1..total).contains(done)).map(|(done, _)| *done).collect();
    assert_eq!(within, [1 << 20, 2 << 20], "told every megabyte of three");
    assert_eq!((told.first(), told.last()), (Some(&(0, total)), Some(&(total, total))));
}

#[test]
fn a_refused_file_still_reaches_the_total() {
    let s = setup();
    let a = session_file(&s.home, "a.jsonl");
    fs::write(&a, format!("{}\n", call_line("t1", "2026-11-01T10:00:00.000Z"))).unwrap();
    let b = session_file(&s.home, "b.jsonl");
    fs::write(&b, format!("{}\n", call_line("t2", "2026-11-01T10:00:00.000Z"))).unwrap();
    let _restore = Restore(a.clone(), 0o644);
    fs::set_permissions(&a, fs::Permissions::from_mode(0o000)).unwrap();
    let total = size(&a) + size(&b);

    let told = sweep_told(&s.db, &claude_root(&s.home));

    assert_eq!((told.first(), told.last()), (Some(&(0, total)), Some(&(total, total))));
    assert_eq!(ids(&s.db), ["t2"]);
}

#[test]
fn turning_off_mid_file_leaves_the_unstored_calls_to_be_read_again() {
    let s = setup();
    let calls: String = (0..1200).map(|i| format!("{}\n", call_line(&format!("t{i}"), "2026-11-01T10:00:00.000Z"))).collect();
    fs::write(session_file(&s.home, "s.jsonl"), calls).unwrap();
    // Turns counting off as the first batch lands, with the rest of the file still to read.
    Connection::open(&s.db)
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER turn_off AFTER INSERT ON usage_source BEGIN
                 INSERT OR REPLACE INTO preferences (key, value) VALUES ('{COUNTING_KEY}', 'false');
             END"
        ))
        .unwrap();

    assert_eq!(sweep(&s.db, &claude_root(&s.home)).0, Commit::Refused);
    assert_eq!(count(&s.db, "usage_event"), 1000);

    Connection::open(&s.db).unwrap().execute_batch("DROP TRIGGER turn_off").unwrap();
    PreferencesStore::new(&s.db).unwrap().set_preference(COUNTING_KEY, "true").unwrap();

    assert_eq!(sweep(&s.db, &claude_root(&s.home)).0, Commit::Written);
    assert_eq!(count(&s.db, "usage_event"), 1200);
}

#[test]
fn turning_off_while_every_file_is_unchanged_lists_no_later_folder() {
    let s = setup();
    copy_fixture(&s.home);
    sweep(&s.db, &roots(&s.home));
    let db = s.db.clone();
    let mut listed = Vec::new();

    let commit = tail::sweep(&s.db, &roots(&s.home), &mut |r| {
        listed.push(r.dir);
        PreferencesStore::new(&db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();
    })
    .unwrap();

    assert_eq!((commit, listed), (Commit::Refused, vec![s.home.join(".claude/projects")]));
}

/// Sweeps two session files, swapping the first for something else after it is listed and before it is opened. Run on
/// its own thread, so an open that blocks fails the test instead of hanging it.
fn sweep_with_a_swapped_file(s: &Setup, swap: fn(&Path, &Path)) -> (Commit, Vec<RootReport>) {
    let first = session_file(&s.home, "a.jsonl");
    fs::write(&first, format!("{}\n", call_line("t1", "2026-11-01T10:00:00.000Z"))).unwrap();
    let second = session_file(&s.home, "b.jsonl");
    fs::write(&second, format!("{}\n", call_line("t2", "2026-11-01T10:00:00.000Z"))).unwrap();
    let outside = s.home.join("outside.jsonl");
    fs::write(&outside, format!("{}\n", call_line("t3", "2026-11-01T10:00:00.000Z"))).unwrap();
    let (db, roots) = (s.db.clone(), claude_root(&s.home));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reports = Vec::new();
        let commit = tail::sweep(&db, &roots, &mut |r| {
            if reports.is_empty() {
                fs::remove_file(&first).unwrap();
                swap(&first, &outside);
            }
            reports.push(r);
        });
        tx.send((commit.unwrap(), reports)).unwrap();
    });
    rx.recv_timeout(Duration::from_secs(10)).expect("the sweep is still opening the swapped file")
}

#[test]
fn a_file_swapped_for_a_link_after_the_listing_is_not_followed() {
    let s = setup();

    let (commit, reports) = sweep_with_a_swapped_file(&s, |file, outside| std::os::unix::fs::symlink(outside, file).unwrap());

    assert_eq!((commit, ids(&s.db)), (Commit::Written, vec!["t2".to_string()]));
    // Skipped as a listed link is: not a refusal.
    assert_eq!(reports.iter().map(|r| r.state).collect::<Vec<_>>(), [SourceState::Readable]);
}

#[test]
fn a_file_swapped_for_a_fifo_after_the_listing_does_not_block_the_sweep() {
    let s = setup();

    let (commit, reports) = sweep_with_a_swapped_file(&s, |file, _| {
        let path = std::ffi::CString::new(file.as_os_str().as_bytes()).unwrap();
        // SAFETY: a NUL-terminated path that lives across the call.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    });

    assert_eq!((commit, ids(&s.db)), (Commit::Written, vec!["t2".to_string()]));
    assert_eq!(reports.iter().map(|r| r.state).collect::<Vec<_>>(), [SourceState::Readable]);
}

/// Puts a folder's mode back even when the test fails.
struct Restore(PathBuf, u32);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

#[test]
fn an_unreadable_folder_is_reported_not_readable() {
    let s = setup();
    copy_fixture(&s.home);
    let project = s.home.join(".claude/projects/-work-demo");
    let _restore = Restore(project.clone(), 0o755);
    fs::set_permissions(&project, fs::Permissions::from_mode(0o000)).unwrap();

    let (_, reports) = sweep(&s.db, &roots(&s.home));

    let claude = last_reports(&reports).into_iter().find(|r| r.engine == Engine::ClaudeCode).unwrap();
    assert_eq!((claude.state, claude.blocked), (SourceState::NotReadable, Some(project.clone())));
    assert_eq!(rows(&s.db).iter().filter(|r| r.call_id.starts_with('c')).count(), 2, "Codex is still read");

    // EPERM is what macOS answers for a protected folder; it cannot be staged with chmod.
    assert_eq!(tail::state_for_error(Some(&std::io::Error::from_raw_os_error(1))), SourceState::BlockedByMacos);
    assert_eq!(tail::state_for_error(Some(&std::io::Error::from_raw_os_error(13))), SourceState::NotReadable);
    assert_eq!(tail::state_for_error(Some(&std::io::Error::from_raw_os_error(5))), SourceState::NotReadable);
    assert_eq!(tail::state_for_error(Some(&std::io::Error::from_raw_os_error(2))), SourceState::Missing);
    assert_eq!(tail::state_for_error(None), SourceState::Readable);
}

#[test]
fn a_refusal_above_a_root_names_the_nearest_folder_that_can_be_looked_up() {
    let s = setup();
    copy_fixture(&s.home);
    let (claude, codex) = (s.home.join(".claude"), s.home.join(".codex"));
    let _restore = (Restore(claude.clone(), 0o755), Restore(codex.clone(), 0o755));
    for dir in [&claude, &codex] {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).unwrap();
    }

    let (_, reports) = sweep(&s.db, &roots(&s.home));

    let seen = last_reports(&reports);
    let blocked: Vec<Option<&Path>> = seen.iter().map(|r| r.blocked.as_deref()).collect();
    assert_eq!(blocked, [Some(claude.as_path()), Some(codex.as_path()), Some(codex.as_path())]);
    // Both Codex roots sit under the one folder: the row lists it once, and Reveal gets a path Finder can show.
    let row = permissions::rows(true, &Observed(seen), None, &[], &s.home).remove(0);
    let named = [&claude, &codex].map(|p| p.to_string_lossy().into_owned());
    assert_eq!((row.paths, row.reveal), (named.to_vec(), Some(named[0].clone())));
}

#[test]
fn a_file_refused_after_the_listing_reports_the_root_again() {
    let s = setup();
    let file = session_file(&s.home, "s.jsonl");
    fs::write(&file, format!("{}\n", call_line("t1", "2026-11-01T10:00:00.000Z"))).unwrap();
    let _restore = Restore(file.clone(), 0o644);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();

    let (_, reports) = sweep(&s.db, &claude_root(&s.home));

    let states: Vec<(SourceState, Option<PathBuf>)> = reports.into_iter().map(|r| (r.state, r.blocked)).collect();
    assert_eq!(states, [(SourceState::Readable, None), (SourceState::NotReadable, Some(file))]);
}

#[test]
fn a_forked_rollout_read_in_two_sweeps_still_skips_its_replay() {
    let s = setup();
    let dir = s.home.join(".codex/sessions/2026/11/01");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("rollout-fork.jsonl");
    let line = |ts: &str, kind: &str, payload: serde_json::Value| json!({"timestamp":ts,"type":kind,"payload":payload}).to_string() + "\n";
    let mcp = |id: &str| json!({"type":"mcp_tool_call_end","call_id":id,"invocation":{"server":"demo","tool":"go"}});
    append(&file, line("2026-11-01T10:00:00.000Z", "session_meta", json!({"cwd":"/work/fork","forked_from_id":"parent"})).as_bytes());
    append(&file, line("2026-11-01T10:00:00.500Z", "event_msg", json!({"type":"user_message","message":"hi"})).as_bytes());
    let codex = [Root { engine: Engine::Codex, dir: s.home.join(".codex/sessions") }];
    sweep(&s.db, &codex);
    assert!(source_rows(&s.db)[0].offset > 0);

    // The second sweep resumes past the session_meta line, which still bounds the replay.
    append(&file, line("2026-11-01T10:00:02.000Z", "event_msg", mcp("c-replayed")).as_bytes());
    append(&file, line("2026-11-01T10:00:10.000Z", "event_msg", mcp("c-new")).as_bytes());
    sweep(&s.db, &codex);

    let rows = rows(&s.db);
    assert_eq!(rows.iter().map(|r| r.call_id.as_str()).collect::<Vec<_>>(), ["c-new"]);
    assert_eq!(rows[0].folder.as_deref(), Some("/work/fork"));
}

#[test]
fn a_marker_in_any_other_field_never_reaches_the_store() {
    const M: &str = "ZZCANARY";
    let s = setup();
    let project = s.home.join(format!(".claude/projects/-work-{M}"));
    let sub = project.join(format!("{M}-session/subagents"));
    fs::create_dir_all(&sub).unwrap();
    let common = |kind: &str| {
        json!({"type":kind,"timestamp":"2026-11-01T10:00:00.000Z","cwd":"/work/demo","sessionId":M,"uuid":M,
               "gitBranch":M,"version":M})
    };
    let with = |kind: &str, message: serde_json::Value| {
        let mut l = common(kind);
        l["message"] = message;
        l.to_string() + "\n"
    };
    let mut claude = String::new();
    claude += &with("assistant", json!({"model":M,"role":"assistant","content":[
        {"type":"text","text":M},
        {"type":"thinking","thinking":M,"signature":M},
        {"type":"tool_use","id":"k1","name":"Skill","input":{"skill":"demo-skill","args":M}},
        {"type":"tool_use","id":"k2","name":"Agent","input":{"subagent_type":"explorer","description":M,"prompt":M}},
        {"type":"tool_use","id":"k3","name":"mcp__demo__search","input":{"q":M}}]}));
    claude += &with("user", json!({"role":"user","content":format!("{M} wrote this prose")}));
    claude += &with("user", json!({"role":"user","content":format!(
        "<command-message>{M}</command-message>\n<command-name>/demo-skill</command-name>\n<command-args>{M}</command-args>")}));
    claude += &with("user", json!({"role":"user","content":format!("<command-name>{M} text</command-name>")}));
    let mut result = common("user");
    result["message"] = json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"k3","content":M}]});
    result["toolUseResult"] = json!({"stdout":M,"file":{"content":M}});
    claude += &(result.to_string() + "\n");
    // Each of these carries a prefilter token, so it reaches the parser or the cap.
    claude += &format!("{{\"type\":\"assistant\",\"tool_use\" {M}\n");
    claude += &(json!({"type":"assistant","timestamp":7,"message":{"content":[{"type":"tool_use","id":M,"name":"Skill","input":{"skill":M}}]}}).to_string() + "\n");
    claude += &format!("{{\"type\":\"assistant\",\"tool_use\":\"{M}{}\"}}\n", "x".repeat(MAX_LINE));
    fs::write(project.join(format!("{M}-session.jsonl")), &claude).unwrap();
    fs::write(sub.join(format!("agent-{M}.jsonl")), with("assistant", json!({"content":[
        {"type":"tool_use","id":"k4","name":"mcp__demo__fetch","input":{"url":M}}]}))).unwrap();

    let codex_dir = s.home.join(".codex/sessions/2026/11/01");
    fs::create_dir_all(&codex_dir).unwrap();
    let codex = [
        json!({"timestamp":"2026-11-01T10:00:00.000Z","type":"session_meta","payload":{"id":M,"cwd":"/work/codex",
               "base_instructions":{"text":M},"git":{"branch":M,"commit_hash":M,"repository_url":M},"instructions":M}}),
        json!({"timestamp":"2026-11-01T10:00:10.000Z","type":"event_msg","payload":{"type":"mcp_tool_call_end","call_id":"k5",
               "invocation":{"server":"demo","tool":"search","arguments":{"q":M}},"result":{"Ok":{"content":[{"type":"text","text":M}]}}}}),
        json!({"timestamp":"2026-11-01T10:00:11.000Z","type":"event_msg","payload":{"type":"item_completed","item":{
               "type":"McpToolCall","id":"k6","server":"demo","tool":"search","arguments":{"q":M},"result":M}}}),
    ];
    let codex: String = codex.iter().map(|l| l.to_string() + "\n").collect();
    fs::write(codex_dir.join(format!("rollout-{M}.jsonl")), codex).unwrap();

    sweep(&s.db, &roots(&s.home));

    let mut found = ids(&s.db);
    found.sort();
    assert_eq!(found, ["k1", "k2", "k3", "k4", "k5", "k6", "typed:1793527200000:demo-skill"]);
    let skipped: u64 = source_rows(&s.db).iter().map(|r| r.skipped).sum();
    assert!(skipped >= 3, "skipped {skipped}");
    let mut checked = 0;
    for entry in fs::read_dir(&s.db_dir).unwrap() {
        let path = entry.unwrap().path();
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.windows(M.len()).any(|w| w == M.as_bytes()), "{} holds the marker", path.display());
        checked += 1;
    }
    assert!(checked >= 1);
}

#[test]
fn the_usage_module_sends_nothing_anywhere() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/usage");
    let mut files: Vec<String> = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        for word in ["log::", "tracing", "print!", "println!", "eprint!", "eprintln!", "dbg!", "sentry", "track_event"] {
            assert!(!text.contains(word), "{} contains {word}", path.display());
        }
        files.push(path.file_name().unwrap().to_string_lossy().into_owned());
    }
    files.sort();
    for expected in ["claude.rs", "codex.rs", "mod.rs", "store.rs", "tail.rs"] {
        assert!(files.iter().any(|f| f == expected), "{expected} not read: {files:?}");
    }
}

const ZST_FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/usage");

/// A fixture's bytes: `codex-rollout{,-part1,-part2}.jsonl{,.zst}`, each `.zst` made by the `zstd` CLI from the
/// `.jsonl` beside it.
fn zst_fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(ZST_FIXTURES).join(name)).unwrap()
}

fn codex_sessions(home: &Path) -> Vec<Root> {
    vec![Root { engine: Engine::Codex, dir: home.join(".codex/sessions") }]
}

/// Writes `bytes` as `name` in a dated Codex session folder.
fn rollout(home: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let dir = home.join(".codex/sessions/2026/11/02");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn inode(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).unwrap().ino()
}

#[test]
fn a_compressed_codex_rollout_is_read() {
    let plain = setup();
    rollout(&plain.home, "rollout-z.jsonl", &zst_fixture("codex-rollout.jsonl"));
    sweep(&plain.db, &codex_sessions(&plain.home));
    let s = setup();
    let archive = rollout(&s.home, "rollout-z.jsonl.zst", &zst_fixture("codex-rollout.jsonl.zst"));

    let (commit, reports) = sweep(&s.db, &codex_sessions(&s.home));

    assert_eq!(commit, Commit::Written);
    assert_eq!(rows(&s.db), rows(&plain.db));
    assert_eq!(ids(&s.db), ["z-a1", "z-b1", "z-b2"]);
    assert!(rows(&s.db).iter().all(|r| r.folder.as_deref() == Some("/work/zst-demo")));
    let stored = source_rows(&s.db);
    assert_eq!(stored.len(), 1);
    assert_eq!((stored[0].offset, stored[0].size, stored[0].skipped), (size(&archive), size(&archive) as i64, 0));
    assert_eq!(last_reports(&reports).into_iter().map(|r| r.state).collect::<Vec<_>>(), [SourceState::Readable]);
}

#[test]
fn the_plain_rollout_wins_over_its_compressed_twin() {
    let s = setup();
    let plain = rollout(&s.home, "rollout-t.jsonl", &zst_fixture("codex-rollout-part1.jsonl"));
    rollout(&s.home, "rollout-t.jsonl.zst", &zst_fixture("codex-rollout.jsonl.zst"));

    sweep(&s.db, &codex_sessions(&s.home));

    let stored = source_rows(&s.db);
    assert_eq!(stored.iter().map(|r| r.inode).collect::<Vec<_>>(), [inode(&plain)]);
    assert_eq!(ids(&s.db), ["z-a1"]);
}

#[test]
fn a_rollout_keeps_its_session_ref_when_compressed() {
    let s = setup();
    // Codex appends to the plain file and then compresses it, so the archive carries a call the plain file lacked.
    let plain = rollout(&s.home, "rollout-k.jsonl", &zst_fixture("codex-rollout-part1.jsonl"));
    sweep(&s.db, &codex_sessions(&s.home));
    assert_eq!(ids(&s.db), ["z-a1"]);
    fs::remove_file(&plain).unwrap();
    rollout(&s.home, "rollout-k.jsonl.zst", &zst_fixture("codex-rollout.jsonl.zst"));

    sweep(&s.db, &codex_sessions(&s.home));

    let rows = rows(&s.db);
    assert_eq!(ids(&s.db), ["z-a1", "z-b1", "z-b2"]);
    assert!(rows.iter().all(|r| r.session_ref == rows[0].session_ref), "{rows:?}");
}

#[test]
fn an_unchanged_codex_archive_is_not_read_again() {
    let s = setup();
    let archive = rollout(&s.home, "rollout-u.jsonl.zst", &zst_fixture("codex-rollout.jsonl.zst"));
    sweep(&s.db, &codex_sessions(&s.home));
    let (events, files) = (rows(&s.db), source_rows(&s.db));
    assert_eq!((events.len(), files.len()), (3, 1));
    assert_eq!(files[0].size, size(&archive) as i64);
    PreferencesStore::new(&s.db).unwrap().set_preference(FIRST_READ_KEY, "true").unwrap();
    // An unchanged archive is not opened, so taking away read access changes nothing.
    let _restore = Restore(archive.clone(), 0o644);
    fs::set_permissions(&archive, fs::Permissions::from_mode(0o000)).unwrap();

    let told = sweep_told(&s.db, &codex_sessions(&s.home));

    assert_eq!(told, [(0, 0)]);
    assert_eq!((rows(&s.db), source_rows(&s.db)), (events, files));
}

#[test]
fn a_corrupt_codex_archive_is_skipped_and_codex_stays_readable() {
    let s = setup();
    let whole = zst_fixture("codex-rollout.jsonl.zst");
    let garbage = rollout(&s.home, "rollout-bad.jsonl.zst", &b"\x8b\x1f not a zstd frame \x00\xff".repeat(64));
    let truncated = rollout(&s.home, "rollout-cut.jsonl.zst", &whole[..whole.len() - 12]);
    rollout(&s.home, "rollout-x.jsonl", &zst_fixture("codex-rollout-part1.jsonl"));

    let (commit, reports) = sweep(&s.db, &codex_sessions(&s.home));

    assert_eq!(commit, Commit::Written);
    assert!(reports.iter().all(|r| r.state == SourceState::Readable && r.blocked.is_none()), "{reports:?}");
    assert_eq!(ids(&s.db), ["z-a1"], "the plain rollout beside them is read");
    let stored = sources(&Connection::open(&s.db).unwrap()).unwrap();
    for bad in [&garbage, &truncated] {
        let hash = blake3::hash(bad.as_os_str().as_bytes()).to_hex().to_string();
        let row = stored.get(&("codex".to_string(), hash)).unwrap_or_else(|| panic!("no row for {}", bad.display()));
        assert_eq!((row.skipped, row.offset, row.size), (1, size(bad), size(bad) as i64), "{}", bad.display());
    }

    // Its stat is stored, so it is not opened again until it changes: taking away read access changes nothing.
    let files = source_rows(&s.db);
    let _restore = Restore(garbage.clone(), 0o644);
    fs::set_permissions(&garbage, fs::Permissions::from_mode(0o000)).unwrap();
    let (_, reports) = sweep(&s.db, &codex_sessions(&s.home));
    assert!(reports.iter().all(|r| r.state == SourceState::Readable), "{reports:?}");
    assert_eq!(source_rows(&s.db), files);
}

#[test]
fn a_zst_outside_a_codex_root_is_not_listed() {
    let s = setup();
    fs::write(session_file(&s.home, "s.jsonl.zst"), zst_fixture("codex-rollout.jsonl.zst")).unwrap();

    sweep(&s.db, &claude_root(&s.home));

    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

#[test]
fn a_multi_frame_codex_archive_is_read_whole() {
    let s = setup();
    let frames = [zst_fixture("codex-rollout-part1.jsonl.zst"), zst_fixture("codex-rollout-part2.jsonl.zst")].concat();
    rollout(&s.home, "rollout-m.jsonl.zst", &frames);

    sweep(&s.db, &codex_sessions(&s.home));

    assert_eq!(ids(&s.db), ["z-a1", "z-b1", "z-b2"]);
    assert!(rows(&s.db).iter().all(|r| r.folder.as_deref() == Some("/work/zst-demo")));
}

#[test]
fn an_archive_rewritten_in_place_is_read_again_from_its_start() {
    let s = setup();
    let archive = rollout(&s.home, "rollout-g.jsonl.zst", &zst_fixture("codex-rollout-part1.jsonl.zst"));
    sweep(&s.db, &codex_sessions(&s.home));
    assert_eq!(ids(&s.db), ["z-a1"]);
    let before = inode(&archive);
    // Same inode and longer, as an append would be, but one frame: the old offset now falls inside it.
    fs::write(&archive, zst_fixture("codex-rollout.jsonl.zst")).unwrap();
    assert_eq!(inode(&archive), before);
    PreferencesStore::new(&s.db).unwrap().set_preference(FIRST_READ_KEY, "true").unwrap();

    let told = sweep_told(&s.db, &codex_sessions(&s.home));

    assert_eq!(told.first(), Some(&(0, size(&archive))), "the whole archive is pending");
    assert_eq!(ids(&s.db), ["z-a1", "z-b1", "z-b2"]);
    assert!(rows(&s.db).iter().all(|r| r.folder.as_deref() == Some("/work/zst-demo")));
    assert_eq!(source_rows(&s.db).iter().map(|r| (r.offset, r.skipped)).collect::<Vec<_>>(), [(size(&archive), 0)]);
}

// OpenCode: its database under `.local/share/opencode`, with the real columns of `session_v2` and `session_part`.

const T: i64 = 1_793_527_200_000;

fn opencode_root(home: &Path) -> Root {
    Root { engine: Engine::OpenCode, dir: home.join(".local/share/opencode") }
}

fn opencode_path(home: &Path) -> PathBuf {
    home.join(".local/share/opencode/opencode.db")
}

/// OpenCode's database with its two tables, in WAL mode as the real one is unless `wal` is false. The connection is
/// left open, as OpenCode's is.
fn opencode_db_with(home: &Path, wal: bool) -> Connection {
    let path = opencode_path(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let db = Connection::open(&path).unwrap();
    if wal {
        let mode: String = db.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
    }
    db.execute_batch(
        "CREATE TABLE session_v2 (id TEXT PRIMARY KEY, directory TEXT NOT NULL, parent_id TEXT);
         CREATE TABLE session_part (message_id TEXT NOT NULL, session_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
             type TEXT NOT NULL, call_id TEXT, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL,
             data TEXT NOT NULL, PRIMARY KEY (message_id, ordinal));",
    )
    .unwrap();
    db
}

fn opencode_db(home: &Path) -> Connection {
    opencode_db_with(home, true)
}

fn oc_session(db: &Connection, id: &str, directory: &str, parent: Option<&str>) {
    db.execute("INSERT INTO session_v2 (id, directory, parent_id) VALUES (?1, ?2, ?3)", rusqlite::params![id, directory, parent])
        .unwrap();
}

/// A `skill` part named by `input.id`, or a `subagent` part named by `input.agent`.
#[allow(clippy::too_many_arguments)]
fn oc_part(db: &Connection, session: &str, id: &str, tool: &str, name: &str, status: &str, created: i64, updated: i64) {
    let input = if tool == "skill" { json!({"id": name}) } else { json!({"agent": name, "prompt": "do it"}) };
    let data = json!({"type":"tool","id":id,"name":tool,"state":{"status":status,"input":input,"content":"","metadata":{}}});
    db.execute(
        "INSERT INTO session_part (message_id, session_id, ordinal, type, call_id, time_created, time_updated, data)
         VALUES (?1, ?2, 0, 'tool', ?3, ?4, ?5, ?6)",
        rusqlite::params![format!("msg_{id}"), session, id, created, updated, data.to_string()],
    )
    .unwrap();
}

fn event_engines(db: &Path) -> Vec<String> {
    let conn = Connection::open(db).unwrap();
    let mut stmt = conn.prepare("SELECT engine FROM usage_event ORDER BY call_id").unwrap();
    let engines = stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    engines
}

fn opencode_report(reports: &[RootReport]) -> RootReport {
    last_reports(reports).into_iter().find(|r| r.engine == Engine::OpenCode).expect("an OpenCode report")
}

#[test]
fn an_opencode_skill_call_is_stored_with_its_folder() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_1", "skill", "grilling", "completed", T, T);

    let (commit, reports) = sweep(&s.db, &[opencode_root(&s.home)]);

    assert_eq!((commit, opencode_report(&reports).state), (Commit::Written, SourceState::Readable));
    assert_eq!(event_engines(&s.db), ["opencode"]);
    let r = row(&rows(&s.db), "toolu_1").clone();
    assert_eq!((r.kind.as_str(), r.name.as_str(), r.in_subagent, r.folder.as_deref()), ("skill", "grilling", false, Some("/w")));
}

// A row's content is never a refusal: one truncated `data` must not fail the query (`json_extract` raises on it),
// show OpenCode as refused, or hold the cursor (--dev review 2026-12-07, finding 3).
#[test]
fn a_truncated_opencode_part_is_passed_over_and_the_rest_are_read() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc.execute(
        "INSERT INTO session_part (message_id, session_id, ordinal, type, call_id, time_created, time_updated, data)
         VALUES ('msg_bad', 'ses_1', 0, 'tool', 'bad', ?1, ?1, '{\"type\":\"tool\",\"id\":\"bad\",\"name\":\"sk')",
        [T],
    )
    .unwrap();
    oc_part(&oc, "ses_1", "toolu_1", "skill", "grilling", "completed", T + 1, T + 1);

    let (commit, reports) = sweep(&s.db, &[opencode_root(&s.home)]);

    let report = opencode_report(&reports);
    assert_eq!((commit, report.state, report.blocked), (Commit::Written, SourceState::Readable, None));
    assert_eq!(event_engines(&s.db), ["opencode"]);
    assert!(rows(&s.db).iter().any(|r| r.call_id == "toolu_1"));
}

#[test]
fn a_part_updated_after_a_sweep_is_one_call() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_1", "skill", "grilling", "running", T, T);
    sweep(&s.db, &[opencode_root(&s.home)]);

    let done = json!({"type":"tool","id":"toolu_1","name":"skill","state":{"status":"completed","input":{"id":"grilling"}}});
    oc.execute("UPDATE session_part SET time_updated = ?1, data = ?2", rusqlite::params![T + 5_000, done.to_string()]).unwrap();
    sweep(&s.db, &[opencode_root(&s.home)]);

    assert_eq!(ids(&s.db), ["toolu_1"]);
    assert_eq!(source_rows(&s.db)[0].offset, (T + 5_000) as u64, "the cursor is the last time_updated read");
}

#[test]
fn a_part_written_in_the_same_millisecond_after_a_sweep_is_read() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_a", "skill", "grilling", "completed", T, T);
    sweep(&s.db, &[opencode_root(&s.home)]);
    oc_part(&oc, "ses_1", "toolu_b", "skill", "grilling", "completed", T, T);
    sweep(&s.db, &[opencode_root(&s.home)]);

    assert_eq!(ids(&s.db), ["toolu_a", "toolu_b"]);
}

#[test]
fn a_part_committed_late_with_an_older_stamp_is_read() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_a", "skill", "grilling", "completed", T, T);
    sweep(&s.db, &[opencode_root(&s.home)]);
    assert_eq!(ids(&s.db), ["toolu_a"]);
    // Stamped before A and committed after the sweep that read A, as a second OpenCode process can.
    oc_part(&oc, "ses_1", "toolu_b", "skill", "grilling", "completed", T - 30_000, T - 30_000);
    sweep(&s.db, &[opencode_root(&s.home)]);

    assert_eq!(ids(&s.db), ["toolu_a", "toolu_b"]);
    assert_eq!(source_rows(&s.db)[0].offset, T as u64, "the cursor never moves back");
}

#[test]
fn two_sessions_in_one_sweep_keep_two_session_refs() {
    let s = setup();
    let oc = opencode_db(&s.home);
    for (session, part) in [("ses_1", "toolu_1"), ("ses_2", "toolu_2")] {
        oc_session(&oc, session, "/w", None);
        oc_part(&oc, session, part, "skill", "grilling", "completed", T, T);
    }
    sweep(&s.db, &[opencode_root(&s.home)]);

    let refs: Vec<String> = rows(&s.db).into_iter().map(|r| r.session_ref).collect();
    assert_eq!(refs.len(), 2);
    assert_ne!(refs[0], refs[1]);

    // Details: a skill no engine loads, with both calls; its sessions figure counts the two.
    let skill = s.home.join("skills/grilling");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: grilling\n---\n").unwrap();
    let conn = Connection::open(&s.db).unwrap();
    conn.execute(
        "INSERT INTO roots (kind, abs_path, label, added_at) VALUES ('engine_global', ?1, 'skills', 0)",
        [s.home.join("skills").to_string_lossy()],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO assets (root_id, category, scope, name, abs_path, parse_status, first_seen, last_seen)
         VALUES (?1, 'skill', 'global', 'grilling', ?2, 'ok', 0, 0)",
        rusqlite::params![conn.last_insert_rowid(), skill.to_string_lossy()],
    )
    .unwrap();
    PreferencesStore::new(&s.db).unwrap().set_preference(FIRST_READ_KEY, "true").unwrap();
    let read = RootReport { engine: Engine::OpenCode, dir: opencode_root(&s.home).dir, state: SourceState::Readable, blocked: None };
    let observed = Observed(vec![read]);
    let input = ShowInput { observed: &observed, annotations: &[], registrations: &[], home: &s.home, now_ms: T + 86_400_000 };
    let target = UsageTarget::Asset { path: skill.to_string_lossy().into_owned() };
    match asset_usage(&conn, &input, &target, None).unwrap() {
        Some(AssetUsage::Counted { calls: Some(f), .. }) => assert_eq!((f.total, f.sessions), (2, 2)),
        other => panic!("not counted: {other:?}"),
    }
}

#[test]
fn the_usage_roots_include_opencode() {
    let home = Path::new("/nonexistent-home");
    let expected = Root { engine: Engine::OpenCode, dir: home.join(".local/share/opencode") };
    assert!(tail::roots(home).contains(&expected), "{:?}", tail::roots(home));
}

#[test]
fn a_locked_opencode_db_stays_readable_and_commits_nothing() {
    // A rollback journal, so an exclusive lock shuts readers out as a busy writer can.
    let s = setup();
    let oc = opencode_db_with(&s.home, false);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_a", "skill", "grilling", "completed", T, T);
    sweep(&s.db, &[opencode_root(&s.home)]);
    let before = source_rows(&s.db);
    assert_eq!(ids(&s.db), ["toolu_a"]);

    oc_part(&oc, "ses_1", "toolu_b", "skill", "grilling", "completed", T + 1, T + 1);
    let lock = Connection::open(opencode_path(&s.home)).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let (commit, reports) = sweep(&s.db, &[opencode_root(&s.home)]);
    lock.execute_batch("ROLLBACK").unwrap();

    assert_eq!((commit, opencode_report(&reports).state), (Commit::Written, SourceState::Readable));
    assert_eq!((ids(&s.db), source_rows(&s.db)), (vec!["toolu_a".to_string()], before));
}

#[test]
fn a_child_session_part_is_in_a_subagent() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_parent", "/w", None);
    oc_session(&oc, "ses_child", "/w", Some("ses_parent"));
    oc_part(&oc, "ses_parent", "toolu_p", "subagent", "general", "completed", T, T);
    oc_part(&oc, "ses_child", "toolu_c", "skill", "grilling", "completed", T, T);
    sweep(&s.db, &[opencode_root(&s.home)]);

    let rows = rows(&s.db);
    let (parent, child) = (row(&rows, "toolu_p"), row(&rows, "toolu_c"));
    assert_eq!((parent.kind.as_str(), parent.name.as_str(), parent.in_subagent), ("agent", "general", false));
    assert!(child.in_subagent);
}

#[test]
fn an_opencode_db_without_session_part_reports_missing() {
    let s = setup();
    let path = opencode_path(&s.home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let old = Connection::open(&path).unwrap();
    old.execute_batch("CREATE TABLE part (id TEXT PRIMARY KEY, session_id TEXT, data TEXT);").unwrap();

    let (commit, reports) = sweep(&s.db, &[opencode_root(&s.home)]);

    let missing = RootReport { engine: Engine::OpenCode, dir: opencode_root(&s.home).dir, state: SourceState::Missing, blocked: None };
    assert_eq!((commit, opencode_report(&reports)), (Commit::Written, missing));
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

#[test]
fn an_unreadable_opencode_db_reports_not_readable_and_commits_nothing() {
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_1", "skill", "grilling", "completed", T, T);
    drop(oc);
    let path = opencode_path(&s.home);
    let _restore = Restore(path.clone(), 0o644);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    fs::write(session_file(&s.home, "s.jsonl"), format!("{}\n", call_line("t1", "2026-11-01T10:00:00.000Z"))).unwrap();
    let mut both = vec![opencode_root(&s.home)];
    both.extend(claude_root(&s.home));

    let (commit, reports) = sweep(&s.db, &both);

    let oc = opencode_report(&reports);
    assert_eq!((commit, oc.state, oc.blocked), (Commit::Written, SourceState::NotReadable, Some(path)));
    assert_eq!(event_engines(&s.db), ["claude-code"], "Claude Code is still read");
}

#[test]
fn clear_keeps_old_opencode_calls_out() {
    let s = setup();
    PreferencesStore::new(&s.db).unwrap().set_preference(CLEARED_KEY, &(T + 1_000).to_string()).unwrap();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    // Made before the Clear, its part updated after it: the call's time is when it was made.
    oc_part(&oc, "ses_1", "toolu_1", "skill", "grilling", "completed", T, T + 2_000);

    sweep(&s.db, &[opencode_root(&s.home)]);

    assert_eq!(count(&s.db, "usage_event"), 0);
    assert_eq!(source_rows(&s.db)[0].offset, (T + 2_000) as u64, "the part was read");
}

#[test]
fn turn_off_stops_an_opencode_read() {
    // Asked of `read_db` itself: a sweep refuses before it lists any root.
    let s = setup();
    let oc = opencode_db(&s.home);
    oc_session(&oc, "ses_1", "/w", None);
    oc_part(&oc, "ses_1", "toolu_1", "skill", "grilling", "completed", T, T);
    PreferencesStore::new(&s.db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();
    let root = opencode_root(&s.home);
    let mut report = opencode::list_db(&root);
    assert_eq!(report.state, SourceState::Readable);

    let mut conn = store::open_writer(&s.db).unwrap();
    let read = opencode::read_db(&mut conn, &root, &mut report, store::reading_allowed).unwrap();

    assert_eq!(read, Commit::Refused);
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}
