//! Resolve the registry against a real filesystem.
//!
//! This is the only module in `mcp/` that touches disk. Registry paths are
//! opened DIRECTLY by absolute path and are never handed to the directory
//! walk, which is why `scanner::is_excluded` — and its `Library` term — stays
//! byte-identical. Weakening that guard would be a separate, reportable change.

use std::fs;
use std::path::{Path, PathBuf};

use crate::mcp::dialect::{self, McpServer};
use crate::mcp::registry::{Dialect, McpSource, ScopeTier, SourceLocation, SOURCES};

/// One server as declared by one host in one file.
///
/// The same server name may appear in many registrations — that is the
/// cross-host coverage this feature exists to show, not duplication to
/// collapse.
#[derive(Debug, Clone)]
pub struct Registration {
    pub server: McpServer,
    pub host_id: &'static str,
    pub tier: ScopeTier,
    pub config_path: String,
}

/// Why one config file yielded nothing usable.
///
/// These were four different sentences in one `Vec<String>`. A permissions
/// failure and a malformed file have different fixes — chmod versus an editor —
/// and a user told only "there was a problem" has to guess which.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum ConfigProblemKind {
    /// Permissions, I/O. `detail` carries the OS error.
    Unreadable,
    /// Malformed. `line` carries a location where the parser gives one.
    Unparseable,
    /// The format is known and deliberately not parsed. Produced by
    /// `Dialect::Unsupported` — a config format Hanger detects but does not
    /// read.
    FormatUnread,
    /// Well-formed, zero servers declared.
    DeclaredNothing,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigProblem {
    pub kind: ConfigProblemKind,
    /// Already through `preferences::sanitise_path`.
    pub path: String,
    pub detail: String,
    /// `Unparseable` only, and only when the parser supplies one. `None` means
    /// the view omits the location rather than inventing a number.
    pub line: Option<u32>,
    /// The host's display name (`registry::host_by_id(host_id).display_name`),
    /// resolved here rather than left as a bare id. Appendix A.3's row
    /// (`{engine} · config format not yet supported`) substitutes this field
    /// directly; `no-hardcoded-engine-copy.test.ts` forbids the view layer
    /// from doing the id-to-name lookup itself, and this is the same
    /// resolution `scanner.rs` already does for the same table. Falls back
    /// to the bare id when the registry does not carry it (`read_swept`'s
    /// `host_id: ""` case for an ad-hoc, undeclared sweep file).
    pub engine: String,
}

/// One path `read_one` actually opened, whether or not it yielded a
/// registration or a problem.
///
/// A file that parses cleanly to zero servers and is not `is_mcp_dedicated`
/// leaves no trace in either `registrations` or `problems` — the only place
/// that knows it was looked at is here. Backs Appendix A.1's "Checked {n}
/// config files across {m} engines" line (§6.3 state 2 / A.1).
#[derive(Debug, Clone)]
pub struct CheckedFile {
    pub host_id: &'static str,
    /// The raw, unsanitised path — deliberately not through
    /// `preferences::sanitise_path` here. Sanitising loses information when
    /// the path falls outside `$HOME` (it degrades to `<sanitised>/{filename}`,
    /// which collides two files that merely share a basename — `.claude/
    /// mcp.json` and `.../Code/User/mcp.json` would both sanitise to
    /// `<sanitised>/mcp.json`). `coverage()` dedupes on this raw form and
    /// sanitises only the output it hands to the frontend.
    pub path: String,
}

#[derive(Debug, Default)]
pub struct DiscoveryResult {
    pub registrations: Vec<Registration>,
    pub problems: Vec<ConfigProblem>,
    /// One entry per (source row, file) pair `read_one` was called with —
    /// `.claude.json` is named by three rows (claude-code/User,
    /// claude-code/Local, claude-ai/Global) and appears three times here.
    /// `coverage()` is where that gets folded down to distinct files.
    pub checked: Vec<CheckedFile>,
    /// Paths that would not say whether a config is there, which is not the same as none. Not a problem and never on
    /// screen as one: the scan takes the machine pass's into the record behind Settings → Permissions.
    pub refused: Refused,
}

