//! The background count: what one tick reads and keeps, the thread that runs it, and what the screens are told.
//!
//! Every root is built by hand over a temp directory or the fixture. Nothing here calls `tail::roots`, so
//! `CLAUDE_CONFIG_DIR` and `CODEX_HOME` cannot point a test at a real session folder.

mod common;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::json;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::usage::store::{usage_state, CLEARED_KEY, COUNTING_KEY, FIRST_READ_KEY};
use tauri_app_lib::usage::tail::{Root, RootReport, SourceState};
use tauri_app_lib::usage::worker::{self, percent, tick, Observed, UsageProgress};
use tauri_app_lib::usage::Engine;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/usage/home");

struct Setup {
    _tmp: tempfile::TempDir,
    db: PathBuf,
    /// A Claude Code projects folder holding one session with one call.
    projects: PathBuf,
    session: PathBuf,
}

/// A store with onboarding finished and nothing else stored, so counting is on.
fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("store/hanger.db");
    fs::create_dir_all(db.parent().unwrap()).unwrap();
    set(&db, "onboarding_complete", "true");
    let projects = tmp.path().join("projects");
    let session = projects.join("-work-demo/s.jsonl");
    fs::create_dir_all(session.parent().unwrap()).unwrap();
    append_call(&session, "t1");
    Setup { _tmp: tmp, db, projects, session }
}

fn set(db: &Path, key: &str, value: &str) {
    PreferencesStore::new(db).unwrap().set_preference(key, value).unwrap();
}

