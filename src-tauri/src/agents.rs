//! Which agent owns a path, and which agents can merely read it.
//!
//! Pure data and one pure function — no I/O, no filesystem access. Shaped
//! after `mcp::registry::SOURCES`, the proven in-repo pattern for a static
//! table that several call sites must agree on.
//!
//! Ownership is exclusive: exactly one agent owns a path, or none does.
//! Reach is not: several agents read the vendor-neutral `.agents/`
//! convention, so nobody owns it and it belongs to the shared store
//! (`engine_id: None`, which is what `scanner.rs`'s store registration has
//! always said). Getting these two confused is the defect this module
//! replaces: `.agents/` was Gemini's `footprint_dir`, so Zed and Amp assets
//! filed under "Gemini / Antigravity".

use std::path::{Component, Path, PathBuf};

/// The vendor-neutral shared directory. Owned by no agent, read by several.
pub const SHARED_AGENTS_DIR: &str = ".agents";

pub struct AgentConfig {
    pub id: &'static str,
    pub name: &'static str,
    /// Home-relative roots this agent owns. First is canonical.
    pub global_roots: &'static [&'static str],
    /// Repo-relative roots this agent owns.
    pub project_roots: &'static [&'static str],
    /// Category → subpath under each root. `None` = agent has no such category.
    pub skills: Option<&'static str>,
    pub rules: Option<&'static str>,
    pub subagents: Option<&'static str>,
    /// True when this agent reads the vendor-neutral `.agents/` convention.
    /// This is a *reach* edge and never implies ownership.
    pub reads_agents_dir: bool,
    /// Home-relative files whose existence proves this agent is installed,
    /// for an agent that owns no directory of its own.
    ///
    /// Detection and ownership are separate: `global_roots` says "assets here
    /// are mine", this says only "I am on this machine". Zed is the case the
    /// roots-only shape had no slot for — it replaced its own rules library
    /// with the shared convention, so it owns nothing to be found by
    /// (spec §4.4, §5), and without a detection signal it can never appear in
    /// the UI at all, not even as a reach tile. Everyone else leaves this
    /// empty and is found by their own root.
    pub detect_files: &'static [&'static str],
    /// Root-relative files, any one of which must sit in a root for it to
    /// count as this engine's. Empty means the root alone is enough.
    ///
    /// For a root another program also creates: `agy` makes `~/.gemini` for
    /// its own `~/.gemini/config`, so the folder alone would show Gemini CLI
    /// on an Antigravity-only machine. `gemini` leaves `settings.json` or
    /// `projects.json` in it and `agy` leaves neither (measured 2026-11-30,
    /// docs/TODO.md T24). Skills, rules and subagents under a root that fails
    /// this are not scanned for the engine, as for any engine not found.
    pub root_markers: &'static [&'static str],
}

/// Every engine Hanger knows how to read, whether or not it has a folder on
/// this machine. `scanner::get_global_agents` is this list filtered by
/// existence; this one is unfiltered.
///
/// The Global empty state names these ("Hanger looks in your home directory
/// for the folders ... keep there"). That sentence listed three engines by
/// hand and went stale the moment `AGENT_CONFIGS` grew past them, so the copy
/// reads this instead and the table below stays the only place the roster is
/// written down. `global_config_path` is None by construction: nothing here
/// was found, these are the ones being looked for.
pub fn known_engines() -> Vec<crate::domain::Agent> {
    AGENT_CONFIGS
        .iter()
        .map(|config| crate::domain::Agent {
            id: config.id.to_string(),
            name: config.name.to_string(),
            global_config_path: None,
            project_footprints: Vec::new(),
        })
        .collect()
}

/// Every standard, home-relative location Hanger checks for a known engine:
/// each entry's owned folders (`global_roots`) plus, for an engine that owns
/// no directory of its own, its file-only detection signal (`detect_files`)
/// — the same two signals `scanner::get_global_agents` reads to decide
/// whether an engine is installed.
///
/// A pure count off the registry, not a probe of any real filesystem: backs
/// Appendix A.2's "Checked {n} locations" line, so a new `AGENT_CONFIGS` row
/// grows the number with no other edit (§6.5's second exit criterion).
pub fn known_engine_locations() -> Vec<&'static str> {
    AGENT_CONFIGS
        .iter()
        .flat_map(|c| c.global_roots.iter().chain(c.detect_files.iter()).copied())
        .collect()
}