/// A path and the refusal it answered with.
type Refused = Vec<(PathBuf, std::io::Error)>;

fn keep_refusal(refused: &mut Refused, path: &Path, error: std::io::Error) {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        refused.push((path.to_path_buf(), error));
    }
}

/// `Path::is_file`, the same stat, keeping a refusal.
fn is_file(path: &Path, refused: &mut Refused) -> bool {
    match fs::metadata(path) {
        Ok(found) => found.is_file(),
        Err(e) => {
            keep_refusal(refused, path, e);
            false
        }
    }
}

/// The backend's own tally of what one `DiscoveryResult` checked — the two
/// counts Appendix A.1 renders, computed once here so the view never derives
/// either from an array's own length (`invariants.md`: counts are
/// backend-owned; `no-frontend-counting.test.ts` forbids `.length` standing
/// in for one) — plus every problem discovery hit while checking, for
/// Appendix A.3/A.4's rows.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct McpCoverage {
    /// Distinct files read, deduplicated — three SOURCES rows can share one
    /// physical `.claude.json`, and a user does not want that path listed
    /// three times in `[Show files]`.
    pub checked_file_count: usize,
    /// Distinct `host_id`s among the files checked.
    pub checked_engine_count: usize,
    /// Sanitised paths, deduplicated and sorted, for the `[Show files]`
    /// disclosure. `checked_files.len() == checked_file_count` always.
    pub checked_files: Vec<String>,
    /// Carried verbatim from `DiscoveryResult.problems` — never filtered or
    /// deduplicated here. `ProfilePane`'s Tools section renders A.3/A.4's
    /// rows from this field, as content next to the server list, not a
    /// `DisclosureBanner`: a config problem is a finding about the scan that
    /// just ran, not a diagnostic about Hanger itself. The view picks which
    /// kinds it has copy for (`Unreadable`, `Unparseable`, `FormatUnread`);
    /// `DeclaredNothing` rides along unfiltered because this fold has no
    /// opinion on which kinds get rendered.
    pub problems: Vec<ConfigProblem>,
}

/// Fold a `DiscoveryResult`'s `checked` list into the two counts and the
/// path list Appendix A.1 renders. Pure — no I/O of its own; `detected`
/// (the machine's currently detected engine ids, `scanner::
/// get_global_agents()`'s output, collected by the caller) is a parameter
/// rather than fetched in here.
///
/// Deduplicates files on the raw path (see `CheckedFile::path`'s doc
/// comment for why sanitising first would be wrong) and sanitises only the
/// strings this hands back — the dedup key and the displayed string are
/// deliberately not the same value.
///
/// `checked_engine_count` counts a checked host only when its `host_id` is
/// also in `detected` — the SAME population the headline's `{engine list}`
/// is built from, so the number can never name more, or fewer, engines
/// than the sentence beside it does. This replaced an earlier
/// `HostKind::Agent` proxy (round 1) that fixed the concrete overcount
/// (`claude-ai`, `HostKind::McpHost`, riding along on a shared
/// `.claude.json`) but introduced the opposite bug: `zed` is one of
/// `AGENT_CONFIGS`'s 11 engines yet the registry marks its `HOSTS` row
/// `HostKind::McpHost` too, so a Zed-only machine would have undercounted
/// to zero. `AGENT_CONFIGS` ids and `registry::HOSTS` ids are the same
/// strings today (checked directly — no normalising map exists or is
/// needed; `scanner::get_engine_key`/`McpHost::engine_key` solve a
/// different problem, an underscored database key, not "is this id a
/// detected engine").
pub fn coverage(result: &DiscoveryResult, detected: &std::collections::HashSet<String>) -> McpCoverage {
    let mut engines: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
    let mut files: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for c in &result.checked {
        if detected.contains(c.host_id) {
            engines.insert(c.host_id);
        }
        files.insert(c.path.clone());
    }
    McpCoverage {
        checked_file_count: files.len(),
        checked_engine_count: engines.len(),
        checked_files: files
            .into_iter()
            .map(|p| crate::preferences::sanitise_path(&p))
            .collect(),
        problems: result.problems.clone(),
    }
}

