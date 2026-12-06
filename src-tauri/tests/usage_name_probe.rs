//! Whether the names a real Claude Code run records are names Hanger matches
//! (`docs/plans/2026-12-03-usage-slice2-show.md`, Task 8). The run is the owner's, in a throwaway
//! `CLAUDE_CONFIG_DIR` that `HANGER_PROBE_DIR` names:
//! `HANGER_PROBE_DIR=<dir> cargo test --test usage_name_probe -- --ignored --nocapture`.
//!
//! The assets planted for that run are rebuilt here from their invented names, and each is asked for through
//! `show::asset_usage`, so the app's own matching decides. Only call kinds and names are ever printed.
//!
//! It proves names only: that each recorded call matches its asset. Which repository a call is counted in
//! (`show::repo_of`) is not tested here, since every call of the run is made in one throwaway project.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::get_engine_key;
use tauri_app_lib::usage::show::{asset_usage, AssetUsage, ServerRegistration, ShowInput, UsageTarget};
use tauri_app_lib::usage::store::{commit_batch, SourceRow, FIRST_READ_KEY};
use tauri_app_lib::usage::worker::Observed;
use tauri_app_lib::usage::{claude, BadLine, Call, Engine};
use walkdir::WalkDir;

/// The session files to read, or why nothing is read: never the real `$HOME/.claude`, anything under it or anything
/// that holds it.
fn probe_projects(dir: Option<&OsStr>, home: &Path) -> Result<PathBuf, String> {
    let dir = dir.filter(|d| !d.is_empty()).ok_or("HANGER_PROBE_DIR is not set")?;
    let real = fs::canonicalize(home.join(".claude"))
        .or_else(|_| fs::canonicalize(home).map(|h| h.join(".claude")))
        .map_err(|e| format!("cannot resolve the home folder: {e}"))?;
    let outside = |path: &Path| {
        let path = fs::canonicalize(path).map_err(|e| format!("cannot resolve {}: {e}", path.display()))?;
        if within(&path, &real) || within(&real, &path) {
            return Err(format!("refused: {} is the real .claude folder, is under it or holds it", path.display()));
        }
        Ok(path)
    };
    // Asked again of projects/, which may itself be a link.
    outside(&outside(Path::new(dir))?.join("projects"))
}

/// Whether `path` is `base` or under it, also by file identity: another case of a name is the same folder.
fn within(path: &Path, base: &Path) -> bool {
    let id = |p: &Path| fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
    path.starts_with(base) || id(base).is_some_and(|b| path.ancestors().any(|a| id(a) == Some(b)))
}

/// Every call under `projects`, read a line at a time by the app's parser.
fn recorded(projects: &Path) -> Vec<Call> {
    let (mut files, mut unreadable, mut rejected, mut calls) = (0, 0, 0, Vec::new());
    for entry in WalkDir::new(projects) {
        let entry = entry.expect("a folder under projects/ that can be read");
        if !entry.file_type().is_file() || entry.path().extension() != Some(OsStr::new("jsonl")) {
            continue;
        }
        files += 1;
        for line in fs::read(entry.path()).expect("a session file that can be read").split(|b| *b == b'\n') {
            if line.is_empty() {
                continue;
            }
            // Whether the file is a subagent's changes no name, so it is not asked.
            match claude::calls_in_line(line, false) {
                Ok(parsed) => {
                    rejected += parsed.rejected;
                    calls.extend(parsed.calls);
                }
                Err(BadLine) => unreadable += 1,
            }
        }
    }
    println!("{files} session files, {} calls, {unreadable} unreadable lines, {rejected} rejected calls", calls.len());
    assert!(files > 0, "no .jsonl file under {}", projects.display());
    calls
}

/// Kind, name and tool of each distinct call: nothing else of a line is shown.
fn shown(calls: &[Call]) -> String {
    let distinct: BTreeSet<String> =
        calls.iter().map(|c| format!("  {} {} {}", c.kind.id(), c.name, c.tool.as_deref().unwrap_or("-"))).collect();
    if distinct.is_empty() {
        return "  none".to_string();
    }
    distinct.into_iter().collect::<Vec<_>>().join("\n")
}

/// A planted skill folder or subagent file, written under `base`, with the `name` its frontmatter gives.
fn plant(base: &Path, file: &str, name: &str) -> PathBuf {
    let path = base.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, format!("---\nname: {name}\ndescription: probe\n---\n")).unwrap();
    path
}

