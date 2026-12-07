//! One asset's usage: which engines' lines it gets, what they count and from when.
//!
//! The store is a temp `PreferencesStore`; inventory rows go in by SQL, and every `usage_event` row through
//! `store::commit_batch`. Annotations are built by hand: `annotations::asset_annotations_on` reads the real home.

mod common;
use common::usage as fx;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use tauri_app_lib::annotations::{AssetAnnotation, EngineReach};
use tauri_app_lib::mcp::dialect::McpServer;
use tauri_app_lib::mcp::discover::Registration;
use tauri_app_lib::mcp::registry::ScopeTier;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::get_engine_key;
use tauri_app_lib::usage::show::{
    asset_usage, dated_ms, repo_of, repo_usage, server_registrations, unused_assets, AlsoLoads, AssetUsage, CallFigures,
    EngineLine, EngineSince, NotShown, RepoRow, RepoUsage, ServerRegistration, ShowInput, UnusedAssets, UnusedReady,
    UnusedTab, UnusedTabs, UsageTarget,
};
use tauri_app_lib::usage::store::{clear_history, commit_batch, SourceRow, COUNTING_KEY, FIRST_READ_KEY};
use tauri_app_lib::usage::tail::{RootReport, SourceState};
use tauri_app_lib::usage::worker::Observed;
use tauri_app_lib::usage::{claude, Call, Engine, Kind};

const DAY: i64 = 86_400_000;
const NOW: i64 = 1_800_000_000_000;
const ROW: SourceRow = SourceRow { dev: 1, inode: 2, offset: 3, size: 4, mtime_ns: 5, skipped: 0 };

struct S {
    _tmp: tempfile::TempDir,
    /// The temp folder, canonical, so stored paths match what `fs::canonicalize` returns.
    base: PathBuf,
    home: PathBuf,
    db: PathBuf,
    conn: Connection,
}

/// A store with onboarding finished and the first read done, and a temp home.
fn store() -> S {
    store_with(true)
}

fn store_with(first_read: bool) -> S {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    fs::create_dir_all(&home).unwrap();
    let db = base.join("hanger.db");
    let prefs = PreferencesStore::new(&db).unwrap();
    prefs.set_preference("onboarding_complete", "true").unwrap();
    if first_read {
        prefs.set_preference(FIRST_READ_KEY, "true").unwrap();
    }
    let conn = Connection::open(&db).unwrap();
    S { _tmp: tmp, base, home, db, conn }
}

impl S {
    fn engine_row(&self, key: &str, name: &str) -> i64 {
        self.conn
            .execute(
                "INSERT INTO engines (key, display_name, config_root, detected_at) VALUES (?1, ?2, '/', 0)",
                params![key, name],
            )
            .unwrap();
        self.conn.last_insert_rowid()
    }

    fn claude(&self) -> i64 {
        self.engine_row(get_engine_key(Engine::ClaudeCode.id()).unwrap(), "Claude Code")
    }

    fn root(&self, kind: &str, path: &Path, engine_id: Option<i64>, label: &str) -> i64 {
        fs::create_dir_all(path).unwrap();
        self.conn
            .execute(
                "INSERT INTO roots (kind, abs_path, engine_id, label, added_at) VALUES (?1, ?2, ?3, ?4, 0)",
                params![kind, path.to_string_lossy(), engine_id, label],
            )
            .unwrap();
        self.conn.last_insert_rowid()
    }

    fn asset(&self, root_id: i64, engine_id: Option<i64>, category: &str, name: &str, abs_path: &str) {
        self.conn
            .execute(
                "INSERT INTO assets (root_id, engine_id, category, scope, name, abs_path, parse_status, first_seen, last_seen)
                 VALUES (?1, ?2, ?3, 'global', ?4, ?5, 'ok', 0, 0)",
                params![root_id, engine_id, category, name, abs_path],
            )
            .unwrap();
    }

    /// A skill folder on disk and its row; returns its path.
    fn skill(&self, root_id: i64, engine_id: Option<i64>, dir: &Path, name: &str) -> String {
        fs::create_dir_all(dir).unwrap();
        let path = dir.to_string_lossy().into_owned();
        self.asset(root_id, engine_id, "skill", name, &path);
        path
    }

    /// Claude Code's global root under the temp home, with its engine row.
    fn claude_root(&self) -> (i64, i64) {
        let claude = self.claude();
        (claude, self.root("engine_global", &self.home.join(".claude"), Some(claude), "Claude Code"))
    }

    /// Every `usage_event` row goes in here, one session per call.
    fn held(&mut self, engine: Engine, session: &str, calls: &[Call]) {
        commit_batch(&mut self.conn, engine, session, session, calls, &ROW).unwrap();
    }

    fn usage(&self, input: &ShowInput, target: &UsageTarget, tool_count: Option<usize>) -> AssetUsage {
        asset_usage(&self.conn, input, target, tool_count).unwrap().expect("a known asset")
    }
}

fn call(kind: Kind, name: &str, tool: Option<&str>, ts_ms: i64, folder: Option<&str>) -> Call {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    Call {
        call_id: format!("c{}", NEXT.fetch_add(1, Ordering::SeqCst)),
        ts_ms,
        kind,
        name: name.to_string(),
        tool: tool.map(str::to_string),
        in_subagent: false,
        folder: folder.map(str::to_string),
    }
}

fn skill_call(name: &str, ts_ms: i64) -> Call {
    call(Kind::Skill, name, None, ts_ms, None)
}

fn mcp_call(server: &str, tool: &str, ts_ms: i64) -> Call {
    call(Kind::Mcp, server, Some(tool), ts_ms, None)
}

fn asset(path: &str) -> UsageTarget {
    UsageTarget::Asset { path: path.to_string() }
}

fn server(name: &str) -> UsageTarget {
    UsageTarget::Server { name: name.to_string() }
}

fn input<'a>(s: &'a S, observed: &'a Observed, annotations: &'a [AssetAnnotation], regs: &'a [ServerRegistration]) -> ShowInput<'a> {
    ShowInput { observed, annotations, registrations: regs, home: &s.home, now_ms: NOW }
}

fn report(engine: Engine, state: SourceState) -> RootReport {
    RootReport { engine, dir: PathBuf::from("/sessions"), state, blocked: None }
}

fn readable() -> Observed {
    Observed(vec![report(Engine::ClaudeCode, SourceState::Readable), report(Engine::Codex, SourceState::Readable)])
}

fn claude_blocked() -> Observed {
    Observed(vec![report(Engine::ClaudeCode, SourceState::BlockedByMacos), report(Engine::Codex, SourceState::Readable)])
}

struct Counted {
    since_ms: Option<i64>,
    calls: Option<CallFigures>,
    engines: Vec<EngineLine>,
    preloaded: bool,
}

impl Counted {
    fn f(&self) -> &CallFigures {
        self.calls.as_ref().expect("figures")
    }

    fn line(&self, key: &str) -> &EngineLine {
        let keys: Vec<&str> = self.engines.iter().map(|l| l.engine_key.as_str()).collect();
        self.engines.iter().find(|l| l.engine_key == key).unwrap_or_else(|| panic!("no {key} line, only {keys:?}"))
    }
}

fn counted(u: AssetUsage) -> Counted {
    match u {
        AssetUsage::Counted { since_ms, calls, engines, preloaded } => Counted { since_ms, calls, engines, preloaded },
        other => panic!("not counted: {other:?}"),
    }
}

fn registration(host: &'static str, name: &str, config_path: &str) -> Registration {
    Registration {
        server: McpServer {
            findings: vec![],
            name: name.to_string(),
            command: "demo".to_string(),
            args: vec![],
            transport: "stdio".to_string(),
            env_keys: vec![],
            project_root: None,
            bridged: false,
            url_fingerprint: None,
        },
        host_id: host,
        tier: ScopeTier::Global,
        config_path: config_path.to_string(),
    }
}

/// A server Claude Code and Codex both declare.
fn both_hosts(name: &str) -> Vec<ServerRegistration> {
    let claude = registration(Engine::ClaudeCode.id(), name, "/h/.claude.json");
    let codex = registration(Engine::Codex.id(), name, "/h/.codex/config.toml");
    server_registrations(&[claude, codex])
}

fn reach(key: &str, name: &str, reached: bool) -> EngineReach {
    EngineReach {
        engine_id: 0,
        engine_key: key.to_string(),
        engine_name: name.to_string(),
        reached,
        via_root: None,
        via_store: None,
        reason: None,
    }
}

