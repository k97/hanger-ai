use tauri_app_lib::agents::AGENT_CONFIGS;
use tauri_app_lib::engine_status::auth::{parse_auth, AuthState};
use tauri_app_lib::engine_status::clis::{cli_for, AuthProbe, LatestSource, ENGINE_CLIS};
use tauri_app_lib::engine_status::install::{claude_channel, install_method, update_command, Channel, InstallMethod};
use tauri_app_lib::engine_status::settings::{inspect, settings_for, SettingsHealth};
use tauri_app_lib::engine_status::version::{is_newer, parse_version};

#[test]
fn engine_clis_are_the_five_in_table_order() {
    let ids: Vec<_> = ENGINE_CLIS.iter().map(|c| c.engine_id).collect();
    assert_eq!(ids, ["claude-code", "codex", "gemini", "antigravity", "opencode"]);
    let bins: Vec<_> = ENGINE_CLIS.iter().map(|c| c.bin).collect();
    assert_eq!(bins, ["claude", "codex", "gemini", "agy", "opencode"]);
}

#[test]
fn every_engine_cli_names_an_agent_config() {
    for c in ENGINE_CLIS {
        assert!(AGENT_CONFIGS.iter().any(|a| a.id == c.engine_id), "{} is not an AGENT_CONFIGS id", c.engine_id);
    }
}

#[test]
fn cli_for_finds_by_engine_id() {
    assert_eq!(cli_for("codex").unwrap().bin, "codex");
    assert!(cli_for("zed").is_none());
    assert!(cli_for("").is_none());
}

#[test]
fn latest_sources_are_the_measured_packages() {
    let latest = |id| cli_for(id).unwrap().latest;
    assert_eq!(latest("claude-code"), LatestSource::Npm("@anthropic-ai/claude-code"));
    assert_eq!(latest("codex"), LatestSource::Npm("@openai/codex"));
    assert_eq!(latest("gemini"), LatestSource::Npm("@google/gemini-cli"));
    assert_eq!(latest("opencode"), LatestSource::Npm("@opencode/cli"));
    assert_eq!(latest("antigravity"), LatestSource::None);
    assert_eq!(cli_for("opencode").unwrap().own_update, Some("opencode upgrade"));
}

#[test]
fn parse_version_reads_each_measured_output() {
    let cases = [
        ("2.1.332 (Claude Code)", Some("2.1.332")),
        ("codex-cli 0.172.0", Some("0.172.0")),
        ("0.56.0\n", Some("0.56.0")),
        ("opencode v2.4.2", Some("2.4.2")),
        ("1.5.18", Some("1.5.18")),
        ("0.72.0-preview.0", Some("0.72.0-preview.0")),
        ("no version here", None),
        ("2.1", None),
    ];
    for (out, want) in cases {
        assert_eq!(parse_version(out).as_deref(), want, "{out:?}");
    }
}

#[test]
fn is_newer_compares_numerically() {
    assert_eq!(is_newer("0.71.1", "0.56.0"), Some(true));
    assert_eq!(is_newer("2.1.332", "2.1.332"), Some(false));
    assert_eq!(is_newer("2.1.326", "2.1.332"), Some(false));
    assert_eq!(is_newer("1.10.0", "1.9.9"), Some(true));
    assert_eq!(is_newer("nightly", "1.0.0"), None);
}

fn put(path: &std::path::Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "x").unwrap();
}

fn link(target: &str, at: &std::path::Path) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(target, at).unwrap();
}