/// Resolve each location through `engine_base`, deduplicate on the resolved
/// path, and sanitise the list for display.
///
/// Split out from `known_engine_locations()` so the dedup can be proven
/// directly: no two `AGENT_CONFIGS` rows share a root today, so a test
/// against the real table alone could never exercise the collapse — this
/// takes an explicit `rels` so one can hand it a synthetic duplicate.
/// Deduplicates on the *resolved* `PathBuf`, not the relative string or the
/// sanitised output — two different relative roots that happen to resolve
/// to the same place (a symlinked home, say) also collapse correctly, and
/// sanitising first would risk the same basename-collision problem
/// `CheckedFile::path`'s doc comment already records for `mcp::discover`.
/// `engine_base`, not `home.join`: this list backs the "[Show locations]"
/// disclosure, and with a variable set, detection itself resolves each root
/// through `engine_base` — a plain home-join here would name a location
/// Hanger never actually checked (review finding, Important 2).
pub fn dedupe_and_sanitise_locations(home: &Path, rels: &[&str]) -> Vec<String> {
    let mut seen: std::collections::BTreeSet<std::path::PathBuf> = std::collections::BTreeSet::new();
    for rel in rels {
        seen.insert(engine_base(home, rel));
    }
    seen.into_iter()
        .map(|p| crate::preferences::sanitise_path(&p.to_string_lossy()))
        .collect()
}

