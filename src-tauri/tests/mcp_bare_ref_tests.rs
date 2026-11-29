//! T42: a bare `$NAME` in an env or header value, judged once per engine.
//!
//! The scan's secret check and the copy path both ask `registry::expands_bare_ref`.
//! Gemini CLI documents `$NAME`; Claude Code documents only `${NAME}`; Codex names
//! variables instead of expanding them; Antigravity documents no expansion. So `$NAME`
//! is a reference from Gemini and a literal from the other three, and a literal under a
//! secret-looking key is a finding on the scan and a refusal on the copy.
//! Values here are variable names and a fake-shaped token, never a real credential.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tauri_app_lib::mcp::discover::{self, DiscoveryResult};
use tauri_app_lib::mcp::findings::{Check, ConfigFinding};
use tauri_app_lib::mcp::official_registry::to_new_server;
use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
use tauri_app_lib::mcp::switch::entry::{EnvRef, HeaderRef, HeaderScheme, Launch, NewServer, UrlTransport};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchFailure, SwitchPlaces};
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::{scan_targets, DirectoryScanner};

const CODEX_ROW: EntryRow =
    EntryRow { host_id: "codex", tier: ScopeTier::Global, file: Some(".codex/config.toml"), env_refs: true, header_refs: true, urls: true, confirmed: "test" };