#[test]
fn a_call_the_recorder_wrote_reaches_its_engines_line() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let path = s.skill(root, Some(claude), &s.home.join(".claude/skills/probe"), "probe");
    s.held(Engine::ClaudeCode, "a", &[skill_call("probe", NOW - DAY)]);

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &asset(&path), None));

    assert_eq!((c.f().total, c.line("claude_code").calls), (1, Some(1)));
    assert_eq!(c.engines.len(), 1, "one line per engine, whichever way its id was spelled");
}

#[test]
fn a_registry_host_gets_the_underscore_key() {
    let found = [
        registration("claude-code", "demo", "/h/.claude.json"),
        registration("codex", "demo", "/h/.codex/config.toml"),
        registration("claude-desktop", "demo", "/h/Library/Application Support/Claude/claude_desktop_config.json"),
    ];
    let regs = server_registrations(&found);
    let keys: Vec<String> = regs.iter().map(|r| r.engine_key.clone()).collect();

    assert_eq!(keys, ["claude_code", "codex", "claude_desktop"]);
    assert_eq!(get_engine_key(Engine::ClaudeCode.id()), Some(keys[0].as_str()));
    assert_eq!(get_engine_key(Engine::Codex.id()), Some(keys[1].as_str()));
    assert_eq!(regs[2].engine_name, "Claude Desktop");
    assert_eq!(regs[1].config_path, "/h/.codex/config.toml");
}

#[test]
fn a_call_by_a_per_skill_links_name_is_counted() {
    let mut s = store();
    let store_dir = s.home.join(".agents/skills");
    let root = s.root("engine_global", &store_dir, None, ".agents");
    let path = s.skill(root, None, &store_dir.join("probe-folder"), "probe-skill");
    fs::create_dir_all(s.home.join(".claude/skills")).unwrap();
    symlink(&path, s.home.join(".claude/skills/probe-link")).unwrap();
    s.held(Engine::ClaudeCode, "a", &[skill_call("probe-link", NOW - DAY)]);

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &asset(&path), None));

    assert_eq!(c.f().total, 1);
}

#[test]
fn no_held_call_is_hidden_and_a_later_engine_says_its_own_date() {
    let mut s = store();
    s.held(Engine::ClaudeCode, "a", &[mcp_call("other", "look", NOW - 5 * DAY)]);
    s.held(Engine::Codex, "b", &[mcp_call("other", "look", NOW - 40 * DAY), mcp_call("shared", "look", NOW - 20 * DAY)]);
    let regs = both_hosts("shared");

    let c = counted(s.usage(&input(&s, &readable(), &[], &regs), &server("shared"), None));

    assert_eq!((c.since_ms, c.f().total), (Some(NOW - 30 * DAY), 1));
    assert_eq!((c.line("codex").calls, c.line("codex").since_ms), (Some(1), None));
    assert_eq!((c.line("claude_code").calls, c.line("claude_code").since_ms), (Some(0), Some(NOW - 5 * DAY)));
}

#[test]
fn an_engine_with_no_history_prints_no_zero() {
    let mut s = store();
    s.held(Engine::ClaudeCode, "a", &[mcp_call("other", "look", NOW - 40 * DAY)]);
    let regs = both_hosts("shared");

    let c = counted(s.usage(&input(&s, &readable(), &[], &regs), &server("shared"), None));

    assert_eq!((c.line("codex").calls, c.line("codex").nothing_held), (None, true));
    assert_eq!((c.line("claude_code").calls, c.line("claude_code").nothing_held), (Some(0), false));
}

#[test]
fn a_blocked_engines_held_call_is_still_shown() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let path = s.skill(root, Some(claude), &s.home.join(".claude/skills/probe"), "probe");
    s.held(Engine::ClaudeCode, "a", &[skill_call("probe", NOW - 3 * DAY)]);

    let c = counted(s.usage(&input(&s, &claude_blocked(), &[], &[]), &asset(&path), None));

    let line = c.line("claude_code");
    assert_eq!((c.f().total, line.calls, line.unread), (1, Some(1), true));
}

#[test]
fn before_the_first_sweep_no_engine_is_read_now() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let quiet = s.skill(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    let called = s.skill(root, Some(claude), &s.home.join(".claude/skills/called"), "called");
    s.held(Engine::ClaudeCode, "a", &[skill_call("unrelated", NOW - 40 * DAY), skill_call("called", NOW - DAY)]);
    let nothing_seen = Observed::default();
    let i = input(&s, &nothing_seen, &[], &[]);

    // The folder may be blocked since the last launch: no 0, which would read "No calls from Claude Code".
    let line = counted(s.usage(&i, &asset(&quiet), None)).line("claude_code").clone();
    assert_eq!((line.calls, line.nothing_held, line.unread), (None, false, false));
    let line = counted(s.usage(&i, &asset(&called), None)).line("claude_code").clone();
    assert_eq!((line.calls, line.unread), (Some(1), true));
}

#[test]
fn a_server_declared_only_in_a_repository_counts_its_calls() {
    let mut s = store();
    let repo = s.base.join("repo");
    let root = s.root("project", &repo, None, "repo");
    fs::write(repo.join(".mcp.json"), r#"{"mcpServers":{"repo-only":{"command":"demo"}}}"#).unwrap();
    s.asset(root, None, "tool", "repo-only", &format!("{}:repo-only", repo.join(".mcp.json").display()));
    s.held(Engine::ClaudeCode, "a", &[mcp_call("repo-only", "look", NOW - DAY)]);

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &server("repo-only"), None));

    assert_eq!((c.f().total, c.line("claude_code").calls), (1, Some(1)));
    assert!(!c.line("vscode").counts_kind);
}

#[test]
fn a_preloaded_skill_says_so_and_another_does_not() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let named = s.skill(root, Some(claude), &s.home.join(".claude/skills/named"), "named");
    let other = s.skill(root, Some(claude), &s.home.join(".claude/skills/other"), "other");
    let agent = s.home.join(".claude/agents/helper.md");
    fs::create_dir_all(agent.parent().unwrap()).unwrap();
    fs::write(&agent, "---\nname: helper\nskills:\n  - named\n---\nBody.\n").unwrap();
    s.asset(root, Some(claude), "subagent", "helper", &agent.to_string_lossy());
    // History, so the answer is Counted rather than "nothing held".
    s.held(Engine::ClaudeCode, "a", &[skill_call("unrelated", NOW - 10 * DAY)]);
    let observed = readable();
    let i = input(&s, &observed, &[], &[]);
    let preloaded = |path: &str| counted(s.usage(&i, &asset(path), None)).preloaded;

    assert_eq!((preloaded(&named), preloaded(&other)), (true, false));
}

#[test]
fn a_call_in_a_nested_repository_belongs_to_the_inner_one() {
    assert_eq!(repo_of("/r/app/site/src", &["/r/app".into(), "/r/app/site".into()]), Some("/r/app/site"));
    assert_eq!(repo_of("/r/application", &["/r/app".into()]), None);
}

#[test]
fn counting_off_then_unread_then_empty_say_so() {
    let set_up = |first_read: bool| {
        let s = store_with(first_read);
        let (claude, root) = s.claude_root();
        let path = s.skill(root, Some(claude), &s.home.join(".claude/skills/probe"), "probe");
        (s, path)
    };
    let usage = |(s, path): &(S, String)| s.usage(&input(s, &readable(), &[], &[]), &asset(path), None);

    // Calls are written first, then counting is turned off.
    let mut off = set_up(true);
    off.0.held(Engine::ClaudeCode, "a", &[skill_call("probe", NOW - DAY)]);
    PreferencesStore::new(&off.0.db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();
    let unread = set_up(false);
    let read_nothing = set_up(true);

    assert_eq!(usage(&off), AssetUsage::Off);
    assert_eq!(usage(&unread), AssetUsage::NotReadYet);
    assert_eq!(usage(&read_nothing), AssetUsage::NoCallsHeld { engines: vec!["Claude Code".to_string()] });
}

#[test]
fn a_skills_figures_split_model_and_typed_and_ignore_older_calls() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let path = s.skill(root, Some(claude), &s.home.join(".claude/skills/deploy"), "deploy");
    let ledger = s.base.join("work/ledger-web");
    s.root("project", &ledger, None, "ledger-web");
    let inside = ledger.join("src/app").to_string_lossy().into_owned();
    s.held(Engine::ClaudeCode, "a", &[skill_call("deploy", NOW - 31 * DAY), skill_call("deploy", NOW - 10 * DAY)]);
    s.held(
        Engine::ClaudeCode,
        "b",
        &[call(Kind::Typed, "deploy", None, NOW - 5 * DAY, None), call(Kind::Skill, "deploy", None, NOW - DAY, Some(&inside))],
    );

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &asset(&path), None));
    let f = c.f();

    assert_eq!((f.total, f.by_model, f.typed, f.sessions), (3, 2, 1, 2));
    let last = f.last.as_ref().unwrap();
    assert_eq!((last.ts_ms, last.repo.as_deref()), (NOW - DAY, Some("ledger-web")));
    assert_eq!((f.tools_called, f.tool_count), (None, None));
}

