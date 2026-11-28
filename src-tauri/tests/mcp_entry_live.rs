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
//! The repository-scope checks (Task 17a, Answer Q2) run the same way, in a
//! throwaway git repo the test makes under `HOME`; their evidence goes under
//! `<base>/codex-project/` and `<base>/gemini-project/`:
//!
//! ```text
//! CODEX_HOME=$HOME/.codex cargo test --test mcp_entry_live live_codex_project  -- --ignored --nocapture
//! cargo test --test mcp_entry_live live_gemini_project -- --ignored --nocapture
//! ```
//!
//! Each does the untracked case (add into the repo's own file through the
//! candidate `Project` row, the engine's listing run with the repo as its
//! working directory, remove, Undo) and then the tracked case (the file is
//! committed; an add and a remove must both be `ReadOnly` with the bytes
//! unchanged). The engines read a repository's file only where they trust the
//! repository, and Hanger refuses a write elsewhere (`NeedsTrust`). So the
//! harness, never Hanger, first writes that trust into the throwaway config:
//! Codex's `[projects."<repo>"] trust_level = "trusted"` in
//! `$CODEX_HOME/config.toml`, Gemini's `$HOME/.gemini/trustedFolders.json`.
//! A pass: the test ends green, `config-after-add.txt` holds the entry, the
//! `list-after-add-*.txt` listing names `hanger-live-check` (Gemini: and not
//! Disabled), `config-after-remove.txt` lacks it, and `tracked-*.txt` records
//! the two refusals.
//!
//! The `_untrusted` variants (`live_codex_project_untrusted`,
//! `live_gemini_project_untrusted`; same commands, same environment) use a
//! second throwaway repo with no trust written. A pass: the add is refused
//! `NeedsTrust`, the repo has no project file, and `refusal.txt` says so,
//! under `<base>/<engine>-project-untrusted/`.
//!
//! For Codex set `CODEX_HOME=$HOME/.codex`: the evidence reads the config through
//! it. Every engine CLI the harness runs (the listings) gets a cleared
//! environment with only `HOME` (the guarded one), `PATH`, `TMPDIR`, `LANG`,
//! `HANGER_LIVE_VAR`, `HANGER_LIVE_TOKEN` and, for Claude Code and Codex, the
//! guarded `CLAUDE_CONFIG_DIR` / `CODEX_HOME`, so an exported override such as
//! `GEMINI_CLI_HOME` or `XDG_*` cannot send it to a real config. Hanger's own
//! ops path is unchanged: `vendor` replaces only `PATH` and empties `CLAUDE_CODE_CHILD_SESSION` for the `claude` it runs,
//! so that child sees the inherited environment, including `HOME` and the guarded
//! `CLAUDE_CONFIG_DIR`; export nothing else that points at a real config.
//! Each engine's `seen` file lives in `hanger-live-scratch/<engine>/` and is
//! deleted before the add.
//!
//! (`cargo` itself needs the real `CARGO_HOME`/`RUSTUP_HOME` when `HOME` is
//! moved: export them first.) `HANGER_LIVE_EVIDENCE` names the evidence base;
//! each engine writes under `<base>/<engine>/`, and the base defaults to `<HOME>/evidence`. The folder path is printed last.
//! `HANGER_LIVE_EVIDENCE` is the one place written outside `HOME`.
//!
//! What the tests assert is only what Hanger's code controls: each ops call
//! returned `Ok` and the config shows or lacks the entry. The engine's own
//! listing is recorded, not asserted: its format is the engine's. The URL entry
//! (`127.0.0.1:9`) proves the reference spelling is stored and listed back, not
//! that a header expands: nothing answers on that port.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
use tauri_app_lib::mcp::switch::entry::{EnvRef, HeaderRef, HeaderScheme, Launch, NewServer, UrlTransport};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchFailure, SwitchPlaces, SwitchReply};
use tauri_app_lib::mcp::switch::project::KnownProject;

const NAME: &str = "hanger-live-check";
const URL_NAME: &str = "hanger-live-url";
const UNSET_NAME: &str = "hanger-live-unset-ref";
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

