//! The static table of MCP hosts and the files they declare servers in.
//!
//! Pure data — no I/O, no filesystem access. `discover` resolves these
//! entries against a real home directory.

/// What a program does with MCP servers.
///
/// `Agent` hosts also own skills, rules and subagents, so they are valid
/// deploy targets. `McpHost` consumes MCP and nothing else — it must never
/// appear as a target for a skill deployment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKind {
    Agent,
    McpHost,
}

/// One engine's confirmed way of adding and removing a server entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryRow {
    pub host_id: &'static str,
    pub tier: ScopeTier,
    /// A `SOURCES` path for `host_id` at `tier`, relative to the home. `None`:
    /// the engine's own command writes (Claude Code).
    pub file: Option<&'static str>,
    /// Whether the engine expands a variable reference in an env value.
    pub env_refs: bool,
    /// Whether it expands one in a header value.
    pub header_refs: bool,
    /// Whether it reads a URL entry in this shape.
    pub urls: bool,
    /// Engine version and date its live check confirmed the row.
    pub confirmed: &'static str,
}

/// Every engine whose add and remove its own live check has confirmed.
///
/// A host with no row is not written to: Hanger shows its servers and offers
/// no add, copy or remove. A row lands with its live check, and raises the
/// floor in `src/__tests__/brand-coverage.test.ts` in the same commit.
/// Each bool is true only where that engine's live check showed it; the
/// evidence lives in the gitignored `docs/evidence`.
pub const ENTRY_WRITES: &[EntryRow] = &[
    EntryRow { host_id: "claude-code", tier: ScopeTier::User, file: None, env_refs: true, header_refs: true, urls: true, confirmed: "claude 2.1.333, 2026-12-02" },
    EntryRow {
        host_id: "codex",
        tier: ScopeTier::Global,
        file: Some(".codex/config.toml"),
        env_refs: true,
        header_refs: true,
        urls: true,
        confirmed: "codex-cli 0.172.0, 2026-12-02",
    },
    EntryRow {
        host_id: "gemini",
        tier: ScopeTier::Global,
        file: Some(".gemini/settings.json"),
        env_refs: false,
        header_refs: false,
        urls: false,
        confirmed: "gemini 0.71.1, 2026-12-02; env_refs unproven (mcp list starts servers only from a trusted folder); a user-scope server is listed disabled in an untrusted folder",
    },
    EntryRow {
        host_id: "codex",
        tier: ScopeTier::Project,
        file: Some(".codex/config.toml"),
        env_refs: true,
        header_refs: false,
        urls: false,
        confirmed: "codex-cli 0.172.0, 2026-12-02; repository scope, trusted repo",
    },
    EntryRow {
        host_id: "gemini",
        tier: ScopeTier::Project,
        file: Some(".gemini/settings.json"),
        env_refs: true,
        header_refs: false,
        urls: false,
        confirmed: "gemini 0.71.1, 2026-12-02; repository scope, trusted folder, listed; reference expansion last shown on 0.56.0, 2026-11-28",
    },
    EntryRow {
        host_id: "antigravity",
        tier: ScopeTier::Global,
        file: Some(".gemini/config/mcp_config.json"),
        env_refs: false,
        header_refs: false,
        urls: false,
        confirmed: "agy 1.5.21, 2026-12-02; env_refs unproven (mcp list does not start servers)",
    },
];

/// Engines whose own docs say a bare `$NAME` in an env or header value is expanded. The scan's secret
/// check and the copy path both ask this, so they cannot disagree. Rulings, 2026-11-30:
/// - `gemini`: yes. "POSIX/Bash syntax: `$VARIABLE_NAME` or `${VARIABLE_NAME}`"
///   (github.com/google-gemini/gemini-cli, docs/tools/mcp-server.md, "Environment variable expansion").
///   That section names `env`; headers rest on configuration.md's "String values within your `settings.json`".
///   Gemini's docs give no case rule and say nothing on `args` or `url`; measured, it does expand both
///   spellings in an argument (gemini 0.71.1, 2026-12-02, `substitutes_in_launch`). Reading only an
///   upper-case `$NAME`, and only in `env` and `headers`, is Hanger's own narrowing
///   (`findings::bare_ref_name`), not Gemini's: a lower-case `$word` is judged as a possible secret
///   (geminicli.com/docs/tools/mcp-server, read 2026-11-30).
/// - `claude-code`: no. Its two forms are `${VAR}` and `${VAR:-default}`; bare `$VAR` is not mentioned
///   (code.claude.com/docs/en/mcp, "Environment variable expansion in .mcp.json").
/// - `codex`: no. It names variables (`env_vars`, `bearer_token_env_var`, `env_http_headers`) and documents
///   no expansion in `env` or `http_headers` (learn.chatgpt.com/docs/config-file/config-reference).
/// - `antigravity`: no. `env` and `headers` are documented with literal examples and no expansion
///   (antigravity.google/docs/mcp?tab=cli).
/// Any other host is treated as not expanding; a bare `$NAME` there is a literal.
pub fn expands_bare_ref(host_id: &str) -> bool {
    host_id == "gemini"
}