/// Expand a source path that may contain a single `*` segment.
///
/// Used for `.claude/plugins/marketplaces/*/.mcp.json`. A path with no `*`
/// returns itself if it exists.
fn resolve_paths(base: &Path, rel: &str, refused: &mut Refused) -> Vec<PathBuf> {
    if !rel.contains('*') {
        let p = base.join(rel);
        return if is_file(&p, refused) { vec![p] } else { Vec::new() };
    }

    let (prefix, suffix) = rel.split_once('*').expect("checked for '*' above");
    let prefix_dir = base.join(prefix.trim_end_matches('/'));
    let suffix = suffix.trim_start_matches('/');

    let entries = match fs::read_dir(&prefix_dir) {
        Ok(entries) => entries,
        Err(e) => {
            keep_refusal(refused, &prefix_dir, e);
            return Vec::new();
        }
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path().join(suffix))
        .filter(|p| is_file(p, refused))
        .collect();
    // read_dir order is filesystem-dependent; sort so discovery is
    // deterministic and test assertions stay stable.
    out.sort();
    out
}

/// True when a file exists *solely* to declare MCP servers, so declaring none
/// is worth a diagnostic.
///
/// A `settings.json` or `config.toml` legitimately carries unrelated
/// configuration and usually has no MCP block at all — warning on those would
/// bury the real signal in noise.
fn is_mcp_dedicated(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|n| n.to_str()),
        Some("mcp.json") | Some(".mcp.json") | Some("mcp_config.json")
            | Some("claude_desktop_config.json")
    )
}

/// Dialect for a file found by filename sweep rather than declared by the
/// registry. Only the extension is available to go on.
fn dialect_for_swept(path: &Path) -> dialect::Dialect {
    match path.extension().and_then(|e| e.to_str()) {
        Some("toml") => dialect::Dialect::CodexToml,
        _ => dialect::Dialect::McpServers,
    }
}

/// `registry::host_by_id(host_id).display_name`, or the bare id when the
/// registry does not carry it. One place, so every `ConfigProblem` resolves
/// its `engine` field the same way `scanner.rs` already resolves the same
/// table for `Tool` rows.
///
/// `pub(crate)`: `mcp::switch` resolves an engine's `engine_name` the same
/// way, and a second copy of this lookup is exactly the drift
/// `invariants.md` warns about for the redactors — one place, not two.
pub(crate) fn engine_display_name(host_id: &str) -> String {
    crate::mcp::registry::host_by_id(host_id)
        .map(|h| h.display_name.to_string())
        .unwrap_or_else(|| host_id.to_string())
}

fn read_one(
    path: &Path,
    dial: dialect::Dialect,
    host_id: &'static str,
    tier: ScopeTier,
    out: &mut DiscoveryResult,
) {
    let path_str = path.to_string_lossy().to_string();
    out.checked.push(CheckedFile {
        host_id,
        path: path_str.clone(),
    });

    let body = match fs::read_to_string(path) {
        Ok(b) => b,
        Err(e) => {
            out.problems.push(ConfigProblem {
                kind: ConfigProblemKind::Unreadable,
                path: crate::preferences::sanitise_path(&path_str),
                detail: e.to_string(),
                line: None,
                engine: engine_display_name(host_id),
            });
            return;
        }
    };

    match dialect::parse_for(&body, dial, tier, host_id) {
        Ok(servers) if servers.is_empty() => {
            // Parsed cleanly, declared nothing. Previously an indistinguishable
            // Ok(0), which is how VS Code's server vanished without trace.
            // Only worth saying for files whose whole purpose is MCP.
            if is_mcp_dedicated(path) {
                out.problems.push(ConfigProblem {
                    kind: ConfigProblemKind::DeclaredNothing,
                    path: crate::preferences::sanitise_path(&path_str),
                    detail: "declares no MCP servers, though this file exists solely to declare them"
                        .to_string(),
                    line: None,
                    engine: engine_display_name(host_id),
                });
            }
        }
        Ok(servers) => {
            for server in servers {
                out.registrations.push(Registration {
                    server,
                    host_id,
                    tier,
                    config_path: path_str.clone(),
                });
            }
        }
        Err(e) if e == dialect::FORMAT_UNREAD => out.problems.push(ConfigProblem {
            kind: ConfigProblemKind::FormatUnread,
            path: crate::preferences::sanitise_path(&path_str),
            detail: "config format not yet supported".to_string(),
            line: None,
            engine: engine_display_name(host_id),
        }),
        Err(e) => {
            let line = parsed_line(&e);
            out.problems.push(ConfigProblem {
                kind: ConfigProblemKind::Unparseable,
                path: crate::preferences::sanitise_path(&path_str),
                detail: e,
                line,
                engine: engine_display_name(host_id),
            });
        }
    }
}

