//! Live checks for adding and removing an MCP server, one per engine.
//!
//! Plan: Task 16 (Gate G-V) of the slice 3 add/remove plan. Each test drives
//! `ops::add_for_with`, the engine's own CLI listing, `remove_for_with` and
//! `undo_for_with` with a candidate `EntryRow` and records what happened for a
//! human to read. Every live test is `#[ignore]`: plain `cargo test` runs only
//! the guard tests at the bottom. The live tests never run against a real home.
//!
//! Run one, with a throwaway `HOME` (add `CLAUDE_CONFIG_DIR` or `CODEX_HOME`
//! inside it for those two engines; the test refuses a value outside `HOME`):
//!
//! ```text
//! export HANGER_LIVE_HOME_IS_THROWAWAY=1 HANGER_LIVE_VAR=live-ok HANGER_LIVE_TOKEN=live-token
//! export HOME=$(mktemp -d)
//! CLAUDE_CONFIG_DIR=$HOME/.claude cargo test --test mcp_entry_live live_claude_code -- --ignored --nocapture
//! CODEX_HOME=$HOME/.codex         cargo test --test mcp_entry_live live_codex       -- --ignored --nocapture
//! cargo test --test mcp_entry_live live_gemini       -- --ignored --nocapture
//! cargo test --test mcp_entry_live live_antigravity  -- --ignored --nocapture
//! ```
//!
//! (`cargo` itself needs the real `CARGO_HOME`/`RUSTUP_HOME` when `HOME` is
//! moved: export them first.) `HANGER_LIVE_EVIDENCE` names the evidence folder;
//! the default is `<HOME>/evidence/<engine>/`. The folder path is printed last.
//!
//! What the tests assert is only what Hanger's code controls: each ops call
//! returned `Ok` and the config shows or lacks the entry. The engine's own
//! listing is recorded, not asserted: its format is the engine's.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
use tauri_app_lib::mcp::switch::entry::{EnvRef, HeaderRef, HeaderScheme, Launch, NewServer, UrlTransport};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchPlaces, SwitchReply};

const NAME: &str = "hanger-live-check";
const URL_NAME: &str = "hanger-live-url";
const OPT_IN: &str = "HANGER_LIVE_HOME_IS_THROWAWAY";

const CLAUDE_ROW: EntryRow =
    EntryRow { host_id: "claude-code", tier: ScopeTier::User, file: None, env_refs: true, header_refs: true, urls: true, confirmed: "live check candidate" };
const CODEX_ROW: EntryRow = EntryRow {
    host_id: "codex",
    tier: ScopeTier::Global,
    file: Some(".codex/config.toml"),
    env_refs: true,
    header_refs: true,
    urls: true,
    confirmed: "live check candidate",
};
const GEMINI_ROW: EntryRow = EntryRow {
    host_id: "gemini",
    tier: ScopeTier::Global,
    file: Some(".gemini/settings.json"),
    env_refs: true,
    header_refs: false,
    urls: false,
    confirmed: "live check candidate",
};
const AGY_ROW: EntryRow = EntryRow {
    host_id: "antigravity",
    tier: ScopeTier::Global,
    file: Some(".gemini/config/mcp_config.json"),
    env_refs: true,
    header_refs: false,
    urls: false,
    confirmed: "live check candidate",
};

/// Whether `home` may be written to by a live check: the opt-in is `1`, the
/// path is absolute with no `..`, and it is strictly under `/private/tmp/`,
/// `/tmp/` or `$TMPDIR`. A real home never is, and the opt-in is the second lock.
fn guard_home(home: &str, opt_in: Option<&str>, tmpdir: Option<&str>) -> Result<PathBuf, String> {
    if opt_in != Some("1") {
        return Err(format!("refusing: {OPT_IN}=1 is not set, so HOME={home} is not declared throwaway"));
    }
    let path = Path::new(home);
    if !path.is_absolute() || path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(format!("refusing: HOME={home} is not an absolute path without `..`"));
    }
    let mut prefixes = vec!["/private/tmp/".to_string(), "/tmp/".to_string()];
    if let Some(t) = tmpdir.filter(|t| !t.is_empty() && *t != "/") {
        prefixes.push(format!("{}/", t.trim_end_matches('/')));
    }
    if !prefixes.iter().any(|p| home.starts_with(p.as_str()) && home.len() > p.len()) {
        return Err(format!("refusing: HOME={home} is not under /private/tmp, /tmp or $TMPDIR"));
    }
    Ok(path.to_path_buf())
}