pub const AGENT_CONFIGS: &[AgentConfig] = &[
    AgentConfig {
        id: "claude-code",
        name: "Claude Code",
        global_roots: &[".claude", ".config/claude"],
        project_roots: &[".claude"],
        skills: Some("skills"),
        rules: Some("rules"),
        subagents: Some("agents"),
        reads_agents_dir: true,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "codex",
        name: "Codex",
        global_roots: &[".codex"],
        project_roots: &[".codex"],
        skills: Some("skills"),
        rules: None,
        subagents: Some("agents"),
        reads_agents_dir: false,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "gemini",
        name: "Gemini CLI",
        global_roots: &[".gemini"],
        project_roots: &[".gemini"],
        skills: Some("skills"),
        rules: None,
        subagents: None,
        reads_agents_dir: true,
        detect_files: &[],
        root_markers: &["settings.json", "projects.json"],
    },
    // Antigravity CLI (`agy`) reads `~/.gemini/config`, inside Gemini CLI's
    // `~/.gemini`; the longer root wins in `engine_for_path`, so the split is
    // by directory. Its workspace is the shared `.agents/`, so it owns no
    // project directory. `reads_agents_dir` rests on `agy`'s own changelog
    // (1.5.16, "discovery of user-global skills in ~/.agents/skills") and the
    // vendor docs, not a measurement (Karthik's ruling, 2026-11-27, Q2 of
    // docs/plans/2026-11-27-antigravity-engine.md).
    AgentConfig {
        id: "antigravity",
        name: "Antigravity CLI",
        global_roots: &[".gemini/config"],
        project_roots: &[],
        skills: Some("skills"),
        rules: Some("rules"),
        subagents: Some("agents"),
        reads_agents_dir: true,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "kiro",
        name: "Kiro",
        global_roots: &[".kiro"],
        project_roots: &[".kiro"],
        skills: Some("skills"),
        rules: Some("steering"),
        subagents: Some("agents"),
        reads_agents_dir: false,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "trae",
        name: "Trae",
        global_roots: &[".trae"],
        project_roots: &[".trae"],
        skills: Some("skills"),
        rules: Some("rules"),
        // Trae's subagents directory is unconfirmed in vendor docs, so it
        // ships without subagent support rather than on a guess (spec §11).
        subagents: None,
        reads_agents_dir: false,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "opencode",
        name: "OpenCode",
        global_roots: &[".config/opencode"],
        project_roots: &[".opencode"],
        skills: None,
        rules: None,
        subagents: Some("agent"),
        reads_agents_dir: false,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "amp",
        name: "Amp",
        global_roots: &[".config/amp"],
        project_roots: &[".amp"],
        skills: None,
        rules: None,
        subagents: None,
        // Amp defaults to the shared convention — that is where its skills
        // live, and reach is how the UI expresses it.
        reads_agents_dir: true,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "zed",
        name: "Zed",
        // Zed owns nothing. It replaced its own Rules Library with the
        // vendor-neutral convention, and is detected by
        // ~/.config/zed/settings.json, already in mcp::registry::SOURCES.
        global_roots: &[],
        project_roots: &[],
        skills: None,
        rules: None,
        subagents: None,
        reads_agents_dir: true,
        // The only row that needs this. Owning nothing means nothing to find
        // it by, so without the settings file Zed is invisible everywhere —
        // no engines row, therefore no reach tile, therefore absent from a UI
        // the spec says it appears throughout (§5).
        detect_files: &[".config/zed/settings.json"],
        root_markers: &[],
    },
    AgentConfig {
        id: "roocode",
        // Upstream archived 2026-05-15; built for the assets already on disk,
        // not for growth. Roo Code passed 3M installs, and archiving a
        // repository does not delete anything from a user's machine.
        name: "Roo Code",
        global_roots: &[".roo"],
        project_roots: &[".roo"],
        skills: Some("skills"),
        rules: Some("rules"),
        subagents: None,
        reads_agents_dir: true,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "kilocode",
        // The live successor. It does NOT read `.roo` — it rebuilt its config
        // on an OpenCode base, so it needs its own row.
        name: "Kilo Code",
        global_roots: &[".kilocode"],
        project_roots: &[".kilocode"],
        skills: None,
        rules: Some("rules"),
        subagents: None,
        reads_agents_dir: false,
        detect_files: &[],
        root_markers: &[],
    },
    AgentConfig {
        id: "cline",
        name: "Cline",
        // Three unrelated homes: a vendor dir, a bare rules dir, and a folder
        // under Documents. Longest-root-wins in engine_for_path is what keeps
        // `.clinerules` from being shadowed.
        global_roots: &[".cline", "Documents/Cline"],
        project_roots: &[".cline", ".clinerules"],
        skills: Some("skills"),
        rules: Some("Rules"),
        subagents: None,
        reads_agents_dir: false,
        detect_files: &[],
        root_markers: &[],
    },
];

/// One kind's word in an engine's own docs. `Hangers` means the docs name it
/// the way Hanger does, or no distinct word was found; `Lacks` means the
/// engine has no such kind at all (docs 2026-11-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Hangers,
    Own(&'static str),
    Lacks,
}

/// What an engine calls each of the four kinds, for the category tabs when
/// that engine is picked (round 58; rulings N1-N9 in
/// `docs/plans/2026-11-28-naming-round.md`, "0.9.1 navigation").
///
/// Keyed by `mcp::registry::HOSTS` id, the picked-engine lens's `engine_id`:
/// `AGENT_CONFIGS` ids are a subset, and Cursor, VS Code, Windsurf, Claude
/// Desktop and Claude.ai are hosts with no `AgentConfig`. `source` is
/// mandatory: the URLs the words were read from and the fetch date. An entry
/// of all `Hangers` still cites the pages that showed no distinct word.
pub struct EngineWords {
    pub id: &'static str,
    pub skills: Word,
    pub rules: Word,
    pub subagents: Word,
    pub tools: Word,
    pub source: &'static str,
}

