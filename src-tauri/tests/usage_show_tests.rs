//! One asset's usage: which engines' lines it gets, what they count and from when.
//!
//! The store is a temp `PreferencesStore`; inventory rows go in by SQL, and every `usage_event` row through
//! `store::commit_batch`. Annotations are built by hand: `annotations::asset_annotations_on` reads the real home.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rusqlite::{params, Connection};
use tauri_app_lib::annotations::{AssetAnnotation, EngineReach};
use tauri_app_lib::mcp::dialect::McpServer;
use tauri_app_lib::mcp::discover::Registration;
use tauri_app_lib::mcp::registry::ScopeTier;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::get_engine_key;
use tauri_app_lib::usage::show::{
    asset_usage, repo_of, server_registrations, AssetUsage, CallFigures, EngineLine, ServerRegistration, ShowInput,
    UsageTarget,
};
use tauri_app_lib::usage::store::{clear_history, commit_batch, SourceRow, COUNTING_KEY, FIRST_READ_KEY};
use tauri_app_lib::usage::tail::{RootReport, SourceState};
use tauri_app_lib::usage::worker::Observed;
use tauri_app_lib::usage::{Call, Engine, Kind};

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