/// An engine's own config-dir variable must stay inside the throwaway home.
fn guard_inside(var: &str, value: Option<String>, home: &Path) -> Option<PathBuf> {
    let value = PathBuf::from(value?);
    let clean = value.is_absolute() && !value.components().any(|c| matches!(c, std::path::Component::ParentDir));
    assert!(clean && value.starts_with(home), "refusing: {var}={} is not inside HOME={}", value.display(), home.display());
    Some(value)
}

struct Live {
    engine: &'static str,
    home: PathBuf,
    evidence: PathBuf,
    scratch: PathBuf,
    places: SwitchPlaces,
    cli: ClaudeCli,
    path_env: String,
}

impl Live {
    fn start(engine: &'static str, config_dir_var: Option<&str>) -> Live {
        let home_text = std::env::var("HOME").expect("HOME is not set");
        let home = guard_home(&home_text, std::env::var(OPT_IN).ok().as_deref(), std::env::var("TMPDIR").ok().as_deref()).unwrap_or_else(|e| panic!("{e}"));
        if let Some(var) = config_dir_var {
            let dir = guard_inside(var, std::env::var(var).ok(), &home);
            assert!(dir.is_some(), "{var} must be set, inside HOME={}", home.display());
            fs::create_dir_all(dir.unwrap()).unwrap();
        }
        let evidence = std::env::var("HANGER_LIVE_EVIDENCE").map(PathBuf::from).unwrap_or_else(|_| home.join("evidence").join(engine));
        let scratch = home.join("hanger-live-scratch");
        for dir in [&evidence, &scratch, &home.join("hanger-live-data")] {
            fs::create_dir_all(dir).unwrap();
        }
        let path_env = std::env::var("PATH").unwrap_or_default();
        let program = std::env::split_paths(&path_env).map(|d| d.join("claude")).find(|p| p.is_file());
        let places = SwitchPlaces::under(home.clone(), home.join("hanger-live-system"), &home.join("hanger-live-data"));
        Live { engine, home, evidence, scratch, places, cli: ClaudeCli { program, path_env: path_env.clone() }, path_env }
    }

    fn note(&self, file: &str, text: &str) {
        let path = self.evidence.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The config text for the evidence: the whole file, except Claude Code's,
    /// where only the server's own entry leaves `.claude.json`.
    fn config_text(&self, row: &EntryRow, name: &str) -> String {
        if let Some(rel) = row.file {
            return fs::read_to_string(self.home.join(rel)).unwrap_or_else(|e| format!("(unreadable: {e})"));
        }
        let dir = std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|_| self.home.clone());
        let file = [dir.join(".claude.json"), self.home.join(".claude.json")].into_iter().find(|p| p.is_file());
        let Some(file) = file else { return "(no .claude.json)".to_string() };
        let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap_or(serde_json::Value::Null);
        match json.get("mcpServers").and_then(|m| m.get(name)) {
            Some(entry) => format!("{}\n", serde_json::to_string_pretty(entry).unwrap()),
            None => format!("(no mcpServers.{name} in {})", file.display()),
        }
    }

    /// Runs the engine's own CLI and records stdout, stderr and the exit code.
    fn list(&self, label: &str, bin: &str, args: &[&str]) {
        let program = std::env::split_paths(&self.path_env).map(|d| d.join(bin)).find(|p| p.is_file());
        let text = match program {
            None => format!("`{bin}` is not on PATH\n"),
            Some(program) => match Command::new(&program).args(args).env("HANGER_LIVE_VAR", "live-ok").output() {
                Ok(out) => format!(
                    "$ {bin} {}\nexit: {:?}\n--- stdout\n{}\n--- stderr\n{}\n",
                    args.join(" "),
                    out.status.code(),
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                ),
                Err(e) => format!("`{bin}` did not run: {e}\n"),
            },
        };
        self.note(&format!("{label}.txt"), &text);
    }

    fn server(&self, env_key: &str, var: &str) -> NewServer {
        let seen = self.scratch.join("seen");
        let seen = seen.to_str().unwrap();
        assert!(!seen.contains(|c: char| c.is_whitespace() || c == '\''), "scratch path cannot be quoted: {seen}");
        NewServer {
            name: NAME.to_string(),
            launch: Launch::Command { command: "/bin/sh".to_string(), args: vec!["-c".to_string(), format!("printenv {env_key} > {seen}")] },
            env: vec![EnvRef { key: env_key.to_string(), var: var.to_string() }],
            headers: Vec::new(),
        }
    }