const CODEX_PROJECT_ROW: EntryRow = EntryRow {
    host_id: "codex",
    tier: ScopeTier::Project,
    file: Some(".codex/config.toml"),
    env_refs: true,
    header_refs: true,
    urls: true,
    confirmed: "live check candidate",
};
const GEMINI_PROJECT_ROW: EntryRow = EntryRow {
    host_id: "gemini",
    tier: ScopeTier::Project,
    file: Some(".gemini/settings.json"),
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
    /// The guarded `CLAUDE_CONFIG_DIR` / `CODEX_HOME`, passed on to listings.
    config_env: Option<(String, PathBuf)>,
}

impl Live {
    fn start(engine: &'static str, config_dir_var: Option<&str>) -> Live {
        let home_text = std::env::var("HOME").expect("HOME is not set");
        let home = guard_home(&home_text, std::env::var(OPT_IN).ok().as_deref(), std::env::var("TMPDIR").ok().as_deref()).unwrap_or_else(|e| panic!("{e}"));
        let mut config_env = None;
        if let Some(var) = config_dir_var {
            let dir = guard_inside(var, std::env::var(var).ok(), &home).unwrap_or_else(|| panic!("{var} must be set, inside HOME={}", home.display()));
            fs::create_dir_all(&dir).unwrap();
            config_env = Some((var.to_string(), dir));
        }
        let evidence = std::env::var("HANGER_LIVE_EVIDENCE").map(PathBuf::from).unwrap_or_else(|_| home.join("evidence")).join(engine);
        let scratch = home.join("hanger-live-scratch").join(engine);
        for dir in [&evidence, &scratch, &home.join("hanger-live-data")] {
            fs::create_dir_all(dir).unwrap();
        }
        let _ = fs::remove_file(scratch.join("seen"));
        let path_env = std::env::var("PATH").unwrap_or_default();
        let program = std::env::split_paths(&path_env).map(|d| d.join("claude")).find(|p| p.is_file());
        let places = SwitchPlaces::under(home.clone(), home.join("hanger-live-system"), &home.join("hanger-live-data"));
        Live { engine, home, evidence, scratch, places, cli: ClaudeCli { program, path_env: path_env.clone() }, path_env, config_env }
    }