/// Whether the engine itself replaces a variable reference in a server's command and arguments when it
/// starts the server: `${NAME}` (`bare` false) or `$NAME` (`bare` true). Measured with a server whose
/// argument held a reference and the engine's own listing, 2026-12-02
/// (docs/diagnostics/2026-12-02-add-server-live-checks.md, disagreement 3):
/// - `claude-code` 2.1.333: `${NAME}` yes; a bare `$NAME` reaches the server literally.
/// - `gemini` 0.71.1: both.
/// - `codex` and `antigravity`: not measured (neither starts a server on a listing), so no claim: false.
pub fn substitutes_in_launch(host_id: &str, bare: bool) -> bool {
    match host_id {
        "claude-code" => !bare,
        "gemini" => true,
        _ => false,
    }
}

/// Which of the three upstream MCP scopes a source populates.
///
/// `Global` is Hanger's machine-wide tier. `User` and `Local` are Claude
/// Code's own terms: user-tier loads everywhere, local-tier loads only in the
/// project it is keyed to, and both live in `~/.claude.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScopeTier {
    Global,
    User,
    Local,
    Project,
}

/// The shape of a config file's server declarations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// `{"mcpServers": {name: {...}}}` — the common case.
    McpServers,
    /// `{"servers": {name: {type, ...}}}` — VS Code.
    VsCodeServers,
    /// `[mcp_servers.name]` TOML tables — Codex.
    CodexToml,
    /// `{"context_servers": {name: {...}}}` — Zed.
    ZedContextServers,
    /// `mcpServers` plus `projects[abs_path].mcpServers` — Claude Code.
    ClaudeJson,
    /// `claudeAiMcpEverConnected` — account-level Claude.ai connectors.
    ///
    /// These run on Anthropic's servers, so no config file describes them and
    /// nothing local can be started. The breadcrumb is the only on-disk trace
    /// they exist, and without it Hanger claims to show every MCP server while
    /// omitting them.
    ClaudeAiConnectors,
    /// `{"mcp": {name: {type: "local"|"remote", ...}}}` — OpenCode, and Kilo
    /// Code, whose v7 config is OpenCode-derived and uses the same key.
    OpenCodeMcp,
    /// `{"amp.mcpServers": {name: {...}}}` — Amp nests its servers under a
    /// dotted key inside a general settings file rather than owning the file.
    AmpSettingsKey,
    /// A format Hanger detects but deliberately does not parse.
    ///
    /// Zero servers and "we cannot read this file" are indistinguishable to a
    /// user, and the second is a fact about Hanger rather than about their
    /// machine. Naming it turns a silent gap into a stated one, and every
    /// engine that ships after us inherits the honest state rather than
    /// looking broken.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceLocation {
    /// Path is relative to the home directory.
    HomeRelative,
    /// Path is relative to a repository root.
    RepoRelative,
    /// Path is relative to the filesystem root — managed and system-wide
    /// configuration. Stored WITHOUT a leading slash: `Path::join` on an
    /// absolute path discards the base, which would defeat the system root
    /// `discover_machine_at` passes and silently read the host.
    SystemAbsolute,
    /// Path is read in every ancestor directory strictly between a repository
    /// root and the home directory. The root itself is covered by the project
    /// pass's walk sweep, and home by a `HomeRelative` row, so this class
    /// covers only the levels in between — which Claude Code's ancestor walk
    /// reaches (measured 2026-08-27) and nothing else expressed.
    RepoAncestors,
}