fn append_call(session: &Path, id: &str) {
    let line = common::usage::tool_line("assistant", id, "mcp__demo__look", json!({}));
    let mut file = fs::OpenOptions::new().create(true).append(true).open(session).unwrap();
    file.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn count(db: &Path, table: &str) -> i64 {
    Connection::open(db).unwrap().query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

fn claude_root(dir: &Path) -> Vec<Root> {
    vec![Root { engine: Engine::ClaudeCode, dir: dir.to_path_buf() }]
}

/// Something an earlier sweep saw, for a tick to forget.
fn seen_before(dir: &Path) -> Mutex<Observed> {
    let report = RootReport { engine: Engine::ClaudeCode, dir: dir.to_path_buf(), state: SourceState::Readable, blocked: None };
    Mutex::new(Observed(vec![report]))
}

#[test]
fn a_shut_gate_walks_nothing_and_forgets_what_it_saw() {
    let s = setup();
    set(&s.db, COUNTING_KEY, "false");
    let observed = seen_before(&s.projects);

    assert!(!tick(&s.db, &claude_root(&s.projects), &observed));

    assert_eq!(observed.lock().unwrap().0, []);
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
}

#[test]
fn an_open_gate_sweeps_and_records_each_root() {
    let s = setup();
    let home = Path::new(FIXTURE);
    let roots = vec![
        Root { engine: Engine::ClaudeCode, dir: home.join(".claude/projects") },
        Root { engine: Engine::Codex, dir: home.join(".codex/sessions") },
        Root { engine: Engine::Codex, dir: home.join(".codex/archived_sessions") },
    ];
    let observed = Mutex::new(Observed::default());

    assert!(tick(&s.db, &roots, &observed));

    let seen: Vec<(PathBuf, SourceState)> = observed.lock().unwrap().0.iter().map(|r| (r.dir.clone(), r.state)).collect();
    let states = [SourceState::Readable, SourceState::Readable, SourceState::Missing];
    assert_eq!(seen, roots.iter().map(|r| r.dir.clone()).zip(states).collect::<Vec<_>>());
    assert!(count(&s.db, "usage_event") > 0);
}

#[test]
fn calls_made_while_off_are_counted_when_turned_back_on() {
    let s = setup();
    let roots = claude_root(&s.projects);
    let observed = Mutex::new(Observed::default());
    assert!(tick(&s.db, &roots, &observed));

    set(&s.db, COUNTING_KEY, "false");
    append_call(&s.session, "t2");
    assert!(!tick(&s.db, &roots, &observed));
    assert_eq!(count(&s.db, "usage_event"), 1);

    set(&s.db, COUNTING_KEY, "true");
    assert!(tick(&s.db, &roots, &observed));
    assert_eq!(count(&s.db, "usage_event"), 2);
}

#[test]
fn a_sweep_that_errs_forgets_what_it_saw() {
    let s = setup();
    // The root is listed and reported before the batch finds the cutoff unreadable.
    set(&s.db, CLEARED_KEY, "soon");
    let observed = seen_before(&s.projects);

    assert!(!tick(&s.db, &claude_root(&s.projects), &observed));

    assert_eq!(observed.lock().unwrap().0, []);
}

#[test]
fn turn_off_behind_the_last_check_leaves_nothing_observed() {
    let s = setup();
    // Counting goes off inside the last batch, after every check the sweep makes.
    Connection::open(&s.db)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER turn_off AFTER INSERT ON usage_source BEGIN
               INSERT OR REPLACE INTO preferences (key, value) VALUES ('usage_counting', 'false');
             END",
        )
        .unwrap();
    let observed = seen_before(&s.projects);

    assert!(!tick(&s.db, &claude_root(&s.projects), &observed));

    assert_eq!(observed.lock().unwrap().0, []);
    assert_eq!(count(&s.db, "usage_event"), 1, "the sweep itself finished");
    // The sweep answered Written, so only the check after it keeps the first read from being remembered.
    assert_eq!(first_read(&s.db), None, "a sweep counting went off behind is not the first read");
}

fn wait_for_calls(db: &Path, calls: i64, seconds: u64) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while count(db, "usage_event") != calls {
        assert!(Instant::now() < until, "{} calls after {seconds} s, not {calls}", count(db, "usage_event"));
        thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_woken_thread_with_counting_unset_counts_and_follows_appends() {
    let s = setup();
    let handle = worker::spawn(s.db.clone(), claude_root(&s.projects), || {}, |_| {});

    handle.wake();
    wait_for_calls(&s.db, 1, 10);

    append_call(&s.session, "t2");
    wait_for_calls(&s.db, 2, 15);

    // The sweep that follows a new watch can have found t2. Only a watch event brings t3 inside the idle minute.
    thread::sleep(Duration::from_secs(1));
    append_call(&s.session, "t3");
    wait_for_calls(&s.db, 3, 15);
    assert_eq!(handle.observed().0.iter().map(|r| r.state).collect::<Vec<_>>(), [SourceState::Readable]);
}

#[test]
fn a_tick_counts_nothing_until_onboarding_is_finished() {
    let s = setup();
    set(&s.db, "onboarding_complete", "false");
    let roots = claude_root(&s.projects);
    let observed = seen_before(&s.projects);

    assert!(!tick(&s.db, &roots, &observed));
    assert_eq!(observed.lock().unwrap().0, []);
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));

    // The next tick reads, with nothing restarted.
    set(&s.db, "onboarding_complete", "true");
    assert!(tick(&s.db, &roots, &observed));
    assert_eq!(count(&s.db, "usage_event"), 1);
}

#[test]
fn the_screens_are_told_what_the_store_holds() {
    let s = setup();
    assert_eq!(serde_json::to_value(usage_state(&s.db).unwrap()).unwrap(), json!({"counting": true}));

    set(&s.db, COUNTING_KEY, "false");
    let told = usage_state(&s.db).unwrap();
    assert_eq!(serde_json::to_value(told).unwrap(), json!({"counting": false}));

    // A store that cannot be asked is an error, never "counting is off".
    Connection::open(&s.db).unwrap().execute_batch("DROP TABLE preferences").unwrap();
    assert!(usage_state(&s.db).is_err());
}

fn first_read(db: &Path) -> Option<String> {
    let conn = Connection::open(db).unwrap();
    conn.query_row("SELECT value FROM preferences WHERE key = ?1", [FIRST_READ_KEY], |r| r.get(0)).ok()
}