struct Machine {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

/// The process environment is shared by every test in this file.
static ENV: Mutex<()> = Mutex::new(());

fn machine(files: &[(&str, &str)]) -> Machine {
    // Discovery resolves a relocated config folder from the process environment.
    {
        let _turn = ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("CLAUDE_CONFIG_DIR");
        std::env::remove_var("CODEX_HOME");
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(dir.path()).expect("real temp dir");
    let m = Machine { _dir: dir, root };
    for (rel, body) in files {
        let path = m.home().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    m
}

impl Machine {
    fn home(&self) -> PathBuf {
        self.root.join("home")
    }
    fn found(&self) -> DiscoveryResult {
        discover::discover_machine_at(&self.home(), &self.root.join("system"))
    }
    fn places(&self) -> SwitchPlaces {
        let switch = self.root.join("data").join("switch");
        SwitchPlaces {
            home: self.home(),
            system: self.root.join("system"),
            backups: switch.join("backups"),
            stash: switch.join("stash"),
            commands: self.root.join("data").join("commands"),
            data_dir: self.root.join("data"),
        }
    }
    fn findings(&self, host: &str, name: &str) -> Vec<ConfigFinding> {
        let found = self.found();
        let reg = found.registrations.iter().find(|r| r.host_id == host && r.server.name == name);
        reg.unwrap_or_else(|| panic!("{host} {name} was not discovered")).server.findings.clone()
    }
    fn key(&self, rel: &str, name: &str) -> String {
        format!("{}:{name}", self.home().join(rel).display())
    }
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: "/usr/bin:/bin".to_string() }
}

fn keys(findings: &[ConfigFinding]) -> Vec<&str> {
    assert!(findings.iter().all(|f| f.check == Check::PlaintextSecret), "{findings:?}");
    findings.iter().map(|f| f.key.as_str()).collect()
}

const ENV_BARE: &str = r#"{"mcpServers": {"s": {"command": "x", "env": {"GITHUB_TOKEN": "$GITHUB_TOKEN"}}}}"#;
const HEADER_BARE: &str =
    r#"{"mcpServers": {"s": {"type": "http", "url": "https://x.example/mcp", "headers": {"Authorization": "Bearer $API_TOKEN"}}}}"#;

// The scan, per engine.

/// The findings a repository-level scan raises for server `s` in `<repo>/<rel>`. `HANGER_TEST_HOME`
/// is process-global, so scans take turns.
fn repo_scan_findings(rel: &str, body: &str) -> Vec<ConfigFinding> {
    let _turn = ENV.lock().unwrap_or_else(|e| e.into_inner());
    for var in ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "COPILOT_HOME"] {
        std::env::remove_var(var);
    }
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    let repo = home.join("repo");
    fs::create_dir_all(repo.join(rel).parent().unwrap()).unwrap();
    fs::write(repo.join(rel), body).unwrap();
    std::env::set_var("HANGER_TEST_HOME", &home);
    let db_path = dir.path().join("hanger.db");
    let scanner = DirectoryScanner { db_path: db_path.clone(), cancellation_token: Arc::new(AtomicBool::new(false)) };
    PreferencesStore::new(&db_path).unwrap();
    let scanned = scan_targets(&scanner, &[repo], |_, _, _| {});
    std::env::remove_var("HANGER_TEST_HOME");
    let inventory = scanned.unwrap();
    let tool = inventory.tools.iter().find(|t| t.name == "s").expect("the repository's server was scanned");
    tool.findings.clone()
}

#[test]
fn a_repository_gemini_file_reads_a_bare_name_as_a_reference_like_the_machine_one() {
    assert!(repo_scan_findings(".gemini/settings.json", ENV_BARE).is_empty());
    assert!(repo_scan_findings(".gemini/settings.json", HEADER_BARE).is_empty());
}

#[test]
fn a_repository_file_of_the_other_engines_still_reads_a_bare_name_as_a_literal() {
    assert_eq!(keys(&repo_scan_findings(".mcp.json", ENV_BARE)), vec!["GITHUB_TOKEN"]);
    // Antigravity's folder sits inside Gemini's and keeps its own rule.
    assert_eq!(keys(&repo_scan_findings(".gemini/config/mcp_config.json", ENV_BARE)), vec!["GITHUB_TOKEN"]);
}

#[test]
fn gemini_reads_a_bare_name_as_a_reference_on_the_scan() {
    let m = machine(&[(".gemini/settings.json", ENV_BARE)]);
    assert!(m.findings("gemini", "s").is_empty());
    let m = machine(&[(".gemini/settings.json", HEADER_BARE)]);
    assert!(m.findings("gemini", "s").is_empty());
}

#[test]
fn gemini_still_flags_a_real_token_and_a_bare_name_in_an_argument() {
    let token = format!("ghp_{}", "a".repeat(36));
    let body = format!(r#"{{"mcpServers": {{"s": {{"command": "x", "env": {{"GITHUB_TOKEN": "{token}"}}}}}}}}"#);
    let m = machine(&[(".gemini/settings.json", &body)]);
    assert_eq!(keys(&m.findings("gemini", "s")), vec!["GITHUB_TOKEN"]);
    // A name that is itself shaped like a token is judged by the value patterns first: `$AKIA` and sixteen
    // upper-case characters is a valid `$NAME`, so only the pattern (the `\b` sits between `$` and `A`) flags it.
    // AWS's own documentation example, not a credential.
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"K": "$AKIAIOSFODNN7EXAMPLE"}}}}"#;
    let m = machine(&[(".gemini/settings.json", body)]);
    let found = m.findings("gemini", "s");
    assert_eq!(keys(&found), vec!["K"]);
    assert_eq!(found[0].pattern, "aws-access-key-id");
    // The exemption covers env and header values; the launch is judged as it always was.
    let body = r#"{"mcpServers": {"s": {"command": "x", "args": ["--token", "$GITHUB_TOKEN"]}}}"#;
    let m = machine(&[(".gemini/settings.json", body)]);
    assert_eq!(keys(&m.findings("gemini", "s")), vec!["--token"]);
}

/// A lower-case or mixed-case `$word` reads as a possible secret even from Gemini: the grammar cannot tell
/// `$ecret123` from a variable name, so only an upper-case name is a reference (ruled 2026-11-30).
const LOWER_ENV: &str = r#"{"mcpServers": {"s": {"command": "x", "env": {"GITHUB_TOKEN": "$ecret123"}}}}"#;
const LOWER_HEADER: &str =
    r#"{"mcpServers": {"s": {"type": "http", "url": "https://x.example/mcp", "headers": {"Authorization": "Bearer $ecret123"}}}}"#;