    fn url_server() -> NewServer {
        NewServer {
            name: URL_NAME.to_string(),
            launch: Launch::Url { url: "http://127.0.0.1:9/mcp".to_string(), transport: UrlTransport::StreamableHttp },
            env: Vec::new(),
            headers: vec![HeaderRef { name: "Authorization".to_string(), var: "HANGER_LIVE_TOKEN".to_string(), scheme: HeaderScheme::Bearer }],
        }
    }

    /// The reply's own key for the server called `name`.
    fn key_of(reply: &SwitchReply, name: &str) -> String {
        reply.context.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("the context after the add has no `{name}`")).key.clone()
    }

    fn copy_receipts(&self) {
        copy_tree(&self.places.backups, &self.evidence.join("receipts/backups"));
        copy_tree(&self.places.commands, &self.evidence.join("receipts/commands"));
    }

    /// add, list, remove, list, undo (the remove's receipt), then, where asked,
    /// a URL entry added, listed and removed.
    async fn run(self, row: EntryRow, server: NewServer, lists: &[(&str, &str, &[&str])], url: bool) {
        let rows = [row];
        let e = self.engine;
        let probe = |_: &str| None;

        let added = ops::add_for_with(&rows, &self.places, &self.cli, e, server, probe).await.unwrap_or_else(|f| panic!("add: {f:?}"));
        let add_receipt = added.receipt_id.clone();
        self.note("receipt-ids.txt", &format!("add: {add_receipt:?}\n"));
        let after_add = self.config_text(&row, NAME);
        self.note("config-after-add.txt", &after_add);
        assert!(after_add.contains(NAME) && !after_add.starts_with("(no "), "the config lacks the entry after add: {after_add}");
        for (label, bin, args) in lists {
            self.list(&format!("list-after-add-{label}"), bin, args);
        }
        if let Ok(seen) = fs::read_to_string(self.scratch.join("seen")) {
            self.note("seen.txt", &seen);
        }

        let key = Self::key_of(&added, NAME);
        let removed = ops::remove_for_with(&rows, &self.places, &self.cli, e, &key, probe).await.unwrap_or_else(|f| panic!("remove: {f:?}"));
        let after_remove = self.config_text(&row, NAME);
        self.note("config-after-remove.txt", &after_remove);
        assert!(!after_remove.contains(NAME) || after_remove.starts_with("(no "), "the entry survived remove: {after_remove}");
        for (label, bin, args) in lists {
            self.list(&format!("list-after-remove-{label}"), bin, args);
        }

        let remove_receipt = removed.receipt_id.clone().expect("remove has a receipt");
        self.note("receipt-ids.txt", &format!("add: {add_receipt:?}\nremove: {remove_receipt:?}\n"));
        ops::undo_for_with(&rows, &self.places, &self.cli, e, &remove_receipt, probe).await.unwrap_or_else(|f| panic!("undo: {f:?}"));
        let after_undo = self.config_text(&row, NAME);
        self.note("config-after-undo.txt", &after_undo);
        assert!(after_undo.contains(NAME) && !after_undo.starts_with("(no "), "undoing the remove did not bring the entry back: {after_undo}");

        if url {
            let added = ops::add_for_with(&rows, &self.places, &self.cli, e, Self::url_server(), probe).await.unwrap_or_else(|f| panic!("url add: {f:?}"));
            let text = self.config_text(&row, URL_NAME);
            self.note("config-url-after-add.txt", &text);
            assert!(text.contains("127.0.0.1:9"), "the URL entry is not in the config: {text}");
            for (label, bin, args) in lists {
                self.list(&format!("list-url-{label}"), bin, args);
            }
            self.list("get-url", lists[0].1, &url_get(e));
            let key = Self::key_of(&added, URL_NAME);
            ops::remove_for_with(&rows, &self.places, &self.cli, e, &key, probe).await.unwrap_or_else(|f| panic!("url remove: {f:?}"));
        }

        self.copy_receipts();
        println!("evidence: {}", self.evidence.display());
    }
}

/// The CLI's own readback of the URL entry. unconfirmed: only Codex's
/// `mcp get <name> --json` is named in the brief; Claude Code's `mcp get` is
/// the same shape without the flag.
fn url_get(engine: &str) -> Vec<&'static str> {
    if engine == "codex" { vec!["mcp", "get", URL_NAME, "--json"] } else { vec!["mcp", "get", URL_NAME] }
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else { return };
    fs::create_dir_all(to).unwrap();
    for entry in entries.flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            let _ = fs::copy(entry.path(), target);
        }
    }
}

