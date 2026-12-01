//! The net under the add writer (A1.1 of docs/plans/2026-12-01-add-server-redesign.md).
//!
//! Every cell is one engine at one scope, in one state of its file, given one server. The table pins what
//! `add_at_with` answers: `ok`, or the refusal code. It was written against `write_new` as it stood after
//! A1.0 and before `plan_add` existed, so the refactor of A1.2 is proven by this staying green, and a
//! planted extra `if` in `write_new` turns a cell red. A refused cell must also leave its file as it was.
//!
//! Claude Code answers `cli_not_found` for most cells because `ClaudeCli { program: None }` is what a
//! test can give it; a few cells use a stand-in `claude` that writes the entry the way the real one does,
//! which is the only way to reach its `already_there`. The real command is A4's.
//!
//! Every cell holds `ENV` and clears `CLAUDE_CONFIG_DIR` and `CODEX_HOME`: `engine_base` reads both, and a
//! session running inside Claude Code has the first set.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::mcp::registry::ENTRY_WRITES;
use tauri_app_lib::mcp::switch::entry::{EnvRef, HeaderRef, HeaderScheme, Launch, NewServer, UrlTransport};
use tauri_app_lib::mcp::switch::ops::{self, AddStage, ClaudeCli, SwitchFailure, SwitchPlaces, Take, ADD_CODES};
use tauri_app_lib::mcp::switch::entry::Literals;
use tauri_app_lib::mcp::switch::project::KnownProject;

static ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    User,
    /// A repository the engine trusts, git does not track the file.
    Repo,
    /// A repository the engine does not trust.
    Untrusted,
    /// Trusted, and git tracks the engine's file there.
    Tracked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum File {
    Fresh,
    /// The server's name is already declared.
    Declared,
    /// A body the editor cannot parse.
    Garbage,
    /// A folder where the file should be: reading it fails.
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cli {
    None,
    /// A stand-in for `claude` that writes the entry as the real command does.
    Fake,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Srv {
    Plain,
    Var,
    Renamed,
    Url,
    Sse,
    UrlHeader,
    UrlBearer,
    SecretArg,
    TokenVar,
    TokenKey,
    Long,
    BadName,
    BadScheme,
}

pub fn token() -> String {
    format!("ghp_{}", "a".repeat(36))
}

pub const NAME: &str = "alpha";

pub fn server(kind: Srv) -> NewServer {
    let command = |args: Vec<String>, env: Vec<EnvRef>| NewServer {
        name: NAME.into(),
        launch: Launch::Command { command: "npx".into(), args },
        env,
        headers: vec![],
    };
    let url = |url: &str, transport, headers: Vec<HeaderRef>| NewServer {
        name: NAME.into(),
        launch: Launch::Url { url: url.into(), transport },
        env: vec![],
        headers,
    };
    let var = |key: &str, var: &str| EnvRef { key: key.into(), var: var.into() };
    let header = |name: &str, scheme| HeaderRef { name: name.into(), var: "API_KEY".into(), scheme };
    let plain = || command(vec!["-y".into(), "@example/x@1.0.0".into()], vec![]);
    match kind {
        Srv::Plain => plain(),
        Srv::Var => command(vec!["-y".into(), "x".into()], vec![var("API_KEY", "API_KEY")]),
        Srv::Renamed => command(vec!["-y".into(), "x".into()], vec![var("API_KEY", "MY_KEY")]),
        Srv::Url => url("https://a.example/mcp", UrlTransport::StreamableHttp, vec![]),
        Srv::Sse => url("https://a.example/sse", UrlTransport::Sse, vec![]),
        Srv::UrlHeader => url("https://a.example/mcp", UrlTransport::StreamableHttp, vec![header("X-Api-Key", HeaderScheme::Raw)]),
        Srv::UrlBearer => {
            url("https://a.example/mcp", UrlTransport::StreamableHttp, vec![header("Authorization", HeaderScheme::Bearer)])
        }
        Srv::SecretArg => command(vec!["--token".into(), token()], vec![]),
        Srv::TokenVar => command(vec!["-y".into(), "x".into()], vec![var("API_KEY", &token())]),
        Srv::TokenKey => command(vec!["-y".into(), "x".into()], vec![var(&token(), "MY_TOKEN")]),
        Srv::Long => NewServer { launch: Launch::Command { command: "x".repeat(5000), args: vec![] }, ..plain() },
        Srv::BadName => NewServer { name: "Context 7".into(), ..plain() },
        Srv::BadScheme => url("ws://a.example/mcp", UrlTransport::StreamableHttp, vec![]),
    }
}

/// One row of the table: the five engines-at-a-scope columns of `ENGINES` read left to right.
pub const ENGINES: [(&str, Scope); 8] = [
    ("claude-code", Scope::User),
    ("claude-code", Scope::Repo),
    ("codex", Scope::User),
    ("codex", Scope::Repo),
    ("gemini", Scope::User),
    ("gemini", Scope::Repo),
    ("antigravity", Scope::User),
    ("antigravity", Scope::Repo),
];

/// What `add_at_with` answers for a fresh file, per server and per column of `ENGINES`. Worked out from
/// `write_new`'s order of checks and `registry::ENTRY_WRITES`, then checked against the tree.
#[rustfmt::skip]
pub const FRESH: [(Srv, [&str; 8]); 13] = [
    //                        claude-U         claude-R         codex-U   codex-R   gemini-U        gemini-R        anti-U          anti-R
    (Srv::Plain,     ["cli_not_found", "no_entry_write", "ok", "ok", "ok", "ok", "ok", "no_entry_write"]),
    (Srv::Var,       ["cli_not_found", "no_entry_write", "ok", "ok", "refs_unconfirmed", "ok", "refs_unconfirmed", "no_entry_write"]),
    (Srv::Renamed,   ["cli_not_found", "no_entry_write", "env_rename_unsupported", "env_rename_unsupported", "refs_unconfirmed", "ok", "refs_unconfirmed", "no_entry_write"]),
    (Srv::Url,       ["cli_not_found", "no_entry_write", "ok", "url_unconfirmed", "url_unconfirmed", "url_unconfirmed", "url_unconfirmed", "no_entry_write"]),
    (Srv::Sse,       ["cli_not_found", "no_entry_write", "url_transport_unsupported", "url_transport_unsupported", "url_unconfirmed", "url_unconfirmed", "url_unconfirmed", "no_entry_write"]),
    (Srv::UrlHeader, ["cli_not_found", "no_entry_write", "ok", "refs_unconfirmed", "url_unconfirmed", "url_unconfirmed", "url_unconfirmed", "no_entry_write"]),
    (Srv::UrlBearer, ["cli_not_found", "no_entry_write", "ok", "refs_unconfirmed", "url_unconfirmed", "url_unconfirmed", "url_unconfirmed", "no_entry_write"]),
    (Srv::SecretArg, ["secret_in_entry", "no_entry_write", "secret_in_entry", "secret_in_entry", "secret_in_entry", "secret_in_entry", "secret_in_entry", "no_entry_write"]),
    (Srv::TokenVar,  ["secret_in_entry"; 8]),
    (Srv::TokenKey,  ["secret_in_entry"; 8]),
    (Srv::Long,      ["input_too_large"; 8]),
    (Srv::BadName,   ["name_refused"; 8]),
    (Srv::BadScheme, ["launch_mismatch"; 8]),
];

/// Cells that vary the scope or the state of the file, for the plain server unless named.
/// (engine, scope, file, cli, server, expected)
#[rustfmt::skip]
pub const STATES: [(&str, Scope, File, Cli, Srv, &str); 24] = [
    // Trust and git, in a repository. Pure refusals come first, so a secret answers before trust does.
    ("codex",  Scope::Untrusted, File::Fresh, Cli::None, Srv::Plain,     "needs_trust"),
    ("gemini", Scope::Untrusted, File::Fresh, Cli::None, Srv::Plain,     "needs_trust"),
    ("codex",  Scope::Untrusted, File::Fresh, Cli::None, Srv::SecretArg, "secret_in_entry"),
    ("gemini", Scope::Untrusted, File::Fresh, Cli::None, Srv::Var,       "needs_trust"),
    ("codex",  Scope::Tracked,   File::Fresh, Cli::None, Srv::Plain,     "read_only"),
    ("gemini", Scope::Tracked,   File::Fresh, Cli::None, Srv::Plain,     "read_only"),
    // The file's own state, at the machine.
    ("codex",       Scope::User, File::Declared,   Cli::None, Srv::Plain, "already_there"),
    ("gemini",      Scope::User, File::Declared,   Cli::None, Srv::Plain, "already_there"),
    ("antigravity", Scope::User, File::Declared,   Cli::None, Srv::Plain, "already_there"),
    ("codex",       Scope::User, File::Garbage,    Cli::None, Srv::Plain, "unparseable"),
    ("gemini",      Scope::User, File::Garbage,    Cli::None, Srv::Plain, "unparseable"),
    ("antigravity", Scope::User, File::Garbage,    Cli::None, Srv::Plain, "unparseable"),
    ("codex",       Scope::User, File::Unreadable, Cli::None, Srv::Plain, "unparseable"),
    ("gemini",      Scope::User, File::Unreadable, Cli::None, Srv::Plain, "unparseable"),
    ("antigravity", Scope::User, File::Unreadable, Cli::None, Srv::Plain, "unparseable"),
    // The same states in a repository the engine trusts.
    ("codex",  Scope::Repo, File::Declared,   Cli::None, Srv::Plain, "already_there"),
    ("gemini", Scope::Repo, File::Declared,   Cli::None, Srv::Plain, "already_there"),
    ("codex",  Scope::Repo, File::Garbage,    Cli::None, Srv::Plain, "unparseable"),
    ("gemini", Scope::Repo, File::Garbage,    Cli::None, Srv::Plain, "unparseable"),
    ("codex",  Scope::Repo, File::Unreadable, Cli::None, Srv::Plain, "unparseable"),
    ("gemini", Scope::Repo, File::Unreadable, Cli::None, Srv::Plain, "unparseable"),
    // Claude Code through a stand-in command: the name check reads `.claude.json`.
    ("claude-code", Scope::User, File::Fresh,    Cli::Fake, Srv::Plain, "ok"),
    ("claude-code", Scope::User, File::Declared, Cli::Fake, Srv::Plain, "already_there"),
    ("claude-code", Scope::User, File::Fresh,    Cli::Fake, Srv::Var,   "ok"),
];

pub struct Bench {
    pub _dir: tempfile::TempDir,
    pub root: PathBuf,
    pub places: SwitchPlaces,
    pub repo: PathBuf,
}

pub fn git_in(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .args(["-c", "user.email=t@example.invalid", "-c", "user.name=t", "-C"])
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .expect("these tests need git on the search path")
        .success();
    assert!(ok, "git {args:?} failed");
}

/// The file an engine's add writes, at the scope: relative to the home or to the repository.
pub fn target(engine: &str, scope: Scope) -> Option<PathBuf> {
    let rel = match (engine, scope) {
        ("claude-code", Scope::User) => ".claude.json",
        ("codex", Scope::User) => ".codex/config.toml",
        ("gemini", Scope::User) => ".gemini/settings.json",
        ("antigravity", Scope::User) => ".gemini/config/mcp_config.json",
        ("codex", _) => ".codex/config.toml",
        ("gemini", _) => ".gemini/settings.json",
        _ => return None,
    };
    Some(PathBuf::from(rel))
}

fn is_toml(engine: &str) -> bool {
    engine == "codex"
}

fn fake_claude(root: &Path, config: &Path) -> ClaudeCli {
    let config = config.to_str().expect("a UTF-8 temp path");
    assert!(!config.contains('\''), "the temp path cannot be quoted");
    // The pre-flight runs `claude` with a scratch CLAUDE_CONFIG_DIR; the real run writes the user file.
    let script = format!(
        "#!/bin/sh
case \"$CLAUDE_CONFIG_DIR\" in
  */.preflight-*)
    {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > \"$CLAUDE_CONFIG_DIR/.claude.json\"
    exit 0 ;;
esac
{{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > '{config}'
"
    );
    let program = root.join("bin").join("claude");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    ClaudeCli { program: Some(program), path_env: "/usr/bin:/bin".to_string() }
}

/// A throwaway machine and repository for one cell. The caller holds `ENV`.
pub fn bench(engine: &str, scope: Scope, file: File) -> (Bench, Option<KnownProject>) {
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::remove_var("CODEX_HOME");
    let dir = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(dir.path()).expect("real temp dir");
    let home = root.join("home");
    let repo = root.join("repo");
    for sub in [".codex", ".gemini/config"] {
        fs::create_dir_all(home.join(sub)).unwrap();
    }
    fs::create_dir_all(&repo).unwrap();
    let switch = root.join("data").join("switch");
    let places = SwitchPlaces {
        home: home.clone(),
        system: root.join("system"),
        backups: switch.join("backups"),
        stash: switch.join("stash"),
        commands: root.join("data").join("commands"),
        data_dir: root.join("data"),
    };
    let in_repo = scope != Scope::User;
    let base = if in_repo { repo.clone() } else { home.clone() };
    let path = target(engine, scope).map(|rel| base.join(rel));
    if let Some(path) = &path {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        match file {
            File::Fresh => {}
            File::Declared if is_toml(engine) => fs::write(path, format!("[mcp_servers.{NAME}]\ncommand = \"echo\"\n")).unwrap(),
            File::Declared => fs::write(path, format!("{{\"mcpServers\":{{\"{NAME}\":{{\"command\":\"echo\"}}}}}}")).unwrap(),
            File::Garbage if is_toml(engine) => fs::write(path, "not = [valid").unwrap(),
            File::Garbage => fs::write(path, "{ not json").unwrap(),
            File::Unreadable => fs::create_dir_all(path).unwrap(),
        }
    }
    let trusted = matches!(scope, Scope::Repo | Scope::Tracked);
    if trusted && engine == "codex" {
        let real = repo.to_string_lossy();
        fs::write(home.join(".codex/config.toml"), format!("[projects.\"{real}\"]\ntrust_level = \"trusted\"\n")).unwrap();
    }
    if trusted && engine == "gemini" {
        let body = serde_json::json!({ repo.to_string_lossy(): "TRUST_FOLDER" }).to_string();
        fs::write(home.join(".gemini/trustedFolders.json"), body).unwrap();
    }
    if engine == "claude-code" && file == File::Declared {
        fs::write(home.join(".claude.json"), format!("{{\"mcpServers\":{{\"{NAME}\":{{\"command\":\"echo\"}}}}}}")).unwrap();
    }
    if scope == Scope::Tracked {
        git_in(&repo, &["init", "-q"]);
        let path = path.expect("a tracked cell has a file");
        if !path.exists() {
            fs::write(&path, "").unwrap();
        }
        git_in(&repo, &["add", "-A"]);
        git_in(&repo, &["commit", "-q", "-m", "tracked"]);
    }
    let project = in_repo.then(|| {
        let spelled = repo.to_string_lossy().into_owned();
        KnownProject::among(&spelled, std::slice::from_ref(&spelled)).expect("a known root")
    });
    (Bench { _dir: dir, root, places, repo }, project)
}

/// The bytes of the file the add would touch, or `None` when it is not there.
fn snapshot(path: &Path) -> Option<Vec<u8>> {
    fs::read(path).ok()
}

/// Run one cell: the add, then what it left behind. `None` is a pass, `Some` says what went wrong.
async fn run_cell(engine: &str, scope: Scope, file: File, cli: Cli, srv: Srv, expected: &str) -> Option<String> {
    let (b, project) = bench(engine, scope, file);
    let cli = match cli {
        Cli::None => ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() },
        Cli::Fake => fake_claude(&b.root, &b.places.home.join(".claude.json")),
    };
    let base = if scope == Scope::User { b.places.home.clone() } else { b.repo.clone() };
    let path = target(engine, scope).map(|rel| base.join(rel));
    let before = path.as_deref().and_then(snapshot);
    let got = ops::add_at_with(ENTRY_WRITES, &b.places, &cli, engine, project.as_ref(), server(srv), |_| None).await;
    let label = format!("{engine} {scope:?} {file:?} {srv:?}");
    let answer = match &got {
        Ok(_) => "ok".to_string(),
        Err(failure) => failure.code().to_string(),
    };
    if answer != expected {
        return Some(format!("{label}: expected {expected}, got {answer}"));
    }
    if let Some(path) = &path {
        let after = snapshot(path);
        if answer == "ok" {
            let text = String::from_utf8_lossy(after.as_deref().unwrap_or_default()).into_owned();
            if !text.contains(NAME) {
                return Some(format!("{label}: ok, but the file does not hold the server"));
            }
        } else if before != after && file != File::Unreadable {
            return Some(format!("{label}: refused {answer}, but the file changed"));
        }
    }
    None
}

/// The whole table. One test, so a failure lists every cell that is wrong, not the first.
#[tokio::test]
async fn the_writer_answers_the_pinned_table() {
    let _turn = ENV.lock().await;
    let mut cells = 0;
    let mut wrong = Vec::new();
    for (srv, row) in FRESH {
        for ((engine, scope), expected) in ENGINES.iter().zip(row) {
            cells += 1;
            wrong.extend(run_cell(engine, *scope, File::Fresh, Cli::None, srv, expected).await);
        }
    }
    for (engine, scope, file, cli, srv, expected) in STATES {
        cells += 1;
        wrong.extend(run_cell(engine, scope, file, cli, srv, expected).await);
    }
    assert_eq!(cells, FRESH.len() * ENGINES.len() + STATES.len(), "the table must not be emptied");
    assert!(wrong.is_empty(), "{} of {cells} cells differ:\n{}", wrong.len(), wrong.join("\n"));
}

// --- A1.2: the writer's checks are one function, stage by stage ----------------------------------

use SwitchFailure as F;

/// Every `SwitchFailure`, its code, and the stage of an add that can refuse with it (plan 4.5).
/// `None`: no add or Undo returns it.
#[rustfmt::skip]
const STAGES: [(SwitchFailure, &str, Option<AddStage>); 29] = [
    (F::NameRefused, "name_refused", Some(AddStage::Pure)),
    (F::KeyRefused, "key_refused", Some(AddStage::Pure)),
    (F::VarRefused, "var_refused", Some(AddStage::Pure)),
    (F::SecretInEntry, "secret_in_entry", Some(AddStage::Pure)),
    (F::BearerNotAuthorization, "bearer_not_authorization", Some(AddStage::Pure)),
    (F::LaunchMismatch, "launch_mismatch", Some(AddStage::Pure)),
    (F::InputTooLarge, "input_too_large", Some(AddStage::Pure)),
    (F::InputReference, "input_reference", Some(AddStage::Pure)),
    (F::UrlHasCredentials, "url_has_credentials", Some(AddStage::Pure)),
    (F::UrlHasQuery, "url_has_query", Some(AddStage::Pure)),
    (F::NoEntryWrite, "no_entry_write", Some(AddStage::Pure)),
    (F::EnvRenameUnsupported, "env_rename_unsupported", Some(AddStage::Pure)),
    (F::RefsUnconfirmed, "refs_unconfirmed", Some(AddStage::Pure)),
    (F::UrlUnconfirmed, "url_unconfirmed", Some(AddStage::Pure)),
    (F::UrlTransportUnsupported, "url_transport_unsupported", Some(AddStage::Pure)),
    (F::NeedsTrust, "needs_trust", Some(AddStage::Io)),
    (F::ReadOnly, "read_only", Some(AddStage::Io)),
    (F::CliNotFound, "cli_not_found", Some(AddStage::Io)),
    (F::AlreadyThere, "already_there", Some(AddStage::Io)),
    (F::Unparseable, "unparseable", Some(AddStage::Io)),
    (F::NotFound, "not_found", Some(AddStage::Io)),
    (F::WouldNotComeBack, "would_not_come_back", Some(AddStage::Exec)),
    (F::CliFailed, "cli_failed", Some(AddStage::Exec)),
    (F::NotVerified, "not_verified", Some(AddStage::Exec)),
    (F::ChangedSinceRead, "changed_since_read", Some(AddStage::Exec)),
    (F::WriteFailed, "write_failed", Some(AddStage::Exec)),
    (F::NotUndoable, "not_undoable", Some(AddStage::Undo)),
    (F::WrongEngine, "wrong_engine", None),
    (F::SourceHasValues, "source_has_values", None),
];

#[test]
fn every_failure_has_a_stage_and_add_codes_lists_the_ones_that_have_one() {
    for (failure, code, stage) in STAGES {
        assert_eq!(failure.code(), code);
        assert_eq!(failure.add_stage(), stage, "{code}");
    }
    let mut want: Vec<&str> = STAGES.iter().filter(|(_, _, stage)| stage.is_some()).map(|(_, code, _)| *code).collect();
    let mut got: Vec<&str> = ADD_CODES.to_vec();
    want.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, want);
    assert_eq!(ADD_CODES.len(), 27);
}

/// The table above lists every variant: the enum's source has as many as the table has rows. A variant
/// added to the enum without a row here fails this; one added without an `add_stage` arm does not compile.
#[test]
fn the_stage_table_lists_every_failure() {
    let source = include_str!("../src/mcp/switch/ops.rs");
    let start = source.find("pub enum SwitchFailure {").expect("the enum");
    let body = &source[start..start + source[start..].find("\n}\n").expect("the enum's end")];
    let variants = body
        .lines()
        .filter(|line| line.starts_with("    ") && !line.starts_with("     ") && line.trim_end().ends_with(',') && !line.trim_start().starts_with("//"))
        .count();
    assert_eq!(variants, STAGES.len());
}

fn stage_of(code: &str) -> Option<AddStage> {
    STAGES.iter().find(|(_, c, _)| *c == code).and_then(|(failure, _, _)| failure.add_stage())
}

/// One cell, asked of the two halves alone. A refusal of the pure stage comes from `plan_add` and nothing
/// that reads is asked; every other answer, `ok` included, passes `plan_add` and is `plan_add_io`'s.
async fn run_halves(engine: &str, scope: Scope, file: File, cli: Cli, srv: Srv, expected: &str) -> Option<String> {
    let (b, project) = bench(engine, scope, file);
    let cli = match cli {
        Cli::None => ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() },
        Cli::Fake => fake_claude(&b.root, &b.places.home.join(".claude.json")),
    };
    let label = format!("{engine} {scope:?} {file:?} {srv:?}");
    let new = server(srv);
    let planned = match ops::plan_add(ENTRY_WRITES, engine, project.as_ref(), &new, &Literals::default()) {
        Ok(planned) => planned,
        Err(failure) => {
            let code = failure.code();
            return (code != expected || stage_of(code) != Some(AddStage::Pure))
                .then(|| format!("{label}: plan_add refused {code}, expected {expected}"));
        }
    };
    if stage_of(expected) == Some(AddStage::Pure) {
        return Some(format!("{label}: plan_add let {expected} through"));
    }
    let io = ops::plan_add_io(&b.places, &cli, engine, project.as_ref(), &planned, &new).await;
    let answer = io.as_ref().map(|_| "ok").unwrap_or_else(|failure| failure.code());
    (answer != expected).then(|| format!("{label}: plan_add_io answered {answer}, expected {expected}"))
}

#[tokio::test]
async fn the_two_halves_split_the_pinned_table_where_add_stage_says() {
    let _turn = ENV.lock().await;
    let mut wrong = Vec::new();
    for (srv, row) in FRESH {
        for ((engine, scope), expected) in ENGINES.iter().zip(row) {
            wrong.extend(run_halves(engine, *scope, File::Fresh, Cli::None, srv, expected).await);
        }
    }
    for (engine, scope, file, cli, srv, expected) in STATES {
        wrong.extend(run_halves(engine, scope, file, cli, srv, expected).await);
    }
    assert!(wrong.is_empty(), "{} cells differ:\n{}", wrong.len(), wrong.join("\n"));
}

/// The text of one top-level function of ops.rs, from its signature to the closing brace at column 0.
fn function_text<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source.find(signature).unwrap_or_else(|| panic!("no {signature}"));
    let end = source[start..].find("\n}\n").expect("the function's end");
    &source[start..start + end]
}

