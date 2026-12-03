//! The background count: what one tick reads and keeps, the thread that runs it, and what the screens are told.
//!
//! Every root is built by hand over a temp directory or the fixture. Nothing here calls `tail::roots`, so
//! `CLAUDE_CONFIG_DIR` and `CODEX_HOME` cannot point a test at a real session folder.

mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::json;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::usage::store::{usage_state, CLEARED_KEY, COUNTING_KEY};
use tauri_app_lib::usage::tail::{Root, RootReport, SourceState};
use tauri_app_lib::usage::worker::{self, tick, Observed};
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
    let handle = worker::spawn(s.db.clone(), claude_root(&s.projects));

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
fn the_thread_counts_nothing_until_onboarding_is_finished_and_it_is_woken() {
    let s = setup();
    set(&s.db, "onboarding_complete", "false");
    let handle = worker::spawn(s.db.clone(), claude_root(&s.projects));

    handle.wake();
    thread::sleep(Duration::from_secs(2));
    assert_eq!((count(&s.db, "usage_event"), count(&s.db, "usage_source")), (0, 0));
    assert_eq!(handle.observed(), Observed::default());

    // What `set_preference` does when onboarding finishes. Well inside the idle minute.
    set(&s.db, "onboarding_complete", "true");
    handle.wake();
    wait_for_calls(&s.db, 1, 15);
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