// unconfirmed: the listing commands below are taken from the brief and the
// engines' usual `mcp list`; `engine_status/clis.rs` names only the binaries
// (`claude`, `codex`, `gemini`, `agy`), and no CLI was run to check them.

#[tokio::test]
#[ignore = "live: run by hand against the real claude CLI in a throwaway HOME"]
async fn live_claude_code() {
    let live = Live::start("claude-code", Some("CLAUDE_CONFIG_DIR"));
    assert!(live.cli.program.is_some(), "no `claude` on PATH");
    // A minimal file for the CLI to write into, if it does not make one.
    let dir = std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap();
    if !dir.join(".claude.json").exists() && !live.home.join(".claude.json").exists() {
        fs::write(dir.join(".claude.json"), "{}\n").unwrap();
    }
    let server = live.server("HANGER_PROBE_KEY", "HANGER_LIVE_VAR");
    live.run(CLAUDE_ROW, server, &[("claude", "claude", &["mcp", "list"])], true).await;
}

#[tokio::test]
#[ignore = "live: run by hand against the real codex CLI in a throwaway HOME"]
async fn live_codex() {
    let live = Live::start("codex", Some("CODEX_HOME"));
    fs::create_dir_all(live.home.join(".codex")).unwrap();
    // Codex needs key == var.
    let server = live.server("HANGER_LIVE_VAR", "HANGER_LIVE_VAR");
    let lists: &[(&str, &str, &[&str])] = &[("codex", "codex", &["mcp", "list"]), ("codex-get", "codex", &["mcp", "get", NAME, "--json"])];
    live.run(CODEX_ROW, server, lists, true).await;
}

#[tokio::test]
#[ignore = "live: run by hand against the real gemini CLI in a throwaway HOME"]
async fn live_gemini() {
    let live = Live::start("gemini", None);
    fs::create_dir_all(live.home.join(".gemini")).unwrap();
    let server = live.server("HANGER_PROBE_KEY", "HANGER_LIVE_VAR");
    live.run(GEMINI_ROW, server, &[("gemini", "gemini", &["mcp", "list"])], false).await;
}

#[tokio::test]
#[ignore = "live: run by hand against the real agy CLI in a throwaway HOME"]
async fn live_antigravity() {
    let live = Live::start("antigravity", None);
    fs::create_dir_all(live.home.join(".gemini/config")).unwrap();
    let server = live.server("HANGER_PROBE_KEY", "HANGER_LIVE_VAR");
    // unconfirmed: `agy mcp list`.
    live.run(AGY_ROW, server, &[("agy", "agy", &["mcp", "list"])], false).await;
}

// The guard: ordinary tests, run by plain `cargo test`.

#[test]
fn a_real_looking_home_is_refused_even_with_the_opt_in() {
    assert!(guard_home("/Users/x", Some("1"), Some("/var/folders/ab/T")).is_err());
    assert!(guard_home("/tmp", Some("1"), None).is_err(), "the temp root itself is not a home");
    assert!(guard_home("/tmp/../Users/x", Some("1"), None).is_err());
    assert!(guard_home("relative/tmp/x", Some("1"), None).is_err());
}

#[test]
fn a_temp_home_without_the_opt_in_is_refused() {
    assert!(guard_home("/private/tmp/h", None, None).is_err());
    assert!(guard_home("/private/tmp/h", Some("0"), None).is_err());
}

#[test]
fn a_temp_home_with_the_opt_in_is_accepted() {
    assert!(guard_home("/private/tmp/h", Some("1"), None).is_ok());
    assert!(guard_home("/tmp/h", Some("1"), None).is_ok());
    assert!(guard_home("/var/folders/ab/T/tmp.X", Some("1"), Some("/var/folders/ab/T/")).is_ok());
}

#[test]
#[should_panic(expected = "not inside HOME")]
fn a_config_dir_outside_home_is_refused() {
    guard_inside("CODEX_HOME", Some("/Users/x/.codex".to_string()), Path::new("/tmp/h"));
}

#[test]
fn a_config_dir_inside_home_is_accepted() {
    assert_eq!(guard_inside("CODEX_HOME", Some("/tmp/h/.codex".to_string()), Path::new("/tmp/h")), Some(PathBuf::from("/tmp/h/.codex")));
    assert_eq!(guard_inside("CODEX_HOME", None, Path::new("/tmp/h")), None);
}
