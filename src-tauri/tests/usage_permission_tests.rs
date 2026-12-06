//! What Settings → Permissions is told: one test per rule of each row, the record a scan leaves behind, and refusals
//! produced by really scanning a `chmod 000` folder or file.
//!
//! A scan here runs under a temp `HANGER_TEST_HOME` with the engines' relocation variables removed, so none of them
//! can point it at a real folder. macOS's own refusal (EPERM) cannot be staged on disk, so those lines are literal.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rusqlite::Connection;
use serde_json::json;
use tauri_app_lib::domain::{Inventory, ProjectScan};
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::{scan_targets, DirectoryScanner};
use tauri_app_lib::usage::permissions::{
    report, rows, scan_access, PermissionRow, RowId, RowState, ScanAccess, PRIVACY_SETTINGS_URL, SCAN_ACCESS_KEY,
};
use tauri_app_lib::usage::store::COUNTING_KEY;
use tauri_app_lib::usage::tail::{RootReport, SourceState};
use tauri_app_lib::usage::worker::Observed;
use tauri_app_lib::usage::Engine;

static ENV: Mutex<()> = Mutex::new(());

/// A throwaway home that a scan reads instead of the real one, and a store beside it.
struct Home {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    db: PathBuf,
    locked: Vec<PathBuf>,
    _env: MutexGuard<'static, ()>,
}

impl Home {
    fn new() -> Home {
        let env = ENV.lock().unwrap_or_else(PoisonError::into_inner);
        let tmp = tempfile::tempdir().unwrap();
        // Canonical, as a real home is: the temp directory is reached through the /var link.
        let home = fs::canonicalize(tmp.path()).unwrap().join("home");
        fs::create_dir_all(&home).unwrap();
        for var in ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "COPILOT_HOME"] {
            std::env::remove_var(var);
        }
        std::env::set_var("HANGER_TEST_HOME", &home);
        let db = tmp.path().join("hanger.db");
        PreferencesStore::new(&db).unwrap();
        Home { _tmp: tmp, home, db, locked: Vec::new(), _env: env }
    }

    fn dir(&self, rel: &str) -> PathBuf {
        let dir = self.home.join(rel);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(&self, rel: &str, body: &str) -> PathBuf {
        let path = self.home.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        path
    }

    /// `chmod 000` until the home is dropped.
    fn lock(&mut self, path: &Path) {
        self.chmod(path, 0o000);
    }

    fn chmod(&mut self, path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        self.locked.push(path.to_path_buf());
    }

    fn store(&self) -> PreferencesStore {
        PreferencesStore::new(&self.db).unwrap()
    }

    /// The app's scan: the machine, then each repository, which is also linked in the store.
    fn scan(&self, repos: &[&Path]) -> Inventory {
        self.scan_unless(repos, false)
    }

    fn scan_unless(&self, repos: &[&Path], cancelled: bool) -> Inventory {
        let mut targets = vec![PathBuf::new()];
        for repo in repos {
            self.store().link_directory(&repo.to_string_lossy()).unwrap();
            targets.push(repo.to_path_buf());
        }
        let scanner = DirectoryScanner { db_path: self.db.clone(), cancellation_token: Arc::new(AtomicBool::new(cancelled)) };
        scan_targets(&scanner, &targets, |_, _, _| {}).unwrap()
    }

    fn record(&self) -> Option<ScanAccess> {
        self.store().get_preference(SCAN_ACCESS_KEY).unwrap().map(|v| serde_json::from_str(&v).unwrap())
    }

    fn report(&self) -> Vec<PermissionRow> {
        report(&self.db, &Observed::default(), &self.home)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        for path in &self.locked {
            let mode = if path.is_dir() { 0o755 } else { 0o644 };
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
        }
        std::env::remove_var("HANGER_TEST_HOME");
    }
}

fn row(rows: &[PermissionRow], id: RowId) -> &PermissionRow {
    rows.iter().find(|r| r.id == id).unwrap()
}