pub const ENGINE_WORDS: &[EngineWords] = &[
    EngineWords {
        id: "claude-code",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Hangers,
        tools: Word::Hangers,
        source: "https://code.claude.com/docs/en/skills https://code.claude.com/docs/en/memory https://code.claude.com/docs/en/sub-agents https://code.claude.com/docs/en/mcp; fetched 2026-11-29",
    },
    EngineWords {
        id: "codex",
        skills: Word::Hangers,
        rules: Word::Own("AGENTS.md"),
        subagents: Word::Own("Custom agents"),
        tools: Word::Hangers,
        source: "https://learn.chatgpt.com/docs/build-skills https://learn.chatgpt.com/docs/agent-configuration/agents-md https://learn.chatgpt.com/docs/subagents https://learn.chatgpt.com/docs/extend/mcp; fetched 2026-11-29",
    },
    EngineWords {
        id: "gemini",
        skills: Word::Hangers,
        rules: Word::Own("Context files"),
        subagents: Word::Lacks,
        tools: Word::Hangers,
        source: "https://geminicli.com/docs/cli/skills https://geminicli.com/docs/cli/gemini-md https://geminicli.com/docs/tools/mcp-server; fetched 2026-11-29",
    },
    EngineWords {
        id: "antigravity",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Hangers,
        tools: Word::Hangers,
        source: "https://antigravity.google/docs/plugins?tab=cli; fetched 2026-11-29",
    },
    EngineWords {
        id: "kiro",
        skills: Word::Hangers,
        rules: Word::Own("Steering"),
        subagents: Word::Own("Custom agents"),
        tools: Word::Hangers,
        source: "https://kiro.dev/docs/skills https://kiro.dev/docs/steering https://kiro.dev/docs/custom-agents/configuration-reference https://kiro.dev/docs/mcp; fetched 2026-11-29",
    },
    EngineWords {
        id: "trae",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Lacks,
        tools: Word::Hangers,
        source: "https://docs.trae.ai/ide/skills https://docs.trae.ai/ide/rules https://docs.trae.ai/ide/model-context-protocol (page titles only); fetched 2026-11-29",
    },
    EngineWords {
        id: "opencode",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Own("Agents"),
        tools: Word::Hangers,
        source: "https://opencode.ai/docs/skills https://opencode.ai/docs/rules https://opencode.ai/docs/agents https://opencode.ai/docs/mcp-servers; fetched 2026-11-29",
    },
    EngineWords {
        id: "amp",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Hangers,
        tools: Word::Hangers,
        source: "https://ampcode.com/manual (navigation only; no distinct word found); fetched 2026-11-29",
    },
    EngineWords {
        id: "zed",
        skills: Word::Hangers,
        rules: Word::Own("Instructions"),
        subagents: Word::Hangers,
        tools: Word::Own("Context servers"),
        source: "https://zed.dev/docs/ai/instructions https://zed.dev/docs/ai/mcp; fetched 2026-11-29",
    },
    EngineWords {
        id: "roocode",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Lacks,
        tools: Word::Hangers,
        source: "https://roocodeinc.github.io/Roo-Code/features (custom modes are a different thing from subagents); fetched 2026-11-29",
    },
    EngineWords {
        id: "kilocode",
        skills: Word::Hangers,
        rules: Word::Own("Custom rules"),
        subagents: Word::Hangers,
        tools: Word::Hangers,
        source: "https://kilo.ai/docs/customize/skills https://kilo.ai/docs/customize/custom-rules https://kilo.ai/docs/customize/custom-subagents; fetched 2026-11-29",
    },
    EngineWords {
        id: "cline",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Lacks,
        tools: Word::Hangers,
        source: "https://docs.cline.bot/customization/skills https://docs.cline.bot/customization/cline-rules https://docs.cline.bot/mcp/mcp-overview; fetched 2026-11-29",
    },
    EngineWords {
        id: "cursor",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Hangers,
        tools: Word::Hangers,
        source: "https://cursor.com/docs/context/skills https://cursor.com/docs/context/rules https://cursor.com/docs/context/subagents https://cursor.com/docs/context/mcp; fetched 2026-11-29",
    },
    EngineWords {
        id: "vscode",
        skills: Word::Hangers,
        rules: Word::Own("Custom instructions"),
        subagents: Word::Own("Custom agents"),
        tools: Word::Hangers,
        source: "https://code.visualstudio.com/docs/copilot/customization/agent-skills https://code.visualstudio.com/docs/copilot/customization/custom-instructions https://code.visualstudio.com/docs/copilot/customization/mcp-servers; fetched 2026-11-29",
    },
    EngineWords {
        id: "windsurf",
        skills: Word::Hangers,
        rules: Word::Hangers,
        subagents: Word::Lacks,
        tools: Word::Hangers,
        source: "https://docs.devin.ai/desktop/cascade/skills https://docs.devin.ai/desktop/cascade/memories https://docs.devin.ai/desktop/cascade/mcp; fetched 2026-11-29",
    },
    EngineWords {
        id: "claude-desktop",
        skills: Word::Lacks,
        rules: Word::Lacks,
        subagents: Word::Lacks,
        tools: Word::Own("Connectors"),
        source: "https://modelcontextprotocol.io/docs/develop/connect-local-servers; fetched 2026-11-29",
    },
    EngineWords {
        id: "claude-ai",
        skills: Word::Lacks,
        rules: Word::Lacks,
        subagents: Word::Lacks,
        tools: Word::Own("Connectors"),
        source: "https://support.claude.com/en/articles/11175166; fetched 2026-11-29",
    },
];

