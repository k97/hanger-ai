//! Budgets for the sweep, all `#[ignore]`. Run in release, one at a time, with the machine's load noted:
//! `cargo test --release --test usage_perf -- --ignored --nocapture --test-threads=1`.
//!
//! The shapes follow `docs/plans/research/2026-12-03-invocation-usage-telemetry.md` §4: `tool_use` lines are 12% of
//! the bytes, about one call per 64 KB, and a few lines run past a megabyte. Every line is synthetic.
//!
//! Peak memory is measured outside the test harness: `generate_into_usage_perf_dir` writes the 270 MB (plus one line
//! just under the cap) into `$USAGE_PERF_DIR`, and `sweep_usage_perf_dir` sweeps it, run alone under
//! `/usr/bin/time -l`. Both return at once when the variable is unset.

use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde_json::json;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::usage::store::Commit;
use tauri_app_lib::usage::tail::{self, Root, MAX_LINE};
use tauri_app_lib::usage::Engine;

const TS: &str = "2026-11-01T10:00:00.000Z";
const MB: usize = 1024 * 1024;

fn store(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let db = dir.join("hanger.db");
    PreferencesStore::new(&db).unwrap().set_preference("onboarding_complete", "true").unwrap();
    db
}

fn root(home: &Path) -> Vec<Root> {
    vec![Root { engine: Engine::ClaudeCode, dir: home.join(".claude/projects") }]
}

fn call_line(id: &str, len: usize) -> String {
    let bare = json!({"type":"assistant","timestamp":TS,"cwd":"/work/demo","message":{"role":"assistant","content":[
        {"type":"tool_use","id":id,"name":"mcp__demo__search","input":{"q":""}}]}})
    .to_string();
    bare.replace(r#""q":"""#, &format!(r#""q":"{}""#, "q".repeat(len.saturating_sub(bare.len()))))
}

fn text_line(len: usize) -> String {
    let bare = json!({"type":"user","timestamp":TS,"cwd":"/work/demo","message":{"role":"user","content":""}}).to_string();
    bare.replace(r#""content":"""#, &format!(r#""content":"{}""#, "t".repeat(len.saturating_sub(bare.len()))))
}

/// About `bytes` of session lines: 12% of them `tool_use` lines of 8 KB, the rest 4 KB of prose.
fn write_session(path: &Path, tag: &str, bytes: usize, big_line: bool) -> usize {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut out = BufWriter::new(fs::OpenOptions::new().create(true).append(true).open(path).unwrap());
    let calls = bytes * 12 / 100 / (8 * 1024);
    let texts = (bytes - calls * 8 * 1024) / (4 * 1024);
    let text = text_line(4 * 1024 - 1);
    let step = (texts / calls.max(1)).max(1);
    let mut written = 0;
    for i in 0..texts {
        writeln!(out, "{text}").unwrap();
        if i % step == 0 && written < calls {
            writeln!(out, "{}", call_line(&format!("{tag}-{i}"), 8 * 1024 - 1)).unwrap();
            written += 1;
        }
    }
    if big_line {
        writeln!(out, "{}", text_line(2 * MB)).unwrap();
    }
    written
}

/// 45 files of 6 MB: 270 MB, a 34th of the 7.9 GB the research measured.
fn write_backfill(home: &Path) -> usize {
    (0..45)
        .map(|f| {
            let path = home.join(format!(".claude/projects/-work-p{}/s{f}.jsonl", f % 9));
            let big = f % 3 == 0;
            write_session(&path, &format!("f{f}"), 6 * MB - if big { 2 * MB } else { 0 }, big)
        })
        .sum()
}

fn dir_bytes(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir).into_iter().filter_map(Result::ok).filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

fn rows(db: &Path) -> i64 {
    Connection::open(db).unwrap().query_row("SELECT COUNT(*) FROM usage_event", [], |r| r.get(0)).unwrap()
}

fn timed_sweep(db: &Path, roots: &[Root]) -> Duration {
    let start = Instant::now();
    let commit = tail::sweep(db, roots, &mut |_| {}).unwrap();
    let took = start.elapsed();
    assert_eq!(commit, Commit::Written);
    took
}

#[test]
#[ignore]
fn backfill_of_270_mb_takes_at_most_one_second() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let calls = write_backfill(&home);
    let db = store(&tmp.path().join("store"));

    let took = timed_sweep(&db, &root(&home));

    println!("backfill: {} MB, 45 files, {calls} calls written, {} rows, first sweep {took:?}", dir_bytes(&home) / MB as u64, rows(&db));
    assert_eq!(rows(&db), calls as i64);
    assert!(took <= Duration::from_secs(1), "first sweep of 270 MB took {took:?}");

    // The worst minute measured: 26 MB appended across 12 files.
    let unchanged = timed_sweep(&db, &root(&home));
    let before = rows(&db);
    let appended: usize = (0..12)
        .map(|f| write_session(&home.join(format!(".claude/projects/-work-p{}/s{f}.jsonl", f % 9)), &format!("a{f}"), 26 * MB / 12, false))
        .sum();
    let took = timed_sweep(&db, &root(&home));
    let over = took.saturating_sub(unchanged);

    println!("append: 26 MB over 12 files, {appended} calls, unchanged sweep {unchanged:?}, sweep after the append {took:?}, over {over:?}");
    assert_eq!(rows(&db) - before, appended as i64);
    assert!(over <= Duration::from_millis(25), "26 MB appended cost {over:?} over an unchanged sweep");
}

#[test]
#[ignore]
fn sixteen_hundred_one_call_files_and_then_nothing_changed() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    for f in 0..1600 {
        let dir = home.join(format!(".claude/projects/-work-p{}", f % 40));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("s{f}.jsonl")), format!("{}\n{}\n", text_line(1024), call_line(&format!("c{f}"), 2048))).unwrap();
    }
    let db = store(&tmp.path().join("store"));

    let first = timed_sweep(&db, &root(&home));
    let unchanged = timed_sweep(&db, &root(&home));

    println!("1,600 files: {} rows, one commit per file; first sweep {first:?}, unchanged sweep {unchanged:?}", rows(&db));
    assert_eq!(rows(&db), 1600);
    assert!(first <= Duration::from_secs(30), "first sweep of 1,600 files took {first:?}");
    assert!(unchanged <= Duration::from_millis(50), "unchanged sweep of 1,600 files took {unchanged:?}");
}