/// Weak by nature, and said so: a text match cannot tell a call from a comment. The matrix above is the
/// real control; this fails when a refactor stops one of the three writers calling the shared function.
#[test]
fn the_writer_and_the_dry_run_call_the_shared_functions() {
    let source = include_str!("../src/mcp/switch/ops.rs");
    let write = function_text(source, "async fn write_new<P>(");
    let dry = function_text(source, "pub fn dry_add(");
    assert!(write.contains("plan_add("), "write_new must call plan_add");
    assert!(write.contains("plan_add_io("), "write_new must call plan_add_io");
    assert!(dry.contains("plan_add("), "dry_add must call plan_add");
    // And neither repeats the checks it was extracted from.
    for text in [write, dry] {
        assert!(!text.contains("entry::check("), "the checks live in plan_add");
        assert!(!text.contains("literals_fit("), "the checks live in plan_add");
    }
}

// --- A1.3: the verdict is the write's answer ---------------------------------------------------------

const ADD_ENGINE_IDS: [&str; 4] = ["claude-code", "codex", "gemini", "antigravity"];

fn said(take: Take) -> String {
    match take {
        Take::Ok => "ok".to_string(),
        Take::Limit { code } => code.code().to_string(),
    }
}

/// Ask the judge, then write, in one throwaway machine. `None` is a pass.
async fn run_verdict(engine: &str, scope: Scope, file: File, cli: Cli, srv: Srv, expected: &str) -> Option<String> {
    let (b, project) = bench(engine, scope, file);
    let cli = match cli {
        Cli::None => ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() },
        Cli::Fake => fake_claude(&b.root, &b.places.home.join(".claude.json")),
    };
    let label = format!("{engine} {scope:?} {file:?} {srv:?}");
    let new = server(srv);
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, project.as_ref(), &new, None).await.expect("no copy source");
    let ids: Vec<&str> = check.engines.iter().map(|v| v.engine_id.as_str()).collect();
    if ids != ADD_ENGINE_IDS {
        return Some(format!("{label}: the verdict covers {ids:?}"));
    }
    let verdict = check.engines.iter().find(|v| v.engine_id == engine).map(|v| said(v.take)).unwrap();
    let written = match ops::add_at_with(ENTRY_WRITES, &b.places, &cli, engine, project.as_ref(), new, |_| None).await {
        Ok(_) => "ok".to_string(),
        Err(failure) => failure.code().to_string(),
    };
    if verdict != written || written != expected {
        return Some(format!("{label}: verdict {verdict}, write {written}, expected {expected}"));
    }
    None
}