pub fn engine_words(id: &str) -> Option<&'static EngineWords> {
    ENGINE_WORDS.iter().find(|w| w.id == id)
}

/// Engine config directories a user can relocate with an environment
/// variable, as (home-relative root, variable name).
///
/// Each prefix must also be an `AGENT_CONFIGS` global_root or the first folder
/// of a home-relative `mcp::registry::SOURCES` path — a prefix nothing
/// declares would never fire, and `every_env_table_entry_names_a_real_agent_root`
/// pins that. `.copilot` is the second kind (ruling 24, 2026-11-25): it holds
/// VS Code's Copilot MCP file and is no engine's asset root, so relocating it
/// moves that one MCP source and no skill, rule or subagent.
///
/// `.claude.json` is NOT listed here: it is not a directory and not a
/// global_root, so `engine_base` special-cases it below against the same
/// variable. Measured 2026-08-28: with CLAUDE_CONFIG_DIR set, Claude Code
/// reads $DIR/.claude.json and stops reading ~/.claude.json.
///
/// That special case is written table-wide — `engine_base` builds
/// `{prefix}.json` for every row here, so `.codex.json` is equally "handled"
/// in the sense that a rel_path spelled that way would relocate with
/// `CODEX_HOME`. It is inert today only because `.codex.json` names no real
/// file Hanger reads; nothing currently asks `engine_base` for it.
pub const CONFIG_DIR_ENVS: &[(&str, &str)] = &[
    (".claude", "CLAUDE_CONFIG_DIR"),
    (".codex", "CODEX_HOME"),
    // From VS Code's documentation, not measured: "setting COPILOT_HOME
    // replaces the default ~/.copilot location. VS Code does not check both
    // locations" (code.visualstudio.com/docs/agents/reference/
    // mcp-configuration, fetched 2026-11-25).
    (".copilot", "COPILOT_HOME"),
];

/// Where a home-relative engine path actually resolves.
///
/// With no variable set this is exactly `home.join(rel_path)`, which is the
/// property `unset_vars_resolve_against_home_exactly_as_before` pins — this
/// function must be a no-op on a machine that has relocated nothing.
///
/// KNOWN CEILING: Hanger reads only its own process environment. Launched
/// from Finder it inherits launchd's, not the user's shell, so a variable
/// exported in ~/.zshrc is invisible here. Stated in docs/roadmap.md rather
/// than worked around; reading shell init files is guesswork with its own
/// failure modes.
pub fn engine_base(home: &Path, rel_path: &str) -> PathBuf {
    for (prefix, var) in CONFIG_DIR_ENVS {
        // `.claude.json` rides the same variable as `.claude` but is a
        // sibling file, not a child of that directory.
        let dotted = format!("{prefix}.json");
        if rel_path == dotted {
            if let Some(base) = relocated(var) {
                return base.join(&dotted);
            }
            continue;
        }
        // Boundary match: `.claude` must not swallow `.claudia`.
        let is_root = rel_path == *prefix;
        let child = rel_path.strip_prefix(prefix).and_then(|r| r.strip_prefix('/'));
        if !is_root && child.is_none() {
            continue;
        }
        if let Some(base) = relocated(var) {
            return match child {
                Some(rest) => base.join(rest),
                None => base,
            };
        }
    }
    home.join(rel_path)
}

