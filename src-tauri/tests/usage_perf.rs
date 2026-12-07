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

use rusqlite::{params, Connection};
use serde_json::json;
use tauri_app_lib::annotations::{asset_annotations_on, AssetAnnotation, EngineReach};
use tauri_app_lib::mcp::dialect::McpServer;
use tauri_app_lib::mcp::discover::{discover_machine, Registration};
use tauri_app_lib::mcp::registry::ScopeTier;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::get_engine_key;
use tauri_app_lib::usage::show::{
    asset_usage, repo_usage, server_registrations, unused_assets, AssetUsage, ServerRegistration, ShowInput, UnusedAssets,
    UsageTarget,
};
use tauri_app_lib::{asset_usage_at, usage_query_at};
use tauri_app_lib::usage::store::{commit_batch, Commit, SourceRow, FIRST_READ_KEY};
use tauri_app_lib::usage::tail::{self, RootReport, Root, SourceState, MAX_LINE};
use tauri_app_lib::usage::worker::Observed;
use tauri_app_lib::usage::{Call, Engine, Kind};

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

/// A copy of a real OpenCode database, made with `sqlite3 <db> "VACUUM INTO '<copy>'"` (a plain copy drops the
/// `-wal`), named by `$USAGE_PERF_OPENCODE`. Returns at once when it is unset. Budget: an unchanged sweep under 250 ms
/// (docs/plans/2026-12-07-usage-unused-loosen-opencode.md, Task 9).
#[test]
#[ignore]
fn sweep_the_real_opencode_db() {
    let Some(copy) = std::env::var_os("USAGE_PERF_OPENCODE").map(PathBuf::from) else {
        println!("USAGE_PERF_OPENCODE is unset: nothing swept, and no budget checked");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("home/.local/share/opencode");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(&copy, dir.join("opencode.db")).unwrap();
    let db = store(&tmp.path().join("store"));
    let roots = vec![Root { engine: Engine::OpenCode, dir }];

    let first = timed_sweep(&db, &roots);
    let read = rows(&db);
    let unchanged = timed_sweep(&db, &roots);

    println!("opencode.db, {} MB: {read} rows; first sweep {first:?}, unchanged sweep {unchanged:?}", fs::metadata(&copy).unwrap().len() / MB as u64);
    assert!(read > 0, "the sweep read no calls, so what it measured is no sweep");
    assert_eq!(rows(&db), read, "an unchanged sweep added rows");
    assert!(unchanged < Duration::from_millis(250), "an unchanged sweep of OpenCode's database took {unchanged:?}");
}

const DAY: i64 = 86_400_000;

fn registration(engine: Engine, name: &str) -> Registration {
    let server = McpServer {
        findings: vec![],
        name: name.to_string(),
        command: "demo".to_string(),
        args: vec![],
        transport: "stdio".to_string(),
        env_keys: vec![],
        project_root: None,
        bridged: false,
        url_fingerprint: None,
    };
    Registration { server, host_id: engine.id(), tier: ScopeTier::Global, config_path: format!("/h/{}.json", engine.id()) }
}

/// The store the timed queries share: 300 skills, 30 subagents and 60 servers, some of each called, among 200,000
/// calls over 60 days from 2,000 skill names, the 60 servers' 1,200 tools and 30 subagents. Every call is made in one
/// linked repository, which has its own 10 skills, 3 subagents and a `.mcp.json` of 3 servers.
struct Big {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    db: PathBuf,
    conn: Connection,
    /// The linked repository's `roots.abs_path`.
    repo: String,
    annotations: Vec<AssetAnnotation>,
    regs: Vec<ServerRegistration>,
    observed: Observed,
    now: i64,
}

impl Big {
    fn input(&self) -> ShowInput<'_> {
        ShowInput { observed: &self.observed, annotations: &self.annotations, registrations: &self.regs, home: &self.home, now_ms: self.now }
    }
}