#[test]
fn since_is_the_first_held_call_when_history_is_short() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let path = s.skill(root, Some(claude), &s.home.join(".claude/skills/probe"), "probe");
    s.held(Engine::ClaudeCode, "a", &[skill_call("other", NOW - 10 * DAY)]);

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &asset(&path), None));

    assert_eq!(c.since_ms, Some(NOW - 10 * DAY));
    assert_eq!(c.line("claude_code").since_ms, None, "a line that starts with the section says no date of its own");
}

#[test]
fn after_clear_since_is_the_clear_and_calls_are_zero() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let path = s.skill(root, Some(claude), &s.home.join(".claude/skills/probe"), "probe");
    s.held(Engine::ClaudeCode, "a", &[skill_call("probe", NOW - 20 * DAY)]);
    clear_history(&mut s.conn, NOW - 2 * DAY).unwrap();

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &asset(&path), None));

    assert_eq!((c.since_ms, c.f().total), (Some(NOW - 2 * DAY), 0));
}

#[test]
fn an_uncounted_loader_and_a_blocked_folder_read_not_counted() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let store_dir = s.home.join(".agents/skills");
    let shared = s.root("engine_global", &store_dir, None, ".agents");
    let read_by_gemini = s.skill(shared, None, &store_dir.join("gem"), "gem");
    let annotations = [AssetAnnotation {
        asset_path: read_by_gemini.clone(),
        mechanism: "none".to_string(),
        reach: vec![reach("gemini", "Gemini CLI", true), reach("cursor", "Cursor", false)],
        beyond: None,
    }];
    let claudes = s.skill(root, Some(claude), &s.home.join(".claude/skills/probe"), "probe");
    // The blocked engine holds history, and no call to this asset.
    s.held(Engine::ClaudeCode, "a", &[skill_call("other", NOW - 3 * DAY)]);

    let gemini = counted(s.usage(&input(&s, &readable(), &annotations, &[]), &asset(&read_by_gemini), None));
    let blocked = counted(s.usage(&input(&s, &claude_blocked(), &[], &[]), &asset(&claudes), None));

    assert_eq!((gemini.line("gemini").calls, gemini.line("gemini").counts_kind), (None, false));
    assert!(gemini.engines.iter().all(|l| l.engine_key != "cursor"), "an engine the asset does not reach is no loader");
    let line = blocked.line("claude_code");
    assert_eq!((line.calls, line.counts_kind, line.nothing_held), (None, true, false));
    assert_eq!(blocked.calls, None);
}

#[test]
fn a_server_counts_both_engines_and_its_tools() {
    let mut s = store();
    let claude: Vec<Call> = (0..104).map(|i| mcp_call("github", &format!("tool{}", i % 6), NOW - DAY - i)).collect();
    let codex: Vec<Call> = (0..8).map(|i| mcp_call("github", &format!("tool{}", i % 3), NOW - DAY - i)).collect();
    s.held(Engine::ClaudeCode, "a", &claude);
    s.held(Engine::Codex, "b", &codex);
    let regs = both_hosts("github");

    let c = counted(s.usage(&input(&s, &readable(), &[], &regs), &server("github"), Some(18)));
    let f = c.f();

    assert_eq!((f.total, f.tools_called, f.tool_count), (112, Some(6), Some(18)));
    assert_eq!((c.line("claude_code").calls, c.line("codex").calls), (Some(104), Some(8)));
}

#[test]
fn two_skills_of_one_name_both_count_the_call() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let a = s.skill(root, Some(claude), &s.home.join(".claude/skills/dup"), "dup");
    let b = s.skill(root, Some(claude), &s.home.join(".claude/skills/dup-copy"), "dup");
    s.held(Engine::ClaudeCode, "a", &[skill_call("dup", NOW - DAY)]);
    let observed = readable();
    let i = input(&s, &observed, &[], &[]);
    let total = |path: &str| counted(s.usage(&i, &asset(path), None)).f().total;

    assert_eq!((total(&a), total(&b)), (1, 1));
}

#[test]
fn a_rule_has_no_usage() {
    let s = store();
    let (claude, root) = s.claude_root();
    let rule = s.home.join(".claude/CLAUDE.md");
    fs::write(&rule, "# rules\n").unwrap();
    let rule_path = rule.to_string_lossy().into_owned();
    s.asset(root, Some(claude), "rule", "CLAUDE.md", &rule_path);
    let observed = readable();

    assert_eq!(asset_usage(&s.conn, &input(&s, &observed, &[], &[]), &asset(&rule_path), None).unwrap(), None);
    assert_eq!(asset_usage(&s.conn, &input(&s, &observed, &[], &[]), &asset("/nowhere"), None).unwrap(), None);
}

// The unused list. Its "older than 30 days" reads each file's birth time, so these tests run on the real clock:
// `later()` is 40 days on, which ages every temp file without touching it; `real_now()` leaves a fresh file young.

fn real_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

fn later() -> i64 {
    real_now() + 40 * DAY
}

fn at<'a>(s: &'a S, observed: &'a Observed, annotations: &'a [AssetAnnotation], regs: &'a [ServerRegistration], now: i64) -> ShowInput<'a> {
    ShowInput { observed, annotations, registrations: regs, home: &s.home, now_ms: now }
}

impl S {
    /// A skill folder with its `SKILL.md`, which is what makes it exist.
    fn skill_md(&self, root_id: i64, engine_id: Option<i64>, dir: &Path, name: &str) -> String {
        let path = self.skill(root_id, engine_id, dir, name);
        fs::write(dir.join("SKILL.md"), format!("---\nname: {name}\n---\n")).unwrap();
        path
    }

    /// A subagent file and its row.
    fn subagent(&self, root_id: i64, engine_id: Option<i64>, name: &str, body: &str) -> String {
        let file = self.home.join(format!(".claude/agents/{name}.md"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, body).unwrap();
        let path = file.to_string_lossy().into_owned();
        self.asset(root_id, engine_id, "subagent", name, &path);
        path
    }

    /// A server's global tool row, which makes it a candidate and dates it (first seen at 0).
    fn server_row(&self, root_id: i64, name: &str) {
        self.asset(root_id, None, "tool", name, &format!("/h/.claude.json:{name}"));
    }

    /// One held call `days` before `now`, so the engine's history starts there.
    fn history(&mut self, engine: Engine, days: i64, now: i64) {
        self.held(engine, &format!("history-{}", engine.id()), &[call(Kind::Typed, "history-only", None, now - days * DAY, None)]);
    }

    fn unused(&self, input: &ShowInput) -> UnusedAssets {
        unused_assets(&self.conn, input).unwrap()
    }
}

fn ready(u: UnusedAssets) -> UnusedReady {
    match u {
        UnusedAssets::Ready(r) => r,
        other => panic!("not ready: {other:?}"),
    }
}

fn claude_only(name: &str) -> Registration {
    registration(Engine::ClaudeCode.id(), name, "/h/.claude.json")
}

fn none_hidden() -> NotShown {
    NotShown { uncounted: 0, waiting: 0, newer: 0 }
}

#[test]
fn a_quiet_old_claude_only_skill_is_listed_and_a_called_one_is_not() {
    // The positive half fails if the engine ids are not mapped: no history is found and nothing is listed.
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/called"), "called");
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::ClaudeCode, "a", &[skill_call("called", now - DAY)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.paths, [quiet]);
    assert_eq!((r.figures.total, r.figures.skills, r.since_ms), (1, 1, now - 30 * DAY));
    assert_eq!(r.tabs.total.engines, ["Claude Code"]);
}

#[test]
fn the_list_names_a_skill_by_its_ok_global_row_as_the_card_does() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    // A failed row first, under another name; the folder and the file name neither of the two.
    let dir = s.home.join(".claude/skills/folder-name");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), "---\nname: front-name\n---\n").unwrap();
    let path = dir.to_string_lossy().into_owned();
    s.conn
        .execute(
            "INSERT INTO assets (root_id, engine_id, category, scope, name, abs_path, parse_status, first_seen, last_seen)
             VALUES (?1, ?2, 'skill', 'global', 'early-name', ?3, 'failed', 0, 0)",
            params![root, claude, path],
        )
        .unwrap();
    s.asset(root, Some(claude), "skill", "stored-name", &path);
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::ClaudeCode, "a", &[skill_call("stored-name", now - DAY)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.paths, [quiet], "a call by the ok row's name keeps the skill off");
}