    fn note(&self, file: &str, text: &str) {
        let path = self.evidence.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The config text for the evidence (Claude Code's: only the server's own
    /// entry leaves `.claude.json`) and whether the file exists and has the
    /// entry. `None`: no config file, which is not the same as "lacks it".
    fn config_text(&self, row: &EntryRow, name: &str) -> (String, Option<bool>) {
        if let Some(rel) = row.file {
            let file = match &self.config_env {
                Some((_, dir)) => dir.join(Path::new(rel).file_name().unwrap()),
                None => self.home.join(rel),
            };
            return match fs::read_to_string(&file) {
                Ok(text) => {
                    let has = text.contains(name);
                    (text, Some(has))
                }
                Err(e) => (format!("(unreadable {}: {e})", file.display()), None),
            };
        }
        let dir = self.config_env.as_ref().map(|(_, d)| d.clone()).unwrap_or_else(|| self.home.clone());
        let Some(file) = [dir.join(".claude.json"), self.home.join(".claude.json")].into_iter().find(|p| p.is_file()) else {
            return ("(no .claude.json)".to_string(), None);
        };
        let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap_or(serde_json::Value::Null);
        match json.get("mcpServers").and_then(|m| m.get(name)) {
            Some(entry) => (format!("{}\n", serde_json::to_string_pretty(entry).unwrap()), Some(true)),
            None => (format!("(no mcpServers.{name} in {})", file.display()), Some(false)),
        }
    }

    /// Records the config under `file` and asserts the entry is there or not.
    fn check(&self, row: &EntryRow, name: &str, file: &str, want: bool) {
        let (text, has) = self.config_text(row, name);
        self.note(file, &text);
        assert_eq!(has, Some(want), "{file}: the config must exist and {} `{name}`: {text}", if want { "hold" } else { "lack" });
    }

    /// Runs the engine's own CLI and records stdout, stderr and the exit code.
    fn list(&self, label: &str, bin: &str, args: &[&str]) {
        self.list_at(label, bin, args, None);
    }

    /// `list`, run from `cwd` when given.
    fn list_at(&self, label: &str, bin: &str, args: &[&str], cwd: Option<&Path>) {
        let program = std::env::split_paths(&self.path_env).map(|d| d.join(bin)).find(|p| p.is_file());
        let text = match program {
            None => format!("`{bin}` is not on PATH\n"),
            Some(program) => match {
                let mut cmd = Command::new(&program);
                if let Some(cwd) = cwd {
                    cmd.current_dir(cwd);
                }
                cmd.args(args).env_clear().env("HOME", &self.home).env("PATH", &self.path_env).env("HANGER_LIVE_VAR", "live-ok").env("HANGER_LIVE_TOKEN", "live-token");
                for var in ["TMPDIR", "LANG"] {
                    if let Ok(v) = std::env::var(var) {
                        cmd.env(var, v);
                    }
                }
                if let Some((var, dir)) = &self.config_env {
                    cmd.env(var, dir);
                }
                cmd.output()
            } {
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

    /// What the engine's own config says when it trusts `repo`, written into the
    /// throwaway home only (Hanger never writes trust).
    fn trust(&self, engine: &str, repo: &Path) {
        if engine == "codex" {
            let dir = self.config_env.as_ref().map(|(_, d)| d.clone()).expect("Codex needs CODEX_HOME");
            let file = dir.join("config.toml");
            let mut text = fs::read_to_string(&file).unwrap_or_default();
            text.push_str(&format!("\n[projects.\"{}\"]\ntrust_level = \"trusted\"\n", repo.display()));
            fs::write(&file, text).unwrap();
        } else {
            let file = self.home.join(".gemini/trustedFolders.json");
            fs::write(&file, serde_json::json!({ repo.to_string_lossy(): "TRUST_FOLDER" }).to_string()).unwrap();
        }
    }

    /// The repo's own file, in a throwaway git repo under `HOME`: add through
    /// `row`, list from the repo, remove, Undo; then commit the file and see an
    /// add and a remove refused with the bytes unchanged. `engine` is the id.
    async fn run_project(self, engine: &str, row: EntryRow, lists: &[(&str, &str, &[&str])], trusted: bool) {
        let repo = self.home.join(if trusted { "hanger-live-repo" } else { "hanger-live-repo-untrusted" });
        fs::create_dir_all(&repo).unwrap();
        let repo = fs::canonicalize(&repo).unwrap();
        git(&repo, &["init", "-q"]);
        let spelled = repo.to_string_lossy().into_owned();
        let project = KnownProject::among(&spelled, std::slice::from_ref(&spelled)).expect("the repo is a known root");
        let rows = [row];
        if trusted {
            self.trust(engine, &repo);
        } else {
            let file = repo.join(row.file.expect("a project row has a file"));
            let refused = ops::add_at_with(&rows, &self.places, &self.cli, engine, Some(&project), self.server("HANGER_LIVE_VAR", "HANGER_LIVE_VAR"), |_| None).await;
            self.note("refusal.txt", &format!("add: {:?}\nproject file exists: {}\n", refused.as_ref().err(), file.exists()));
            assert_eq!(refused.err(), Some(SwitchFailure::NeedsTrust), "an add into a repo the engine does not trust");
            assert!(!file.exists(), "a refused add wrote the repo's file");
            println!("evidence: {}", self.evidence.display());
            return;
        }
        let file = repo.join(row.file.expect("a project row has a file"));
        let probe = |_: &str| None;
        let has = |name: &str| fs::read_to_string(&file).map(|t| t.contains(name)).unwrap_or(false);
        let key_var = if engine == "codex" { "HANGER_LIVE_VAR" } else { "HANGER_PROBE_KEY" };

        let added = ops::add_at_with(&rows, &self.places, &self.cli, engine, Some(&project), self.server(key_var, "HANGER_LIVE_VAR"), probe)
            .await
            .unwrap_or_else(|f| panic!("project add: {f:?}"));
        assert!(has(NAME), "the repo's file lacks the entry after the add");
        self.note("config-after-add.txt", &fs::read_to_string(&file).unwrap());
        self.note("receipt-ids.txt", &format!("add: {:?}\n", added.receipt_id));
        for (label, bin, args) in lists {
            self.list_at(&format!("list-after-add-{label}"), bin, args, Some(&repo));
        }

        let key = Self::key_of(&added, NAME);
        let removed = ops::remove_at_with(&rows, &self.places, &self.cli, engine, Some(&project), &key, probe)
            .await
            .unwrap_or_else(|f| panic!("project remove: {f:?}"));
        assert!(!has(NAME), "the entry is still in the repo's file after the remove");
        self.note("config-after-remove.txt", &fs::read_to_string(&file).unwrap_or_default());
        for (label, bin, args) in lists {
            self.list_at(&format!("list-after-remove-{label}"), bin, args, Some(&repo));
        }
        let receipt = removed.receipt_id.clone().expect("remove has a receipt");
        ops::undo_at_with(&rows, &self.places, &self.cli, engine, Some(&project), &receipt, probe)
            .await
            .unwrap_or_else(|f| panic!("project undo: {f:?}"));
        assert!(has(NAME), "the Undo did not put the entry back");
        self.note("config-after-undo.txt", &fs::read_to_string(&file).unwrap());

        // The tracked case: the user commits the file.
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "tracked"]);
        let before = fs::read(&file).unwrap();
        let mut other = self.server(key_var, "HANGER_LIVE_VAR");
        other.name = "hanger-live-other".to_string();
        let refused_add = ops::add_at_with(&rows, &self.places, &self.cli, engine, Some(&project), other, probe).await;
        let refused_remove = ops::remove_at_with(&rows, &self.places, &self.cli, engine, Some(&project), &key, probe).await;
        self.note(
            "tracked-refusals.txt",
            &format!("add: {:?}\nremove: {:?}\n", refused_add.as_ref().err(), refused_remove.as_ref().err()),
        );
        assert_eq!(refused_add.err(), Some(SwitchFailure::ReadOnly), "an add into a tracked file");
        assert_eq!(refused_remove.err(), Some(SwitchFailure::ReadOnly), "a remove from a tracked file");
        assert_eq!(fs::read(&file).unwrap(), before, "a refused write changed the tracked file");
        self.note("tracked-config.txt", &fs::read_to_string(&file).unwrap());

        self.copy_receipts();
        println!("evidence: {}", self.evidence.display());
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
        self.check(&row, NAME, "config-after-add.txt", true);
        for (label, bin, args) in lists {
            self.list(&format!("list-after-add-{label}"), bin, args);
        }
        if let Ok(seen) = fs::read_to_string(self.scratch.join("seen")) {
            self.note("seen.txt", &seen);
        }

        let key = Self::key_of(&added, NAME);
        let removed = ops::remove_for_with(&rows, &self.places, &self.cli, e, &key, probe).await.unwrap_or_else(|f| panic!("remove: {f:?}"));
        self.check(&row, NAME, "config-after-remove.txt", false);
        for (label, bin, args) in lists {
            self.list(&format!("list-after-remove-{label}"), bin, args);
        }

        let remove_receipt = removed.receipt_id.clone().expect("remove has a receipt");
        self.note("receipt-ids.txt", &format!("add: {add_receipt:?}\nremove: {remove_receipt:?}\n"));
        ops::undo_for_with(&rows, &self.places, &self.cli, e, &remove_receipt, probe).await.unwrap_or_else(|f| panic!("undo: {f:?}"));
        self.check(&row, NAME, "config-after-undo.txt", true);

        if url {
            let added = ops::add_for_with(&rows, &self.places, &self.cli, e, Self::url_server(), probe).await.unwrap_or_else(|f| panic!("url add: {f:?}"));
            self.check(&row, URL_NAME, "config-url-after-add.txt", true);
            assert!(self.config_text(&row, URL_NAME).0.contains("127.0.0.1:9"), "the URL is not in the config");
            for (label, bin, args) in lists {
                self.list(&format!("list-url-{label}"), bin, args);
            }
            self.list("get-url", lists[0].1, &url_get(e));
            let key = Self::key_of(&added, URL_NAME);
            ops::remove_for_with(&rows, &self.places, &self.cli, e, &key, probe).await.unwrap_or_else(|f| panic!("url remove: {f:?}"));
            self.check(&row, URL_NAME, "config-url-after-remove.txt", false);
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

/// `git` in `dir`, with no inherited repository variable and an identity of its own.
fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.email=live@example.invalid", "-c", "user.name=live", "-C"])
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .expect("git did not run")
        .success();
    assert!(ok, "git {args:?} failed");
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

/// A reference to a variable that is not exported, added from a process that
/// says it is a Claude Code session. Same guard, throwaway `HOME` and
/// environment as `live_claude_code`:
///
/// ```text
/// export HANGER_LIVE_HOME_IS_THROWAWAY=1 HANGER_LIVE_VAR=live-ok HANGER_LIVE_TOKEN=live-token
/// export HOME=$(mktemp -d)
/// CLAUDE_CONFIG_DIR=$HOME/.claude cargo test --test mcp_entry_live live_claude_code_unset_reference_in_a_session -- --ignored --nocapture
/// ```
///
/// Evidence goes under `<base>/claude-code-unset-ref/`. A pass: the add is
/// `Ok` although `CLAUDE_CODE_CHILD_SESSION=1` is set in this process (the
/// vendor clears it for its `claude`), and `config-after-add.txt` holds
/// `${HANGER_LIVE_UNSET}` verbatim.
#[tokio::test]
#[ignore = "live: run by hand against the real claude CLI in a throwaway HOME"]
async fn live_claude_code_unset_reference_in_a_session() {
    let live = Live::start("claude-code-unset-ref", Some("CLAUDE_CONFIG_DIR"));
    assert!(live.cli.program.is_some(), "no `claude` on PATH");
    let dir = std::env::var("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap();
    if !dir.join(".claude.json").exists() && !live.home.join(".claude.json").exists() {
        fs::write(dir.join(".claude.json"), "{}\n").unwrap();
    }
    std::env::remove_var("HANGER_LIVE_UNSET");
    std::env::set_var("CLAUDE_CODE_CHILD_SESSION", "1");
    // Its own name, so it can run in the same HOME after `live_claude_code`,
    // which leaves `hanger-live-check` declared (its last step undoes the remove).
    let mut server = live.server("HANGER_PROBE_KEY", "HANGER_LIVE_UNSET");
    server.name = UNSET_NAME.to_string();
    // `live.engine` is this test's evidence label, not an engine id.
    let added = ops::add_for_with(&[CLAUDE_ROW], &live.places, &live.cli, CLAUDE_ROW.host_id, server, |_| None).await;
    std::env::remove_var("CLAUDE_CODE_CHILD_SESSION");
    live.note("add-result.txt", &format!("{:?}\n", added.as_ref().err()));
    added.unwrap_or_else(|f| panic!("add inside a session: {f:?}"));
    live.check(&CLAUDE_ROW, UNSET_NAME, "config-after-add.txt", true);
    let (text, _) = live.config_text(&CLAUDE_ROW, UNSET_NAME);
    assert!(text.contains("${HANGER_LIVE_UNSET}"), "the reference is not stored verbatim: {text}");
    println!("evidence: {}", live.evidence.display());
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
#[ignore = "live: run by hand against the real codex CLI in a throwaway HOME"]
async fn live_codex_project() {
    let live = Live::start("codex-project", Some("CODEX_HOME"));
    fs::create_dir_all(live.home.join(".codex")).unwrap();
    let lists: &[(&str, &str, &[&str])] = &[("codex", "codex", &["mcp", "list"]), ("codex-get", "codex", &["mcp", "get", NAME, "--json"])];
    live.run_project("codex", CODEX_PROJECT_ROW, lists, true).await;
}

#[tokio::test]
#[ignore = "live: run by hand against the real codex CLI in a throwaway HOME"]
async fn live_codex_project_untrusted() {
    let live = Live::start("codex-project-untrusted", Some("CODEX_HOME"));
    fs::create_dir_all(live.home.join(".codex")).unwrap();
    live.run_project("codex", CODEX_PROJECT_ROW, &[], false).await;
}

#[tokio::test]
#[ignore = "live: run by hand against the real gemini CLI in a throwaway HOME"]
async fn live_gemini_project() {
    let live = Live::start("gemini-project", None);
    fs::create_dir_all(live.home.join(".gemini")).unwrap();
    live.run_project("gemini", GEMINI_PROJECT_ROW, &[("gemini", "gemini", &["mcp", "list"])], true).await;
}

#[tokio::test]
#[ignore = "live: run by hand against the real gemini CLI in a throwaway HOME"]
async fn live_gemini_project_untrusted() {
    let live = Live::start("gemini-project-untrusted", None);
    fs::create_dir_all(live.home.join(".gemini")).unwrap();
    live.run_project("gemini", GEMINI_PROJECT_ROW, &[], false).await;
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
fn a_root_or_empty_tmpdir_does_not_make_a_real_home_pass() {
    assert!(guard_home("/Users/x", Some("1"), Some("/")).is_err());
    assert!(guard_home("/Users/x", Some("1"), Some("")).is_err());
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