#[tokio::test]
async fn the_verdict_equals_the_write_for_every_pinned_cell() {
    let _turn = ENV.lock().await;
    let mut wrong = Vec::new();
    let mut cells = 0;
    for (srv, row) in FRESH {
        for ((engine, scope), expected) in ENGINES.iter().zip(row) {
            cells += 1;
            wrong.extend(run_verdict(engine, *scope, File::Fresh, Cli::None, srv, expected).await);
        }
    }
    for (engine, scope, file, cli, srv, expected) in STATES {
        cells += 1;
        wrong.extend(run_verdict(engine, scope, file, cli, srv, expected).await);
    }
    assert_eq!(cells, FRESH.len() * ENGINES.len() + STATES.len());
    assert!(wrong.is_empty(), "{} of {cells} cells differ:\n{}", wrong.len(), wrong.join("\n"));
}

#[tokio::test]
async fn a_field_problem_comes_back_on_its_field() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let mut bad = server(Srv::Var);
    bad.name = "Context 7".into();
    bad.env[0].key = "".into();
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &bad, None).await.unwrap();
    let got: Vec<(&str, &str)> = check.fields.iter().map(|p| (p.field.as_str(), p.code.code())).collect();
    assert_eq!(got, [("name", "name_refused"), ("env.0.key", "key_refused")]);
    // The same code, as each engine's limit.
    assert!(check.engines.iter().all(|v| v.take == Take::Limit { code: SwitchFailure::NameRefused }), "{:?}", check.engines);
}