#[test]
fn a_call_by_folder_name_link_name_or_qualified_name_keeps_a_skill_off_the_list() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let skills = s.home.join(".claude/skills");
    let quiet = s.skill_md(root, Some(claude), &skills.join("quiet"), "quiet");
    s.skill_md(root, Some(claude), &skills.join("by-folder"), "front-matter-name");
    let linked = s.skill_md(root, Some(claude), &skills.join("linked-real"), "linked-real");
    symlink(&linked, skills.join("by-link")).unwrap();
    s.skill_md(root, Some(claude), &skills.join("deploy"), "deploy");
    s.history(Engine::ClaudeCode, 40, now);
    s.held(
        Engine::ClaudeCode,
        "a",
        &[skill_call("by-folder", now - DAY), skill_call("by-link", now - DAY), call(Kind::Typed, "apps/web:deploy", None, now - DAY, None)],
    );

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.paths, [quiet]);
}

#[test]
fn a_skill_a_subagent_preloads_is_not_listed() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/named"), "named");
    s.subagent(root, Some(claude), "helper", "---\nname: helper\nskills: named\n---\nBody.\n");
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::ClaudeCode, "a", &[call(Kind::Agent, "helper", None, now - DAY, None)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!((r.paths, r.tabs.total.not_shown), (vec![quiet], none_hidden()));
}

#[test]
fn before_the_first_sweep_of_a_launch_the_answer_is_pending() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/used-yesterday"), "used-yesterday");
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::ClaudeCode, "a", &[skill_call("used-yesterday", now - DAY)]);
    let unread = store_with(false);

    assert_eq!(s.unused(&at(&s, &Observed::default(), &[], &[], now)), UnusedAssets::Pending);
    assert_eq!(unread.unused(&at(&unread, &readable(), &[], &[], now)), UnusedAssets::Pending);
    PreferencesStore::new(&s.db).unwrap().set_preference(COUNTING_KEY, "false").unwrap();
    assert_eq!(s.unused(&at(&s, &readable(), &[], &[], now)), UnusedAssets::Off);
}

#[test]
fn with_no_engine_read_now_a_refusal_says_blocked_and_none_says_short() {
    let mut s = store();
    let now = later();
    s.history(Engine::ClaudeCode, 40, now);
    let refused = Observed(vec![report(Engine::ClaudeCode, SourceState::BlockedByMacos), report(Engine::Codex, SourceState::NotReadable)]);
    let missing = Observed(vec![report(Engine::ClaudeCode, SourceState::Missing), report(Engine::Codex, SourceState::Missing)]);

    assert_eq!(s.unused(&at(&s, &refused, &[], &[], now)), UnusedAssets::Blocked);
    assert_eq!(s.unused(&at(&s, &missing, &[], &[], now)), UnusedAssets::ShortHistory { held_since_ms: None });
}

#[test]
fn a_blocked_claude_folder_lists_no_claude_asset_and_counts_it_as_waiting() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.server_row(root, "codex-srv");
    let regs = server_registrations(&[registration(Engine::Codex.id(), "codex-srv", "/h/.codex/config.toml")]);
    s.history(Engine::ClaudeCode, 40, now);
    s.history(Engine::Codex, 40, now);

    let r = ready(s.unused(&at(&s, &claude_blocked(), &[], &regs, now)));

    assert_eq!((r.paths.len(), r.server_names.clone()), (0, vec!["codex-srv".to_string()]));
    assert_eq!((r.tabs.total.not_shown.uncounted, r.tabs.total.not_shown.waiting), (0, 1));
    assert_eq!(r.tabs.total.engines, ["Codex"]);
}

#[test]
fn an_engine_with_five_days_of_history_waits_while_another_has_forty() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.server_row(root, "codex-only");
    let found = [registration(Engine::Codex.id(), "codex-only", "/h/.codex/config.toml")];
    let regs = server_registrations(&found);
    s.history(Engine::ClaudeCode, 5, now);
    s.history(Engine::Codex, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!((r.paths.len(), r.server_names.clone(), r.tabs.total.not_shown.waiting), (0, vec!["codex-only".to_string()], 1));
    assert_eq!((r.registrations, r.figures.registrations), (vec!["/h/.codex/config.toml:codex-only".to_string()], 1));
}

#[test]
fn an_asset_nothing_loads_is_neither_listed_nor_counted() {
    // Decided: an asset no engine loads is left off the unused list (docs/plans/2026-12-03-usage-slice2-decisions.md, round 5).
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    let loose = s.base.join("loose");
    let nobody = s.root("engine_global", &loose, None, "loose");
    s.skill_md(nobody, None, &loose.join("orphan"), "orphan");
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!((r.paths, r.tabs.total.not_shown), (vec![quiet], none_hidden()));
}

#[test]
fn two_servers_sharing_a_prefix_are_both_used_by_one_call() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    for name in ["github", "github__issues", "quiet-srv"] {
        s.server_row(root, name);
    }
    let regs = server_registrations(&[claude_only("github"), claude_only("github__issues"), claude_only("quiet-srv")]);
    s.history(Engine::ClaudeCode, 40, now);
    // Recorded split at its first "__": `mcp__github__issues__list`.
    s.held(Engine::ClaudeCode, "a", &[mcp_call("github", "issues__list", now - DAY)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!(r.server_names, ["quiet-srv"]);
}

#[test]
fn a_connector_call_keeps_its_server_out_of_every_bucket() {
    // A connector's claude_ai loader is never counted, so it is never listed either way; what the call changes is
    // whether it adds to `uncounted`. Only the uncalled one does.
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "Claude Docs");
    s.server_row(root, "Claude Notes");
    let found = [registration("claude-ai", "Claude Docs", "claude.ai"), registration("claude-ai", "Claude Notes", "claude.ai")];
    let regs = server_registrations(&found);
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::ClaudeCode, "a", &[mcp_call("claude_ai_Claude_Docs", "read", now - DAY)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!((r.server_names.len(), r.tabs.total.not_shown.uncounted), (0, 1));
}

#[test]
fn a_plugin_call_keeps_its_server_off_the_list() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "ctx");
    s.server_row(root, "quiet-plugin");
    let plugins = "/h/.claude/plugins/marketplaces/demo/.mcp.json";
    let regs = server_registrations(&[registration(Engine::ClaudeCode.id(), "ctx", plugins), registration(Engine::ClaudeCode.id(), "quiet-plugin", plugins)]);
    s.history(Engine::ClaudeCode, 40, now);
    // Recorded split at its first "__": `mcp__plugin_demo_ctx__search`.
    s.held(Engine::ClaudeCode, "a", &[mcp_call("plugin_demo_ctx", "search", now - DAY)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!(r.server_names, ["quiet-plugin"]);
}

#[test]
fn the_age_falls_back_to_first_seen_without_a_creation_date() {
    assert_eq!(dated_ms(None, 5), 5);
    assert_eq!(dated_ms(Some(UNIX_EPOCH + Duration::from_millis(9)), 5), 9);
}

#[test]
fn a_deleted_skills_row_is_neither_listed_nor_counted() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    let gone = s.skill(root, Some(claude), &s.home.join(".claude/skills/gone"), "gone");
    fs::remove_dir(&gone).unwrap();
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.figures.total, r.paths.len() as i64 + r.server_names.len() as i64);
    assert!(!r.paths.contains(&gone));
    assert_eq!((r.paths, r.tabs.total.not_shown), (vec![quiet], none_hidden()));
}

#[test]
fn a_server_claude_desktop_or_an_unknown_engine_also_holds_is_listed() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    for name in ["desk", "odd", "plain"] {
        s.server_row(root, name);
    }
    let found = [
        claude_only("desk"),
        registration("claude-desktop", "desk", "/h/Library/Application Support/Claude/claude_desktop_config.json"),
        claude_only("odd"),
        registration("mystery-host", "odd", "/h/.mystery.json"),
        claude_only("plain"),
    ];
    let regs = server_registrations(&found);
    s.history(Engine::ClaudeCode, 40, now);
    s.history(Engine::Codex, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!((r.server_names, r.tabs.total.not_shown.uncounted), (vec!["desk".to_string(), "odd".to_string(), "plain".to_string()], 0));
    assert_eq!(
        r.registrations,
        [
            "/h/.claude.json:desk",
            "/h/Library/Application Support/Claude/claude_desktop_config.json:desk",
            "/h/.claude.json:odd",
            "/h/.mystery.json:odd",
            "/h/.claude.json:plain",
        ]
    );
}