#[test]
fn install_method_classifies_each_measured_layout() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    put(&h.join(".local/share/claude/versions/2.1.332"));
    link(h.join(".local/share/claude/versions/2.1.332").to_str().unwrap(), &h.join(".local/bin/claude"));
    assert_eq!(install_method(&h.join(".local/bin/claude"), h), InstallMethod::Native);

    put(&h.join(".npm-global/lib/node_modules/@openai/codex/bin/codex.js"));
    link(h.join(".npm-global/lib/node_modules/@openai/codex/bin/codex.js").to_str().unwrap(), &h.join(".npm-global/bin/codex"));
    assert_eq!(install_method(&h.join(".npm-global/bin/codex"), h), InstallMethod::Npm);

    put(&h.join(".bun/install/global/node_modules/@google/gemini-cli/bundle/gemini.js"));
    link(h.join(".bun/install/global/node_modules/@google/gemini-cli/bundle/gemini.js").to_str().unwrap(), &h.join(".bun/bin/gemini"));
    assert_eq!(install_method(&h.join(".bun/bin/gemini"), h), InstallMethod::Bun);

    put(&h.join(".bun/install/global/node_modules/@opencode/cli/bin/opencode.exe"));
    link("../install/global/node_modules/@opencode/cli/bin/opencode.exe", &h.join(".bun/bin/opencode"));
    assert_eq!(install_method(&h.join(".bun/bin/opencode"), h), InstallMethod::Bun);

    put(&h.join(".opencode/bin/opencode"));
    put(&h.join(".local/bin/agy"));
    assert_eq!(install_method(&h.join(".opencode/bin/opencode"), h), InstallMethod::Other);
    assert_eq!(install_method(&h.join(".local/bin/agy"), h), InstallMethod::Other);
}

#[test]
fn homebrew_layouts_name_their_formula() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    let brew = h.join("opt/homebrew");
    put(&brew.join("Caskroom/claude-code@latest/2.1.332/claude"));
    assert_eq!(
        install_method(&brew.join("Caskroom/claude-code@latest/2.1.332/claude"), h),
        InstallMethod::Homebrew { name: "claude-code@latest".into() }
    );
    put(&brew.join("Cellar/gemini-cli/0.56.0/libexec/lib/node_modules/@google/gemini-cli/dist/index.js"));
    link("../libexec/lib/node_modules/@google/gemini-cli/dist/index.js", &brew.join("Cellar/gemini-cli/0.56.0/bin/gemini"));
    link("../Cellar/gemini-cli/0.56.0/bin/gemini", &brew.join("bin/gemini"));
    assert_eq!(
        install_method(&brew.join("bin/gemini"), h),
        InstallMethod::Homebrew { name: "gemini-cli".into() }
    );
}

#[test]
fn update_command_per_method() {
    let cmd = |id, m: &InstallMethod| update_command(cli_for(id).unwrap(), m);
    assert_eq!(cmd("codex", &InstallMethod::Npm).as_deref(), Some("npm install -g @openai/codex@latest"));
    assert_eq!(cmd("gemini", &InstallMethod::Bun).as_deref(), Some("bun add -g @google/gemini-cli@latest"));
    assert_eq!(cmd("claude-code", &InstallMethod::Native).as_deref(), Some("claude update"));
    assert_eq!(
        cmd("claude-code", &InstallMethod::Homebrew { name: "claude-code".into() }).as_deref(),
        Some("brew upgrade claude-code")
    );
    assert_eq!(cmd("opencode", &InstallMethod::Bun).as_deref(), Some("opencode upgrade"));
    assert_eq!(cmd("opencode", &InstallMethod::Other).as_deref(), Some("opencode upgrade"));
    assert_eq!(cmd("codex", &InstallMethod::Other), None);
    assert_eq!(cmd("antigravity", &InstallMethod::Other), None);
    assert_eq!(cmd("gemini", &InstallMethod::Native), None);
}

