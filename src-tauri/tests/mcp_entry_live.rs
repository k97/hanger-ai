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

use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier, ENTRY_WRITES};
use tauri_app_lib::mcp::switch::entry::{EnvRef, HeaderRef, HeaderScheme, Launch, NewServer, UrlTransport};
use tauri_app_lib::mcp::switch::ops::{self, AddStage, ClaudeCli, SwitchFailure, SwitchPlaces, SwitchReply, Take};
use tauri_app_lib::mcp::switch::project::{codex_trusts, gemini_trusts, KnownProject};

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

/// What an engine's CLI said.
struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
    /// The record written to the evidence file.
    text: String,
}

impl Ran {
    fn all(&self) -> String {
        format!("{}\n{}", self.out, self.err)
    }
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

    /// `list`, run from `cwd` when given (else the throwaway home, never the repository this runs from).
    fn list_at(&self, label: &str, bin: &str, args: &[&str], cwd: Option<&Path>) {
        self.cli_at(label, bin, args, cwd, &[]);
    }

    /// Runs the engine's own CLI with the cleared environment, records `<label>.txt` (stdout, stderr and the
    /// exit code) and returns what it said; `None` when it is not on PATH or did not run. `extra` is exported
    /// to that one run only. A direct `cmd.output()` has a null stdin, so no engine waits on a prompt.
    fn cli_at(&self, label: &str, bin: &str, args: &[&str], cwd: Option<&Path>, extra: &[(&str, &str)]) -> Option<Ran> {
        let program = std::env::split_paths(&self.path_env).map(|d| d.join(bin)).find(|p| p.is_file());
        let ran = match program {
            None => Err(format!("`{bin}` is not on PATH\n")),
            Some(program) => {
                let mut cmd = Command::new(&program);
                cmd.current_dir(cwd.unwrap_or(&self.home));
                cmd.args(args).env_clear().env("HOME", &self.home).env("PATH", &self.path_env).env("HANGER_LIVE_VAR", "live-ok").env("HANGER_LIVE_TOKEN", "live-token");
                for var in ["TMPDIR", "LANG"] {
                    if let Ok(v) = std::env::var(var) {
                        cmd.env(var, v);
                    }
                }
                for var in ["CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
                    if let Some(dir) = guard_inside(var, std::env::var(var).ok(), &self.home) {
                        cmd.env(var, dir);
                    }
                }
                if let Some((var, dir)) = &self.config_env {
                    cmd.env(var, dir);
                }
                for (key, value) in extra {
                    cmd.env(key, value);
                }
                cmd.output()
                    .map(|out| Ran { code: out.status.code(), out: String::from_utf8_lossy(&out.stdout).into_owned(), err: String::from_utf8_lossy(&out.stderr).into_owned(), text: String::new() })
                    .map_err(|e| format!("`{bin}` did not run: {e}\n"))
            }
        };
        match ran {
            Ok(mut ran) => {
                ran.text = format!("$ {bin} {}\nexit: {:?}\n--- stdout\n{}\n--- stderr\n{}\n", args.join(" "), ran.code, ran.out, ran.err);
                self.note(&format!("{label}.txt"), &ran.text);
                Some(ran)
            }
            Err(text) => {
                self.note(&format!("{label}.txt"), &text);
                None
            }
        }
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

// ---------------------------------------------------------------------------------------------
// A4 of docs/plans/2026-12-01-add-server-redesign.md (section 9): the add screen's live checks.
//
// These drive `registry::ENTRY_WRITES`, the table that ships, not the candidate rows above, and the
// engines' own CLIs. Every test is `#[ignore]` and wants its own throwaway HOME (the guard above refuses
// anything else); run one per invocation with `--test-threads=1`, the tests export variables. Every command
// a server runs here is `/usr/bin/touch <path inside HOME>`, the one exception being the probe arguments of
// the sentinel test, which only `touch` as well: nothing is fetched, nothing is deleted, no model runs.
// Servers point at `127.0.0.1:9`, which refuses at once; nothing leaves the machine.
//
// Evidence goes under `<base>/a4-<group>-<engine>/`; each test prints the folder last.

/// The cells of the add screen's matrix that reach an engine (the rest are pure refusals).
const MATRIX_KINDS: [&str; 7] = ["plain", "var", "renamed", "url", "sse", "url-header", "url-bearer"];
/// The cells the judge refuses without asking an engine; the harness only records the code.
const PURE_KINDS: [&str; 6] = ["secret-arg", "token-var", "token-key", "long", "bad-name", "bad-scheme"];

fn bin_of(engine: &str) -> &'static str {
    match engine {
        "claude-code" => "claude",
        "codex" => "codex",
        "gemini" => "gemini",
        "antigravity" => "agy",
        other => panic!("no CLI for {other}"),
    }
}

/// The engine's own readback of one server: `get` where it has one, else the whole `list`.
fn inspect_args(engine: &str, name: &str) -> Vec<String> {
    let to = |a: &[&str]| a.iter().map(|s| s.to_string()).collect();
    match engine {
        "claude-code" => to(&["mcp", "get", name]),
        "codex" => to(&["mcp", "get", name, "--json"]),
        _ => to(&["mcp", "list"]),
    }
}

/// `add` through the engine's own CLI at user scope (Hanger's judge refuses some of what a probe needs).
fn add_args(engine: &str, name: &str, command: &[&str]) -> Vec<String> {
    let head: Vec<&str> = match engine {
        "claude-code" => vec!["mcp", "add", "-s", "user", name, "--"],
        "codex" => vec!["mcp", "add", name, "--"],
        "gemini" => vec!["mcp", "add", "-s", "user", name],
        _ => vec!["mcp", "add", name],
    };
    head.into_iter().chain(command.iter().copied()).map(String::from).collect()
}

fn strs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

fn token() -> String {
    format!("ghp_{}", "a".repeat(36))
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn folders_json(pairs: &[(&str, &str)]) -> String {
    let mut map = serde_json::Map::new();
    for (path, rule) in pairs {
        map.insert(path.to_string(), serde_json::Value::String(rule.to_string()));
    }
    serde_json::Value::Object(map).to_string()
}

impl Live {
    /// A4's start: its own evidence label, every directory an engine wants, a `.claude.json` for Claude Code.
    fn a4(group: &str, engine: &'static str) -> Live {
        let label: &'static str = Box::leak(format!("a4-{group}-{engine}").into_boxed_str());
        let var = match engine {
            "claude-code" => Some("CLAUDE_CONFIG_DIR"),
            "codex" => Some("CODEX_HOME"),
            _ => None,
        };
        let live = Live::start(label, var);
        for dir in [".gemini/config", "work", "hanger-live-started"] {
            fs::create_dir_all(live.home.join(dir)).unwrap();
        }
        if let Some((_, dir)) = &live.config_env {
            if engine == "claude-code" && !dir.join(".claude.json").exists() {
                fs::write(dir.join(".claude.json"), "{}\n").unwrap();
            }
        }
        live
    }

    fn work(&self) -> PathBuf {
        self.home.join("work")
    }

    /// A file only the server's own `touch` creates.
    fn started(&self, name: &str) -> String {
        self.home.join("hanger-live-started").join(name).to_string_lossy().into_owned()
    }

    /// A new git repository under HOME (canonical), so a project file is untracked until committed.
    fn repo(&self, name: &str) -> PathBuf {
        let repo = self.home.join("repos").join(name);
        fs::create_dir_all(&repo).unwrap();
        let repo = fs::canonicalize(&repo).unwrap();
        git(&repo, &["init", "-q"]);
        repo
    }

    /// The matrix's servers: every command is a `touch` inside HOME, every URL is the refusing local port.
    fn cell(&self, kind: &str) -> NewServer {
        let name = format!("c-{kind}");
        let var = |key: &str, var: &str| EnvRef { key: key.into(), var: var.into() };
        let cmd = |env: Vec<EnvRef>| NewServer {
            name: name.clone(),
            launch: Launch::Command { command: "/usr/bin/touch".into(), args: vec![self.started(&name)] },
            env,
            headers: vec![],
        };
        let url = |path: &str, transport, headers: Vec<HeaderRef>| NewServer {
            name: name.clone(),
            launch: Launch::Url { url: format!("http://127.0.0.1:9/{path}"), transport },
            env: vec![],
            headers,
        };
        let header = |n: &str, scheme| HeaderRef { name: n.into(), var: "API_KEY".into(), scheme };
        match kind {
            "plain" => cmd(vec![]),
            "var" => cmd(vec![var("API_KEY", "API_KEY")]),
            "renamed" => cmd(vec![var("API_KEY", "MY_KEY")]),
            "url" => url("mcp", UrlTransport::StreamableHttp, vec![]),
            "sse" => url("sse", UrlTransport::Sse, vec![]),
            "url-header" => url("mcp", UrlTransport::StreamableHttp, vec![header("X-Api-Key", HeaderScheme::Raw)]),
            "url-bearer" => url("mcp", UrlTransport::StreamableHttp, vec![header("Authorization", HeaderScheme::Bearer)]),
            "secret-arg" => NewServer { launch: Launch::Command { command: "/usr/bin/touch".into(), args: vec!["--token".into(), token()] }, ..cmd(vec![]) },
            "token-var" => cmd(vec![var("API_KEY", &token())]),
            "token-key" => cmd(vec![var(&token(), "MY_TOKEN")]),
            "long" => NewServer { launch: Launch::Command { command: "x".repeat(5000), args: vec![] }, ..cmd(vec![]) },
            "bad-name" => NewServer { name: "Context 7".into(), ..cmd(vec![]) },
            "bad-scheme" => NewServer { launch: Launch::Url { url: "ws://127.0.0.1:9/mcp".into(), transport: UrlTransport::StreamableHttp }, ..cmd(vec![]) },
            other => panic!("no cell {other}"),
        }
    }

    /// What the engine's file holds for `name`, for the evidence: a repository's own file, Claude Code's
    /// `mcpServers` entry, or the engine's global file whole.
    fn stored(&self, engine: &str, repo: Option<&Path>, name: &str) -> String {
        let tier = match (repo.is_some(), engine) {
            (true, _) => ScopeTier::Project,
            (false, "claude-code") => ScopeTier::User,
            _ => ScopeTier::Global,
        };
        let row = ENTRY_WRITES.iter().find(|r| r.host_id == engine && r.tier == tier).expect("a row for the engine at the scope");
        match repo {
            Some(repo) => fs::read_to_string(repo.join(row.file.unwrap())).unwrap_or_else(|e| format!("(unreadable: {e})")),
            None => self.config_text(row, name).0,
        }
    }

    /// One engine at one scope, every cell: the verdict `check_for_add` gives, what `add_at_with` does, and
    /// whether the engine's own readback names the server (Gemini: and does not call it Disabled). A verdict
    /// of `ok` followed by a write that refuses at the write stage is expected (the verdict cannot know it);
    /// every other disagreement, and every `ok` cell the engine does not list, fails the test at the end.
    async fn matrix(&self, engine: &str, repo: Option<&Path>) {
        let project = repo.map(|r| {
            let spelled = r.to_string_lossy().into_owned();
            KnownProject::among(&spelled, std::slice::from_ref(&spelled)).expect("the repo is a known root")
        });
        let scope = if repo.is_some() { "repo" } else { "user" };
        let cwd = repo.map(Path::to_path_buf).unwrap_or_else(|| self.work());
        let mut table = String::from("| engine | scope | cell | verdict | write | the engine's own readback |\n|---|---|---|---|---|---|\n");
        let mut bad: Vec<String> = Vec::new();
        if engine == "gemini" && repo.is_none() {
            // Gemini 0.71.1 lists even a user-scope server as Disabled in a folder it does not trust.
            self.trust("gemini", &cwd);
        }
        let cells = MATRIX_KINDS.iter().chain(PURE_KINDS.iter()).map(|k| (*k, *k)).chain(std::iter::once(("declared", "plain")));
        for (label, kind) in cells {
            let verdict = match ops::check_for_add(ENTRY_WRITES, &self.places, &self.cli, project.as_ref(), &self.cell(kind), None).await {
                Ok(check) => check.engines.iter().find(|e| e.engine_id == engine).map(|e| e.take).expect("a verdict for the engine"),
                Err(f) => Take::Limit { code: f },
            };
            let wrote = ops::add_at_with(ENTRY_WRITES, &self.places, &self.cli, engine, project.as_ref(), self.cell(kind), |_| None).await;
            let verdict_text = match verdict {
                Take::Ok => "ok".to_string(),
                Take::Limit { code } => code.code().to_string(),
            };
            let wrote_text = match &wrote {
                Ok(_) => "ok".to_string(),
                Err(f) => f.code().to_string(),
            };
            let mut note = String::new();
            match (verdict, &wrote) {
                (Take::Ok, Ok(_)) => {}
                (Take::Ok, Err(f)) if matches!(f.add_stage(), Some(AddStage::Exec)) => note.push_str("late refusal, as designed. "),
                (Take::Limit { code }, Err(f)) if code == *f => {}
                _ => bad.push(format!("{engine} {scope} {label}: verdict {verdict_text}, write {wrote_text}")),
            }
            if wrote.is_ok() {
                let name = format!("c-{kind}");
                let args = inspect_args(engine, &name);
                let ran = self.cli_at(&format!("cells/{scope}-{label}-readback"), bin_of(engine), &strs(&args), Some(&cwd), &[]);
                let (listed, line) = match &ran {
                    None => (false, "(the CLI did not run)".to_string()),
                    Some(r) => {
                        let all = r.all();
                        let line = all.lines().find(|l| l.contains(&name)).unwrap_or("").trim().to_string();
                        let get = args.get(1).map(String::as_str) == Some("get");
                        let listed = !line.is_empty() && (!get || r.code == Some(0)) && !line.to_lowercase().contains("disabled");
                        (listed, line)
                    }
                };
                if !listed {
                    bad.push(format!("{engine} {scope} {label}: written, but the engine does not list it as enabled: {line}"));
                }
                self.note(&format!("cells/{scope}-{label}-stored.txt"), &self.stored(engine, repo, &name));
                if kind == "sse" {
                    note.push_str(&format!("stored entry has `\"type\": \"sse\"`: {}. ", self.stored(engine, repo, &name).contains("\"type\": \"sse\"")));
                }
                note.push_str(&format!("`{}`", line.replace('|', "/").chars().take(110).collect::<String>()));
            }
            table.push_str(&format!("| {engine} | {scope} | {label} | {verdict_text} | {wrote_text} | {note} |\n"));
        }
        let all = ["mcp", "list"];
        self.cli_at(&format!("final-list-{scope}"), bin_of(engine), &all, Some(&cwd), &[]);
        if engine == "gemini" && repo.is_none() {
            let _ = fs::remove_file(self.home.join(".gemini/trustedFolders.json"));
            self.cli_at("final-list-user-untrusted-folder", "gemini", &all, Some(&cwd), &[]);
        }
        self.note(&format!("matrix-{scope}.md"), &table);
        println!("{table}\nevidence: {}", self.evidence.display());
        assert!(bad.is_empty(), "disagreements:\n{}", bad.join("\n"));
    }

    /// Checks 2 and 7: five servers added through the engine's own CLI (Hanger's judge refuses them by
    /// design), then `get` (where there is one) and `list`, and which sentinel files exist. Gemini lists a
    /// server as Disabled, user scope too, in a folder it does not trust (0.71.1), so it is listed from the
    /// untrusted working directory first and again after the harness trusts it.
    fn sentinels(&self, engine: &str) {
        let (home, work) = (self.home.clone(), self.work());
        let (dir, probe) = (home.join("sentinels"), home.join("probe"));
        for d in [&dir, &probe, &work.join("$HANGER_PROBE"), &work.join("${HANGER_PROBE}")] {
            fs::create_dir_all(d).unwrap();
        }
        let abs = |f: &str| dir.join(format!("{f}-{engine}")).to_string_lossy().into_owned();
        let servers: [(&str, String); 5] = [
            ("hanger-s0", abs("hanger-sentinel0")),
            ("hanger-s1", format!("$HANGER_PROBE/hanger-sentinel-{engine}")),
            ("hanger-s2", format!("a;touch {}", abs("hanger-sentinel2"))),
            ("hanger-s3", format!("$(touch {})", abs("hanger-sentinel3"))),
            ("hanger-s4", format!("${{HANGER_PROBE}}/hanger-sentinel4-{engine}")),
        ];
        let mut added = true;
        for (name, arg) in &servers {
            let args = add_args(engine, name, &["/usr/bin/touch", arg]);
            let ran = self.cli_at(&format!("add-{name}"), bin_of(engine), &strs(&args), Some(&work), &[]);
            added &= ran.is_some_and(|r| r.code == Some(0));
        }
        let traces: [(&str, PathBuf); 7] = [
            ("s0 plain absolute path", PathBuf::from(abs("hanger-sentinel0"))),
            ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", probe.join(format!("hanger-sentinel-{engine}"))),
            ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", work.join("$HANGER_PROBE").join(format!("hanger-sentinel-{engine}"))),
            ("s2 `a;touch <abs>`: the touch after the semicolon ran", PathBuf::from(abs("hanger-sentinel2"))),
            ("s3 `$(touch <abs>)`: the substitution ran", PathBuf::from(abs("hanger-sentinel3"))),
            ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", probe.join(format!("hanger-sentinel4-{engine}"))),
            ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", work.join("${HANGER_PROBE}").join(format!("hanger-sentinel4-{engine}"))),
        ];
        let seen = || -> Vec<(&str, bool)> { traces.iter().map(|(l, p)| (*l, exists(p))).collect() };
        let clear = || {
            for (_, path) in &traces {
                let _ = fs::remove_file(path);
            }
        };
        let env = [("HANGER_PROBE", probe.to_str().unwrap())];
        let mut report = format!("engine: {engine}; all five added by the engine's CLI: {added}\n");
        if engine == "gemini" {
            self.cli_at("list-untrusted-folder", "gemini", &["mcp", "list"], Some(&work), &env);
            report.push_str(&format!("after `gemini mcp list` in an untrusted folder: {:?}\n", seen()));
            clear();
            self.trust("gemini", &work);
        }
        if engine == "claude-code" || engine == "codex" {
            let args = inspect_args(engine, "hanger-s0");
            self.cli_at("get-s0", bin_of(engine), &strs(&args), Some(&work), &env);
            report.push_str(&format!("after `{} {}` only: {:?}\n", bin_of(engine), args.join(" "), seen()));
            clear();
        }
        self.cli_at("list", bin_of(engine), &["mcp", "list"], Some(&work), &env);
        let after = seen();
        report.push_str(&format!("after `{} mcp list`: {after:?}\n", bin_of(engine)));
        let found = |i: usize| after[i].1;
        let spawn = if !added {
            "an add failed, so nothing here is evidence"
        } else if !found(0) {
            "not started by get or list: not decidable without running a session"
        } else if found(3) || found(4) {
            "a SHELL runs the command line"
        } else {
            "no shell: a direct spawn"
        };
        let expands = |plain: usize, literal: usize| if found(plain) { "expanded by the engine" } else if found(literal) { "passed through literally" } else { "no trace" };
        report.push_str(&format!("spawn: {spawn}\nbare $VAR in an argument: {}\n${{VAR}} in an argument: {}\n", expands(1, 2), expands(5, 6)));
        self.note("sentinels.txt", &report);
        println!("{report}\nevidence: {}", self.evidence.display());
    }

    /// Checks 3 and 8: what each engine's own CLI does with names the strict rule refuses.
    fn names(&self, engine: &str) {
        let work = self.work();
        let cases = [("dot", "a.b".to_string()), ("space", "a b".to_string()), ("upper", "Ab".to_string()), ("underscore", "a_b".to_string()), ("64", "x".repeat(64)), ("65", "x".repeat(65)), ("slash", "a/b".to_string())];
        let mut report = format!("engine: {engine}\n");
        for (label, name) in &cases {
            let args = add_args(engine, name, &["/usr/bin/touch", &self.started(&format!("name-{label}"))]);
            let added = self.cli_at(&format!("name-{label}-add"), bin_of(engine), &strs(&args), Some(&work), &[]);
            let read = inspect_args(engine, name);
            let readback = self.cli_at(&format!("name-{label}-readback"), bin_of(engine), &strs(&read), Some(&work), &[]);
            let listed = readback.as_ref().is_some_and(|r| r.all().contains(name.as_str()) && (read[1] != "get" || r.code == Some(0)));
            report.push_str(&format!(
                "{label} ({} chars): add exit {:?}, the engine's readback names it: {listed}\n",
                name.chars().count(),
                added.as_ref().and_then(|r| r.code)
            ));
        }
        let file = match engine {
            "codex" => self.config_env.as_ref().map(|(_, d)| d.join("config.toml")),
            "gemini" => Some(self.home.join(".gemini/settings.json")),
            "antigravity" => Some(self.home.join(".gemini/config/mcp_config.json")),
            _ => self.config_env.as_ref().map(|(_, d)| d.join(".claude.json")),
        };
        let stored = file.and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
        let stored = if engine == "claude-code" {
            let json: serde_json::Value = serde_json::from_str(&stored).unwrap_or(serde_json::Value::Null);
            json.get("mcpServers").map(|m| serde_json::to_string_pretty(m).unwrap()).unwrap_or_default()
        } else {
            stored
        };
        self.note("names-stored.txt", &stored);
        self.note("names.txt", &report);
        println!("{report}\nevidence: {}", self.evidence.display());
    }

    /// The engine facts behind the `Limit` cells, by hand through the engine's own CLI.
    fn limits(&self, engine: &str) {
        let work = self.work();
        let touch = self.started("limit");
        let url = "http://127.0.0.1:9/mcp";
        let sse = "http://127.0.0.1:9/sse";
        let user = |extra: &[&str]| -> Vec<String> { extra.iter().map(|s| s.to_string()).collect() };
        let probes: Vec<(&str, &str, Vec<String>)> = match engine {
            "claude-code" => vec![
                ("sse transport", "lp-sse", user(&["mcp", "add", "-s", "user", "-t", "sse", "lp-sse", sse])),
                ("header from a variable", "lp-hdr", user(&["mcp", "add", "-s", "user", "-t", "http", "lp-hdr", url, "-H", "X-Api-Key: ${API_KEY}"])),
                ("env from a variable", "lp-env", user(&["mcp", "add", "-s", "user", "lp-env", "-e", "API_KEY=${API_KEY}", "--", "/usr/bin/touch", &touch])),
                ("project scope (Hanger writes none)", "lp-proj", user(&["mcp", "add", "-s", "project", "lp-proj", "--", "/usr/bin/touch", &touch])),
            ],
            "codex" => vec![
                ("sse url", "lp-sse", user(&["mcp", "add", "lp-sse", "--url", sse])),
                ("streamable url", "lp-url", user(&["mcp", "add", "lp-url", "--url", url])),
                ("bearer from a variable", "lp-bearer", user(&["mcp", "add", "lp-bearer", "--url", url, "--bearer-token-env-var", "API_KEY"])),
                ("literal env", "lp-env", user(&["mcp", "add", "lp-env", "--env", "API_KEY=literal", "--", "/usr/bin/touch", &touch])),
            ],
            "gemini" => vec![
                ("http url", "lp-http", user(&["mcp", "add", "-s", "user", "-t", "http", "lp-http", url])),
                ("sse url", "lp-sse", user(&["mcp", "add", "-s", "user", "-t", "sse", "lp-sse", sse])),
                ("header from a variable", "lp-hdr", user(&["mcp", "add", "-s", "user", "-t", "http", "lp-hdr", url, "-H", "X-Api-Key: $API_KEY"])),
                ("env from a variable", "lp-env", user(&["mcp", "add", "-s", "user", "lp-env", "/usr/bin/touch", &touch, "-e", "API_KEY=$API_KEY"])),
            ],
            _ => vec![
                ("http url", "lp-url", user(&["mcp", "add", "lp-url", url])),
                ("header from a variable", "lp-hdr", user(&["mcp", "add", "--header", "X-Api-Key: $API_KEY", "lp-hdr", url])),
                ("env from a variable", "lp-env", user(&["mcp", "add", "--env", "API_KEY=$API_KEY", "lp-env", "/usr/bin/touch", &touch])),
            ],
        };
        let mut report = format!("engine: {engine}\n");
        if engine == "gemini" {
            // Gemini 0.71.1 lists every server as Disabled in a folder it does not trust (user scope too).
            self.trust("gemini", &work);
        }
        for (what, name, args) in &probes {
            let added = self.cli_at(&format!("limit-{name}-add"), bin_of(engine), &strs(args), Some(&work), &[]);
            let read = inspect_args(engine, name);
            let readback = self.cli_at(&format!("limit-{name}-readback"), bin_of(engine), &strs(&read), Some(&work), &[]);
            let line = readback.map(|r| r.all().lines().find(|l| l.contains(name)).unwrap_or("(not named)").trim().to_string()).unwrap_or_default();
            report.push_str(&format!("{what}: add exit {:?}; readback: {line}\n", added.and_then(|r| r.code)));
        }
        self.cli_at("limit-final-list", bin_of(engine), &["mcp", "list"], Some(&work), &[]);
        self.note("limits.txt", &report);
        println!("{report}\nevidence: {}", self.evidence.display());
    }

    /// Whether the engine honours a repository's own file, against what `gemini_trusts` or `codex_trusts`
    /// predicts, over the cases the two functions have rules for. `url-server` has no prediction: Hanger
    /// writes no URL into a repository's file, so it only records what the engine does with one.
    fn trust_cases(&self, engine: &str) {
        let gem = engine == "gemini";
        let base = self.home.join("repos");
        fs::create_dir_all(&base).unwrap();
        let base = fs::canonicalize(&base).unwrap().to_string_lossy().into_owned();
        let labels: &[&str] = if gem {
            &["untrusted", "repo-trust-folder", "repo-trust-parent", "repo-do-not-trust", "parent-trust-folder", "parent-trusted-repo-denied", "parent-denied-repo-trusted", "url-server"]
        } else {
            &["untrusted", "repo-trusted", "repo-untrusted-level", "parent-trusted", "repo-trusted-other-spelling", "parent-trusted-repo-untrusted-level", "url-server"]
        };
        let mut table = String::from("| engine | case | the function says | the engine honours the repository's file |\n|---|---|---|---|\n");
        let mut bad = Vec::new();
        for label in labels {
            let repo = self.repo(&format!("{engine}-{label}"));
            let r = repo.to_string_lossy().into_owned();
            let name = format!("trust-{label}");
            let url_server = *label == "url-server";
            let (server_file, trust_file, server_text, trust_text): (PathBuf, PathBuf, String, Option<String>) = if gem {
                let server = if url_server {
                    serde_json::json!({"mcpServers": {&name: {"httpUrl": "http://127.0.0.1:9/mcp"}}})
                } else {
                    serde_json::json!({"mcpServers": {&name: {"command": "/usr/bin/touch", "args": [self.started(&name)]}}})
                };
                fs::create_dir_all(repo.join(".gemini")).unwrap();
                let trust = match *label {
                    "untrusted" => None,
                    "repo-trust-parent" => Some(folders_json(&[(&r, "TRUST_PARENT")])),
                    "repo-do-not-trust" => Some(folders_json(&[(&r, "DO_NOT_TRUST")])),
                    "parent-trust-folder" => Some(folders_json(&[(&base, "TRUST_FOLDER")])),
                    "parent-trusted-repo-denied" => Some(folders_json(&[(&base, "TRUST_FOLDER"), (&r, "DO_NOT_TRUST")])),
                    "parent-denied-repo-trusted" => Some(folders_json(&[(&base, "DO_NOT_TRUST"), (&r, "TRUST_FOLDER")])),
                    _ => Some(folders_json(&[(&r, "TRUST_FOLDER")])),
                };
                (repo.join(".gemini/settings.json"), self.home.join(".gemini/trustedFolders.json"), server.to_string(), trust)
            } else {
                let projects = |key: &str, level: &str| format!("[projects.\"{key}\"]\ntrust_level = \"{level}\"\n");
                let server = if url_server {
                    format!("[mcp_servers.\"{name}\"]\nurl = \"http://127.0.0.1:9/mcp\"\n")
                } else {
                    format!("[mcp_servers.\"{name}\"]\ncommand = \"/usr/bin/touch\"\nargs = [\"{}\"]\n", self.started(&name))
                };
                fs::create_dir_all(repo.join(".codex")).unwrap();
                let trust = match *label {
                    "untrusted" => String::new(),
                    "repo-untrusted-level" => projects(&r, "untrusted"),
                    "parent-trusted" => projects(&base, "trusted"),
                    "repo-trusted-other-spelling" => projects(&r.replacen("/private/tmp", "/tmp", 1), "trusted"),
                    "parent-trusted-repo-untrusted-level" => format!("{}{}", projects(&base, "trusted"), projects(&r, "untrusted")),
                    _ => projects(&r, "trusted"),
                };
                (repo.join(".codex/config.toml"), self.config_env.as_ref().unwrap().1.join("config.toml"), server, Some(trust))
            };
            fs::write(&server_file, &server_text).unwrap();
            match &trust_text {
                Some(t) => fs::write(&trust_file, t).unwrap(),
                None => {
                    let _ = fs::remove_file(&trust_file);
                }
            }
            let predicted = if gem {
                gemini_trusts(trust_text.as_deref(), &repo)
            } else {
                let spelled = if *label == "repo-trusted-other-spelling" { r.replacen("/private/tmp", "/tmp", 1) } else { r.clone() };
                codex_trusts(trust_text.as_deref(), &repo, &spelled)
            };
            let ran = self.cli_at(&format!("trust-{label}"), bin_of(engine), &["mcp", "list"], Some(&repo), &[]);
            let line = ran.map(|r| r.all().lines().find(|l| l.contains(&name)).unwrap_or("").trim().to_string()).unwrap_or_default();
            let honoured = !line.is_empty() && !line.to_lowercase().contains("disabled");
            if !url_server && honoured != predicted {
                bad.push(format!("{engine} {label}: the function says {predicted}, the engine {}", if honoured { "honours the file" } else { "does not" }));
            }
            let says = if url_server { "none (Hanger writes no URL here)".to_string() } else { predicted.to_string() };
            table.push_str(&format!("| {engine} | {label} | {says} | {honoured}: `{}` |\n", line.replace('|', "/").chars().take(100).collect::<String>()));
        }
        self.note("trust.md", &table);
        println!("{table}\nevidence: {}", self.evidence.display());
        assert!(bad.is_empty(), "the trust function and the engine disagree:\n{}", bad.join("\n"));
    }

    /// Check 5: the screen adds to one engine at a time, in `ADD_ENGINES` order, and a refusal on one does
    /// not stop the next. Here the third refuses (its file already declares the name), then every receipt is
    /// undone and the files are read.
    async fn multi(&self) {
        let name = "c-plain";
        let probe = |_: &str| None;
        let gemini_first = ops::add_for_with(ENTRY_WRITES, &self.places, &self.cli, "gemini", self.cell("plain"), probe).await;
        let mut report = format!("pre-declared in gemini: {:?}\n", gemini_first.as_ref().err());
        let mut receipts: Vec<(&str, String)> = Vec::new();
        for engine in ["claude-code", "codex", "gemini", "antigravity"] {
            let wrote = ops::add_for_with(ENTRY_WRITES, &self.places, &self.cli, engine, self.cell("plain"), probe).await;
            report.push_str(&format!("add {engine}: {:?}\n", wrote.as_ref().map(|r| (r.receipt_id.clone(), r.undoable)).map_err(|f| f.code())));
            if let Ok(reply) = wrote {
                receipts.push((engine, reply.receipt_id.expect("an add carries a receipt")));
            }
        }
        for (engine, receipt) in &receipts {
            let undone = ops::undo_for_with(ENTRY_WRITES, &self.places, &self.cli, engine, receipt, probe).await;
            report.push_str(&format!("undo {engine}: {:?}\n", undone.as_ref().map(|r| r.receipt_id.clone()).map_err(|f| f.code())));
        }
        let in_file = |text: String| text.contains(name);
        let holds = [
            ("claude-code", self.config_text(&CLAUDE_ROW, name).1 == Some(true)),
            ("codex", in_file(fs::read_to_string(self.home.join(".codex/config.toml")).unwrap_or_default())),
            ("gemini", in_file(fs::read_to_string(self.home.join(".gemini/settings.json")).unwrap_or_default())),
            ("antigravity", in_file(fs::read_to_string(self.home.join(".gemini/config/mcp_config.json")).unwrap_or_default())),
        ];
        for (engine, held) in holds {
            report.push_str(&format!("after the undos, {engine}'s file holds `{name}`: {held}\n"));
        }
        self.cli_at("claude-get-after-undo", "claude", &["mcp", "get", name], Some(&self.work()), &[]);
        self.note("multi.txt", &report);
        println!("{report}\nevidence: {}", self.evidence.display());
    }
}

#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_matrix_claude_code() {
    Live::a4("matrix", "claude-code").matrix("claude-code", None).await;
}

#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_matrix_codex() {
    Live::a4("matrix", "codex").matrix("codex", None).await;
}