#[test]
fn history_under_30_days_waits_and_clear_restarts_the_wait() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.history(Engine::ClaudeCode, 10, now);
    let observed = readable();

    assert_eq!(s.unused(&at(&s, &observed, &[], &[], now)), UnusedAssets::ShortHistory { held_since_ms: Some(now - 10 * DAY) });
    s.history(Engine::ClaudeCode, 40, now);
    assert_eq!(ready(s.unused(&at(&s, &observed, &[], &[], now))).paths.len(), 1);
    clear_history(&mut s.conn, now - 2 * DAY).unwrap();
    assert_eq!(s.unused(&at(&s, &observed, &[], &[], now)), UnusedAssets::ShortHistory { held_since_ms: Some(now - 2 * DAY) });
}

#[test]
fn a_blocked_engine_with_older_history_takes_the_date_out_of_the_menu() {
    let mut s = store();
    let now = later();
    s.history(Engine::ClaudeCode, 40, now);
    s.history(Engine::Codex, 5, now);

    assert_eq!(s.unused(&at(&s, &claude_blocked(), &[], &[], now)), UnusedAssets::ShortHistory { held_since_ms: None });
}

#[test]
fn an_asset_younger_than_30_days_counts_as_newer() {
    // A fresh temp file: its birth time is now. The server's row was first seen 40 days ago, so it is listed.
    let mut s = store();
    let now = real_now();
    let (claude, root) = s.claude_root();
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/fresh"), "fresh");
    s.conn
        .execute(
            "INSERT INTO assets (root_id, category, scope, name, abs_path, parse_status, first_seen, last_seen)
             VALUES (?1, 'tool', 'global', 'old-srv', '/h/.claude.json:old-srv', 'ok', ?2, ?2)",
            params![root, now - 40 * DAY],
        )
        .unwrap();
    let regs = server_registrations(&[claude_only("old-srv")]);
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!((r.paths.len(), r.server_names, r.tabs.total.not_shown.newer), (0, vec!["old-srv".to_string()], 1));
}

#[test]
fn rules_are_nowhere_in_the_answer() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    let rule = s.home.join(".claude/CLAUDE.md");
    fs::write(&rule, "# rules\n").unwrap();
    s.asset(root, Some(claude), "rule", "CLAUDE.md", &rule.to_string_lossy());
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!((r.paths, r.figures.total), (vec![quiet], 1));
    for tab in [r.tabs.total, r.tabs.skills, r.tabs.servers, r.tabs.subagents] {
        assert_eq!(tab.not_shown, none_hidden());
    }
}

fn hidden(uncounted: i64, waiting: i64, newer: i64) -> NotShown {
    NotShown { uncounted, waiting, newer }
}

#[test]
fn each_tab_counts_only_its_own_kind_as_not_shown() {
    // The real clock, so the files made here are newer than 30 days. Codex has 5 days of history, Claude Code 40.
    let mut s = store();
    let now = real_now();
    let (claude, root) = s.claude_root();
    let elsewhere = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/elsewhere"), "elsewhere");
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/fresh"), "fresh");
    s.subagent(root, Some(claude), "young", "---\nname: young\n---\n");
    // Only Gemini CLI loads it, so it is `uncounted`; `elsewhere` has Claude Code too, so it is listed or `newer`.
    let loose = s.base.join("loose");
    let nobody = s.root("engine_global", &loose, None, "loose");
    let gem = s.skill_md(nobody, None, &loose.join("gem"), "gem");
    s.server_row(root, "codex-srv");
    let regs = server_registrations(&[registration(Engine::Codex.id(), "codex-srv", "/h/.codex/config.toml")]);
    let annotations = [AssetAnnotation {
        asset_path: elsewhere,
        mechanism: "none".to_string(),
        reach: vec![reach("gemini", "Gemini CLI", true)],
        beyond: None,
    }, gemini_reaches(&gem)];
    s.history(Engine::ClaudeCode, 40, now);
    s.history(Engine::Codex, 5, now);

    let tabs = ready(s.unused(&at(&s, &readable(), &annotations, &regs, now))).tabs;

    assert_eq!(tabs.skills.not_shown, hidden(1, 0, 2), "skills");
    assert_eq!(tabs.servers.not_shown, hidden(0, 1, 0), "servers");
    assert_eq!(tabs.subagents.not_shown, hidden(0, 0, 1), "subagents");
    assert_eq!(tabs.total.not_shown, hidden(1, 1, 3), "all three");
}

#[test]
fn each_tab_names_only_the_ready_engines_that_count_its_kind() {
    // All names the ready engines that count a kind with something listed: Codex counts servers only.
    let both: &[&str] = &["Claude Code", "Codex"];
    let claude_alone: &[&str] = &["Claude Code"];
    for (listed, total) in [("nothing", &[][..]), ("skill", claude_alone), ("subagent", claude_alone), ("server", both)] {
        let mut s = store();
        let now = later();
        let (claude, root) = s.claude_root();
        let mut found = Vec::new();
        match listed {
            "skill" => drop(s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet")),
            "subagent" => drop(s.subagent(root, Some(claude), "quiet", "---\nname: quiet\n---\n")),
            "server" => {
                s.server_row(root, "quiet-srv");
                found.push(claude_only("quiet-srv"));
            }
            _ => {}
        }
        let regs = server_registrations(&found);
        s.history(Engine::ClaudeCode, 40, now);
        s.history(Engine::Codex, 40, now);

        let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

        assert_eq!(r.figures.total, i64::from(listed != "nothing"), "{listed}");
        assert_eq!(r.tabs.skills.engines, claude_alone, "{listed}: skills");
        assert_eq!(r.tabs.subagents.engines, claude_alone, "{listed}: subagents");
        assert_eq!(r.tabs.servers.engines, both, "{listed}: servers");
        assert_eq!(r.tabs.total.engines, total, "{listed}: all");
    }
}

#[test]
fn with_only_codex_ready_the_skill_and_subagent_tabs_name_no_engine() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "codex-srv");
    let regs = server_registrations(&[registration(Engine::Codex.id(), "codex-srv", "/h/.codex/config.toml")]);
    s.history(Engine::Codex, 40, now);

    let tabs = ready(s.unused(&at(&s, &claude_blocked(), &[], &regs, now))).tabs;

    assert!(tabs.skills.engines.is_empty() && tabs.subagents.engines.is_empty(), "{tabs:?}");
    assert_eq!((tabs.servers.engines, tabs.total.engines), (vec!["Codex".to_string()], vec!["Codex".to_string()]));
}

#[test]
fn a_link_to_a_skill_stored_under_a_linked_folder_keeps_it_off_the_list() {
    // The row holds the path through a linked folder; the per-skill link resolves to the real one.
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    let real = s.base.join("real");
    fs::create_dir_all(real.join("probe")).unwrap();
    symlink(&real, s.base.join("alias")).unwrap();
    s.skill_md(root, Some(claude), &s.base.join("alias/probe"), "probe");
    symlink(real.join("probe"), s.home.join(".claude/skills/probe-link")).unwrap();
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::ClaudeCode, "a", &[skill_call("probe-link", now - DAY)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.paths, [quiet]);
}

// Fix round 1: a name the store froze at first sight, a typed MCP prompt, Reach under a linked repository, the JSON.

/// A file under the temp home's `.claude/agents`, returned as a path.
fn agent_file(s: &S, file: &str, body: &str) -> String {
    let path = s.home.join(".claude/agents").join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, body).unwrap();
    path.to_string_lossy().into_owned()
}

fn agent_call(name: &str, ts_ms: i64) -> Call {
    call(Kind::Agent, name, None, ts_ms, None)
}