#[test]
fn gemini_judges_a_lower_case_dollar_word_as_a_possible_secret_on_the_scan() {
    let m = machine(&[(".gemini/settings.json", LOWER_ENV)]);
    assert_eq!(keys(&m.findings("gemini", "s")), vec!["GITHUB_TOKEN"]);
    let m = machine(&[(".gemini/settings.json", LOWER_HEADER)]);
    assert_eq!(keys(&m.findings("gemini", "s")), vec!["Authorization"]);
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"API_KEY": "$password"}}}}"#;
    let m = machine(&[(".gemini/settings.json", body)]);
    assert_eq!(keys(&m.findings("gemini", "s")), vec!["API_KEY"]);
    // An upper-case first letter is not enough: the rest must be upper-case too.
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"API_KEY": "$Ecret123"}}}}"#;
    let m = machine(&[(".gemini/settings.json", body)]);
    assert_eq!(keys(&m.findings("gemini", "s")), vec!["API_KEY"]);
}

#[test]
fn claude_code_codex_and_antigravity_read_a_bare_name_as_a_literal_on_the_scan() {
    let m = machine(&[(".mcp.json", ENV_BARE)]);
    assert_eq!(keys(&m.findings("claude-code", "s")), vec!["GITHUB_TOKEN"]);
    let m = machine(&[(".mcp.json", HEADER_BARE)]);
    assert_eq!(keys(&m.findings("claude-code", "s")), vec!["Authorization"]);
    let codex = "[mcp_servers.s]\ncommand = \"x\"\n[mcp_servers.s.env]\nGITHUB_TOKEN = \"$GITHUB_TOKEN\"\n";
    let m = machine(&[(".codex/config.toml", codex)]);
    assert_eq!(keys(&m.findings("codex", "s")), vec!["GITHUB_TOKEN"]);
    let m = machine(&[(".gemini/config/mcp_config.json", ENV_BARE)]);
    assert_eq!(keys(&m.findings("antigravity", "s")), vec!["GITHUB_TOKEN"]);
}

// The copy, per source engine, into Codex (whose own form is a variable name).

fn env_vars_of(codex_file: &Path) -> String {
    let text = fs::read_to_string(codex_file).unwrap();
    text.lines().find(|l| l.starts_with("env_vars")).unwrap_or("").to_string()
}

async fn copy_to_codex(m: &Machine, rel: &str) -> Result<(), SwitchFailure> {
    fs::create_dir_all(m.home().join(".codex")).unwrap();
    fs::write(m.home().join(".codex/config.toml"), "model = \"x\"\n").unwrap();
    let from = m.key(rel, "s");
    ops::copy_for_with(&[CODEX_ROW], &m.places(), &no_cli(), "codex", &from, None, |_| None).await.map(|_| ())
}

#[tokio::test]
async fn a_gemini_bare_name_is_copied_as_a_reference() {
    let m = machine(&[(".gemini/settings.json", ENV_BARE)]);
    copy_to_codex(&m, ".gemini/settings.json").await.unwrap();
    let codex = m.home().join(".codex/config.toml");
    assert_eq!(env_vars_of(&codex), r#"env_vars = ["GITHUB_TOKEN"]"#);
    // The whole file: the reference replaces the value, so nothing else carries `$GITHUB_TOKEN`.
    let text = fs::read_to_string(&codex).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nargs = []\ncommand = \"x\"\nenv_vars = [\"GITHUB_TOKEN\"]\n");
}

#[tokio::test]
async fn a_gemini_lower_case_dollar_word_is_refused_on_the_copy() {
    let mixed = r#"{"mcpServers": {"s": {"command": "x", "env": {"API_KEY": "$Ecret123"}}}}"#;
    for body in [LOWER_ENV, LOWER_HEADER, mixed] {
        let m = machine(&[(".gemini/settings.json", body)]);
        let got = copy_to_codex(&m, ".gemini/settings.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry));
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), "model = \"x\"\n");
    }
}

#[tokio::test]
async fn a_gemini_bare_bearer_header_is_copied_as_a_reference() {
    let m = machine(&[(".gemini/settings.json", HEADER_BARE)]);
    copy_to_codex(&m, ".gemini/settings.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nbearer_token_env_var = \"API_TOKEN\"\nurl = \"https://x.example/mcp\"\n");
}