#[tokio::test]
async fn a_copy_source_that_is_not_there_is_not_found() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let got = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &server(Srv::Plain), Some("/nowhere:nobody")).await;
    assert_eq!(got.err(), Some(SwitchFailure::NotFound));
}

/// Where a canary can sit in an entry, and the entry that puts it there: the reply carries none of it.
/// The token form takes the judge's refusal paths; the plain form is what a clean entry holds.
fn canary_servers(c: &str) -> Vec<(&'static str, NewServer)> {
    let cmd = |command: &str, args: Vec<String>| NewServer {
        name: "canary-ok".into(),
        launch: Launch::Command { command: command.into(), args },
        env: vec![],
        headers: vec![],
    };
    let url = |u: String| NewServer {
        name: "canary-ok".into(),
        launch: Launch::Url { url: u, transport: tauri_app_lib::mcp::switch::entry::UrlTransport::StreamableHttp },
        env: vec![],
        headers: vec![],
    };
    let mut env_key = cmd("npx", vec!["-y".into(), "x".into()]);
    env_key.env = vec![EnvRef { key: c.to_string(), var: "MY_TOKEN".into() }];
    let mut env_var = cmd("npx", vec!["-y".into(), "x".into()]);
    env_var.env = vec![EnvRef { key: "K".into(), var: c.to_string() }];
    let mut header_name = url("https://a.example/mcp".into());
    header_name.headers = vec![HeaderRef { name: c.to_string(), var: "MY_TOKEN".into(), scheme: HeaderScheme::Raw }];
    let mut header_var = url("https://a.example/mcp".into());
    header_var.headers = vec![HeaderRef { name: "X-Key".into(), var: c.to_string(), scheme: HeaderScheme::Raw }];
    vec![
        ("name", NewServer { name: format!("{c} x"), ..cmd("npx", vec![]) }),
        ("command", cmd(c, vec![])),
        ("argument value", cmd("npx", vec!["--token".into(), c.to_string()])),
        ("positional argument", cmd("npx", vec!["-y".into(), c.to_string()])),
        ("flag name", cmd("npx", vec![format!("--token-{c}=value1")])),
        ("flag value joined", cmd("npx", vec![format!("--api-key={c}")])),
        ("url path", url(format!("https://a.example/{c}"))),
        ("url host", url(format!("https://{c}.example/mcp"))),
        ("url password", url(format!("https://user:{c}@a.example/mcp"))),
        ("url user", url(format!("https://{c}@a.example/mcp"))),
        ("url query value", url(format!("https://a.example/mcp?token={c}"))),
        ("url query key", url(format!("https://a.example/mcp?token_{c}=v"))),
        ("url fragment", url(format!("https://a.example/mcp#{c}"))),
        ("env key", env_key),
        ("env var", env_var),
        ("header name", header_name),
        ("header var", header_var),
    ]
}