fn big() -> Big {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    let db = store(&base.join("store"));
    PreferencesStore::new(&db).unwrap().set_preference(FIRST_READ_KEY, "true").unwrap();
    let mut conn = Connection::open(&db).unwrap();
    // Files made now read as 40 days old.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 + 40 * DAY;

    let key = get_engine_key(Engine::ClaudeCode.id()).unwrap();
    conn.execute("INSERT INTO engines (key, display_name, config_root, detected_at) VALUES (?1, 'Claude Code', '/', 0)", [key]).unwrap();
    let claude = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO roots (kind, abs_path, engine_id, label, added_at) VALUES ('engine_global', ?1, ?2, 'Claude Code', 0)",
        params![home.join(".claude").to_string_lossy(), claude],
    )
    .unwrap();
    let root = conn.last_insert_rowid();
    let repo = base.join("work/demo");
    fs::create_dir_all(&repo).unwrap();
    conn.execute(
        "INSERT INTO roots (kind, abs_path, engine_id, label, added_at) VALUES ('project', ?1, NULL, 'demo', 0)",
        [repo.to_string_lossy()],
    )
    .unwrap();
    let project = conn.last_insert_rowid();
    let asset = |conn: &Connection, root: i64, engine: Option<i64>, scope: &str, category: &str, name: &str, path: &str| {
        conn.execute(
            "INSERT INTO assets (root_id, engine_id, category, scope, name, abs_path, parse_status, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'ok', 0, 0)",
            params![root, engine, category, scope, name, path],
        )
        .unwrap();
    };
    let skill_file = |dir: &Path| {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
        dir.to_string_lossy().into_owned()
    };
    let agent_file = |file: &Path| {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "---\nname: x\n---\n").unwrap();
        file.to_string_lossy().into_owned()
    };
    let mut annotations = Vec::new();
    for i in 0..300 {
        let path = skill_file(&home.join(format!(".claude/skills/skill-{i}")));
        asset(&conn, root, Some(claude), "global", "skill", &format!("skill-{i}"), &path);
        let reach = EngineReach {
            engine_id: claude,
            engine_key: key.to_string(),
            engine_name: "Claude Code".to_string(),
            reached: true,
            via_root: None,
            via_store: None,
            reason: None,
        };
        annotations.push(AssetAnnotation { asset_path: path, mechanism: "none".to_string(), reach: vec![reach], beyond: None });
    }
    for i in 0..30 {
        let path = agent_file(&home.join(format!(".claude/agents/agent-{i}.md")));
        asset(&conn, root, Some(claude), "global", "subagent", &format!("agent-{i}"), &path);
    }
    let mut found = Vec::new();
    for i in 0..60 {
        let (engine, name) = (if i % 2 == 0 { Engine::ClaudeCode } else { Engine::Codex }, format!("server-{i}"));
        asset(&conn, root, None, "global", "tool", &name, &format!("/h/{}.json:{name}", engine.id()));
        found.push(registration(engine, &name));
    }
    let regs = server_registrations(&found);

    // The repository's own: skill-300 to 303, agent-4 and agent-9 are called there, skill-304 to 309 and agent-5 are
    // not; of its servers, server-8 and server-10 are called and repo-only is not.
    for i in 300..310 {
        let path = skill_file(&repo.join(format!(".claude/skills/skill-{i}")));
        asset(&conn, project, Some(claude), "project", "skill", &format!("skill-{i}"), &path);
    }
    for i in [4, 5, 9] {
        let path = agent_file(&repo.join(format!(".claude/agents/agent-{i}.md")));
        asset(&conn, project, Some(claude), "project", "subagent", &format!("agent-{i}"), &path);
    }
    let mcp = repo.join(".mcp.json");
    fs::write(&mcp, r#"{"mcpServers":{"server-8":{"command":"demo"},"server-10":{"command":"demo"},"repo-only":{"command":"demo"}}}"#).unwrap();
    for name in ["server-8", "server-10", "repo-only"] {
        asset(&conn, project, None, "project", "tool", name, &format!("{}:{name}", mcp.display()));
    }

    // Some of each kind are called (12 servers from server-8 up, the skills whose number ends in 0 to 3, agent-4, 9
    // and 14); every other name is noise that matches nothing.
    let folder = repo.to_string_lossy().into_owned();
    let mut n = 0;
    let mut next = |i: usize| {
        n += 1;
        let ts = now - 60 * DAY + (i as i64 * 60 * DAY / 200_000);
        let (kind, name, tool) = match i % 10 {
            0..=3 => (Kind::Skill, format!("skill-{}", i % 2000), None),
            4..=7 => (Kind::Mcp, format!("server-{}", i % 30 * 2), Some(format!("tool_{}", i % 20))),
            8 => (Kind::Typed, format!("cmd-{}", i % 500), None),
            _ => (Kind::Agent, format!("agent-{}", i % 15), None),
        };
        Call { call_id: format!("c{n}"), ts_ms: ts, kind, name, tool, in_subagent: false, folder: Some(folder.clone()) }
    };
    let row = SourceRow { dev: 1, inode: 2, offset: 3, size: 4, mtime_ns: 5, skipped: 0 };
    for batch in 0..200 {
        let calls: Vec<Call> = (batch * 1000..(batch + 1) * 1000).map(&mut next).collect();
        let engine = if batch % 10 == 0 { Engine::Codex } else { Engine::ClaudeCode };
        assert_eq!(commit_batch(&mut conn, engine, &format!("s{batch}"), &format!("s{batch}"), &calls, &row).unwrap(), Commit::Written);
    }
    assert_eq!(rows(&db), 200_000);
    let observed = Observed(vec![
        RootReport { engine: Engine::ClaudeCode, dir: PathBuf::from("/s"), state: SourceState::Readable, blocked: None },
        RootReport { engine: Engine::Codex, dir: PathBuf::from("/s"), state: SourceState::Readable, blocked: None },
    ]);
    Big { _tmp: tmp, home, db, conn, repo: folder, annotations, regs, observed, now }
}