/// An env var's value, ignoring empty strings — an exported-but-empty
/// variable means "unset" far more often than it means "resolve to /".
fn relocated(var: &str) -> Option<PathBuf> {
    std::env::var(var).ok().filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Split a path into its string components, skipping the root and any
/// prefix. Whole-component matching is the point: `contains("/.data")`
/// matches `/srv/database`, which is how a path substring check quietly
/// claims a directory that is not an agent's.
fn components(path: &Path) -> Vec<&str> {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect()
}

/// Does `needle` (a `/`-separated relative root) appear as a run of whole
/// components in `hay`? Returns the index just past the match.
fn match_run(hay: &[&str], needle: &str) -> Option<usize> {
    let want: Vec<&str> = needle.split('/').filter(|s| !s.is_empty()).collect();
    if want.is_empty() || want.len() > hay.len() {
        return None;
    }
    for start in 0..=(hay.len() - want.len()) {
        if hay[start..start + want.len()] == want[..] {
            return Some(start + want.len());
        }
    }
    None
}

/// The agent that owns this path, or `None` when no agent claims it.
///
/// Derived from `AGENT_CONFIGS` — never from a hardcoded substring. Longest
/// root wins, so a vendor root nested inside a project root beats a shorter
/// match. A path under the shared `.agents/` directory always resolves to
/// `None`: it is store-owned (spec §4.4).
pub fn engine_for_path(path: &Path) -> Option<&'static AgentConfig> {
    let comps = components(path);
    if comps.iter().any(|c| *c == SHARED_AGENTS_DIR) {
        return None;
    }

    let mut best: Option<(&'static AgentConfig, usize)> = None;
    for config in AGENT_CONFIGS {
        for root in config.global_roots.iter().chain(config.project_roots.iter()) {
            let depth = root.split('/').filter(|s| !s.is_empty()).count();
            if match_run(&comps, root).is_some() {
                let better = match best {
                    None => true,
                    Some((_, best_depth)) => depth > best_depth,
                };
                if better {
                    best = Some((config, depth));
                }
            }
        }
    }
    best.map(|(c, _)| c)
}

/// The agent that owns this *subagent file*, requiring its containing
/// `agents`-style directory to sit directly under the agent's own root — no
/// intervening directories.
///
/// `engine_for_path` only requires the root to appear *somewhere* in the
/// path, which is correct for skills, rules and tools: a Claude Code plugin
/// legitimately nests a `skills/` directory several levels under `.claude/`.
/// It is wrong for subagents — `.claude/plugins/foo/agents/bar.md` must not
/// resolve as a Claude Code subagent merely because `.claude` and some
/// `agents` directory both appear somewhere in the path. This restores the
/// adjacency the old `contains("/.claude/agents/")` chain enforced by
/// construction, without reintroducing a substring check.
///
/// Unlike `engine_for_path`, this returns on the first `(config, root)` pair
/// whose `root/subagents` needle matches, rather than preferring the longest
/// match. That is safe today only because every config with `subagents:
/// Some(_)` (claude-code, codex, antigravity, kiro, opencode) has a distinct
/// leaf root component name — `.claude`, `.config/claude`, `.codex`,
/// `.gemini/config`, `.kiro`, `.config/opencode`, `.opencode` — so no two
/// configs' needles can both match the same path: `match_run` requires the
/// *whole* needle to equal a contiguous run of components, and none of these
/// needles is a component-wise suffix of another. It would stop being safe the moment two
/// subagent-bearing configs shared a root whose last path segment is the same
/// string (e.g. a future agent rooted at plain `opencode` without the dot, or
/// two configs both rooted at a bare `agents`-adjacent name) — at that point
/// this must switch to longest-root-wins, matching `engine_for_path`.
///
/// This is not just true today: the participant set is not expected to grow
/// either. Roo Code, Kilo Code and Cline — the remaining rows the agent-
/// detection plan adds after this one — all declare `subagents: None`, so
/// the property above survives the rest of the plan as written, not only
/// this snapshot of the table. It grew once since, on 2026-11-27, by
/// Antigravity CLI: its needle `.gemini/config/agents` is no component-wise
/// suffix of another, and Gemini CLI (`.gemini`) declares no subagents.
pub fn subagent_owner_for_path(path: &Path) -> Option<&'static AgentConfig> {
    let comps = components(path);
    if comps.is_empty() || comps.iter().any(|c| *c == SHARED_AGENTS_DIR) {
        return None;
    }
    for config in AGENT_CONFIGS {
        let Some(dir) = config.subagents else { continue };
        for root in config.global_roots.iter().chain(config.project_roots.iter()) {
            let needle = format!("{root}/{dir}");
            // The file itself must be the component immediately after the
            // matched run: the subagents directory holds subagent files
            // directly, not further nesting, and nothing may sit between the
            // root and it.
            if match_run(&comps, &needle) == Some(comps.len() - 1) {
                return Some(config);
            }
        }
    }
    None
}