#[tokio::test]
async fn nothing_the_person_sent_comes_back() {
    let _turn = ENV.lock().await;
    let (b, project) = bench("gemini", Scope::Repo, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    // A credential-shaped canary and a plain one: the reply holds neither, in any position.
    let token_canary = format!("ghp_{}", "q".repeat(36));
    let plain_canary = "zzcanaryzz".to_string();
    let mut seen = 0;
    for canary in [token_canary.as_str(), plain_canary.as_str()] {
        for (position, new) in canary_servers(canary) {
            for scope in [None, project.as_ref()] {
                let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, scope, &new, None).await.expect("no copy source");
                let wire = serde_json::to_string(&check).unwrap().to_lowercase();
                let needle = canary.to_lowercase();
                assert!(!wire.contains(&needle), "{position} ({canary}) came back: {wire}");
                assert!(!wire.contains("qqqqqqqq") && !wire.contains("canaryzz"), "{position} came back in part: {wire}");
                seen += 1;
            }
        }
    }
    assert_eq!(seen, 2 * 17 * 2);
}

/// A finding's key is one of a fixed few words, whatever the flag or query key was.
#[tokio::test]
async fn a_finding_names_what_kind_of_place_not_the_text() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let new = NewServer { launch: Launch::Command { command: "npx".into(), args: vec!["--token-mine=value1".into()] }, ..server(Srv::Plain) };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, None).await.unwrap();
    assert!(!check.findings.is_empty(), "the secret in an argument is a finding");
    assert!(check.findings.iter().all(|f| ["arg", "launch", "userinfo", "url-username", "npx"].contains(&f.key.as_str())), "{:?}", check.findings);
}

/// Measured, not guarded: what one verdict costs on this machine (it waits on `search_path` and runs
/// `git ls-files` for each repository engine). The bound is only there to catch a hang.
#[tokio::test]
async fn one_verdict_in_a_repository_costs_what_it_costs() {
    let _turn = ENV.lock().await;
    let (b, project) = bench("codex", Scope::Tracked, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let new = server(Srv::Plain);
    let began = std::time::Instant::now();
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, project.as_ref(), &new, None).await.unwrap();
    let first = began.elapsed();
    let began = std::time::Instant::now();
    ops::check_for_add(ENTRY_WRITES, &b.places, &cli, project.as_ref(), &new, None).await.unwrap();
    eprintln!("check_for_add in a git repository: first {first:?}, second {:?}", began.elapsed());
    assert_eq!(check.engines.len(), 4);
    assert!(first < std::time::Duration::from_secs(20), "a verdict took {first:?}");
}

/// A docker `-e NAME=value` is judged `secret_in_entry` for every engine, shows in Needs review as a secret
/// in an argument (`arg`), and neither the name nor the value comes back.
#[tokio::test]
async fn a_docker_env_literal_is_refused_and_never_echoed() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let new = NewServer {
        launch: Launch::Command {
            command: "docker".into(),
            args: ["run", "-i", "--rm", "-e", "ZZNAMECANARY=zzvaluecanary", "ghcr.io/x/y:1"].map(String::from).to_vec(),
        },
        ..server(Srv::Plain)
    };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, None).await.unwrap();
    assert!(
        check.engines.iter().all(|v| v.take == Take::Limit { code: SwitchFailure::SecretInEntry }),
        "{:?}",
        check.engines
    );
    assert!(check.findings.iter().any(|f| f.key == "arg"), "a secret in an argument is a finding: {:?}", check.findings);
    let wire = serde_json::to_string(&check).unwrap().to_lowercase();
    assert!(!wire.contains("zzvaluecanary") && !wire.contains("zznamecanary"), "{wire}");
}