fn root(state: SourceState, dir: &str) -> RootReport {
    let refused = matches!(state, SourceState::BlockedByMacos | SourceState::NotReadable);
    RootReport { engine: Engine::ClaudeCode, dir: dir.into(), state, blocked: refused.then(|| dir.into()) }
}

fn sessions(counting: bool, seen: Vec<RootReport>) -> PermissionRow {
    let out = rows(counting, &Observed(seen), None, &[], Path::new("/h"));
    row(&out, RowId::Sessions).clone()
}

fn engines(lines: &[&str]) -> PermissionRow {
    let lines: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let access = scan_access(&lines, &[]);
    let out = rows(true, &Observed::default(), Some(&access), &[], Path::new("/h"));
    row(&out, RowId::Engines).clone()
}

fn repositories(access: Option<&ScanAccess>, linked: &[&str]) -> PermissionRow {
    let linked: Vec<String> = linked.iter().map(|l| l.to_string()).collect();
    let out = rows(true, &Observed::default(), access, &linked, Path::new("/h"));
    row(&out, RowId::Repositories).clone()
}

fn recorded(repos: &[(&str, bool)]) -> ScanAccess {
    ScanAccess { engine_denials: Vec::new(), repos: repos.iter().map(|(p, b)| (p.to_string(), *b)).collect() }
}

fn found(row: &PermissionRow) -> (Option<RowState>, Vec<&str>, Option<&str>) {
    (row.state, row.paths.iter().map(String::as_str).collect(), row.reveal.as_deref())
}

#[test]
fn nothing_observed_claims_no_state() {
    let out = rows(true, &Observed::default(), None, &[], Path::new("/h"));
    assert_eq!(out.iter().map(|r| r.id).collect::<Vec<_>>(), [RowId::Sessions, RowId::Engines, RowId::Repositories]);
    assert_eq!(found(row(&out, RowId::Sessions)), (None, vec![], None));
    assert_eq!(found(row(&out, RowId::Engines)), (None, vec![], None));
}

#[test]
fn sessions_with_counting_off_are_turned_off_whatever_was_seen() {
    let off = sessions(false, vec![root(SourceState::BlockedByMacos, "/h/a")]);
    assert_eq!(found(&off), (Some(RowState::TurnedOff), vec![], None));
}

#[test]
fn a_session_folder_macos_blocks_outranks_every_other() {
    let row = sessions(true, vec![
        root(SourceState::NotReadable, "/h/a"),
        root(SourceState::BlockedByMacos, "/h/b"),
        root(SourceState::Readable, "/h/c"),
    ]);
    assert_eq!(found(&row), (Some(RowState::BlockedByMacos), vec!["/h/a", "/h/b"], Some("/h/a")));
}

#[test]
fn a_session_folder_that_cannot_be_read_outranks_a_readable_one() {
    let row = sessions(true, vec![root(SourceState::Readable, "/h/a"), root(SourceState::NotReadable, "/h/b")]);
    assert_eq!(found(&row), (Some(RowState::NotReadable), vec!["/h/b"], Some("/h/b")));
}

#[test]
fn one_readable_session_folder_is_reading() {
    let row = sessions(true, vec![root(SourceState::Missing, "/h/a"), root(SourceState::Readable, "/h/b")]);
    assert_eq!(found(&row), (Some(RowState::Reading), vec![], None));
}

#[test]
fn no_session_folder_at_all_is_nothing_to_read() {
    let row = sessions(true, vec![root(SourceState::Missing, "/h/a"), root(SourceState::Missing, "/h/b")]);
    assert_eq!(found(&row), (Some(RowState::NothingToRead), vec![], None));
}

#[test]
fn a_macos_sentence_in_either_form_blocks_the_engine_folders() {
    for line in [
        "Cline may be installed — macOS blocked access to /h/Documents/Cline",
        "Cline has a folder Hanger could not read — macOS blocked access to /h/Documents/Cline",
    ] {
        let row = engines(&[line]);
        assert_eq!(found(&row), (Some(RowState::Blocked), vec![line], Some("/h/Documents/Cline")));
    }
}