/// Every agent that reads the shared `.agents/` directory. This is the reach
/// set for store-owned convention assets — never an ownership answer.
pub fn agents_reading_shared_dir() -> Vec<&'static AgentConfig> {
    AGENT_CONFIGS.iter().filter(|c| c.reads_agents_dir).collect()
}

/// Whether this path sits inside the shared `.agents/` store, and if so where
/// inside it — the path below the `.agents` component.
///
/// Ownership and destination are different questions. `engine_for_path`
/// answers "who owns this" with `None` here, correctly (spec §4.4); that is
/// not the same as "there is nowhere to put this". A store asset's
/// destination is the *destination project's own* shared directory, at the
/// same relative place, which is what this returns the tail for.
///
/// Intermediate directories are preserved deliberately: a skill at
/// `~/.agents/skills/foo/SKILL.md` belongs at
/// `<proj>/.agents/skills/foo/SKILL.md`, and flattening it to
/// `<proj>/.agents/SKILL.md` would put a skill body where no agent looks for
/// one. Whole-component matching, never a substring: `contains(".agents")`
/// also matches `~/my.agents-backup`.
///
/// The *first* `.agents` component wins. A nested second one is part of the
/// asset's own layout and travels with it rather than re-rooting the answer.
pub fn shared_agents_subpath(path: &Path) -> Option<std::path::PathBuf> {
    let comps = components(path);
    let at = comps.iter().position(|c| *c == SHARED_AGENTS_DIR)?;
    let below = &comps[at + 1..];
    if below.is_empty() {
        // The container itself, not an asset in it. Nothing to deploy.
        return None;
    }
    Some(below.iter().copied().collect())
}

/// Look up a config by id.
pub fn config_for_id(id: &str) -> Option<&'static AgentConfig> {
    AGENT_CONFIGS.iter().find(|c| c.id == id)
}

/// Rules files that name their own agent. Unlike directories, a rules file is
/// attributed by filename — `.cursorrules` says "Cursor" wherever it sits.
/// `AGENTS.md` is deliberately absent: it is the vendor-neutral convention
/// several agents read, so like `.agents/` it has no owner.
pub const RULE_FILE_OWNERS: &[(&str, &str, &str)] = &[
    (".cursorrules", "cursor", "Cursor"),
    ("copilot-instructions.md", "copilot", "GitHub Copilot"),
];

/// The engine key and display name that own this rules filename, if any.
pub fn engine_for_rule_file(filename: &str) -> Option<(&'static str, &'static str)> {
    RULE_FILE_OWNERS
        .iter()
        .find(|(name, _, _)| *name == filename)
        .map(|(_, key, display)| (*key, *display))
}
