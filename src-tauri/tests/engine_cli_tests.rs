use tauri_app_lib::agents::AGENT_CONFIGS;
use tauri_app_lib::engine_status::clis::{cli_for, LatestSource, ENGINE_CLIS};
use tauri_app_lib::engine_status::install::{claude_channel, install_method, update_command, Channel, InstallMethod};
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