#[test]
fn a_config_file_macos_refuses_blocks_the_engine_folders() {
    let plain = "~/y: Permission denied (os error 13)";
    let line = "~/x: Operation not permitted (os error 1)";
    let row = engines(&[line, plain]);
    assert_eq!(found(&row), (Some(RowState::Blocked), vec![line, plain], Some("/h/x")));
    // The macOS line decides wherever it stands.
    assert_eq!(engines(&[plain, line]).state, Some(RowState::Blocked));
}

#[test]
fn any_other_refusal_leaves_the_engine_folders_not_readable() {
    for (line, reveal) in [
        ("Codex skills folder — Permission denied: /h/.codex/skills", Some("/h/.codex/skills")),
        ("~/.claude.json: Permission denied (os error 13)", Some("/h/.claude.json")),
        ("Failed to parse skill frontmatter at /h/s/SKILL.md: Permission denied (os error 13)", Some("/h/s/SKILL.md")),
        // Outside home the scan keeps only a name, which cannot be revealed.
        ("<sanitised>/mcp.json: Permission denied (os error 13)", None),
        ("Failed to canonicalize path <sanitised>/s: Permission denied (os error 13)", None),
    ] {
        assert_eq!(found(&engines(&[line])), (Some(RowState::NotReadable), vec![line], reveal), "{line}");
    }
}

#[test]
fn a_scan_that_met_no_refusal_reads_the_engine_folders() {
    let row = engines(&[
        "Reap skipped for global root Codex: walk contained skipped or unreadable entries",
        "~/.claude.json: expected value at line 1 column 1",
        "~/x: Input/output error (os error 5)",
    ]);
    assert_eq!(found(&row), (Some(RowState::Reading), vec![], None));
}

#[test]
fn a_refusal_two_readers_met_is_listed_once() {
    let line = "~/.claude/mcp.json: Permission denied (os error 13)";
    assert_eq!(engines(&[line, line]).paths, [line]);
}

#[test]
fn only_a_repositorys_own_refusal_blocks_it() {
    let machine = vec!["~/.claude.json: Permission denied (os error 13)".to_string()];
    let repo = |path: &str, own: Option<&str>| ProjectScan {
        path: path.to_string(),
        layered: false,
        rule_chains: Default::default(),
        // A project's warnings begin with the machine's.
        parse_warnings: machine.iter().cloned().chain(own.map(str::to_string)).collect(),
        nested_repo_candidates: Vec::new(),
    };
    let access = scan_access(&machine, &[
        repo("/h/healthy", None),
        repo("/h/phrase", Some("Permission denied: ~/phrase")),
        repo("/h/macos", Some("macOS blocked access to ~/macos")),
        repo("/h/coded", Some("~/coded/.mcp.json: Permission denied (os error 13)")),
        repo("/h/eperm", Some("~/eperm/.mcp.json: Operation not permitted (os error 1)")),
        // Not a leading phrase: an engine's refusal, as RepoPane.tsx reads it.
        repo("/h/engine", Some("Cline may be installed — macOS blocked access to ~/Cline")),
    ]);
    let blocked: Vec<&str> = access.repos.iter().filter(|(_, b)| **b).map(|(p, _)| p.as_str()).collect();
    assert_eq!(blocked, ["/h/coded", "/h/eperm", "/h/macos", "/h/phrase"]);
    assert_eq!(access.repos.len(), 6);
    assert_eq!(access.engine_denials, machine);
}

#[test]
fn no_repository_in_a_protected_folder_is_nothing_to_read() {
    for linked in [&[][..], &["/h/Work/a", "/h/DocumentsOld/b"][..]] {
        let row = repositories(Some(&recorded(&[("/h/Work/a", true)])), linked);
        assert_eq!(found(&row), (Some(RowState::NothingToRead), vec![], None));
    }
}

#[test]
fn a_blocked_protected_repository_outranks_an_unscanned_one() {
    let access = recorded(&[("/h/Documents/a", false), ("/h/Desktop/b", true)]);
    let row = repositories(Some(&access), &["/h/Documents/a", "/h/Downloads/new", "/h/Desktop/b"]);
    assert_eq!(found(&row), (Some(RowState::Blocked), vec!["/h/Desktop/b"], Some("/h/Desktop/b")));
}