#[derive(Debug, Clone, Copy)]
pub struct McpHost {
    pub id: &'static str,
    pub display_name: &'static str,
    pub kind: HostKind,
}

#[derive(Debug, Clone, Copy)]
pub struct McpSource {
    pub host_id: &'static str,
    pub location: SourceLocation,
    /// Relative to whichever base `location` names — home, a repo root, or
    /// the filesystem root. A `*` segment marks a glob.
    pub path: &'static str,
    pub tier: ScopeTier,
    pub dialect: Dialect,
}

pub const HOSTS: &[McpHost] = &[
    McpHost { id: "claude-code", display_name: "Claude Code", kind: HostKind::Agent },
    McpHost { id: "codex", display_name: "Codex", kind: HostKind::Agent },
    McpHost { id: "gemini", display_name: "Gemini CLI", kind: HostKind::Agent },
    McpHost { id: "antigravity", display_name: "Antigravity CLI", kind: HostKind::Agent },
    McpHost { id: "claude-desktop", display_name: "Claude Desktop", kind: HostKind::McpHost },
    McpHost { id: "vscode", display_name: "VS Code", kind: HostKind::McpHost },
    McpHost { id: "cursor", display_name: "Cursor", kind: HostKind::McpHost },
    // Rebranded from Windsurf on 2026-06-02. The id stays `windsurf` because
    // it keys existing rows and ids are internal; only the label is user-
    // facing, and it names a product that no longer exists.
    McpHost { id: "windsurf", display_name: "Devin Desktop", kind: HostKind::McpHost },
    McpHost { id: "zed", display_name: "Zed", kind: HostKind::McpHost },
    // Account-level, not machine configuration. Its servers run on
    // Anthropic's infrastructure; only the fact of connection is on disk.
    McpHost { id: "claude-ai", display_name: "Claude.ai", kind: HostKind::McpHost },
    McpHost { id: "kiro", display_name: "Kiro", kind: HostKind::Agent },
    McpHost { id: "trae", display_name: "Trae", kind: HostKind::Agent },
    McpHost { id: "opencode", display_name: "OpenCode", kind: HostKind::Agent },
    McpHost { id: "amp", display_name: "Amp", kind: HostKind::Agent },
    McpHost { id: "roocode", display_name: "Roo Code", kind: HostKind::Agent },
    McpHost { id: "kilocode", display_name: "Kilo Code", kind: HostKind::Agent },
    McpHost { id: "cline", display_name: "Cline", kind: HostKind::Agent },
];

/// Local bridges that proxy a remote MCP endpoint over stdio.
///
/// A table rather than a literal buried in the parser: `mcp-remote` is the
/// common wrapper today and others will appear, and adding one must be a row.
pub const BRIDGES: &[&str] = &["mcp-remote"];

/// Runners that precede the real program in a launch.
pub const RUNNERS: &[&str] = &["npx", "bunx", "uvx", "pnpm", "yarn"];

use Dialect::*;
use ScopeTier::*;
use SourceLocation::*;