/// The planted assets no call in `calls` counts for, by what the app's Usage section says of each.
fn unmatched(calls: &[Call]) -> Vec<&'static str> {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let db = base.join("hanger.db");
    let prefs = PreferencesStore::new(&db).unwrap();
    prefs.set_preference("onboarding_complete", "true").unwrap();
    prefs.set_preference(FIRST_READ_KEY, "true").unwrap();
    let mut conn = Connection::open(&db).unwrap();
    conn.execute(
        "INSERT INTO roots (kind, abs_path, label, added_at) VALUES ('engine_global', ?1, 'probe', 0)",
        [base.to_string_lossy()],
    )
    .unwrap();
    let root = conn.last_insert_rowid();

    let mut targets: Vec<(&'static str, UsageTarget)> = Vec::new();
    // The stored name is the folder's or the file's stem, which the matcher has anyway: it adds no alias.
    for (label, category, file, name) in [
        ("user skill probe-folder (name probe-name)", "skill", "skills/probe-folder/SKILL.md", "probe-name"),
        ("nested skill web/probe-nested", "skill", "web/.claude/skills/probe-nested/SKILL.md", "probe-nested"),
        ("plugin skill probe-plugin/probe-kit-skill", "skill", "probe-plugin/skills/probe-kit-skill/SKILL.md", "probe-kit-skill"),
        ("subagent probe-helper (file probe-agent-file.md)", "subagent", "agents/probe-agent-file.md", "probe-helper"),
    ] {
        let file = plant(&base, file, name);
        let path = if category == "skill" { file.parent().unwrap() } else { &file };
        let stored = path.file_stem().unwrap().to_string_lossy();
        let path = path.to_string_lossy().into_owned();
        conn.execute(
            "INSERT INTO assets (root_id, category, scope, name, abs_path, parse_status, first_seen, last_seen)
             VALUES (?1, ?2, 'global', ?3, ?4, 'ok', 0, 0)",
            params![root, category, stored, path],
        )
        .unwrap();
        targets.push((label, UsageTarget::Asset { path }));
    }

    let key = get_engine_key(Engine::ClaudeCode.id()).unwrap();
    // Hanger knows a server as a plugin's only from an installed plugin's folder, so the run's `--plugin-dir` plugin is
    // registered as an installed one.
    let servers = [
        ("MCP server probe.docs server", "probe.docs server", "/probe/mcp.json"),
        ("plugin MCP server kitbox.tools", "kitbox.tools", "/probe/plugins/marketplaces/probe/probe-plugin/.mcp.json"),
    ];
    let registrations: Vec<ServerRegistration> = servers
        .iter()
        .map(|(_, name, config)| ServerRegistration {
            name: name.to_string(),
            engine_key: key.to_string(),
            engine_name: "Claude Code".to_string(),
            config_path: config.to_string(),
        })
        .collect();
    targets.extend(servers.iter().map(|(label, name, _)| (*label, UsageTarget::Server { name: name.to_string() })));

    let row = SourceRow { dev: 1, inode: 1, offset: 0, size: 0, mtime_ns: 0, skipped: 0 };
    commit_batch(&mut conn, Engine::ClaudeCode, "probe", "probe", calls, &row).unwrap();
    let input = ShowInput {
        observed: &Observed::default(),
        annotations: &[],
        registrations: &registrations,
        home: &base,
        // Just after the newest call, so the 30-day window holds the run whenever this is rerun.
        now_ms: calls.iter().map(|c| c.ts_ms).max().unwrap_or(0) + 1,
    };
    targets
        .into_iter()
        .filter(|(_, target)| {
            let usage = asset_usage(&conn, &input, target, None).unwrap().expect("a planted asset");
            !matches!(usage, AssetUsage::Counted { calls: Some(f), .. } if f.total > 0)
        })
        .map(|(label, _)| label)
        .collect()
}

#[test]
#[ignore = "needs HANGER_PROBE_DIR, a throwaway CLAUDE_CONFIG_DIR a real Claude Code run has written to"]
fn a_real_run_records_names_hanger_matches() {
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let dir = std::env::var_os("HANGER_PROBE_DIR");
    let projects = probe_projects(dir.as_deref(), &home).unwrap_or_else(|why| panic!("{why}"));
    let calls = recorded(&projects);
    let list = shown(&calls);
    println!("recorded calls (kind name tool):\n{list}");
    let missed = unmatched(&calls);
    assert!(missed.is_empty(), "not matched:\n  {}\nrecorded calls (kind name tool):\n{list}", missed.join("\n  "));
}

#[test]
fn the_probe_refuses_the_real_claude_folder_and_anything_around_it() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    for dir in ["home/.claude/projects", "home/.claude/inner/projects", "home/.claude-probe/projects", "linked", "projects"] {
        fs::create_dir_all(base.join(dir)).unwrap();
    }
    symlink(home.join(".claude"), base.join("to-claude")).unwrap();
    // A harmless folder whose projects/ is a link into the real one.
    symlink(home.join(".claude/projects"), base.join("linked/projects")).unwrap();
    let ask = |dir: &Path| probe_projects(Some(dir.as_os_str()), &home);

    assert!(probe_projects(None, &home).is_err(), "unset");
    assert!(probe_projects(Some(OsStr::new("")), &home).is_err(), "empty");
    for refused in [
        home.join(".claude"),
        home.join(".claude/inner"),
        home.join(".claude/inner/.."),
        home.clone(),
        base.clone(),
        base.join("to-claude"),
        base.join("linked"),
        base.join("nowhere"),
    ] {
        assert!(ask(&refused).is_err(), "{}", refused.display());
    }
    // The default macOS volume ignores case: another spelling is the same folder.
    if home.join(".CLAUDE").exists() {
        assert!(ask(&home.join(".CLAUDE/inner")).is_err(), "another case");
    }
    let beside = home.join(".claude-probe");
    assert_eq!(ask(&beside), Ok(beside.join("projects")));
}