#[tokio::test]
async fn a_bare_name_from_the_other_engines_is_refused_not_written_as_a_reference() {
    for (rel, body) in [(".mcp.json", ENV_BARE), (".gemini/config/mcp_config.json", ENV_BARE)] {
        let m = machine(&[(rel, body)]);
        let before = "model = \"x\"\n";
        let got = copy_to_codex(&m, rel).await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{rel}");
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), before, "{rel}");
    }
    let m = machine(&[(".mcp.json", HEADER_BARE)]);
    assert_eq!(copy_to_codex(&m, ".mcp.json").await.err(), Some(SwitchFailure::SecretInEntry));
    let codex = "[mcp_servers.s]\ncommand = \"x\"\n[mcp_servers.s.env]\nGITHUB_TOKEN = \"$GITHUB_TOKEN\"\n";
    let m = machine(&[(".codex/config.toml", codex)]);
    let from = m.key(".codex/config.toml", "s");
    let got = ops::copy_for_with(&[CODEX_ROW], &m.places(), &no_cli(), "codex", &from, Some("t".into()), |_| None).await;
    assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry));
}

#[tokio::test]
async fn a_braced_name_from_claude_code_is_still_a_reference() {
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"GITHUB_TOKEN": "${GITHUB_TOKEN}"}}}}"#;
    let m = machine(&[(".mcp.json", body)]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    assert_eq!(env_vars_of(&m.home().join(".codex/config.toml")), r#"env_vars = ["GITHUB_TOKEN"]"#);
}

#[tokio::test]
async fn a_literal_bare_name_under_a_plain_key_is_carried_as_a_literal_not_a_reference() {
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"REGION": "$REGION"}}}}"#;
    let m = machine(&[(".mcp.json", body)]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    let codex = m.home().join(".codex/config.toml");
    assert_eq!(env_vars_of(&codex), "");
    let text = fs::read_to_string(&codex).unwrap();
    assert!(text.lines().any(|l| l == r#"env = { REGION = "$REGION" }"#), "{text}");
}

// A `${NAME:-default}` is a reference with a default the engine would use, so the default is a literal
// that can carry a secret. An empty default and a plain `${NAME}` stay references.
const DEFAULT_ENV: &str = r#"{"mcpServers": {"s": {"command": "x", "env": {"API_KEY": "${API_KEY:-hunter2hunter2}"}}}}"#;
const DEFAULT_HEADER: &str = r#"{"mcpServers": {"s": {"type": "http", "url": "https://x.example/mcp", "headers": {"Authorization": "Bearer ${API_TOKEN:-hunter2hunter2}"}}}}"#;

#[test]
fn a_non_empty_default_under_a_secret_looking_key_is_a_finding_on_the_scan() {
    let m = machine(&[(".mcp.json", DEFAULT_ENV)]);
    assert_eq!(keys(&m.findings("claude-code", "s")), vec!["API_KEY"]);
    let m = machine(&[(".mcp.json", DEFAULT_HEADER)]);
    assert_eq!(keys(&m.findings("claude-code", "s")), vec!["Authorization"]);
}

#[test]
fn an_empty_default_a_plain_reference_and_a_benign_default_are_not_findings() {
    for value in ["${API_KEY:-}", "${API_KEY}"] {
        let body = format!(r#"{{"mcpServers": {{"s": {{"command": "x", "env": {{"API_KEY": "{value}"}}}}}}}}"#);
        let m = machine(&[(".mcp.json", &body)]);
        assert!(m.findings("claude-code", "s").is_empty(), "{value}");
    }
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"REGION": "${REGION:-us-east-1}"}}}}"#;
    let m = machine(&[(".mcp.json", body)]);
    assert!(m.findings("claude-code", "s").is_empty());
}