/// Review finding 2: the canary's name position held a name the rule refuses, so a name that is valid and
/// credential-shaped was never tried. It is refused on its field, in every engine's verdict, and not echoed.
#[tokio::test]
async fn a_valid_name_shaped_like_a_credential_is_refused_and_not_echoed() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let name = format!("ghp_{}", "q".repeat(36));
    assert!(tauri_app_lib::mcp::switch::entry::add_name_refused(&name) == false, "this name must be one the rule accepts");
    let new = NewServer { name: name.clone(), ..server(Srv::Plain) };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, None).await.unwrap();
    let fields: Vec<(&str, &str)> = check.fields.iter().map(|p| (p.field.as_str(), p.code.code())).collect();
    assert_eq!(fields, [("name", "secret_in_entry")]);
    assert!(check.engines.iter().all(|v| v.take == Take::Limit { code: SwitchFailure::SecretInEntry }), "{:?}", check.engines);
    assert!(!serde_json::to_string(&check).unwrap().contains("qqqqqqqq"));
    // And the write refuses it too.
    let wrote = ops::add_for(&b.places, &cli, "codex", new, |_| None).await;
    assert_eq!(wrote.err(), Some(SwitchFailure::SecretInEntry));
}

/// Review findings 5 and 6, through the verdict and the writer: an input reference and an empty command
/// are refused by every engine's verdict and by the write, with the same code.
#[tokio::test]
async fn an_input_reference_and_an_empty_command_stop_at_the_judge_and_the_writer() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let with = |command: &str, args: &[&str]| NewServer {
        launch: Launch::Command { command: command.into(), args: args.iter().map(|a| a.to_string()).collect() },
        ..server(Srv::Plain)
    };
    for (new, code) in [
        (with("npx", &["-y", "${input:token}"]), SwitchFailure::InputReference),
        (with("", &[]), SwitchFailure::LaunchMismatch),
    ] {
        let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, None).await.unwrap();
        assert!(check.engines.iter().all(|v| v.take == Take::Limit { code }), "{code:?}: {:?}", check.engines);
        assert_eq!(ops::add_for(&b.places, &cli, "codex", new, |_| None).await.err(), Some(code));
    }
    assert!(!b.places.home.join(".codex/config.toml").exists());
}

// --- review finding 3: what `copyFrom` does to a verdict --------------------------------------------

/// A machine with a Claude Code source server `github`, and its registration key.
fn copy_bench(env: &str) -> (Bench, String) {
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let file = b.places.home.join(".claude.json");
    fs::write(&file, format!(r#"{{"mcpServers": {{"github": {{"command": "gh-mcp", "env": {env}}}}}}}"#)).unwrap();
    let key = format!("{}:github", file.display());
    (b, key)
}

/// A source with a plain literal: the copy is a verdict like any other, the literal is neither in the reply
/// nor a reason to refuse, and the write that follows agrees with it.
#[tokio::test]
async fn a_copy_source_with_a_plain_literal_gives_a_verdict_and_the_write_agrees() {
    let _turn = ENV.lock().await;
    let (b, key) = copy_bench(r#"{"LOG_LEVEL": "debuglevelcanary"}"#);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let new = NewServer { name: "copied".into(), ..server(Srv::Plain) };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, Some(&key)).await.expect("the source is there");
    let codex = check.engines.iter().find(|v| v.engine_id == "codex").unwrap();
    assert_eq!(codex.take, Take::Ok, "{:?}", check.engines);
    assert!(!serde_json::to_string(&check).unwrap().contains("debuglevelcanary"));
    let wrote = ops::add_copying(&b.places, &cli, "codex", None, new, Some(&key), |_| None).await;
    assert!(wrote.is_ok(), "{:?}", wrote.err());
    // The literal env values of a copy cannot sit on a URL entry: that is a verdict (a limit), not an error.
    let url = NewServer { name: "copied-url".into(), ..server(Srv::Url) };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &url, Some(&key)).await.expect("a verdict");
    assert!(check.engines.iter().all(|v| v.take == Take::Limit { code: SwitchFailure::LaunchMismatch }), "{:?}", check.engines);
}

/// A source holding a secret literal is not a verdict at all: the call is an `Err` with the code the copy
/// itself refuses with, the same one `add_copying` answers.
#[tokio::test]
async fn a_copy_source_holding_a_secret_literal_is_an_error_not_a_verdict() {
    let _turn = ENV.lock().await;
    let (b, key) = copy_bench(&format!(r#"{{"API_KEY": "{}"}}"#, token()));
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let new = NewServer { name: "copied".into(), ..server(Srv::Plain) };
    let got = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, Some(&key)).await;
    assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry));
    let wrote = ops::add_copying(&b.places, &cli, "codex", None, new, Some(&key), |_| None).await;
    assert_eq!(wrote.err(), Some(SwitchFailure::SecretInEntry));
}

// --- review finding 7: a verdict writes nothing, anywhere ---------------------------------------------

/// Every file (its bytes) and folder under `root`, by relative path: the whole bench, not one target.
fn tree(root: &Path) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    fn walk(dir: &Path, root: &Path, out: &mut std::collections::BTreeMap<String, Option<Vec<u8>>>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                out.insert(rel, None);
                walk(&path, root, out);
            } else {
                out.insert(rel, Some(fs::read(&path).unwrap_or_default()));
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// The whole temp folder (the home, the repository, Hanger's data and backups folders and the stand-in
/// command) is byte-for-byte what it was after `check_for_add`, for every engine and scope the table
/// reaches. A write to the target file would be caught by the writer answering `already_there`; a write
/// anywhere else was not (the review's plant R2).
#[tokio::test]
async fn a_verdict_writes_nothing_anywhere() {
    let _turn = ENV.lock().await;
    let mut checked = 0;
    for (engine, scope, file, cli, srv) in [
        ("codex", Scope::User, File::Fresh, Cli::None, Srv::Plain),
        ("gemini", Scope::User, File::Declared, Cli::None, Srv::Plain),
        ("antigravity", Scope::User, File::Garbage, Cli::None, Srv::Var),
        ("claude-code", Scope::User, File::Fresh, Cli::Fake, Srv::Plain),
        ("claude-code", Scope::User, File::Declared, Cli::Fake, Srv::Url),
        ("codex", Scope::Repo, File::Fresh, Cli::None, Srv::Plain),
        ("gemini", Scope::Repo, File::Declared, Cli::None, Srv::Var),
        ("codex", Scope::Untrusted, File::Fresh, Cli::None, Srv::Plain),
        ("gemini", Scope::Tracked, File::Fresh, Cli::None, Srv::Plain),
        ("codex", Scope::User, File::Unreadable, Cli::None, Srv::SecretArg),
    ] {
        let (b, project) = bench(engine, scope, file);
        let cli = match cli {
            Cli::None => ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() },
            Cli::Fake => fake_claude(&b.root, &b.places.home.join(".claude.json")),
        };
        let before = tree(&b.root);
        let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, project.as_ref(), &server(srv), None).await.unwrap();
        assert_eq!(check.engines.len(), 4);
        let after = tree(&b.root);
        let moved: Vec<&String> = after.keys().chain(before.keys()).filter(|k| before.get(*k) != after.get(*k)).collect();
        assert!(moved.is_empty(), "{engine} {scope:?} {file:?} {srv:?}: check_for_add changed {moved:?}");
        checked += 1;
    }
    assert_eq!(checked, 10);
}