pub const SOURCES: &[McpSource] = &[
    // Claude Code — user tier and local tier share one file.
    McpSource { host_id: "claude-code", location: HomeRelative, path: ".claude.json", tier: User, dialect: ClaudeJson },
    McpSource { host_id: "claude-code", location: HomeRelative, path: ".claude.json", tier: Local, dialect: ClaudeJson },
    // ~/.mcp.json — reached by Claude Code's ancestor walk from any project
    // under $HOME (measured 2026-08-27; the docs say "project root" and are
    // incomplete). Global by ruling: it reaches every project under home.
    // Mid-tree .mcp.json files are the RepoAncestors row in Plan B.
    McpSource { host_id: "claude-code", location: HomeRelative, path: ".mcp.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "claude-code", location: HomeRelative, path: ".claude/mcp.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "claude-code", location: HomeRelative, path: ".claude/settings.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "claude-code", location: HomeRelative, path: ".claude/plugins/marketplaces/*/.mcp.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "claude-code", location: RepoRelative, path: ".mcp.json", tier: Project, dialect: McpServers },
    McpSource { host_id: "claude-code", location: RepoAncestors, path: ".mcp.json", tier: Project, dialect: McpServers },
    McpSource { host_id: "claude-code", location: RepoRelative, path: ".claude/settings.json", tier: Project, dialect: McpServers },

    // Managed MCP servers — a deployed, fleet-wide server set, same format as
    // a project .mcp.json (code.claude.com/docs/en/managed-mcp, fetched
    // 2026-08-27). KNOWN GAP: when this file exists it takes EXCLUSIVE
    // control and suppresses every other source, which Hanger reads but does
    // not model — it will list the suppressed sources as reaching. Karthik's
    // ruling 2026-08-27: ship the read now, record the gap
    // (docs/roadmap.md, reach-state entry).
    McpSource { host_id: "claude-code", location: SystemAbsolute, path: "Library/Application Support/ClaudeCode/managed-mcp.json", tier: Global, dialect: McpServers },

    // Claude.ai — account-level connectors, not machine configuration.
    McpSource { host_id: "claude-ai", location: HomeRelative, path: ".claude.json", tier: Global, dialect: ClaudeAiConnectors },

    // Codex
    McpSource { host_id: "codex", location: HomeRelative, path: ".codex/config.toml", tier: Global, dialect: CodexToml },
    McpSource { host_id: "codex", location: RepoRelative, path: ".codex/config.toml", tier: Project, dialect: CodexToml },

    // Gemini
    McpSource { host_id: "gemini", location: HomeRelative, path: ".gemini/settings.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "gemini", location: RepoRelative, path: ".gemini/settings.json", tier: Project, dialect: McpServers },

    // Gemini's system tier — outranks workspace and user, and MERGES with
    // them rather than suppressing (gemini-cli docs/cli/enterprise.md,
    // fetched 2026-08-27), so listing it alongside the others is accurate.
    McpSource { host_id: "gemini", location: SystemAbsolute, path: "Library/Application Support/GeminiCli/settings.json", tier: Global, dialect: McpServers },

    // Antigravity CLI. `agy` 1.5.18 lists the servers in this file and no
    // other: not `~/.gemini/antigravity/mcp_config.json`, not Gemini CLI's
    // settings (docs/plans/2026-11-27-antigravity-engine.md, Evidence).
    McpSource { host_id: "antigravity", location: HomeRelative, path: ".gemini/config/mcp_config.json", tier: Global, dialect: McpServers },

    // Claude Desktop
    McpSource { host_id: "claude-desktop", location: HomeRelative, path: "Library/Application Support/Claude/claude_desktop_config.json", tier: Global, dialect: McpServers },

    // VS Code
    //
    // The Copilot harness reads `$COPILOT_HOME/mcp-config.json` ("or
    // `~/.copilot/mcp-config.json` when `COPILOT_HOME` is unset") and
    // "`.mcp.json` at the workspace root"; "Both files use a top-level
    // `mcpServers` object" (code.visualstudio.com/docs/agents/reference/
    // mcp-configuration, page dated 11/18/2026, fetched 2026-11-25).
    // COPILOT_HOME is honoured through `agents::CONFIG_DIR_ENVS` (ruling 24).
    // Global, like every other host's home-wide file; `User` is Claude Code's
    // own term for `~/.claude.json`.
    //
    // KNOWN LIMIT: VS Code now has two dialects at Global (`McpServers` here,
    // `VsCodeServers` in the profile rows below) and two at Project, so
    // `switch::context::dialect_of` answers `None` for vscode at either tier.
    // That is the "not a guess" answer, never a wrong dialect, and it matters
    // only to a flag switch, which vscode has no `SWITCHES` row for.
    McpSource { host_id: "vscode", location: HomeRelative, path: ".copilot/mcp-config.json", tier: Global, dialect: McpServers },
    // Workspace root only: the docs name no ancestor walk, so there is no
    // `RepoAncestors` row for vscode (Claude Code's own walk is its row above).
    //
    // KNOWN LIMIT: this is the same file as Claude Code's `.mcp.json` row, so
    // a server in it is two registrations (one per host) with one
    // `RegistrationKey` — `{config_path}:{server_name}` names no host. The
    // file still counts once (`coverage`, `servers::file_count`), but the
    // server's `registrations` list carries the same key twice, and a lookup
    // by key (`discover::resolve_registration`) answers with Claude Code's
    // row, which comes first. docs/roadmap.md, MCP section.
    McpSource { host_id: "vscode", location: RepoRelative, path: ".mcp.json", tier: Project, dialect: McpServers },
    // The `servers` files below belong to the Local harness, which the same
    // page calls deprecated and "will be removed in February 2027". Still
    // read until then.
    McpSource { host_id: "vscode", location: HomeRelative, path: "Library/Application Support/Code/User/mcp.json", tier: Global, dialect: VsCodeServers },
    // Per-profile servers — each VS Code profile carries its own mcp.json
    // (code.visualstudio.com MCP docs, fetched 2026-08-27). Same dialect as
    // the default profile's User/mcp.json above.
    McpSource { host_id: "vscode", location: HomeRelative, path: "Library/Application Support/Code/User/profiles/*/mcp.json", tier: Global, dialect: VsCodeServers },
    McpSource { host_id: "vscode", location: RepoRelative, path: ".vscode/mcp.json", tier: Project, dialect: VsCodeServers },

    // Cursor
    McpSource { host_id: "cursor", location: HomeRelative, path: ".cursor/mcp.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "cursor", location: RepoRelative, path: ".cursor/mcp.json", tier: Project, dialect: McpServers },

    // Devin Desktop (formerly Windsurf).
    // Legacy Cascade agent — still read, so still declared.
    McpSource { host_id: "windsurf", location: HomeRelative, path: ".codeium/windsurf/mcp_config.json", tier: Global, dialect: McpServers },
    // Devin Local, the default agent for new tabs. Without these three a
    // Devin Desktop user on the default agent sees zero servers.
    McpSource { host_id: "windsurf", location: HomeRelative, path: ".config/devin/config.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "windsurf", location: RepoRelative, path: ".devin/config.json", tier: Project, dialect: McpServers },
    McpSource { host_id: "windsurf", location: RepoRelative, path: ".devin/mcp_config.json", tier: Project, dialect: McpServers },

    // Zed
    McpSource { host_id: "zed", location: HomeRelative, path: ".config/zed/settings.json", tier: Global, dialect: ZedContextServers },

    // Kiro
    McpSource { host_id: "kiro", location: HomeRelative, path: ".kiro/settings/mcp.json", tier: Global, dialect: McpServers },
    McpSource { host_id: "kiro", location: RepoRelative, path: ".kiro/settings/mcp.json", tier: Project, dialect: McpServers },

    // Trae
    McpSource { host_id: "trae", location: RepoRelative, path: ".trae/mcp.json", tier: Project, dialect: McpServers },

    // OpenCode
    McpSource { host_id: "opencode", location: HomeRelative, path: ".config/opencode/opencode.json", tier: Global, dialect: OpenCodeMcp },
    McpSource { host_id: "opencode", location: RepoRelative, path: "opencode.json", tier: Project, dialect: OpenCodeMcp },

    // Amp — servers nest inside a settings file Amp does not own.
    McpSource { host_id: "amp", location: HomeRelative, path: ".config/amp/settings.json", tier: Global, dialect: AmpSettingsKey },

    // Roo Code
    McpSource { host_id: "roocode", location: RepoRelative, path: ".roo/mcp.json", tier: Project, dialect: McpServers },

    // Kilo Code — JSONC. `discover.rs` reads every source that resolves to an
    // existing file and appends all registrations; Hanger enforces no
    // precedence between `.kilo/kilo.jsonc` and the root `kilo.jsonc` below.
    // Kilo Code itself prefers `.kilo/kilo.jsonc` when both are present, but
    // a user with both and an overlapping server name sees both entries here.
    McpSource { host_id: "kilocode", location: HomeRelative, path: ".config/kilo/kilo.jsonc", tier: Global, dialect: OpenCodeMcp },
    McpSource { host_id: "kilocode", location: RepoRelative, path: ".kilo/kilo.jsonc", tier: Project, dialect: OpenCodeMcp },
    McpSource { host_id: "kilocode", location: RepoRelative, path: "kilo.jsonc", tier: Project, dialect: OpenCodeMcp },

    // Cline — its MCP settings live in VS Code's extension storage, keyed by
    // an extension id that can change. Declared explicitly so a change breaks
    // a test rather than silently reporting zero servers.
    McpSource { host_id: "cline", location: HomeRelative, path: "Library/Application Support/Code/User/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json", tier: Global, dialect: McpServers },

    // Continue is NOT registered here. Its format and path were verified
    // against upstream docs and qualify ("YAML at a path we can name" —
    // ~/.continue/config.yaml, top-level `mcpServers` key), but adding the
    // HOSTS entry fails `src/__tests__/brand-coverage.test.ts`, which
    // requires every host id to resolve to a mark in `src/data/brands.ts` —
    // a file outside this task's touch scope. See docs/roadmap.md.
];

impl McpHost {
    /// The stable `engines.key` for this host.
    ///
    /// The database uses underscores where registry ids use hyphens.
    pub fn engine_key(&self) -> String {
        self.id.replace('-', "_")
    }
}

pub fn host_by_id(id: &str) -> Option<&'static McpHost> {
    HOSTS.iter().find(|h| h.id == id)
}

/// Resolve a host from its `engines.key`.
///
/// `kind` is derived through this lookup rather than stored as a column.
/// Whether VS Code is an MCP-only host is a fact about VS Code, fixed at
/// compile time — not per-machine state. Persisting it would duplicate this
/// table inside SQLite, put the two copies out of sync the moment one changed,
/// and demand a schema migration to correct what is really a typo in a
/// constant.
pub fn host_by_engine_key(key: &str) -> Option<&'static McpHost> {
    HOSTS.iter().find(|h| h.engine_key() == key)
}

/// How one engine is told that a server is off.
///
/// A kind per mechanism rather than one flag for every host, because the
/// engines do not agree and a wrong guess is not harmless: of four engines
/// measured, one honours a key in the file, one ignores it and starts the
/// server anyway, one refuses to load its whole config over it, and one
/// could not be confirmed either way. The runs are in
/// `docs/plans/2026-11-24-context-control-engine-matrix.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchKind {
    /// `enabled = false` in the server's table or object.
    ///
    /// Codex reads this key and lists the server as `disabled` (engine
    /// matrix, "Codex — honoured").
    EnabledKey,
    /// `"disabled": true` in the server's object.
    ///
    /// The other spelling of the same idea, and the one the engine matrix's
    /// check sheets try by hand for Cursor, Claude Desktop and VS Code. The
    /// same matrix shows Gemini CLI rejecting this key and Claude Code
    /// ignoring it, so a host gets it only after its own check passes.
    /// Antigravity CLI's did (engine matrix, "Antigravity CLI").
    ///
    /// Only `disabled` is read and written: `agy` ignores `enabled`, listing
    /// `"enabled": false` as enabled (Karthik's ruling, 2026-11-27, Q6 of
    /// `docs/plans/2026-11-27-antigravity-engine.md`). A future host that
    /// honours both spellings gets a kind of its own.
    DisabledKey,
    /// `claude mcp remove` / `claude mcp add-json`, config kept in Hanger's stash.
    ///
    /// Claude Code has no machine-wide flag and ignores one written into
    /// `~/.claude.json` (engine matrix, "Claude Code — a flag is ignored;
    /// remove and restore round-trips"). Off is therefore a removal through
    /// its own command, and on is a restore of the entry Hanger kept.
    ClaudeCli,
    /// `{"<name>": {"enabled": false}}` in `~/.gemini/mcp-server-enablement.json`.
    ///
    /// Gemini CLI keeps on and off in a state file of its own, beside its
    /// settings and outside the server's declaration. Its command for this,
    /// `gemini mcp disable`, fails for every server on 0.56.0 and exits 0, so
    /// the file is written directly (engine matrix, "Gemini CLI"; ruling 13 in
    /// `docs/plans/2026-11-24-context-control.md`). The file is keyed by
    /// server name alone: one entry covers every Gemini server of that name,
    /// at any scope.
    GeminiEnablementFile,
}