/// The list is timed alone.
#[test]
#[ignore = "timing, release build"]
fn the_unused_list_over_200k_calls() {
    let b = big();

    let start = Instant::now();
    let answer = unused_assets(&b.conn, &b.input()).unwrap();
    let elapsed = start.elapsed();

    let UnusedAssets::Ready(r) = answer else { panic!("not ready: {answer:?}") };
    println!(
        "unused list over {} calls: {elapsed:?}; {} skills, {} subagents, {} servers listed",
        rows(&b.db),
        r.figures.skills,
        r.figures.subagents,
        r.figures.servers
    );
    assert!(r.figures.skills > 0 && r.figures.subagents > 0 && r.figures.servers > 0, "the list was not read: {:?}", r.figures);
    assert!(elapsed < Duration::from_millis(300), "the unused list took {elapsed:?}");
}

/// Details for a server, timed alone: every call in the window is matched against the known servers.
#[test]
#[ignore = "timing, release build"]
fn server_details_over_200k_calls() {
    let b = big();

    let start = Instant::now();
    let answer = asset_usage(&b.conn, &b.input(), &UsageTarget::Server { name: "server-8".to_string() }, Some(20)).unwrap();
    let elapsed = start.elapsed();

    let Some(AssetUsage::Counted { calls: Some(f), .. }) = answer else { panic!("no figures: {answer:?}") };
    println!("server details over {} calls: {elapsed:?}; {} calls, {} tools called", rows(&b.db), f.total, f.tools_called.unwrap_or(0));
    assert!(f.total > 0, "the server's calls were not counted");
    assert!(elapsed < Duration::from_millis(300), "server details took {elapsed:?}");
}

/// The repository card, timed alone.
#[test]
#[ignore = "timing, release build"]
fn the_repository_card_over_200k_calls() {
    let b = big();

    let start = Instant::now();
    let answer = repo_usage(&b.conn, &b.input(), &b.repo).unwrap();
    let elapsed = start.elapsed();

    let card = answer.expect("a section");
    println!("repository card over {} calls: {elapsed:?}; rows {:?}", rows(&b.db), card.rows.iter().map(|r| (&r.name, r.calls)).collect::<Vec<_>>());
    assert!(card.rows.iter().any(|r| r.calls > 0), "no row has a call: {:?}", card.rows);
    assert!(elapsed < Duration::from_millis(300), "the repository card took {elapsed:?}");
}

/// Each command's whole path: discovery over a home holding the servers' config files, the annotations over the
/// store, then the query, as the commands run it (`usage_query_at`, `asset_usage_at`).
#[test]
#[ignore = "timing, release build"]
fn each_commands_whole_path_over_200k_calls() {
    let b = big();
    let claude: Vec<String> = (0..60).step_by(2).map(|i| format!(r#""server-{i}":{{"command":"demo"}}"#)).collect();
    fs::write(b.home.join(".claude.json"), format!(r#"{{"mcpServers":{{{}}}}}"#, claude.join(","))).unwrap();
    let codex: String = (1..60).step_by(2).map(|i| format!("[mcp_servers.server-{i}]\ncommand = \"demo\"\n\n")).collect();
    fs::create_dir_all(b.home.join(".codex")).unwrap();
    fs::write(b.home.join(".codex/config.toml"), codex).unwrap();
    // The annotations read the home folder through this variable, in this process only; nothing else here runs.
    std::env::set_var("HANGER_TEST_HOME", &b.home);
    let found = discover_machine(&b.home).registrations.len();
    let annotated = asset_annotations_on(&b.conn).unwrap().len();
    assert!(found >= 60 && annotated > 0, "discovery found {found} registrations, the annotations {annotated} assets");

    let timed = |what: &str, run: &dyn Fn() -> bool| {
        let start = Instant::now();
        let ok = run();
        let elapsed = start.elapsed();
        println!("{what}, whole path, over {} calls: {elapsed:?}", rows(&b.db));
        assert!(ok, "{what} answered nothing to time");
        elapsed
    };
    let list = timed("unused list", &|| {
        matches!(usage_query_at(&b.db, &b.home, &b.observed, b.now, |c, i, _| unused_assets(c, i)), Ok(UnusedAssets::Ready(_)))
    });
    let server = UsageTarget::Server { name: "server-8".to_string() };
    let details = timed("server details", &|| {
        matches!(asset_usage_at(&b.db, &b.home, &b.observed, b.now, &server), Ok(AssetUsage::Counted { calls: Some(_), .. }))
    });
    let card = timed("repository card", &|| {
        matches!(usage_query_at(&b.db, &b.home, &b.observed, b.now, |c, i, _| repo_usage(c, i, &b.repo)), Ok(Some(_)))
    });
    std::env::remove_var("HANGER_TEST_HOME");
    for (what, took) in [("unused list", list), ("server details", details), ("repository card", card)] {
        assert!(took < Duration::from_millis(300), "{what}'s whole path took {took:?}");
    }
}