#[tokio::test]
async fn a_non_empty_default_under_a_secret_looking_key_is_refused_on_the_copy() {
    for body in [DEFAULT_ENV, DEFAULT_HEADER] {
        let m = machine(&[(".mcp.json", body)]);
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry));
        let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
        assert_eq!(text, "model = \"x\"\n");
    }
}

#[tokio::test]
async fn an_empty_default_is_copied_and_a_benign_default_is_carried_whole() {
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"API_KEY": "${API_KEY:-}"}}}}"#;
    let m = machine(&[(".mcp.json", body)]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    // An empty default carries no value, so the copy writes the reference, not the literal.
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nargs = []\ncommand = \"x\"\nenv_vars = [\"API_KEY\"]\n");
    let body = r#"{"mcpServers": {"s": {"command": "x", "env": {"REGION": "${REGION:-us-east-1}"}}}}"#;
    let m = machine(&[(".mcp.json", body)]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert!(text.lines().any(|l| l == r#"env = { REGION = "${REGION:-us-east-1}" }"#), "{text}");
}

// Padding around a value is trimmed alike by the scan and the copy, so a value the scan reads as a
// reference is one the copy carries as a reference.
const PADDED_ENV: &str = r#"{"mcpServers": {"s": {"command": "x", "env": {"GITHUB_TOKEN": " $GITHUB_TOKEN "}}}}"#;
const PADDED_HEADER: &str =
    r#"{"mcpServers": {"s": {"type": "http", "url": "https://x.example/mcp", "headers": {"X-Api-Key": " $API_KEY "}}}}"#;

#[tokio::test]
async fn a_padded_bare_name_is_a_reference_on_the_scan_and_on_the_copy() {
    for body in [PADDED_ENV, PADDED_HEADER] {
        let m = machine(&[(".gemini/settings.json", body)]);
        assert!(m.findings("gemini", "s").is_empty());
        copy_to_codex(&m, ".gemini/settings.json").await.unwrap();
        let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
        assert!(!text.contains("$GITHUB_TOKEN") && !text.contains("$API_KEY"), "{text}");
    }
    let m = machine(&[(".gemini/settings.json", PADDED_ENV)]);
    copy_to_codex(&m, ".gemini/settings.json").await.unwrap();
    assert_eq!(env_vars_of(&m.home().join(".codex/config.toml")), r#"env_vars = ["GITHUB_TOKEN"]"#);
    let m = machine(&[(".gemini/settings.json", PADDED_HEADER)]);
    copy_to_codex(&m, ".gemini/settings.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert!(text.lines().any(|l| l.contains("env_http_headers") && l.contains(r#"X-Api-Key = "API_KEY""#)), "{text}");
}

// A value shaped like a token is never a reference, on the scan or the copy: the value patterns win.
#[tokio::test]
async fn a_token_shaped_value_is_refused_on_the_copy_not_written_as_a_variable_name() {
    for value in ["$AKIAIOSFODNN7EXAMPLE", "${AKIAIOSFODNN7EXAMPLE}"] {
        let body = format!(
            r#"{{"mcpServers": {{"s": {{"command": "x", "env": {{"AKIAIOSFODNN7EXAMPLE": "{value}"}}}}}}}}"#
        );
        let m = machine(&[(".gemini/settings.json", &body)]);
        let got = copy_to_codex(&m, ".gemini/settings.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{value}");
        let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
        assert_eq!(text, "model = \"x\"\n", "{value}");
    }
}

// A placeholder is one reference and nothing else. Each of these has a `${...}` shape and carries a value.
const NOT_ONE_REFERENCE: [&str; 7] = [
    "${A}${B:-hunter2hunter2}",
    "${A}hunter2hunter2${B}",
    "${VAR:=hunter2hunter2}",
    "${VAR:+hunter2hunter2}",
    "${VAR-hunter2hunter2}",
    "${VAR:?hunter2hunter2}",
    "${${X}}",
];

fn env_body(key: &str, value: &str) -> String {
    format!(r#"{{"mcpServers": {{"s": {{"command": "x", "env": {{"{key}": "{value}"}}}}}}}}"#)
}

#[test]
fn a_dollar_brace_value_that_is_not_one_reference_is_a_finding_on_the_scan() {
    for value in NOT_ONE_REFERENCE {
        let m = machine(&[(".mcp.json", &env_body("API_KEY", value))]);
        assert_eq!(keys(&m.findings("claude-code", "s")), vec!["API_KEY"], "{value}");
    }
    // One reference, in the forms the engines write it, is not.
    for value in ["${API_KEY}", "${API_KEY:-}", "${env:API_KEY}", "${input:api-key}"] {
        let m = machine(&[(".mcp.json", &env_body("API_KEY", value))]);
        assert!(m.findings("claude-code", "s").is_empty(), "{value}");
    }
}

#[tokio::test]
async fn a_dollar_brace_value_that_is_not_one_reference_is_refused_on_the_copy() {
    for value in NOT_ONE_REFERENCE {
        let m = machine(&[(".mcp.json", &env_body("API_KEY", value))]);
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{value}");
        let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
        assert_eq!(text, "model = \"x\"\n", "{value}");
    }
}

#[test]
fn only_gemini_expands_a_bare_name() {
    use tauri_app_lib::mcp::registry::expands_bare_ref;
    assert!(expands_bare_ref("gemini"));
    for host in ["claude-code", "codex", "antigravity", "cursor", "vscode", ""] {
        assert!(!expands_bare_ref(host), "{host}");
    }
}

// A variable named like a credential. The add form and a Registry entry hand `check` a name and nothing
// else, so `check` is the only place that can see a pasted token there.

const GEMINI_ROW: EntryRow =
    EntryRow { host_id: "gemini", tier: ScopeTier::Global, file: Some(".gemini/settings.json"), env_refs: true, header_refs: true, urls: true, confirmed: "test" };

fn token_shaped_names() -> Vec<String> {
    // AWS's documented example, then a name built at run time so no token-looking literal sits in the source.
    vec!["AKIAIOSFODNN7EXAMPLE".to_string(), format!("ghp_{}", "a".repeat(24))]
}

fn command_server(var: &str) -> NewServer {
    NewServer {
        name: "s".into(),
        launch: Launch::Command { command: "x".into(), args: vec![] },
        env: vec![EnvRef { key: var.into(), var: var.into() }],
        headers: vec![],
    }
}

fn url_server(var: &str, scheme: HeaderScheme) -> NewServer {
    NewServer {
        name: "s".into(),
        launch: Launch::Url { url: "https://x.example/mcp".into(), transport: UrlTransport::StreamableHttp },
        env: vec![],
        headers: vec![HeaderRef { name: "Authorization".into(), var: var.into(), scheme }],
    }
}

/// Adds `server` to a machine whose engine file holds `before`, and says the add was refused with
/// `SecretInEntry` and the file is byte for byte as it was.
async fn refused_and_unchanged(row: EntryRow, engine: &str, rel: &str, before: &str, server: NewServer, what: &str) {
    let m = machine(&[(rel, before)]);
    let got = ops::add_for_with(&[row], &m.places(), &no_cli(), engine, server, |_| None).await;
    assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{what}");
    assert_eq!(fs::read_to_string(m.home().join(rel)).unwrap(), before, "{what}");
}

#[tokio::test]
async fn the_add_form_refuses_a_variable_named_like_a_token() {
    for name in token_shaped_names() {
        let what = |kind: &str| format!("{kind} {name}");
        refused_and_unchanged(GEMINI_ROW, "gemini", ".gemini/settings.json", "{\"mcpServers\":{}}", command_server(&name), &what("gemini env")).await;
        refused_and_unchanged(CODEX_ROW, "codex", ".codex/config.toml", "model = \"x\"\n", command_server(&name), &what("codex env")).await;
        for scheme in [HeaderScheme::Raw, HeaderScheme::Bearer] {
            let server = url_server(&name, scheme);
            refused_and_unchanged(CODEX_ROW, "codex", ".codex/config.toml", "model = \"x\"\n", server, &what("codex header")).await;
        }
    }
}

fn registry_record(file: &str) -> serde_json::Value {
    let path = format!("{}/tests/fixtures/official_registry/{file}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[tokio::test]
async fn a_registry_entry_naming_a_token_shaped_variable_is_refused_on_add() {
    for name in token_shaped_names() {
        let mut record = registry_record("record_npm.json");
        record["server"]["packages"][0]["environmentVariables"] = serde_json::json!([{"name": name, "isRequired": true}]);
        let server = to_new_server(&record).unwrap();
        assert_eq!(server.env[0].var, name);
        refused_and_unchanged(GEMINI_ROW, "gemini", ".gemini/settings.json", "{\"mcpServers\":{}}", server.clone(), &format!("gemini {name}")).await;
        refused_and_unchanged(CODEX_ROW, "codex", ".codex/config.toml", "model = \"x\"\n", server, &format!("codex {name}")).await;
    }
    // A header's variable is its name in capitals, so only the upper-case shape survives the mapping.
    let mut record = registry_record("record_remote.json");
    record["server"]["remotes"][0]["headers"] = serde_json::json!([{"name": "AKIAIOSFODNN7EXAMPLE", "isRequired": true}]);
    let server = to_new_server(&record).unwrap();
    assert_eq!(server.headers[0].var, "AKIAIOSFODNN7EXAMPLE");
    refused_and_unchanged(CODEX_ROW, "codex", ".codex/config.toml", "model = \"x\"\n", server, "codex registry header").await;
}

// VS Code's `${env:NAME}` is a reference to NAME; its `${input:id}` asks the person at run time, which no other
// engine does. The scan reads both as placeholders, so the copy has to say what it does with each: the first
// becomes a reference, the second is refused. Neither is written into the target as the text it was.

const NOTHING_WRITTEN: &str = "model = \"x\"\n";

fn header_body(name: &str, value: &str) -> String {
    format!(r#"{{"mcpServers": {{"s": {{"type": "http", "url": "https://x.example/mcp", "headers": {{"{name}": "{value}"}}}}}}}}"#)
}

#[tokio::test]
async fn an_env_reference_is_copied_as_a_reference_to_its_name() {
    let m = machine(&[(".mcp.json", &env_body("API_KEY", "${env:API_KEY}"))]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nargs = []\ncommand = \"x\"\nenv_vars = [\"API_KEY\"]\n");

    let m = machine(&[(".mcp.json", &header_body("Authorization", "Bearer ${env:API_TOKEN}"))]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nbearer_token_env_var = \"API_TOKEN\"\nurl = \"https://x.example/mcp\"\n");

    let m = machine(&[(".mcp.json", &header_body("X-Api-Key", "${env:API_KEY}"))]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert!(!text.contains("${env:"), "{text}");
    assert!(text.lines().any(|l| l.contains("env_http_headers") && l.contains(r#"X-Api-Key = "API_KEY""#)), "{text}");
}

#[tokio::test]
async fn an_input_reference_is_refused_on_the_copy_wherever_it_sits() {
    let launch = r#"{"mcpServers": {"s": {"command": "x", "args": ["--dir", "${input:dir}"]}}}"#.to_string();
    let bodies = [
        env_body("API_KEY", "${input:api-key}"),
        env_body("REGION", "${input:region}"),
        env_body("REGION", "${input:}"),
        header_body("Authorization", "Bearer ${input:token}"),
        header_body("X-Region", "${input:region}"),
        launch,
    ];
    for body in bodies {
        let m = machine(&[(".mcp.json", &body)]);
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::InputReference), "{body}");
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), NOTHING_WRITTEN, "{body}");
    }
}

#[tokio::test]
async fn an_env_form_that_is_not_one_reference_is_a_literal_the_secret_rules_judge() {
    // Under a secret-looking key each is a finding on the scan and a refusal on the copy.
    let token_name = "${env:AKIAIOSFODNN7EXAMPLE}";
    for value in ["${env:}", "${env:A}${env:B}", "${env:my-var}", "${env:1X}", "${env:A:-x}", token_name] {
        let m = machine(&[(".mcp.json", &env_body("API_KEY", value))]);
        assert_eq!(keys(&m.findings("claude-code", "s")), vec!["API_KEY"], "{value}");
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{value}");
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), NOTHING_WRITTEN, "{value}");
    }
    // Under a plain key nothing calls it a secret, so it travels as the text it is, never as a reference.
    let m = machine(&[(".mcp.json", &env_body("REGION", "${env:}"))]);
    copy_to_codex(&m, ".mcp.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nargs = []\ncommand = \"x\"\nenv = { REGION = \"${env:}\" }\n");
}

// The scan reads `bearer\s+`, so a tab after Bearer is as much a reference as a space. The copy reads the same
// separator, and a literal after a tab is still a secret on both.

#[tokio::test]
async fn a_tab_after_bearer_is_a_reference_on_the_scan_and_on_the_copy() {
    for value in ["Bearer\\t${API_TOKEN}", "bearer \\t ${API_TOKEN}", "Bearer\\t${env:API_TOKEN}"] {
        let m = machine(&[(".mcp.json", &header_body("Authorization", value))]);
        assert!(m.findings("claude-code", "s").is_empty(), "{value}");
        copy_to_codex(&m, ".mcp.json").await.unwrap();
        let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
        assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nbearer_token_env_var = \"API_TOKEN\"\nurl = \"https://x.example/mcp\"\n", "{value}");
    }
    // Gemini's bare name after a tab.
    let m = machine(&[(".gemini/settings.json", &header_body("Authorization", "Bearer\\t$API_TOKEN"))]);
    assert!(m.findings("gemini", "s").is_empty());
    copy_to_codex(&m, ".gemini/settings.json").await.unwrap();
    let text = fs::read_to_string(m.home().join(".codex/config.toml")).unwrap();
    assert_eq!(text, "model = \"x\"\n\n[mcp_servers.s]\nbearer_token_env_var = \"API_TOKEN\"\nurl = \"https://x.example/mcp\"\n");
}

#[tokio::test]
async fn a_literal_after_a_tab_is_refused_and_is_not_a_reference_to_a_variable_named_for_it() {
    for value in ["Bearer\\thunter2hunter2", "Bearer\\t${A}${B:-hunter2hunter2}", "Bearer\\t${env:A}${env:B}"] {
        let m = machine(&[(".mcp.json", &header_body("Authorization", value))]);
        assert_eq!(keys(&m.findings("claude-code", "s")), vec!["Authorization"], "{value}");
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{value}");
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), NOTHING_WRITTEN, "{value}");
    }
}

#[tokio::test]
async fn two_env_references_in_one_value_are_one_literal_not_a_reference() {
    // Under a secret-looking key, on an env value and on a header value.
    for body in [env_body("API_KEY", "${env:A}${env:B}"), header_body("X-Api-Key", "${env:A}${env:B}")] {
        let m = machine(&[(".mcp.json", &body)]);
        let key = if body.contains("headers") { "X-Api-Key" } else { "API_KEY" };
        assert_eq!(keys(&m.findings("claude-code", "s")), vec![key], "{body}");
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{body}");
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), NOTHING_WRITTEN, "{body}");
    }
}

// `${input:-x}` is the shell's `${input:-default}`: a variable named `input` with a plaintext default, not an
// input reference. Claude Code reads it that way, so the scan judges it as the literal it is.

#[tokio::test]
async fn a_shell_default_on_a_variable_named_input_is_a_literal_not_a_placeholder() {
    for value in ["${input:-hunter2hunter2}", "${input:-x}", "${input:+x}", "${input:=x}"] {
        let m = machine(&[(".mcp.json", &env_body("API_KEY", value))]);
        assert_eq!(keys(&m.findings("claude-code", "s")), vec!["API_KEY"], "{value}");
        let got = copy_to_codex(&m, ".mcp.json").await;
        assert_eq!(got.err(), Some(SwitchFailure::SecretInEntry), "{value}");
        assert_eq!(fs::read_to_string(m.home().join(".codex/config.toml")).unwrap(), NOTHING_WRITTEN, "{value}");
    }
}