/// One engine's confirmed way of switching a server off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchRow {
    pub host_id: &'static str,
    pub kind: SwitchKind,
    /// Which tiers this mechanism covers.
    pub tiers: &'static [ScopeTier],
    /// Engine version and date the engine's own listing confirmed it.
    pub confirmed: &'static str,
}

/// Every engine with a way of switching a server off that its own `mcp list`
/// has confirmed.
///
/// A host with no row is read-only: Hanger shows its servers and offers no
/// switch. A row is added only with the engine's own listing as evidence —
/// vendor documentation alone is not enough — and each row here is a section
/// of `docs/plans/2026-11-24-context-control-engine-matrix.md`.
pub const SWITCHES: &[SwitchRow] = &[
    // "Codex — honoured". The global file was measured for the matrix; a
    // trusted project's `.codex/config.toml` reads `disabled` the same way
    // (ruling 14 in `docs/plans/2026-11-24-context-control.md`).
    SwitchRow { host_id: "codex", kind: SwitchKind::EnabledKey, tiers: &[Global, Project], confirmed: "codex-cli 0.171.0, 2026-11-24" },
    // "Claude Code — a flag is ignored; remove and restore round-trips". User
    // scope only: that is the scope the round trip was measured at, so a
    // project's `.mcp.json` server and a local-scope server get no switch.
    SwitchRow { host_id: "claude-code", kind: SwitchKind::ClaudeCli, tiers: &[User], confirmed: "claude 2.1.331, 2026-11-24" },
    // "Gemini CLI — … its own file works". Global only, because the state
    // file is keyed by name: a switch offered on one project's server would
    // reach every project's server of that name (ruling 18 in the plan).
    SwitchRow { host_id: "gemini", kind: SwitchKind::GeminiEnablementFile, tiers: &[Global], confirmed: "gemini 0.56.0, 2026-11-24" },
    // "Antigravity CLI: a disabled key in the entry is honoured; enabled is
    // ignored". `agy mcp list` on a throwaway home listed `"disabled": true`
    // as disabled and `"disabled": false` as enabled. Global only: the
    // workspace `.agents/mcp_config.json` is not a source yet, and `mcp list`
    // did not show it when measured.
    SwitchRow { host_id: "antigravity", kind: SwitchKind::DisabledKey, tiers: &[Global], confirmed: "agy 1.5.18, 2026-11-27" },
    // OpenCode has no row. Its config reader accepts `"enabled": false`, but
    // `opencode mcp list` could not be isolated to confirm it (engine matrix,
    // "OpenCode").
];