#[test]
fn a_renamed_or_repaired_asset_answers_to_its_current_names() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    // A skill renamed since first sight: the row keeps its first name, SKILL.md says the new one.
    let renamed_skill = s.home.join(".claude/skills/folder-z");
    s.skill(root, Some(claude), &renamed_skill, "old-skill");
    fs::write(renamed_skill.join("SKILL.md"), "---\nname: new-skill\n---\n").unwrap();
    // A subagent first seen broken, so stored under its file name, then repaired: the scanner's upsert keeps the name.
    let repaired = agent_file(&s, "helper.md", "---\nname: reviewer\n---\n");
    let prefs = PreferencesStore::new(&s.db).unwrap();
    prefs.upsert_asset(root, Some(claude), "subagent", "global", "helper.md", &repaired, None, None, "failed", Some("bad"), 0, 0).unwrap();
    prefs.upsert_asset(root, Some(claude), "subagent", "global", "reviewer", &repaired, None, None, "ok", None, 0, 0).unwrap();
    let stored: String = s.conn.query_row("SELECT name FROM assets WHERE abs_path = ?1", [&repaired], |r| r.get(0)).unwrap();
    assert_eq!(stored, "helper.md", "the store keeps the name it first wrote");
    // A subagent whose name: was edited, and one called by its file's stem.
    let renamed = agent_file(&s, "agent-r.md", "---\nname: after\n---\n");
    s.asset(root, Some(claude), "subagent", "before", &renamed);
    let by_stem = agent_file(&s, "stem-agent.md", "---\nname: elsewise\n---\n");
    s.asset(root, Some(claude), "subagent", "stored-other", &by_stem);
    s.history(Engine::ClaudeCode, 40, now);
    s.held(
        Engine::ClaudeCode,
        "a",
        &[skill_call("new-skill", now - DAY), agent_call("reviewer", now - DAY), agent_call("after", now - DAY), agent_call("stem-agent", now - DAY)],
    );

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.paths, [quiet]);
}

#[test]
fn details_count_a_call_by_a_subagents_current_name() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let renamed = agent_file(&s, "agent-r.md", "---\nname: after\n---\n");
    s.asset(root, Some(claude), "subagent", "before", &renamed);
    s.held(Engine::ClaudeCode, "a", &[agent_call("after", NOW - DAY)]);

    let c = counted(s.usage(&input(&s, &readable(), &[], &[]), &asset(&renamed), None));

    assert_eq!((c.f().total, c.line("claude_code").calls), (1, Some(1)));
}

#[test]
fn a_typed_mcp_prompt_keeps_its_server_off_the_list() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "github");
    s.server_row(root, "quiet-srv");
    let regs = server_registrations(&[claude_only("github"), claude_only("quiet-srv")]);
    s.history(Engine::ClaudeCode, 40, now);
    // `/mcp__github__pr_review`, as the recorder stores it: a typed command named without its "/".
    s.held(Engine::ClaudeCode, "a", &[call(Kind::Typed, "mcp__github__pr_review", None, now - DAY, None)]);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!(r.server_names, ["quiet-srv"]);
}

#[test]
fn a_typed_mcp_prompt_read_from_a_session_line_keeps_its_server_off_the_list() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "github");
    s.server_row(root, "quiet-srv");
    let regs = server_registrations(&[claude_only("github"), claude_only("quiet-srv")]);
    s.history(Engine::ClaudeCode, 40, now);
    let line = fx::typed_line("<command-name>/mcp__github__pr_review</command-name>");
    let mut calls = claude::calls_in_line(line.as_bytes(), false).expect("a readable line").calls;
    // The parser keeps the line's own time; only the time moves, into the window.
    calls.iter_mut().for_each(|c| c.ts_ms = now - DAY);
    s.held(Engine::ClaudeCode, "a", &calls);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert_eq!((calls.len(), r.server_names.as_slice()), (1, &["quiet-srv".to_string()][..]));
}

#[test]
fn a_typed_mcp_prompt_counts_for_its_server_but_is_no_tool() {
    let mut s = store();
    s.held(Engine::ClaudeCode, "a", &[mcp_call("github", "search", NOW - 2 * DAY)]);
    s.held(Engine::ClaudeCode, "b", &[call(Kind::Typed, "mcp__github__pr_review", None, NOW - DAY, None)]);
    let regs = server_registrations(&[claude_only("github")]);

    let c = counted(s.usage(&input(&s, &readable(), &[], &regs), &server("github"), None));
    let f = c.f();

    assert_eq!((f.total, f.typed, f.sessions, f.tools_called), (2, 1, 2, Some(1)));
    assert_eq!((f.last.as_ref().unwrap().ts_ms, c.line("claude_code").calls), (NOW - DAY, Some(2)));
}

#[test]
fn a_global_skill_under_a_linked_repository_keeps_its_reach_and_is_listed() {
    // A project walk re-parents a global row to the repository that holds its real path; Reach still names Gemini.
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    let repo = s.base.join("repo");
    let project = s.root("project", &repo, None, "repo");
    let shared = s.skill_md(project, Some(claude), &repo.join("skills/shared"), "shared");
    let annotations = [AssetAnnotation {
        asset_path: shared.clone(),
        mechanism: "none".to_string(),
        reach: vec![reach("gemini", "Gemini CLI", true)],
        beyond: None,
    }];
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &annotations, &[], now)));
    assert_eq!((r.paths, r.tabs.total.not_shown.uncounted), (vec![quiet, shared.clone()], 0));

    let c = counted(s.usage(&at(&s, &readable(), &annotations, &[], now), &asset(&shared), None));
    assert!(c.engines.iter().any(|l| l.engine_key == "gemini" && !l.counts_kind), "Details name Gemini as a loader");
}

#[test]
fn the_reply_is_flat_json_as_ipc_md_entry_79_says() {
    let total = UnusedTab { engines: vec!["Claude Code".to_string()], ..Default::default() };
    let r = UnusedReady { since_ms: 1, tabs: UnusedTabs { total, ..Default::default() }, ..Default::default() };
    let v = serde_json::to_value(UnusedAssets::Ready(r)).unwrap();
    let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();

    assert_eq!(keys(&v), ["figures", "paths", "registrations", "server_names", "since_ms", "state", "tabs"]);
    assert_eq!((&v["state"], &v["since_ms"], &v["tabs"]["total"]["engines"][0]), (&serde_json::json!("ready"), &serde_json::json!(1), &serde_json::json!("Claude Code")));
    assert_eq!(keys(&v["figures"]), ["registrations", "servers", "skills", "subagents", "total"]);
    assert_eq!(keys(&v["tabs"]), ["servers", "skills", "subagents", "total"]);
    assert_eq!(keys(&v["tabs"]["total"]), ["also", "engines", "not_shown"]);
    assert_eq!(keys(&v["tabs"]["total"]["not_shown"]), ["newer", "uncounted", "waiting"]);
    assert_eq!(
        serde_json::to_value(UnusedAssets::ShortHistory { held_since_ms: None }).unwrap(),
        serde_json::json!({ "state": "short_history", "held_since_ms": null })
    );
    assert_eq!(serde_json::to_value(UnusedAssets::Pending).unwrap(), serde_json::json!({ "state": "pending" }));
}

// The 2026-12-07 ruling: listed when every engine that can count the kind is ready and silent; the others are named.

fn gemini_reaches(path: &str) -> AssetAnnotation {
    AssetAnnotation { asset_path: path.to_string(), mechanism: "none".to_string(), reach: vec![reach("gemini", "Gemini CLI", true)], beyond: None }
}

#[test]
fn a_skill_claude_code_and_gemini_load_is_listed_and_names_gemini() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let shared = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/shared"), "shared");
    let annotations = [gemini_reaches(&shared)];
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &annotations, &[], now)));

    let also = Some(AlsoLoads { engines: vec!["Gemini CLI".to_string()], names: vec!["shared".to_string()] });
    assert_eq!(r.paths, [shared]);
    assert_eq!((&r.tabs.skills.also, &r.tabs.total.also), (&also, &also));
}

#[test]
fn an_asset_only_uncounted_engines_load_is_uncounted_not_listed() {
    let mut s = store();
    let now = later();
    let loose = s.base.join("loose");
    let nobody = s.root("engine_global", &loose, None, "loose");
    let gem = s.skill_md(nobody, None, &loose.join("gem"), "gem");
    let annotations = [gemini_reaches(&gem)];
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &annotations, &[], now)));

    assert!(r.paths.is_empty(), "{:?}", r.paths);
    assert_eq!((r.tabs.skills.not_shown, r.tabs.skills.also), (hidden(1, 0, 0), None));
}

#[test]
fn a_listed_kind_waits_while_any_counting_loader_is_not_ready() {
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "both-srv");
    let regs = both_hosts("both-srv");
    s.history(Engine::ClaudeCode, 40, now);
    s.history(Engine::Codex, 5, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &regs, now)));

    assert!(r.server_names.is_empty(), "{:?}", r.server_names);
    assert_eq!(r.tabs.servers.not_shown, hidden(0, 1, 0));
}

#[test]
fn a_tab_with_no_uncounted_loader_has_no_also() {
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &readable(), &[], &[], now)));

    assert_eq!(r.paths, [quiet]);
    assert_eq!((r.tabs.skills.also, r.tabs.total.also), (None, None));
}

// The repository card: this repository's own skills, subagents and servers, and the calls made in it.

impl S {
    /// A linked repository under the temp folder.
    fn repo(&self, rel: &str) -> (PathBuf, i64) {
        let path = self.base.join(rel);
        let id = self.root("project", &path, None, rel);
        (path, id)
    }