#[test]
fn the_first_written_sweep_is_remembered_and_a_refused_one_is_not() {
    let s = setup();
    let roots = claude_root(&s.projects);
    let observed = Mutex::new(Observed::default());
    set(&s.db, COUNTING_KEY, "false");

    assert!(!tick(&s.db, &roots, &observed));
    assert_eq!(first_read(&s.db), None);

    set(&s.db, COUNTING_KEY, "true");
    assert!(tick(&s.db, &roots, &observed));
    assert_eq!(first_read(&s.db).as_deref(), Some("true"));
}

fn wait_for_announcements(told: &AtomicUsize, n: usize, seconds: u64) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while told.load(Ordering::SeqCst) < n {
        assert!(Instant::now() < until, "{} announcements after {seconds} s, not {n}", told.load(Ordering::SeqCst));
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_change_is_announced_for_something_new_only() {
    let s = setup();
    let told = Arc::new(AtomicUsize::new(0));
    let counter = told.clone();
    let handle = worker::spawn(
        s.db.clone(),
        claude_root(&s.projects),
        move || {
            counter.fetch_add(1, Ordering::SeqCst);
        },
        |_| {},
    );

    handle.wake();
    wait_for_announcements(&told, 1, 10);
    let after_first = told.load(Ordering::SeqCst);

    // The thread sweeps once more for its new watch, then this wake; both find nothing new. Two spacings and a settle.
    handle.wake();
    thread::sleep(Duration::from_secs(12));
    let after_unchanged = told.load(Ordering::SeqCst);

    append_call(&s.session, "t2");
    handle.wake();
    wait_for_announcements(&told, 2, 15);
    wait_for_calls(&s.db, 2, 1);
    let after_append = told.load(Ordering::SeqCst);

    assert_eq!((after_first, after_unchanged, after_append), (1, 1, 2));
}

#[test]
fn percent_waits_a_second_and_stops_at_99() {
    assert_eq!(percent(50, 100, Duration::from_millis(999)), None);
    assert_eq!(percent(50, 100, Duration::from_secs(1)), Some(50));
    assert_eq!(percent(100, 100, Duration::from_secs(2)), Some(99));
    assert_eq!(percent(0, 0, Duration::from_secs(2)), None);
}

#[test]
fn the_progress_reply_holds_a_flag_and_a_percent_only() {
    let reading = UsageProgress { first_read_done: false, percent: Some(42) };
    assert_eq!(serde_json::to_value(reading).unwrap(), json!({"first_read_done": false, "percent": 42}));
    let idle = UsageProgress { first_read_done: true, percent: None };
    assert_eq!(serde_json::to_value(idle).unwrap(), json!({"first_read_done": true, "percent": null}));
}

/// Every root is listed before any file is read, so a root reports again after the later roots' first reports. It keeps
/// its place: Settings → Permissions names and reveals the refused folders in this order.
#[test]
fn a_root_whose_file_refuses_keeps_its_place() {
    let s = setup();
    let codex = s.projects.parent().unwrap().join("sessions");
    fs::create_dir_all(&codex).unwrap();
    fs::set_permissions(&s.session, fs::Permissions::from_mode(0o000)).unwrap();
    let roots = vec![Root { engine: Engine::ClaudeCode, dir: s.projects.clone() }, Root { engine: Engine::Codex, dir: codex.clone() }];
    let observed = Mutex::new(Observed::default());

    let open = tick(&s.db, &roots, &observed);
    fs::set_permissions(&s.session, fs::Permissions::from_mode(0o644)).unwrap();

    assert!(open);
    let seen: Vec<(PathBuf, SourceState)> = observed.lock().unwrap().0.iter().map(|r| (r.dir.clone(), r.state)).collect();
    assert_eq!(seen, [(s.projects.clone(), SourceState::NotReadable), (codex, SourceState::Readable)]);
}