/// The row that switches `host_id`'s servers at `tier`, or `None` where
/// Hanger has no confirmed way to switch them.
pub fn switch_for(host_id: &str, tier: ScopeTier) -> Option<&'static SwitchRow> {
    SWITCHES.iter().find(|row| row.host_id == host_id && row.tiers.contains(&tier))
}

/// How one engine is told, for one project only, that a server is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSwitchKind {
    /// `projects[<real path>].disabledMcpServers` in `~/.claude.json`.
    ClaudeProjectList,
    /// A server's `enabled` key in the repo's own `.codex/config.toml`.
    CodexProjectFile,
    /// The `mcp.excluded` list in the repo's own `.gemini/settings.json`.
    GeminiProjectExcluded,
}

/// One engine's confirmed per-project switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectSwitchRow {
    pub host_id: &'static str,
    pub kind: ProjectSwitchKind,
    /// The item tiers the override reaches.
    pub tiers: &'static [ScopeTier],
    /// Engine version and date its own listing confirmed it.
    pub confirmed: &'static str,
}

/// Every engine with a per-project switch its own listing has confirmed.
///
/// A row lands with the writer that uses it, so a row never claims a switch
/// Hanger cannot yet make. Claude Code's, Codex's and Gemini CLI's are here.
pub const PROJECT_SWITCHES: &[ProjectSwitchRow] = &[
    ProjectSwitchRow {
        host_id: "claude-code",
        kind: ProjectSwitchKind::ClaudeProjectList,
        tiers: &[ScopeTier::User],
        confirmed: "claude 2.1.332, 2026-11-28, throwaway HOME; /mcp disable read from its source and a live write, mcp get and Undo checked, 2026-11-28",
    },
    ProjectSwitchRow {
        host_id: "codex",
        kind: ProjectSwitchKind::CodexProjectFile,
        tiers: &[ScopeTier::Global, ScopeTier::Project],
        confirmed: "codex-cli 0.172.0, 2026-11-28, throwaway HOME",
    },
    ProjectSwitchRow {
        host_id: "gemini",
        kind: ProjectSwitchKind::GeminiProjectExcluded,
        tiers: &[ScopeTier::Global, ScopeTier::Project],
        confirmed: "gemini 0.56.0, 2026-11-28, throwaway HOME",
    },
];

/// The row that switches `host_id`'s servers at `tier` for one project.
pub fn project_switch_for(host_id: &str, tier: ScopeTier) -> Option<&'static ProjectSwitchRow> {
    PROJECT_SWITCHES.iter().find(|row| row.host_id == host_id && row.tiers.contains(&tier))
}