#[test]
fn claude_channel_follows_the_setting_and_the_cask() {
    let n = InstallMethod::Native;
    assert_eq!(claude_channel(&n, Some(r#"{"autoUpdatesChannel":"stable"}"#)), Channel::Stable);
    assert_eq!(claude_channel(&n, Some(r#"{"autoUpdatesChannel":"latest"}"#)), Channel::Latest);
    assert_eq!(claude_channel(&n, None), Channel::Latest);
    assert_eq!(claude_channel(&n, Some(r#"{"broken":"#)), Channel::Latest);
    assert_eq!(claude_channel(&n, Some(r#"{"env":{"autoUpdatesChannel":"stable"}}"#)), Channel::Latest);
    assert_eq!(claude_channel(&InstallMethod::Homebrew { name: "claude-code".into() }, None), Channel::Stable);
    assert_eq!(claude_channel(&InstallMethod::Homebrew { name: "claude-code@latest".into() }, None), Channel::Latest);
    assert_eq!(claude_channel(&InstallMethod::Npm, Some(r#"{"autoUpdatesChannel":"stable"}"#)), Channel::Latest);
}

fn signed_in(m: Option<&str>) -> AuthState {
    AuthState::SignedIn { method: m.map(String::from) }
}

#[test]
fn claude_signed_out_json_is_signed_out() {
    let body = r#"{"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty", "configDirectory": "/tmp/x/.claude"}"#;
    assert_eq!(parse_auth(AuthProbe::ClaudeJson, Some(body)), AuthState::SignedOut);
}

#[test]
fn claude_signed_in_keeps_only_the_method() {
    let body = r#"{"loggedIn":true,"authMethod":"claude.ai","email":"someone@example.com","orgName":"Acme","configDirectory":"/Users/someone/.claude"}"#;
    let s = parse_auth(AuthProbe::ClaudeJson, Some(body));
    assert_eq!(s, signed_in(Some("claude.ai")));
    let json = serde_json::to_string(&s).unwrap();
    for leak in ["someone@example.com", "Acme", "/Users/someone"] {
        assert!(!json.contains(leak), "{leak} leaked into {json}");
    }
}

#[test]
fn claude_auth_method_outside_the_token_shape_is_dropped() {
    for m in ["someone@example.com", "none", "", "ABC", &"a".repeat(33)] {
        let body = format!(r#"{{"loggedIn":true,"authMethod":"{m}"}}"#);
        assert_eq!(parse_auth(AuthProbe::ClaudeJson, Some(&body)), signed_in(None), "{m}");
    }
    assert_eq!(parse_auth(AuthProbe::ClaudeJson, Some(r#"{"loggedIn":true}"#)), signed_in(None));
    assert_eq!(parse_auth(AuthProbe::ClaudeJson, Some("not json")), AuthState::NotReported);
    assert_eq!(parse_auth(AuthProbe::ClaudeJson, Some(r#"{"loggedIn":"yes"}"#)), AuthState::NotReported);
}

#[test]
fn codex_lines() {
    let p = AuthProbe::CodexText;
    assert_eq!(parse_auth(p, Some("Not logged in\n")), AuthState::SignedOut);
    assert_eq!(parse_auth(p, Some("Logged in using ChatGPT\n")), signed_in(Some("chatgpt")));
    let key_line = "Logged in using an API key - ".to_string() + "sk-proj-" + "***ABCD";
    let s = parse_auth(p, Some(&key_line));
    assert_eq!(s, signed_in(Some("api_key")));
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("sk-proj") && !json.contains("ABCD"), "{json}");
    assert_eq!(parse_auth(p, Some("\n  Logged in using something else")), signed_in(None));
    assert_eq!(parse_auth(p, Some("")), AuthState::NotReported);
    assert_eq!(parse_auth(p, Some("error: unknown")), AuthState::NotReported);
}

#[test]
fn opencode_arrays() {
    let p = AuthProbe::OpenCodeJson;
    assert_eq!(parse_auth(p, Some("[]")), AuthState::NotReported);
    assert_eq!(parse_auth(p, Some("[{}]")), signed_in(None));
    assert_eq!(parse_auth(p, Some("No authenticated integrations")), AuthState::NotReported);
    assert_eq!(parse_auth(p, Some(r#"{"a":1}"#)), AuthState::NotReported);
}

#[test]
fn signed_out_output_is_read_whatever_the_exit_status() {
    // parse_auth reads whatever text it is given (stdout, or stderr when stdout is blank, per
    // auth_text): a failed exit still prints "Not logged in".
    assert_eq!(parse_auth(AuthProbe::CodexText, Some("Not logged in")), AuthState::SignedOut);
}

#[test]
fn no_output_is_not_reported() {
    for p in [AuthProbe::ClaudeJson, AuthProbe::CodexText, AuthProbe::OpenCodeJson] {
        assert_eq!(parse_auth(p, None), AuthState::NotReported);
    }
}

#[test]
fn absent_is_missing() {
    let t = tempfile::tempdir().unwrap();
    let s = inspect(&t.path().join("nope.json"));
    assert_eq!(s.health, SettingsHealth::Missing);
    assert_eq!(s.modified_ms, None);
}

#[test]
fn a_file_with_comments_is_ok() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("opencode.json");
    std::fs::write(&p, "// note\n{\"a\":1,}").unwrap();
    let s = inspect(&p);
    assert_eq!(s.health, SettingsHealth::Ok);
    assert!(s.modified_ms.is_some());
}

#[cfg(unix)]
#[test]
fn an_unopenable_file_is_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("locked.json");
    std::fs::write(&p, "{}").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Root opens a mode-0 file anyway; skip the assertion then.
    if std::fs::File::open(&p).is_err() {
        assert_eq!(inspect(&p).health, SettingsHealth::Unreadable);
    }
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
}

#[test]
fn a_directory_is_unreadable() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(inspect(t.path()).health, SettingsHealth::Unreadable);
}

#[test]
fn settings_for_lists_the_rows_file_under_home() {
    let t = tempfile::tempdir().unwrap();
    let v = settings_for(cli_for("opencode").unwrap(), t.path());
    assert_eq!(v.len(), 1);
    assert!(v[0].path.ends_with(".config/opencode/opencode.json"), "{}", v[0].path);
}

#[test]
fn antigravity_has_no_settings_file_until_one_is_cited() {
    let t = tempfile::tempdir().unwrap();
    assert!(settings_for(cli_for("antigravity").unwrap(), t.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_is_unreadable() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("settings.json");
    std::os::unix::fs::symlink(t.path().join("gone.json"), &p).unwrap();
    let s = inspect(&p);
    assert_eq!(s.health, SettingsHealth::Unreadable);
    assert_eq!(s.modified_ms, None);
}

// ---- status::gather and check_targets ----

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri_app_lib::engine_status::latest::LatestCache;
use tauri_app_lib::engine_status::status::{check_targets, gather};

const BASE_PATH: &str = "/bin:/usr/bin";

fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn path_with(dir: &Path) -> String {
    format!("{}:{BASE_PATH}", dir.display())
}

fn cache(latest: &str, stable: Option<&str>) -> LatestCache {
    LatestCache { latest: Some(latest.into()), stable: stable.map(Into::into), checked_at_ms: 42 }
}

/// A `claude` native install at `version`, linked from `<home>/.local/bin`; returns the PATH dir.
fn claude_native(home: &Path, version: &str) -> PathBuf {
    let real = home.join(".local/share/claude/versions").join(version);
    script(&real, &format!("echo '{version} (Claude Code)'"));
    let bin = home.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    symlink(&real, bin.join("claude")).unwrap();
    bin
}

#[tokio::test]
async fn a_missing_engine_is_not_installed_and_not_reported() {
    let home = tempfile::tempdir().unwrap();
    let all = gather(home.path(), "", Duration::from_secs(1), |_| None).await;
    assert_eq!(all.len(), 5);
    for e in &all {
        assert!(!e.installed && e.version.is_none() && e.install_method.is_none(), "{}", e.engine_id);
        assert_eq!(e.auth, AuthState::NotReported);
        assert!(!e.update_available && e.update_command.is_none());
    }
}

#[tokio::test]
async fn a_fake_codex_reports_version_signed_out_and_its_update() {
    let home = tempfile::tempdir().unwrap();
    let real = home.path().join(".npm-global/lib/node_modules/@openai/codex/bin/codex.js");
    script(&real, "case \"$1\" in --version) echo 'codex-cli 0.171.0';; login) echo 'Not logged in'; exit 1;; esac");
    let bin = home.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    symlink(&real, bin.join("codex")).unwrap();
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(2), |id| {
        (id == "codex").then(|| cache("0.172.0", None))
    })
    .await;
    let e = all.iter().find(|e| e.engine_id == "codex").unwrap();
    assert!(e.installed);
    assert_eq!(e.engine_name, "Codex");
    assert_eq!(e.version.as_deref(), Some("0.171.0"));
    assert_eq!(e.install_method, Some(InstallMethod::Npm));
    assert!(e.update_available);
    assert_eq!(e.update_command.as_deref(), Some("npm install -g @openai/codex@latest"));
    assert_eq!(e.auth, AuthState::SignedOut);
    // The webview's types will be checked against this reply, printed (Task 9
    // imports it). The temp home becomes a fixed stand-in so the fixture holds
    // no path from the machine that captured it.
    let reply = tauri_app_lib::engine_status::status::EngineStatusReply { engines: all.clone(), checks_on: true };
    let json = serde_json::to_string_pretty(&reply).unwrap();
    println!("{}", json.replace(home.path().to_str().unwrap(), "/Users/someone"));
}

#[tokio::test]
async fn a_homebrew_gemini_is_on_the_latest_channel() {
    // Only Claude Code has a channel; a formula name without `@latest` must not read as Stable.
    let home = tempfile::tempdir().unwrap();
    let brew = home.path().join("opt/homebrew");
    let real = brew.join("Cellar/gemini-cli/0.56.0/libexec/lib/node_modules/@google/gemini-cli/dist/index.js");
    script(&real, "echo 'gemini 0.56.0'");
    std::fs::create_dir_all(brew.join("bin")).unwrap();
    symlink(&real, brew.join("Cellar/gemini-cli/0.56.0/bin-gemini")).unwrap();
    symlink("../Cellar/gemini-cli/0.56.0/bin-gemini", brew.join("bin/gemini")).unwrap();
    let all = gather(home.path(), &path_with(&brew.join("bin")), Duration::from_secs(2), |id| {
        (id == "gemini").then(|| cache("0.57.0", Some("0.50.0")))
    })
    .await;
    let e = all.iter().find(|e| e.engine_id == "gemini").unwrap();
    assert_eq!(e.install_method, Some(InstallMethod::Homebrew { name: "gemini-cli".into() }));
    assert_eq!(e.channel, Channel::Latest);
    assert_eq!(e.latest.as_deref(), Some("0.57.0"));
}

#[tokio::test]
async fn claude_native_on_stable_ahead_of_stable_has_no_update() {
    assert!(std::env::var_os("CLAUDE_CONFIG_DIR").is_none(), "CLAUDE_CONFIG_DIR would move the settings file");
    let home = tempfile::tempdir().unwrap();
    let bin = claude_native(home.path(), "2.1.332");
    std::fs::create_dir_all(home.path().join(".claude")).unwrap();
    std::fs::write(home.path().join(".claude/settings.json"), r#"{"autoUpdatesChannel":"stable"}"#).unwrap();
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(2), |id| {
        (id == "claude-code").then(|| cache("2.1.332", Some("2.1.326")))
    })
    .await;
    let e = all.iter().find(|e| e.engine_id == "claude-code").unwrap();
    assert_eq!(e.channel, Channel::Stable);
    assert_eq!(e.latest.as_deref(), Some("2.1.326"));
    assert!(!e.update_available);
    assert_eq!(e.update_command, None);
}

#[tokio::test]
async fn claude_native_on_latest_behind_latest_offers_claude_update() {
    assert!(std::env::var_os("CLAUDE_CONFIG_DIR").is_none(), "CLAUDE_CONFIG_DIR would move the settings file");
    let home = tempfile::tempdir().unwrap();
    let bin = claude_native(home.path(), "2.1.330");
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(2), |id| {
        (id == "claude-code").then(|| cache("2.1.332", Some("2.1.326")))
    })
    .await;
    let e = all.iter().find(|e| e.engine_id == "claude-code").unwrap();
    assert_eq!(e.channel, Channel::Latest);
    assert_eq!(e.latest.as_deref(), Some("2.1.332"));
    assert_eq!(e.update_command.as_deref(), Some("claude update"));
}

#[tokio::test]
async fn one_hung_cli_costs_one_timeout() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    for name in ["claude", "codex"] {
        script(&bin.join(name), "exec sleep 30");
    }
    let started = Instant::now();
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(1), |_| None).await;
    // Two commands in sequence would take 2 s.
    assert!(started.elapsed() < Duration::from_millis(1800), "{:?}", started.elapsed());
    for id in ["claude-code", "codex"] {
        let e = all.iter().find(|e| e.engine_id == id).unwrap();
        assert!(e.installed && e.version.is_none() && e.auth == AuthState::NotReported, "{id}");
    }
}

#[test]
fn check_targets_lists_installed_rows_with_a_package() {
    let t = tempfile::tempdir().unwrap();
    for name in ["gemini", "agy"] {
        script(&t.path().join(name), "true");
    }
    assert_eq!(check_targets(&path_with(t.path())), [("gemini", "@google/gemini-cli")]);
}

#[tokio::test]
async fn a_version_command_that_fails_reports_no_version() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    script(&bin.join("codex"), "echo 'codex-cli 0.171.0'; exit 1");
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(2), |_| None).await;
    let e = all.iter().find(|e| e.engine_id == "codex").unwrap();
    assert!(e.installed);
    assert_eq!(e.version, None);
}

// codex 0.172.0 writes `login status` to stderr, leaving stdout empty (G3, row B4c).
#[tokio::test]
async fn codex_sign_in_written_to_stderr_is_read() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    script(&bin.join("codex"), "case \"$1\" in --version) echo 'codex-cli 0.172.0';; login) echo 'Logged in using ChatGPT' >&2; exit 0;; esac");
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(2), |_| None).await;
    let e = all.iter().find(|e| e.engine_id == "codex").unwrap();
    assert_eq!(e.auth, AuthState::SignedIn { method: Some("chatgpt".into()) });
}

#[tokio::test]
async fn codex_signed_out_written_to_stderr_is_signed_out() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    script(&bin.join("codex"), "case \"$1\" in --version) echo 'codex-cli 0.172.0';; login) echo 'Not logged in' >&2; exit 1;; esac");
    let all = gather(home.path(), &path_with(&bin), Duration::from_secs(2), |_| None).await;
    let e = all.iter().find(|e| e.engine_id == "codex").unwrap();
    assert_eq!(e.auth, AuthState::SignedOut);
}

#[test]
fn auth_text_prefers_non_blank_stdout_then_stderr() {
    use tauri_app_lib::engine_status::auth::auth_text;
    assert_eq!(auth_text("{\"loggedIn\":true}", "warning: update available"), "{\"loggedIn\":true}");
    assert_eq!(auth_text("", "Logged in using ChatGPT\n"), "Logged in using ChatGPT\n");
    assert_eq!(auth_text(" \n\t", "Not logged in"), "Not logged in");
    assert_eq!(parse_auth(AuthProbe::CodexText, Some(auth_text("", ""))), AuthState::NotReported);
}

#[tokio::test]
async fn run_capture_both_keeps_each_stream() {
    use tauri_app_lib::engine_status::run::run_capture_both_inheriting;
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("two");
    script(&p, "echo out; echo err >&2; exit 3");
    let got = run_capture_both_inheriting(&p, &[], None, &[], Duration::from_secs(2)).await.expect("the script runs");
    assert!(!got.ok);
    assert_eq!((got.stdout.as_str(), got.stderr.as_str()), ("out\n", "err\n"));
}

// A CLI found only through the merged login-shell PATH is read for version and
// sign-in, and the child gets that PATH: `codex` calls `codex-helper` by bare
// name, so it fails unless `row` passes the merged PATH to the child. This does
// not call `search_path`; that composition is proved by the Finder-launched
// live check.
#[tokio::test]
async fn an_engine_found_only_through_the_merged_login_shell_path_is_read_with_that_path() {
    use tauri_app_lib::engine_status::resolve::{cached_shell_path, merge_paths};
    let t = tempfile::tempdir().unwrap();
    let bin = t.path().join("npm-prefix/bin");
    script(&bin.join("codex-helper"), "case \"$1\" in version) echo 'codex-cli 0.172.0';; status) echo 'Logged in using ChatGPT' >&2;; esac");
    script(&bin.join("codex"), "case \"$1\" in --version) codex-helper version;; login) codex-helper status;; esac");
    let shell = t.path().join("fakeshell");
    script(&shell, &format!("printf '__HANGER_PATH_START__{}:/usr/bin__HANGER_PATH_END__'", bin.display()));
    let cell = tokio::sync::OnceCell::new();
    let from_shell = cached_shell_path(&cell, &shell, Duration::from_secs(2)).await;
    let merged = merge_paths(from_shell.as_deref(), "/usr/bin:/bin");

    let blind = gather(t.path(), "/usr/bin:/bin", Duration::from_secs(2), |_| None).await;
    assert!(!blind.iter().find(|e| e.engine_id == "codex").unwrap().installed);
    let all = gather(t.path(), &merged, Duration::from_secs(2), |_| None).await;
    let e = all.iter().find(|e| e.engine_id == "codex").unwrap();
    assert_eq!(e.version.as_deref(), Some("0.172.0"));
    assert_eq!(e.auth, AuthState::SignedIn { method: Some("chatgpt".into()) });
}