    /// A skill folder with its `SKILL.md` and its row, loaded by `engine_id`.
    fn repo_skill(&self, root_id: i64, engine_id: Option<i64>, repo: &Path, name: &str) -> String {
        self.skill_md(root_id, engine_id, &repo.join(".claude/skills").join(name), name)
    }

    /// A config file holding `name`, and its tool row (`{file}:{name}`), engine NULL as the project walk stores it.
    fn repo_server(&self, root_id: i64, file: &Path, name: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "{}").unwrap();
        self.asset(root_id, None, "tool", name, &format!("{}:{name}", file.display()));
    }

    fn card(&self, input: &ShowInput, root: &Path) -> Option<RepoUsage> {
        repo_usage(&self.conn, input, &root.to_string_lossy()).unwrap()
    }
}

/// A call made with `folder` as its working folder.
fn here(kind: Kind, name: &str, tool: Option<&str>, ts_ms: i64, folder: &Path) -> Call {
    call(kind, name, tool, ts_ms, Some(&folder.to_string_lossy()))
}

fn row(name: &str, calls: i64) -> RepoRow {
    RepoRow { name: name.to_string(), calls }
}

#[test]
fn calls_are_counted_in_the_folder_and_below_it_only() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/ledger-web");
    s.repo_skill(root, Some(claude), &repo, "fmt");
    let r = s.base.join("r");
    let calls = [
        here(Kind::Skill, "fmt", None, NOW - DAY, &repo),
        here(Kind::Skill, "fmt", None, NOW - DAY, &repo.join("api")),
        here(Kind::Skill, "fmt", None, NOW - DAY, &r.join("ledger-web-2")),
        here(Kind::Skill, "fmt", None, NOW - DAY, &r),
    ];
    s.held(Engine::ClaudeCode, "a", &calls);

    let card = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");

    assert_eq!(card.rows, [row("fmt", 2)]);
}

#[test]
fn a_nested_linked_repository_keeps_its_own_calls() {
    let mut s = store();
    let claude = s.claude();
    let (app, app_root) = s.repo("r/app");
    let (site, site_root) = s.repo("r/app/site");
    s.repo_skill(app_root, Some(claude), &app, "deploy");
    s.repo_skill(site_root, Some(claude), &site, "deploy");
    s.held(
        Engine::ClaudeCode,
        "a",
        &[here(Kind::Skill, "deploy", None, NOW - DAY, &site.join("x")), here(Kind::Skill, "deploy", None, NOW - DAY, &app.join("lib"))],
    );
    let observed = readable();
    let i = input(&s, &observed, &[], &[]);

    let outer = s.card(&i, &app).expect("the outer section");
    let inner = s.card(&i, &site).expect("the inner section");

    assert_eq!((outer.rows, inner.rows), (vec![row("deploy", 1)], vec![row("deploy", 1)]));
    assert_eq!((outer.nested, inner.nested), (true, false));
}

#[test]
fn four_rows_most_called_first_with_the_quiet_ones_at_zero() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/many");
    for name in ["a", "b", "c", "d", "e"] {
        s.repo_skill(root, Some(claude), &repo, name);
    }
    let mut calls = Vec::new();
    for (name, n) in [("a", 3), ("b", 5), ("d", 1)] {
        calls.extend((0..n).map(|_| here(Kind::Skill, name, None, NOW - DAY, &repo)));
    }
    s.held(Engine::ClaudeCode, "a", &calls);

    let card = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");

    assert_eq!(card.rows, [row("b", 5), row("a", 3), row("d", 1), row("c", 0)]);
}

#[test]
fn global_assets_and_rules_are_not_rows() {
    let mut s = store();
    let (claude, global) = s.claude_root();
    s.skill_md(global, Some(claude), &s.home.join(".claude/skills/everywhere"), "everywhere");
    let (repo, root) = s.repo("r/web");
    s.repo_skill(root, Some(claude), &repo, "own");
    fs::write(repo.join("CLAUDE.md"), "Rules.\n").unwrap();
    s.asset(root, Some(claude), "rule", "CLAUDE.md", &repo.join("CLAUDE.md").to_string_lossy());
    s.held(
        Engine::ClaudeCode,
        "a",
        &[here(Kind::Skill, "everywhere", None, NOW - DAY, &repo), here(Kind::Skill, "CLAUDE.md", None, NOW - DAY, &repo)],
    );

    let card = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");

    assert_eq!(card.rows, [row("own", 0)]);
}

#[test]
fn a_tool_row_stored_as_global_belongs_to_the_repository_its_file_is_in() {
    let mut s = store();
    let (_, global) = s.claude_root();
    let (outer, _) = s.repo("r/outer");
    let (inner, _) = s.repo("r/outer/inner");
    // An inner walk stored the outer `.mcp.json` row under another root, as global, with no engine.
    s.repo_server(global, &outer.join(".mcp.json"), "srv");
    s.held(Engine::ClaudeCode, "a", &[here(Kind::Mcp, "srv", Some("look"), NOW - DAY, &outer)]);
    let observed = readable();
    let i = input(&s, &observed, &[], &[]);

    let card = s.card(&i, &outer).expect("the outer section");

    assert_eq!(card.rows, [row("srv", 1)]);
    assert_eq!(s.card(&i, &inner), None);
}

#[test]
fn a_deleted_skill_is_not_a_row() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/web");
    s.repo_skill(root, Some(claude), &repo, "kept");
    let gone = s.repo_skill(root, Some(claude), &repo, "gone");
    fs::remove_file(Path::new(&gone).join("SKILL.md")).unwrap();
    s.held(Engine::ClaudeCode, "a", &[here(Kind::Skill, "gone", None, NOW - DAY, &repo)]);

    let card = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");

    assert_eq!(card.rows, [row("kept", 0)]);
}

#[test]
fn the_card_hides_no_held_call_and_dates_the_later_engine() {
    let mut s = store();
    let (repo, root) = s.repo("r/web");
    s.repo_server(root, &repo.join(".mcp.json"), "shared");
    s.repo_server(root, &repo.join(".codex/config.toml"), "shared");
    s.history(Engine::ClaudeCode, 5, NOW);
    s.history(Engine::Codex, 40, NOW);
    s.held(Engine::Codex, "b", &[here(Kind::Mcp, "shared", Some("look"), NOW - 20 * DAY, &repo)]);

    let RepoUsage { rows, since_ms, later, nothing_held, .. } =
        s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");

    assert_eq!((rows[0].calls, since_ms), (1, NOW - 30 * DAY));
    assert_eq!(later, [EngineSince { name: "Claude Code".into(), since_ms: NOW - 5 * DAY }]);
    assert_eq!((rows.len(), nothing_held), (1, Vec::<String>::new()), "one row per server, nothing unheld");
}

#[test]
fn a_server_declared_only_in_the_repository_is_a_row_with_its_call() {
    let mut s = store();
    let (repo, root) = s.repo("r/web");
    s.repo_server(root, &repo.join(".mcp.json"), "repo-only");
    s.held(Engine::ClaudeCode, "a", &[here(Kind::Mcp, "repo-only", Some("look"), NOW - DAY, &repo)]);

    let RepoUsage { rows, also, .. } = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");

    assert_eq!((rows[0].name.as_str(), rows[0].calls), ("repo-only", 1));
    assert_eq!(also.unwrap(), AlsoLoads { engines: vec!["VS Code".into()], names: vec!["repo-only".into()] });
}

#[test]
fn a_blocked_folder_shows_no_quiet_row_and_an_engine_holding_nothing_is_named() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/web");
    s.repo_skill(root, Some(claude), &repo, "quiet");
    s.repo_server(root, &repo.join(".codex/config.toml"), "srv");
    s.repo_server(root, &repo.join(".mcp.json"), "srv");
    s.history(Engine::ClaudeCode, 40, NOW);

    // Claude Code blocked: "No calls" would speak for a folder Hanger cannot read.
    assert_eq!(s.card(&input(&s, &claude_blocked(), &[], &[]), &repo), None);

    let card = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");
    assert_eq!(card.rows, [row("quiet", 0), row("srv", 0)]);
    assert_eq!((card.since_ms, card.nothing_held), (NOW - 30 * DAY, vec!["Codex".to_string()]));
}