fn perf_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("USAGE_PERF_DIR").map(PathBuf::from);
    if dir.is_none() {
        println!("USAGE_PERF_DIR is unset: nothing generated or swept, and no budget checked");
    }
    dir
}

#[test]
#[ignore]
fn generate_into_usage_perf_dir() {
    let Some(dir) = perf_dir() else { return };
    let home = dir.join("home");
    let calls = write_backfill(&home);
    // One line just under the cap that the prefilter passes, its bulk an escaped string in a field the parser
    // ignores, as a Write call's file body is: an escape keeps serde from borrowing it, so the untagged content
    // buffer copies it.
    let bare = call_line("near-cap", 0);
    let unit = r#"fn x() {\n    \"y\"\n}\n"#;
    let body = unit.repeat((MAX_LINE - 64 - bare.len()) / unit.len());
    let near_cap = bare.replace(r#""q":"""#, &format!(r#""q":"{body}""#));
    assert!(near_cap.len() < MAX_LINE);
    let big = home.join(".claude/projects/-work-big");
    fs::create_dir_all(&big).unwrap();
    fs::write(big.join("big.jsonl"), format!("{near_cap}\n")).unwrap();
    println!("generated {} MB, {} calls, near-cap line {} bytes", dir_bytes(&home) / MB as u64, calls + 1, near_cap.len());
}

#[test]
#[ignore]
fn sweep_usage_perf_dir() {
    let Some(dir) = perf_dir() else { return };
    let db = store(&dir.join("store"));
    let before = rows(&db);
    let took = timed_sweep(&db, &root(&dir.join("home")));
    assert!(rows(&db) > before, "the sweep read no calls, so what it measured is no sweep; a used $USAGE_PERF_DIR/store does this");
    println!("swept {} MB: {} rows in {took:?}", dir_bytes(&dir.join("home")) / MB as u64, rows(&db));
}