/// Recover the line number a parser put in its message.
///
/// Both parsers this module drives already carry a location in their Display
/// form — `serde_json` writes "at line 3 column 5" and `toml` writes "at line 3,
/// column 5". Reading it back here keeps one small parse in one place; the
/// alternative is a custom error type threaded through every dialect, including
/// TOML's, whose error type is unrelated to serde's.
///
/// Returns `None` when no location is present, so the caller omits the
/// parenthetical rather than inventing a number.
fn parsed_line(message: &str) -> Option<u32> {
    let rest = message.split("at line ").nth(1)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// `read_one` for tests that need to name the dialect directly rather than go
/// through a registry row.
pub fn read_one_for_test(
    path: &Path,
    dial: dialect::Dialect,
    host_id: &'static str,
    tier: ScopeTier,
) -> DiscoveryResult {
    let mut out = DiscoveryResult::default();
    read_one(path, dial, host_id, tier, &mut out);
    out
}

fn read_source(base: &Path, source: &'static McpSource, out: &mut DiscoveryResult) {
    for path in resolve_paths(base, source.path, &mut out.refused) {
        read_one(&path, source.dialect, source.host_id, source.tier, out);
    }
}

/// Read a config file located by filename sweep rather than declared by the
/// registry.
///
/// The registry says where known hosts keep their config. The sweep exists
/// because Hanger also surfaces loose, ad-hoc configs in non-standard paths —
/// a stated product goal, and the only reason `.agents/mcp.json` and deeply
/// nested `mcp.json` files are found at all. Dropping it in favour of fixed
/// paths would take the fixture from 4 global tools to 1.
///
/// `host_id` is `""` when no footprint directory identifies an owner.
pub fn read_swept(path: &Path, host_id: &'static str, tier: ScopeTier) -> DiscoveryResult {
    let mut out = DiscoveryResult::default();
    read_one(path, dialect_for_swept(path), host_id, tier, &mut out);
    out
}

/// Resolve one registration by its key, reading only the file the key names.
///
/// `mcp_probe` used to answer "what does this registration launch?" by
/// re-scanning the whole machine (`run_scan`) and filtering the result —
/// measured at 11.2s on a real machine. `registration_key` is
/// `"{config_path}:{server_name}"` (`RegistrationKey::new`, `domain.rs`); the
/// file is already named in the key, so there is nothing to walk.
///
/// The separator is the **first** colon — matching the only other place a key
/// of this shape is split (`preferences.rs`'s `abs_path.split_once(':')`),
/// not the last. `config_path` is a filesystem path and never contains one on
/// macOS; `server_name` is an arbitrary config key with no such guarantee, so
/// splitting on the first colon is the only choice that stays correct even if
/// a server name did.
///
/// A path matching a row in `registry::SOURCES` is read with **that row's
/// declared dialect** — the same one `read_source`/`discover_machine` use —
/// never guessed from the extension. `read_swept`'s extension guess
/// (`dialect_for_swept`) is correct only for a path *no* `SOURCES` row names:
/// a genuinely ad-hoc, undeclared sweep file, which is what it exists for.
/// Guessing for a registry-declared path is wrong: `VsCodeServers` reads
/// `"servers"`, `ZedContextServers` reads `"context_servers"`, `OpenCodeMcp`
/// reads `"mcp"`, `AmpSettingsKey` reads the dotted `"amp.mcpServers"` key,
/// Kilocode's `.jsonc` has no extension match at all, `ClaudeJson` at
/// `ScopeTier::Local` reads `projects[repo].mcpServers` instead of the
/// top-level key, and `ClaudeAiConnectors` reads a different key entirely —
/// every one of those would parse the file successfully and then search
/// under the wrong key, returning "No registration matches" for a
/// registration that is really there.
///
/// `.claude.json` names three `SOURCES` rows sharing one path
/// (claude-code/User, claude-code/Local, claude-ai/Global). Each candidate is
/// tried in turn and the first that actually contains `server_name` wins, so
/// the `host_id`/`tier` on the `Registration` this returns are never a guess
/// among the three — they are the row proven, by successfully finding the
/// server under it, to be the right one for this key.
pub fn resolve_registration(registration_key: &str) -> Result<Registration, String> {
    let (config_path, server_name) = registration_key
        .split_once(':')
        .ok_or_else(|| format!("Malformed registration key: {}", registration_key))?;

    let path = Path::new(config_path);
    let candidates = matching_sources(config_path);

    if candidates.is_empty() {
        // No registry row names this path — an ad-hoc, swept config, exactly
        // what read_swept's extension guess exists for. "" host matches its
        // own doc comment for this case.
        let result = read_swept(path, "", ScopeTier::Global);
        return result
            .registrations
            .into_iter()
            .find(|r| r.server.name == server_name)
            .ok_or_else(|| format!("No registration matches {}", registration_key));
    }

    for source in candidates {
        let mut out = DiscoveryResult::default();
        read_one(path, source.dialect, source.host_id, source.tier, &mut out);
        if let Some(reg) = out.registrations.into_iter().find(|r| r.server.name == server_name) {
            return Ok(reg);
        }
    }

    Err(format!("No registration matches {}", registration_key))
}

/// True when `rel`, resolved against `base`, names `path` — expanding a `*`
/// glob segment via [`resolve_paths`] rather than rejecting it outright.
///
/// `resolve_paths` reads the filesystem and returns an empty vec when the
/// glob's parent directory does not exist, so a non-existent path simply
/// finds no candidate here — the same behaviour as a literal path that does
/// not exist.
fn rel_matches(base: &Path, rel: &str, path: &Path) -> bool {
    if !rel.contains('*') {
        return base.join(rel).as_path() == path;
    }
    resolve_paths(base, rel, &mut Vec::new()).iter().any(|p| p.as_path() == path)
}

/// Like [`rel_matches`], but for a `HomeRelative` row, honouring a relocated
/// config directory via `home_base_for` — the same split `discover_machine_at`
/// uses. Without this, a probe against a relocated `.claude.json` finds no
/// candidate here, falls back to an extension guess, resolves the wrong
/// dialect, and the server renders as failed (the defect `4846cec` fixed).
fn home_rel_matches(home: &Path, rel: &str, path: &Path) -> bool {
    let (base, rest) = home_base_for(home, rel);
    if rest.is_empty() {
        return base.as_path() == path;
    }
    rel_matches(&base, &rest, path)
}

/// Every `SOURCES` row whose location resolves to `config_path`.
///
/// Usually one row. `.claude.json` is the exception — three rows share its
/// path — which is why this returns every match rather than the first: the
/// caller tries each declared dialect in turn and keeps only the one that
/// actually finds the server, rather than guessing which of three is right.
///
/// Glob rows (a `*` segment in `path`) are matched too, via `rel_matches` —
/// they used to be filtered out here unconditionally, which was harmless only
/// by accident for the one glob source that existed before this branch (its
/// dialect happens to equal `read_swept`'s extension-guessed fallback). The
/// VS Code per-profile glob does not share that accident: it declares
/// `VsCodeServers`, which the fallback cannot recover.
fn matching_sources(config_path: &str) -> Vec<&'static McpSource> {
    let path = Path::new(config_path);
    let home = crate::scanner::get_home_dir();

    let machine: Vec<&'static McpSource> = SOURCES
        .iter()
        .filter(|s| s.location == SourceLocation::HomeRelative)
        .filter(|s| home_rel_matches(&home, s.path, path))
        .collect();
    if !machine.is_empty() {
        return machine;
    }

    let system: Vec<&'static McpSource> = SOURCES
        .iter()
        .filter(|s| s.location == SourceLocation::SystemAbsolute)
        .filter(|s| rel_matches(Path::new("/"), s.path, path))
        .collect();
    if !system.is_empty() {
        return system;
    }

    // No `RepoRelative` row is a glob today, and this filter's `ends_with`
    // match has no fixed base to expand one against (the repo root is
    // unknown here) — `rel_matches` doesn't apply. No `*` guard is needed
    // either: a literal `*` byte never appears in a real resolved path, so a
    // future glob row here would simply not match via `ends_with`, same as a
    // literal row that isn't present.
    let repo: Vec<&'static McpSource> = SOURCES
        .iter()
        .filter(|s| matches!(s.location, SourceLocation::RepoRelative | SourceLocation::RepoAncestors))
        .filter(|s| path.ends_with(s.path))
        .collect();
    // RepoRelative and RepoAncestors both name `.mcp.json`. They differ only
    // in where the file is looked for, and the caller has already settled
    // that by handing us a concrete path — so identical (host, dialect,
    // tier) triples are one candidate, not two. A HashSet catches the
    // duplicate regardless of where the two rows sit in SOURCES, unlike
    // `dedup_by_key`, which only removes CONSECUTIVE duplicates.
    let mut seen: std::collections::HashSet<(&'static str, Dialect, ScopeTier)> =
        std::collections::HashSet::new();
    repo.into_iter().filter(|s| seen.insert((s.host_id, s.dialect, s.tier))).collect()
}

/// Like [`read_swept`], but surfaces a parse failure as `Err` instead of a
/// warning.
///
/// The scanner records a *failed asset row* for a config it cannot parse, so a
/// broken file stays visible instead of silently disappearing. That needs the
/// failure distinguished from "parsed fine, declared nothing" — the two were
/// indistinguishable before this module existed.
pub fn parse_swept(
    path: &Path,
    host_id: &'static str,
    tier: ScopeTier,
) -> Result<Vec<Registration>, String> {
    let path_str = path.to_string_lossy().to_string();
    let body = fs::read_to_string(path).map_err(|e| {
        format!(
            "Failed to read tool config at {}: {}",
            crate::preferences::sanitise_path(&path_str),
            e
        )
    })?;

    let servers = dialect::parse_for(&body, dialect_for_swept(path), tier, host_id).map_err(|e| {
        format!(
            "Failed to parse {} at {}",
            path.extension().and_then(|x| x.to_str()).unwrap_or("config"),
            crate::preferences::sanitise_path(&path_str)
        ) + &format!(": {}", e)
    })?;

    Ok(servers
        .into_iter()
        .map(|server| Registration {
            server,
            host_id,
            tier,
            config_path: path_str.clone(),
        })
        .collect())
}

/// Every machine-level registration under `home`, reading system-wide
/// configuration from the real filesystem root.
///
/// Production entry point; the four callers in `lib.rs` and `scanner.rs` use
/// this. Tests use `discover_machine_at` so a fixture assertion cannot be
/// changed by whatever managed configuration the host machine happens to
/// carry.
pub fn discover_machine(home: &Path) -> DiscoveryResult {
    discover_machine_at(home, Path::new("/"))
}

/// `discover_machine` with the system root injected.
///
/// `SystemAbsolute` sources resolve against `system`, everything else against
/// `home`. Splitting the two roots is what makes the fixture tests hermetic:
/// they pass a root that holds nothing, so `registrations.len() == 16` stays
/// a statement about the fixture rather than about the developer's machine.
pub fn discover_machine_at(home: &Path, system: &Path) -> DiscoveryResult {
    let mut out = DiscoveryResult::default();
    for source in SOURCES.iter().filter(|s| {
        matches!(
            s.location,
            SourceLocation::HomeRelative | SourceLocation::SystemAbsolute
        )
    }) {
        match source.location {
            SourceLocation::SystemAbsolute => read_source(system, source, &mut out),
            _ => {
                let (base, rest) = home_base_for(home, source.path);
                // engine_base already returns the FULL path for a
                // single-segment row (rest == ""); resolve_paths cannot be
                // used for that case (see home_base_for's doc comment), so
                // the empty remainder is handled here at the call site
                // rather than by changing resolve_paths, which globs
                // correctly for every other caller.
                let paths = if rest.is_empty() {
                    if is_file(&base, &mut out.refused) { vec![base.clone()] } else { Vec::new() }
                } else {
                    resolve_paths(&base, &rest, &mut out.refused)
                };
                for path in paths {
                    read_one(&path, source.dialect, source.host_id, source.tier, &mut out);
                }
            }
        }
    }
    out
}

/// Base for a HomeRelative row, honouring a relocated config directory.
///
/// Globs must keep working, so this resolves the row's first path segment
/// through `engine_base` and returns the remainder for `resolve_paths` to
/// expand. `.claude/plugins/marketplaces/*/.mcp.json` under a relocated
/// CLAUDE_CONFIG_DIR must still glob.
///
/// **MEASURED 2026-08-28: `resolve_paths(base, "")` returns NOTHING.**
/// `Path::join("")` appends a trailing separator, so
/// `Path::new("/Users/k/.mcp.json").join("")` is `"/Users/k/.mcp.json/"` and
/// `is_file()` on that is `false`. A single-segment row (`.mcp.json`,
/// `.claude.json`) has an empty remainder here — `engine_base` already
/// returned its complete path — so the caller must special-case the empty
/// remainder rather than handing it to `resolve_paths`.
pub(crate) fn home_base_for(home: &Path, rel: &str) -> (PathBuf, String) {
    let (first, rest) = match rel.split_once('/') {
        Some((f, r)) => (f, r.to_string()),
        None => (rel, String::new()),
    };
    (crate::agents::engine_base(home, first), rest)
}

/// Registrations reaching `repo_root` from `.mcp.json` files in ancestor
/// directories.
///
/// The walk covers directories strictly between `repo_root` and `home`, both
/// endpoints excluded: the root itself is read by the project pass's walk
/// sweep, and home by the `HomeRelative` row in the machine pass. Including
/// either here would persist the same file twice for one project.
///
/// A `repo_root` that is not under `home` walks nothing. Ancestor reach above
/// an unrelated tree is a claim this function cannot verify, and walking to
/// the filesystem root would read arbitrary directories.
pub fn discover_repo_ancestors(repo_root: &Path, home: &Path) -> DiscoveryResult {
    let mut out = DiscoveryResult::default();
    if !repo_root.starts_with(home) {
        return out;
    }
    for source in SOURCES
        .iter()
        .filter(|s| s.location == SourceLocation::RepoAncestors)
    {
        let mut dir = repo_root.parent();
        while let Some(d) = dir {
            if d == home || !d.starts_with(home) {
                break;
            }
            read_source(d, source, &mut out);
            dir = d.parent();
        }
    }
    out
}

/// Every repo-level registration under `repo_root`.
pub fn discover_repo(repo_root: &Path) -> DiscoveryResult {
    let mut out = DiscoveryResult::default();
    for source in SOURCES
        .iter()
        .filter(|s| s.location == SourceLocation::RepoRelative)
    {
        read_source(repo_root, source, &mut out);
    }
    out
}
