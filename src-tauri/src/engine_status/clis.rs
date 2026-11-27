//! The engine CLIs Hanger manages: one row per engine that ships a terminal
//! program. The table is data only; running, probing and drawing are done by
//! the callers that read it.

/// How to read an engine's sign-in state from the output of its auth command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthProbe {
    ClaudeJson,
    CodexText,
    OpenCodeJson,
}

/// Where the newest published version of a CLI is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatestSource {
    /// An npm package name.
    Npm(&'static str),
    None,
}

#[derive(Debug)]
pub struct EngineCli {
    /// An `agents::AGENT_CONFIGS` id.
    pub engine_id: &'static str,
    /// Command name, resolved with `resolve::resolve_in`.
    pub bin: &'static str,
    pub latest: LatestSource,
    /// Argv after `bin`, and how to read what it prints.
    pub auth: Option<(&'static [&'static str], AuthProbe)>,
    /// A command the CLI ships for updating itself.
    pub own_update: Option<&'static str>,
    /// Home-relative, resolved through `agents::engine_base`.
    pub settings_files: &'static [&'static str],
}

pub const ENGINE_CLIS: &[EngineCli] = &[
    EngineCli {
        engine_id: "claude-code",
        bin: "claude",
        latest: LatestSource::Npm("@anthropic-ai/claude-code"),
        auth: Some((&["auth", "status"], AuthProbe::ClaudeJson)),
        own_update: None,
        settings_files: &[".claude/settings.json"],
    },
    EngineCli {
        engine_id: "codex",
        bin: "codex",
        latest: LatestSource::Npm("@openai/codex"),
        auth: Some((&["login", "status"], AuthProbe::CodexText)),
        own_update: None,
        settings_files: &[".codex/config.toml"],
    },
    EngineCli {
        engine_id: "gemini",
        bin: "gemini",
        latest: LatestSource::Npm("@google/gemini-cli"),
        auth: None,
        own_update: None,
        settings_files: &[".gemini/settings.json"],
    },
    EngineCli {
        engine_id: "antigravity",
        bin: "agy",
        latest: LatestSource::None,
        auth: None,
        own_update: None,
        // No documented settings file; add one when a source is cited.
        settings_files: &[],
    },
    EngineCli {
        engine_id: "opencode",
        bin: "opencode",
        latest: LatestSource::Npm("@opencode/cli"),
        auth: Some((
            &["auth", "list", "--standalone", "--format", "json"],
            AuthProbe::OpenCodeJson,
        )),
        own_update: Some("opencode upgrade"),
        settings_files: &[".config/opencode/opencode.json"],
    },
];

pub fn cli_for(engine_id: &str) -> Option<&'static EngineCli> {
    ENGINE_CLIS.iter().find(|c| c.engine_id == engine_id)
}