#[test]
fn an_unscanned_protected_repo_is_not_checked_yet_never_allowed() {
    let other = recorded(&[("/h/Documents/a", false)]);
    for access in [None, Some(&other)] {
        let row = repositories(access, &["/h/Documents/a", "/h/Downloads/new"]);
        assert_eq!(found(&row), (Some(RowState::NotCheckedYet), vec![], None));
    }
}

#[test]
fn protected_repositories_that_were_all_read_are_allowed() {
    let linked = ["/h/Documents/a", "/h/Desktop/b", "/h/Downloads/c"];
    let access = recorded(&[(linked[0], false), (linked[1], false), (linked[2], false)]);
    assert_eq!(found(&repositories(Some(&access), &linked)), (Some(RowState::Allowed), vec![], None));
}

#[test]
fn a_scan_with_no_linked_repo_still_records_engine_denials() {
    let mut h = Home::new();
    let skills = h.dir(".claude/skills");
    h.lock(&skills);

    h.scan(&[]);

    let out = h.report();
    let engines = row(&out, RowId::Engines);
    assert_eq!(engines.state, Some(RowState::NotReadable), "{engines:?}");
    // The temp home is outside the real one, and the walk's line keeps its path as the scan met it.
    let line = format!("Claude Code skills folder — Permission denied: {}", skills.display());
    assert_eq!(engines.paths, [line]);
    assert_eq!(engines.reveal.as_deref(), skills.to_str());
    assert_eq!(row(&out, RowId::Repositories).state, Some(RowState::NothingToRead));
}

#[test]
fn a_scanned_repository_that_refuses_is_blocked() {
    let mut h = Home::new();
    h.dir(".claude");
    let repo = h.dir("Documents/shut");
    h.lock(&repo);

    h.scan(&[&repo]);

    let out = h.report();
    assert_eq!(found(row(&out, RowId::Repositories)), (Some(RowState::Blocked), vec![repo.to_str().unwrap()], repo.to_str()));
    assert_eq!(row(&out, RowId::Engines).state, Some(RowState::Reading));
}