/// Review finding 8: an entry over a cap is read by nothing else, as `check_fields` says of itself. The
/// regexes and the URL parse of Needs review (`check_entry`) were still run over it first.
#[tokio::test]
async fn an_entry_over_a_cap_is_not_read_for_findings() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("codex", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let long = NewServer {
        launch: Launch::Command { command: "x".repeat(5000), args: vec!["--token".into(), token()] },
        ..server(Srv::Plain)
    };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &long, None).await.unwrap();
    let fields: Vec<(&str, &str)> = check.fields.iter().map(|p| (p.field.as_str(), p.code.code())).collect();
    assert_eq!(fields, [("launch", "input_too_large")]);
    assert_eq!(check.findings, [], "an over-long entry is refused for its size, and nothing else is read");
    // Within the caps the same arguments are a finding.
    let short = NewServer { launch: Launch::Command { command: "x".into(), args: vec!["--token".into(), token()] }, ..server(Srv::Plain) };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &short, None).await.unwrap();
    assert!(!check.findings.is_empty());
}

/// A4 disagreement 1 (docs/diagnostics/2026-12-02-add-server-live-checks.md): gemini 0.71.1 lists a user-scope
/// server as Disabled in a folder it does not trust, so the row's `confirmed` text must not say the only
/// untrusted-folder fact is "server not started".
#[test]
fn the_gemini_user_row_records_that_an_untrusted_folder_disables_its_servers() {
    use tauri_app_lib::mcp::registry::ScopeTier;
    let row = ENTRY_WRITES.iter().find(|r| r.host_id == "gemini" && r.tier == ScopeTier::Global).expect("a Gemini user row");
    assert!(row.confirmed.contains("disabled in an untrusted folder"), "{}", row.confirmed);
    assert!(!row.confirmed.contains("server not started"), "{}", row.confirmed);
}

/// A4 disagreement 3: the note rides on an engine's row only where the engine would take the server, and
/// only for an engine measured to replace the reference. A refused row has its refusal and nothing more.
#[tokio::test]
async fn a_variable_in_an_argument_is_noted_on_an_engine_that_takes_it_and_replaces_it() {
    let _turn = ENV.lock().await;
    let (b, _) = bench("gemini", Scope::User, File::Fresh);
    let cli = ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() };
    let new = NewServer { launch: Launch::Command { command: "npx".into(), args: vec!["--root".into(), "${HOME}".into()] }, ..server(Srv::Plain) };
    let check = ops::check_for_add(ENTRY_WRITES, &b.places, &cli, None, &new, None).await.unwrap();
    let by_engine: Vec<(&str, &Take, Option<ops::VerdictNote>)> = check.engines.iter().map(|v| (v.engine_id.as_str(), &v.take, v.note)).collect();
    assert_eq!(by_engine[0], ("claude-code", &Take::Limit { code: SwitchFailure::CliNotFound }, None), "refused: no note");
    assert_eq!(by_engine[1], ("codex", &Take::Ok, None), "Codex is unmeasured: nothing said");
    assert_eq!(by_engine[2], ("gemini", &Take::Ok, Some(ops::VerdictNote::VariableSubstituted)));
    assert_eq!(by_engine[3], ("antigravity", &Take::Ok, None), "Antigravity is unmeasured: nothing said");
    // The note is a fixed code: nothing the person sent comes back with it.
    assert!(!serde_json::to_string(&check).unwrap().contains("HOME"));
}

/// A4 disagreement 7: the versions the live run listed every `Ok` cell on (2026-12-02), which are what a row's
/// `confirmed` text must say it was confirmed with. A row measured on an older engine says so in its own text.
#[test]
fn each_entry_row_says_the_engine_version_the_a4_run_listed_it_on() {
    let want = [("claude-code", "claude 2.1.333"), ("codex", "codex-cli 0.172.0"), ("gemini", "gemini 0.71.1"), ("antigravity", "agy 1.5.21")];
    for row in ENTRY_WRITES {
        let (_, version) = want.iter().find(|(id, _)| *id == row.host_id).expect("a first-cut engine");
        assert!(row.confirmed.starts_with(&format!("{version}, 2026-12-02")), "{} {:?}: {}", row.host_id, row.tier, row.confirmed);
    }
    assert_eq!(ENTRY_WRITES.len(), 6);
}