#[test]
fn a_blocked_engine_holding_calls_is_named_as_not_read_now() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/web");
    s.repo_skill(root, Some(claude), &repo, "fmt");
    s.held(Engine::ClaudeCode, "a", &[here(Kind::Skill, "fmt", None, NOW - DAY, &repo), here(Kind::Skill, "fmt", None, NOW - DAY, &repo)]);

    let card = s.card(&input(&s, &claude_blocked(), &[], &[]), &repo).expect("a held figure still draws");

    assert_eq!((card.rows, card.unread), (vec![row("fmt", 2)], vec!["Claude Code".to_string()]));
}

#[test]
fn a_blocked_loader_holding_nothing_is_named_as_not_read_now() {
    let mut s = store();
    let (repo, root) = s.repo("r/web");
    s.repo_server(root, &repo.join(".mcp.json"), "srv");
    s.repo_server(root, &repo.join(".codex/config.toml"), "srv");
    s.history(Engine::Codex, 40, NOW);
    s.held(Engine::Codex, "b", &[here(Kind::Mcp, "srv", Some("look"), NOW - DAY, &repo)]);

    let card = s.card(&input(&s, &claude_blocked(), &[], &[]), &repo).expect("Codex's call draws the row");

    assert_eq!(card.rows, [row("srv", 1)]);
    // Claude Code holds nothing and is not read: neither "later" nor "nothing held" can name it.
    assert_eq!((card.later, card.nothing_held), (Vec::new(), Vec::<String>::new()));
    assert_eq!(card.unread, ["Claude Code"]);
}

#[test]
fn every_engine_read_now_names_none_as_not_read_and_before_the_first_sweep_each_is() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/web");
    s.repo_skill(root, Some(claude), &repo, "fmt");
    s.repo_skill(root, Some(claude), &repo, "quiet");
    s.held(Engine::ClaudeCode, "a", &[here(Kind::Skill, "fmt", None, NOW - DAY, &repo)]);

    let card = s.card(&input(&s, &readable(), &[], &[]), &repo).expect("a section");
    assert_eq!((card.rows, card.unread), (vec![row("fmt", 1), row("quiet", 0)], Vec::<String>::new()));

    // Nothing observed yet: the folder may be blocked since the last launch, so no "No calls" row.
    let before_the_first_sweep = Observed(Vec::new());
    let card = s.card(&input(&s, &before_the_first_sweep, &[], &[]), &repo).expect("a section");
    assert_eq!((card.rows, card.unread), (vec![row("fmt", 1)], vec!["Claude Code".to_string()]));
}

#[test]
fn counting_off_or_unread_or_nothing_to_show_draws_no_section() {
    let set_up = |first_read: bool| {
        let mut s = store_with(first_read);
        let claude = s.claude();
        let (repo, root) = s.repo("r/web");
        s.repo_skill(root, Some(claude), &repo, "fmt");
        s.held(Engine::ClaudeCode, "a", &[here(Kind::Skill, "fmt", None, NOW - DAY, &repo)]);
        (s, repo)
    };
    let (s, repo) = set_up(true);
    let observed = readable();
    assert!(s.card(&input(&s, &observed, &[], &[]), &repo).is_some(), "the control: this set-up draws a section");
    let (unread, repo_unread) = set_up(false);
    assert_eq!(unread.card(&input(&unread, &observed, &[], &[]), &repo_unread), None);
    let off = PreferencesStore::new(&s.db).unwrap();
    off.set_preference(COUNTING_KEY, "false").unwrap();
    assert_eq!(s.card(&input(&s, &observed, &[], &[]), &repo), None);
    // A repository with nothing of its own.
    let (empty, _) = s.repo("r/empty");
    off.set_preference(COUNTING_KEY, "true").unwrap();
    assert_eq!(s.card(&input(&s, &observed, &[], &[]), &empty), None);
}

#[test]
fn the_repo_reply_is_flat_json_as_ipc_md_entry_80_says() {
    let r = RepoUsage {
        since_ms: 1,
        later: vec![EngineSince { name: "Claude Code".into(), since_ms: 2 }],
        nothing_held: vec!["Codex".into()],
        unread: vec!["Claude Code".into()],
        rows: vec![row("fmt", 3)],
        also: None,
        nested: true,
    };

    assert_eq!(
        serde_json::to_value(Some(r)).unwrap(),
        serde_json::json!({
            "since_ms": 1,
            "later": [{ "name": "Claude Code", "since_ms": 2 }],
            "nothing_held": ["Codex"],
            "unread": ["Claude Code"],
            "rows": [{ "name": "fmt", "calls": 3 }],
            "also": null,
            "nested": true,
        })
    );
    let also = AlsoLoads { engines: vec!["VS Code".into()], names: vec!["fmt".into()] };
    assert_eq!(serde_json::to_value(also).unwrap(), serde_json::json!({ "engines": ["VS Code"], "names": ["fmt"] }));
    assert_eq!(serde_json::to_value(None::<RepoUsage>).unwrap(), serde_json::Value::Null);
}

// OpenCode, counted for skills and subagents from its database.

fn with_opencode() -> Observed {
    let mut observed = readable();
    observed.0.push(report(Engine::OpenCode, SourceState::Readable));
    observed
}

#[test]
fn an_opencode_skill_call_keeps_a_skill_off_the_list() {
    // Name matching ignores the engine. OpenCode is no loader of the skill: `agents.rs` does not make it one.
    let mut s = store();
    let now = later();
    let (claude, root) = s.claude_root();
    let quiet = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/quiet"), "quiet");
    s.skill_md(root, Some(claude), &s.home.join(".claude/skills/grilling"), "grilling");
    s.history(Engine::ClaudeCode, 40, now);
    s.held(Engine::OpenCode, "oc", &[skill_call("grilling", now - DAY)]);

    let r = ready(s.unused(&at(&s, &with_opencode(), &[], &[], now)));

    assert_eq!(r.paths, [quiet]);
}

#[test]
fn details_add_an_opencode_line_for_an_opencode_call() {
    let mut s = store();
    let (claude, root) = s.claude_root();
    let path = s.skill_md(root, Some(claude), &s.home.join(".claude/skills/grilling"), "grilling");
    s.held(Engine::OpenCode, "oc", &[skill_call("grilling", NOW - DAY)]);

    let c = counted(s.usage(&input(&s, &with_opencode(), &[], &[]), &asset(&path), None));

    let line = c.line("opencode");
    assert_eq!((line.name.as_str(), line.calls, line.counts_kind), ("OpenCode", Some(1), true));
}

#[test]
fn opencode_counts_skills_and_subagents_not_servers() {
    // OpenCode is read now and holds 40 days, so only its not counting servers keeps the server off the list.
    let mut s = store();
    let now = later();
    let (_, root) = s.claude_root();
    s.server_row(root, "oc-srv");
    let regs = server_registrations(&[registration(Engine::OpenCode.id(), "oc-srv", "/h/.config/opencode/opencode.json")]);
    s.history(Engine::ClaudeCode, 40, now);
    s.history(Engine::OpenCode, 40, now);

    let r = ready(s.unused(&at(&s, &with_opencode(), &[], &regs, now)));

    assert_eq!((r.server_names.len(), r.tabs.servers.not_shown.clone()), (0, hidden(1, 0, 0)));
}

#[test]
fn an_opencode_subagent_waits_while_opencode_holds_no_calls() {
    // Decided: accepted in docs/plans/2026-12-07-usage-unused-loosen-opencode.md, Task 4 (review 2, N4).
    let mut s = store();
    let now = later();
    s.claude_root();
    let opencode = s.engine_row(get_engine_key(Engine::OpenCode.id()).unwrap(), "OpenCode");
    let oc_root = s.root("engine_global", &s.home.join(".config/opencode"), Some(opencode), "OpenCode");
    s.subagent(oc_root, Some(opencode), "reviewer", "---\nname: reviewer\n---\n");
    s.history(Engine::ClaudeCode, 40, now);

    let r = ready(s.unused(&at(&s, &with_opencode(), &[], &[], now)));

    assert_eq!((r.paths.len(), r.tabs.subagents.not_shown.clone()), (0, hidden(0, 1, 0)));
}

#[test]
fn the_repository_card_carries_an_opencode_line() {
    let mut s = store();
    let claude = s.claude();
    let (repo, root) = s.repo("r/oc-web");
    s.repo_skill(root, Some(claude), &repo, "fmt");
    s.history(Engine::ClaudeCode, 40, NOW);
    s.held(Engine::OpenCode, "oc", &[here(Kind::Skill, "fmt", None, NOW - 2 * DAY, &repo)]);

    let card = s.card(&input(&s, &with_opencode(), &[], &[]), &repo).expect("a section");

    assert_eq!(card.rows, [row("fmt", 1)]);
    assert_eq!(card.later, [EngineSince { name: "OpenCode".to_string(), since_ms: NOW - 2 * DAY }]);
}