#[test]
fn an_unreadable_engine_mcp_config_is_the_engines_and_no_repositorys() {
    let mut h = Home::new();
    // Read twice, by the walk's sweep and from the registry.
    let config = h.file(".claude/mcp.json", r#"{"mcpServers":{}}"#);
    h.lock(&config);
    let repo = h.dir("Documents/fine");

    h.scan(&[&repo]);

    let out = h.report();
    let engines = row(&out, RowId::Engines);
    assert_eq!(engines.state, Some(RowState::NotReadable), "{engines:?}");
    assert_eq!(engines.paths.len(), 1, "{engines:?}");
    assert!(engines.paths[0].ends_with("mcp.json: Permission denied (os error 13)"), "{engines:?}");
    assert_eq!(row(&out, RowId::Repositories).state, Some(RowState::Allowed), "{:?}", h.record());
}

#[test]
fn an_unreadable_mcp_config_inside_a_repository_blocks_it() {
    let mut h = Home::new();
    h.dir(".claude");
    let config = h.file("Documents/repo/.mcp.json", r#"{"mcpServers":{}}"#);
    h.lock(&config);
    let repo = h.home.join("Documents/repo");

    h.scan(&[&repo]);

    let out = h.report();
    assert_eq!(row(&out, RowId::Repositories).state, Some(RowState::Blocked), "{:?}", h.record());
    assert_eq!(row(&out, RowId::Engines).state, Some(RowState::Reading), "{:?}", h.record());
}

#[test]
fn a_repository_linked_through_a_symlink_matches_what_the_scan_recorded() {
    let h = Home::new();
    h.dir(".claude");
    let repo = h.dir("Documents/real");
    let alias = h.home.join("alias");
    symlink(&repo, &alias).unwrap();

    h.scan(&[&alias]);

    let access = h.record().unwrap();
    // `link_directory` stores the canonical path, so the link's own spelling is handed in here.
    let out = rows(true, &Observed::default(), Some(&access), &[alias.to_string_lossy().into_owned()], &h.home);
    assert_eq!(row(&out, RowId::Repositories).state, Some(RowState::Allowed), "{access:?}");
}

#[test]
fn a_protected_folder_that_is_itself_a_link_still_counts_as_protected() {
    let h = Home::new();
    h.dir(".claude");
    h.dir("Cloud/Documents/repo");
    symlink(h.home.join("Cloud/Documents"), h.home.join("Documents")).unwrap();
    let repo = h.home.join("Documents/repo");

    h.scan(&[&repo]);

    assert_eq!(row(&h.report(), RowId::Repositories).state, Some(RowState::Allowed), "{:?}", h.record());
}

#[test]
fn a_cancelled_scan_records_nothing() {
    let h = Home::new();
    h.dir(".claude");

    h.scan_unless(&[], true);
    assert!(h.record().is_none());

    // Nor does it replace what the last completed scan found.
    let earlier = r#"{"engine_denials":["~/x: Operation not permitted (os error 1)"],"repos":{}}"#;
    h.store().set_preference(SCAN_ACCESS_KEY, earlier).unwrap();
    h.scan_unless(&[&h.dir("Documents/repo")], true);
    assert_eq!(h.store().get_preference(SCAN_ACCESS_KEY).unwrap().as_deref(), Some(earlier));
}

#[test]
fn what_the_store_cannot_say_has_no_state() {
    let h = Home::new();
    let seen = Observed(vec![root(SourceState::Readable, "/h/a")]);
    let states = |db: &Path| report(db, &seen, &h.home).iter().map(|r| r.state).collect::<Vec<_>>();
    h.store().set_preference(COUNTING_KEY, "false").unwrap();
    assert_eq!(states(&h.db), [Some(RowState::TurnedOff), None, Some(RowState::NothingToRead)]);

    // A record that does not parse is no record of either kind.
    h.store().set_preference(SCAN_ACCESS_KEY, "soon").unwrap();
    assert_eq!(states(&h.db), [Some(RowState::TurnedOff), None, None]);

    // Linked repositories that cannot be listed are not "none linked".
    h.store().set_preference(SCAN_ACCESS_KEY, r#"{"engine_denials":[],"repos":{}}"#).unwrap();
    Connection::open(&h.db).unwrap().execute_batch("ALTER TABLE roots RENAME TO roots_gone").unwrap();
    assert_eq!(states(&h.db), [Some(RowState::TurnedOff), Some(RowState::Reading), None]);

    // A store that cannot be opened says nothing at all: not "Turned off", and not "Reading" either.
    let garbage = h.file("garbage.db", "not a database");
    assert_eq!(states(&garbage), [None, None, None]);
}

#[test]
fn a_row_is_spelled_as_the_screen_reads_it() {
    let blocked = sessions(true, vec![root(SourceState::BlockedByMacos, "/h/a")]);
    assert_eq!(
        serde_json::to_value(blocked).unwrap(),
        json!({"id": "sessions", "state": "blocked_by_macos", "paths": ["/h/a"], "reveal": "/h/a"})
    );
    let unknown = rows(true, &Observed::default(), None, &[], Path::new("/h"));
    assert_eq!(serde_json::to_value(&unknown[1]).unwrap(), json!({"id": "engines", "state": null, "paths": [], "reveal": null}));
    let states = [
        RowState::Reading, RowState::TurnedOff, RowState::Blocked, RowState::NotReadable, RowState::Allowed,
        RowState::NotCheckedYet, RowState::NothingToRead,
    ];
    assert_eq!(
        serde_json::to_value(states).unwrap(),
        json!(["reading", "turned_off", "blocked", "not_readable", "allowed", "not_checked_yet", "nothing_to_read"])
    );
    assert_eq!(serde_json::to_value(RowId::Repositories).unwrap(), json!("repositories"));
}

#[test]
fn the_settings_link_is_files_and_folders_not_full_disk_access() {
    assert!(PRIVACY_SETTINGS_URL.contains("Privacy_FilesAndFolders"));
    assert!(!PRIVACY_SETTINGS_URL.contains("AllFiles"));
}

const SKILL: &str = "---\nname: demo\ndescription: A demo.\n---\nBody.\n";
const SUBAGENT: &str = "---\nname: helper\ndescription: Helps.\n---\nBody.\n";

/// Scans the machine alone and asserts the engines row names `refused`, and only it.
fn assert_engines_refused(h: &Home, refused: &Path) {
    h.scan(&[]);
    let out = h.report();
    let line = format!("Permission denied: {}", refused.display());
    assert_eq!(
        found(row(&out, RowId::Engines)),
        (Some(RowState::NotReadable), vec![line.as_str()], refused.to_str())
    );
}

#[test]
fn an_engine_folder_that_will_not_list_is_not_readable_and_names_only_itself() {
    let mut h = Home::new();
    h.file(".claude/CLAUDE.md", "Rules.\n");
    let folder = h.home.join(".claude");
    h.lock(&folder);
    assert_engines_refused(&h, &folder);
}

#[test]
fn an_engine_rule_file_that_cannot_be_read_is_reported() {
    let mut h = Home::new();
    let file = h.file(".claude/CLAUDE.md", "Rules.\n");
    h.lock(&file);
    assert_engines_refused(&h, &file);
}

#[test]
fn an_engine_skill_file_that_cannot_be_read_is_reported() {
    let mut h = Home::new();
    let file = h.file(".claude/skills/demo/SKILL.md", SKILL);
    h.lock(&file);
    assert_engines_refused(&h, &file);
}

#[test]
fn an_engine_subagent_file_that_cannot_be_read_is_reported() {
    let mut h = Home::new();
    let file = h.file(".claude/agents/helper.md", SUBAGENT);
    h.lock(&file);
    assert_engines_refused(&h, &file);
}

/// A skills or subagents folder linked to somewhere that refuses: the stat fails, so no walk ever meets it.
fn assert_a_linked_folder_behind_a_refusal_is_reported(name: &str) {
    let mut h = Home::new();
    h.dir(".claude");
    h.dir(&format!("vault/{name}"));
    let link = h.home.join(".claude").join(name);
    symlink(h.home.join("vault").join(name), &link).unwrap();
    let vault = h.home.join("vault");
    h.lock(&vault);
    assert_engines_refused(&h, &link);
}

#[test]
fn an_engine_skills_folder_that_cannot_be_reached_is_reported() {
    assert_a_linked_folder_behind_a_refusal_is_reported("skills");
}

#[test]
fn an_engine_subagents_folder_that_cannot_be_reached_is_reported() {
    assert_a_linked_folder_behind_a_refusal_is_reported("agents");
}

/// Scans a repository under Documents holding one refused file and asserts it, and not the engines, is blocked.
fn assert_a_refused_repo_file_blocks(rel: &str, body: &str) {
    let mut h = Home::new();
    let repo = h.dir("Documents/app");
    let file = h.file(&format!("Documents/app/{rel}"), body);
    h.lock(&file);
    h.scan(&[&repo]);
    let repo = repo.to_string_lossy().into_owned();
    assert_eq!(h.record().unwrap().repos.get(&repo), Some(&true));
    let out = h.report();
    assert_eq!(found(row(&out, RowId::Repositories)), (Some(RowState::Blocked), vec![repo.as_str()], Some(repo.as_str())));
    assert_eq!(found(row(&out, RowId::Engines)), (Some(RowState::Reading), vec![], None));
}

#[test]
fn a_repository_rule_file_that_cannot_be_read_blocks_it() {
    assert_a_refused_repo_file_blocks("CLAUDE.md", "Rules.\n");
}

#[test]
fn a_repository_skill_file_that_cannot_be_read_blocks_it() {
    assert_a_refused_repo_file_blocks("demo/SKILL.md", SKILL);
}

#[test]
fn a_repository_subagent_file_that_cannot_be_read_blocks_it() {
    assert_a_refused_repo_file_blocks(".claude/agents/helper.md", SUBAGENT);
}

/// What a refused file adds is for the access record alone: the scan's warnings, which are on screen, and what it
/// stores of each kind are as they were before the record learned of these reads. Passed unchanged on the tree
/// before that change.
#[test]
fn a_refused_file_changes_no_warning_and_no_count() {
    let mut h = Home::new();
    let repo = h.dir("Documents/app");
    h.file(".claude.json", r#"{"mcpServers":{"one":{"command":"one-server"}}}"#);
    h.file("Documents/app/.mcp.json", r#"{"mcpServers":{"two":{"command":"two-server"}}}"#);
    h.file(".claude/skills/demo/SKILL.md", SKILL);
    h.file(".claude/agents/helper.md", SUBAGENT);
    h.file("Documents/app/AGENTS.md", "Rules.\n");
    h.file(".codex/AGENTS.md", "Rules.\n");
    // Two warnings the scan already makes, so that the list compared is not an empty one.
    h.file(".claude/agents/broken.md", "No frontmatter.\n");
    h.file("Documents/app/broken/SKILL.md", "No frontmatter.\n");
    h.file("Documents/app/demo/SKILL.md", SKILL);
    h.file("Documents/app/.claude/agents/helper.md", SUBAGENT);
    for (rel, body) in [
        (".claude/CLAUDE.md", "Rules.\n"),
        (".claude/skills/no/SKILL.md", SKILL),
        (".claude/agents/no.md", SUBAGENT),
        ("Documents/app/CLAUDE.md", "Rules.\n"),
        ("Documents/app/no/SKILL.md", SKILL),
        ("Documents/app/.claude/agents/no.md", SUBAGENT),
        (".codex/config.toml", ""),
    ] {
        let file = h.file(rel, body);
        h.lock(&file);
    }
    // MCP hosts with no engine folder, and Antigravity's plugins, each behind a folder that will not list.
    for (rel, folder) in [
        ("Library/Application Support/Claude/claude_desktop_config.json", "Library/Application Support/Claude"),
        ("Library/Application Support/Code/User/profiles/one/mcp.json", "Library/Application Support/Code/User/profiles"),
        (".gemini/config/plugins/one/agents/helper.md", ".gemini/config/plugins"),
    ] {
        h.file(rel, r#"{"mcpServers":{"hidden":{"command":"hidden-server"}}}"#);
        let folder = h.home.join(folder);
        h.lock(&folder);
    }

    let inventory = h.scan(&[&repo]);
    let mut warnings = inventory.project_scans[0].parse_warnings.clone();
    warnings.sort();
    let conn = Connection::open(&h.db).unwrap();
    let mut stored = conn
        .prepare("select category, scope, count(*) from assets group by category, scope order by category, scope")
        .unwrap();
    let counts: Vec<(String, String, i64)> =
        stored.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
    assert_eq!(
        warnings,
        [
            "<sanitised>/config.toml: Permission denied (os error 13)",
            "<sanitised>/config.toml: Permission denied (os error 13)",
            "Failed to parse skill frontmatter at <sanitised>/SKILL.md: Missing frontmatter block delimiter '---'",
            "Failed to parse subagent frontmatter at <sanitised>/broken.md: Missing frontmatter block delimiter '---'",
        ]
    );
    let expected = [
        ("rule", "global", 1),
        ("rule", "project", 1),
        ("skill", "global", 1),
        ("skill", "project", 2),
        ("subagent", "global", 2),
        ("subagent", "project", 1),
        ("tool", "global", 1),
        ("tool", "project", 1),
    ];
    assert_eq!(counts, expected.map(|(kind, scope, n)| (kind.to_string(), scope.to_string(), n)));
}

/// Neither its plugins folder nor its MCP config is named beside it.
#[test]
fn an_antigravity_root_that_will_not_list_names_only_itself() {
    let mut h = Home::new();
    h.file(".gemini/config/plugins/one/agents/helper.md", SUBAGENT);
    let root = h.home.join(".gemini/config");
    h.lock(&root);
    assert_engines_refused(&h, &root);
}

#[test]
fn an_antigravity_plugins_folder_that_will_not_list_is_reported() {
    let mut h = Home::new();
    let plugins = h.dir(".gemini/config/plugins");
    h.lock(&plugins);
    assert_engines_refused(&h, &plugins);
}

#[test]
fn an_antigravity_plugins_folder_linked_behind_a_refusal_is_reported() {
    let mut h = Home::new();
    h.dir(".gemini/config");
    h.dir("vault/plugins");
    let link = h.home.join(".gemini/config/plugins");
    symlink(h.home.join("vault/plugins"), &link).unwrap();
    let vault = h.home.join("vault");
    h.lock(&vault);
    assert_engines_refused(&h, &link);
}

#[test]
fn an_antigravity_plugin_that_cannot_be_reached_is_reported() {
    let mut h = Home::new();
    h.dir(".gemini/config/plugins/one");
    // Lists and cannot be entered: nothing can be asked of a plugin under it, so the folder is named.
    let plugins = h.home.join(".gemini/config/plugins");
    h.chmod(&plugins, 0o444);
    assert_engines_refused(&h, &plugins);
}

/// An MCP host with no engine folder of its own: the config file is all there is to ask for, and the folder that
/// refuses to answer is named.
#[test]
fn an_mcp_host_folder_that_refuses_is_reported() {
    let mut h = Home::new();
    let config = h.file("Library/Application Support/Claude/claude_desktop_config.json", "{}");
    let folder = config.parent().unwrap();
    h.lock(folder);
    assert_engines_refused(&h, folder);
}

#[test]
fn a_folder_of_mcp_profiles_that_will_not_list_is_reported() {
    let mut h = Home::new();
    let profiles = h.dir("Library/Application Support/Code/User/profiles");
    h.lock(&profiles);
    assert_engines_refused(&h, &profiles);
}

#[test]
fn an_mcp_profile_that_refuses_is_reported() {
    let mut h = Home::new();
    let config = h.file("Library/Application Support/Code/User/profiles/one/mcp.json", "{}");
    let profile = config.parent().unwrap();
    h.lock(profile);
    assert_engines_refused(&h, profile);
}

/// Three sources read `.claude.json`; it is named once.
#[test]
fn an_mcp_config_linked_behind_a_refusal_is_reported_once() {
    let mut h = Home::new();
    let target = h.file("vault/claude.json", "{}");
    let link = h.home.join(".claude.json");
    symlink(&target, &link).unwrap();
    h.lock(target.parent().unwrap());
    assert_engines_refused(&h, &link);
}

#[test]
fn what_is_not_there_is_never_refused() {
    let h = Home::new();
    // Host folders holding no config, a file where a folder is looked for, and a folder where a file is.
    h.dir("Library/Application Support/Claude");
    h.dir("Library/Application Support/Code/User");
    h.dir(".gemini/config");
    h.file(".cursor", "");
    h.dir(".codex/config.toml");
    h.file(".claude/plugins/marketplaces", "");
    h.scan(&[]);
    assert_eq!(h.record().unwrap().engine_denials, Vec::<String>::new());
    assert_eq!(found(row(&h.report(), RowId::Engines)), (Some(RowState::Reading), vec![], None));
}

/// Several configs are looked for under it, none of which need be there: the folder is what refused, it exists and
/// Finder can show it.
#[test]
fn a_locked_folder_holding_several_configs_is_named_once() {
    let mut h = Home::new();
    let user = h.dir("Library/Application Support/Code/User");
    h.lock(&user);
    assert_engines_refused(&h, &user);
}

/// A folder that lists and cannot be entered refuses every path under it, there or not.
fn assert_a_folder_that_cannot_be_entered_names_only_itself(folder: &str, file: &str) {
    let mut h = Home::new();
    h.file(&format!("{folder}/{file}"), "Rules.\n");
    let folder = h.home.join(folder);
    h.chmod(&folder, 0o444);
    assert_engines_refused(&h, &folder);
}

#[test]
fn an_engine_folder_that_cannot_be_entered_names_only_itself() {
    assert_a_folder_that_cannot_be_entered_names_only_itself(".claude", "CLAUDE.md");
}

#[test]
fn an_antigravity_root_that_cannot_be_entered_names_only_itself() {
    assert_a_folder_that_cannot_be_entered_names_only_itself(".gemini/config", "GEMINI.md");
}
