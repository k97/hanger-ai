use tauri_app_lib::agents::AGENT_CONFIGS;
use tauri_app_lib::engine_status::clis::{cli_for, LatestSource, ENGINE_CLIS};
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