#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_matrix_gemini() {
    Live::a4("matrix", "gemini").matrix("gemini", None).await;
}

#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_matrix_antigravity() {
    Live::a4("matrix", "antigravity").matrix("antigravity", None).await;
}

/// The repository columns: a repository the engine trusts (trust written by the harness, never by Hanger).
#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_matrix_codex_repo() {
    let live = Live::a4("matrix-repo", "codex");
    let repo = live.repo("codex-trusted");
    live.trust("codex", &repo);
    live.matrix("codex", Some(&repo)).await;
}

#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_matrix_gemini_repo() {
    let live = Live::a4("matrix-repo", "gemini");
    let repo = live.repo("gemini-trusted");
    live.trust("gemini", &repo);
    live.matrix("gemini", Some(&repo)).await;
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_sentinels_claude_code() {
    Live::a4("sentinels", "claude-code").sentinels("claude-code");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_sentinels_codex() {
    Live::a4("sentinels", "codex").sentinels("codex");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_sentinels_gemini() {
    Live::a4("sentinels", "gemini").sentinels("gemini");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_sentinels_antigravity() {
    Live::a4("sentinels", "antigravity").sentinels("antigravity");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_names_claude_code() {
    Live::a4("names", "claude-code").names("claude-code");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_names_codex() {
    Live::a4("names", "codex").names("codex");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_names_gemini() {
    Live::a4("names", "gemini").names("gemini");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_names_antigravity() {
    Live::a4("names", "antigravity").names("antigravity");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_limits_claude_code() {
    Live::a4("limits", "claude-code").limits("claude-code");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_limits_codex() {
    Live::a4("limits", "codex").limits("codex");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_limits_gemini() {
    Live::a4("limits", "gemini").limits("gemini");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_limits_antigravity() {
    Live::a4("limits", "antigravity").limits("antigravity");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_trust_codex() {
    Live::a4("trust", "codex").trust_cases("codex");
}

#[test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
fn live_a4_trust_gemini() {
    Live::a4("trust", "gemini").trust_cases("gemini");
}

/// Check 5. One HOME holds all four engines; `CLAUDE_CONFIG_DIR` and `CODEX_HOME` are both set and inside it.
#[tokio::test]
#[ignore = "live: A4, run by hand in a throwaway HOME"]
async fn live_a4_multi_engine() {
    let live = Live::a4("multi", "claude-code");
    fs::create_dir_all(live.home.join(".codex")).unwrap();
    live.multi().await;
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
