//! `engine_kinds`: the per-engine tab data (round 58, item 3).
//!
//! Two halves. The table guard needs no home. The count tests build a real
//! store in a temp home and compare the new figures with `count_assets` and
//! with an independent join over `asset_annotations`, which is the filter the
//! picked-engine lens applies. `HANGER_TEST_HOME` is process-global, so the
//! count tests share one lock.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use tauri_app_lib::agents::{engine_words, Word, AGENT_CONFIGS, ENGINE_WORDS};
use tauri_app_lib::annotations::asset_annotations;
use tauri_app_lib::engine_kinds::{engine_kinds, EngineKinds};
use tauri_app_lib::mcp::registry::HOSTS;
use tauri_app_lib::preferences::PreferencesStore;
use tauri_app_lib::scanner::{count_assets, Grouping};

static ENV_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();
fn env_lock() -> MutexGuard<'static, ()> {
    ENV_MUTEX.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|p| p.into_inner())
}

// ---- the table -----------------------------------------------------------

#[test]
fn every_host_and_every_agent_config_has_an_entry_and_nothing_else_does() {
    for host in HOSTS {
        assert!(engine_words(host.id).is_some(), "HOSTS id {} has no ENGINE_WORDS entry", host.id);
    }
    for config in AGENT_CONFIGS {
        assert!(engine_words(config.id).is_some(), "AGENT_CONFIGS id {} has no ENGINE_WORDS entry", config.id);
    }
    for w in ENGINE_WORDS {
        assert!(HOSTS.iter().any(|h| h.id == w.id), "ENGINE_WORDS id {} is no host's", w.id);
    }
    assert_eq!(ENGINE_WORDS.len(), HOSTS.len(), "one entry per host, none twice");
}

#[test]
fn every_entry_cites_where_its_words_were_read() {
    for w in ENGINE_WORDS {
        assert!(w.source.contains("https://"), "{}: source names no URL", w.id);
        assert!(w.source.contains("fetched 2026-11-29"), "{}: source has no fetch date", w.id);
    }
}

#[test]
fn an_own_word_differs_from_hangers_and_is_not_blank() {
    let hangers = |kind: &str| match kind {
        "skills" => "Skills",
        "rules" => "Rules",
        "subagents" => "Subagents",
        _ => "MCP servers",
    };
    for w in ENGINE_WORDS {
        for (kind, word) in [("skills", w.skills), ("rules", w.rules), ("subagents", w.subagents), ("tools", w.tools)] {
            if let Word::Own(own) = word {
                assert!(!own.trim().is_empty(), "{} {kind}: blank word", w.id);
                assert_ne!(own, hangers(kind), "{} {kind}: an own word equal to Hanger's is no override", w.id);
            }
        }
    }
}

#[test]
fn a_kind_an_engine_lacks_is_one_hanger_does_not_model_for_it() {
    for config in AGENT_CONFIGS {
        let w = engine_words(config.id).unwrap();
        assert!(!(w.skills == Word::Lacks && (config.skills.is_some() || config.reads_agents_dir)), "{}: skills", config.id);
        assert!(!(w.rules == Word::Lacks && config.rules.is_some()), "{}: rules", config.id);
        assert!(!(w.subagents == Word::Lacks && config.subagents.is_some()), "{}: subagents", config.id);
    }
    // Every host has the MCP kind: no host lacks it.
    for w in ENGINE_WORDS {
        assert_ne!(w.tools, Word::Lacks, "{}: every HOSTS entry is an MCP host", w.id);
    }
}

#[test]
fn the_ruled_words_are_exactly_the_addendum() {
    // N2-N7, as ruled in docs/plans/2026-11-28-naming-round.md.
    let own = |id: &str| {
        let w = engine_words(id).unwrap();
        (w.skills, w.rules, w.subagents, w.tools)
    };
    use Word::*;
    assert_eq!(own("codex"), (Hangers, Own("AGENTS.md"), Own("Custom agents"), Hangers));
    assert_eq!(own("gemini"), (Hangers, Own("Context files"), Lacks, Hangers));
    assert_eq!(own("kiro"), (Hangers, Own("Steering"), Own("Custom agents"), Hangers));
    assert_eq!(own("opencode"), (Hangers, Hangers, Own("Agents"), Hangers));
    assert_eq!(own("zed"), (Hangers, Own("Instructions"), Hangers, Own("Context servers")));
    assert_eq!(own("kilocode"), (Hangers, Own("Custom rules"), Hangers, Hangers));
    assert_eq!(own("vscode"), (Hangers, Own("Custom instructions"), Own("Custom agents"), Hangers));
    assert_eq!(own("claude-desktop"), (Lacks, Lacks, Lacks, Own("Connectors")));
    assert_eq!(own("claude-ai"), (Lacks, Lacks, Lacks, Own("Connectors")));
    assert_eq!(own("claude-code"), (Hangers, Hangers, Hangers, Hangers));
}

// ---- the counts ----------------------------------------------------------

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

struct Fixture {
    db_path: PathBuf,
    store: PreferencesStore,
}

/// A home with: Claude Code owning two skills, one rule file and one
/// subagent; Codex owning one skill and one MCP server; the shared store
/// holding one skill that Zed and Amp read and Codex does not; Cursor (a host
/// with no directory) registering two servers.
fn fixture(name: &str) -> Fixture {
    let dir = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let home = fs::canonicalize(&dir).unwrap();
    std::env::set_var("HANGER_TEST_HOME", &home);

    for d in [".claude/skills", ".claude/agents", ".codex/skills", ".agents/skills", ".config/amp", ".config/zed"] {
        fs::create_dir_all(home.join(d)).unwrap();
    }
    fs::write(home.join(".config/zed/settings.json"), "{}").unwrap();

    let db_path = home.join("store.db");
    let store = PreferencesStore::new(&db_path).unwrap();
    let t = now();
    let mut engine = |key: &str, display: &str, root: &PathBuf| {
        let id = store.upsert_engine(key, display, root.to_str().unwrap(), t).unwrap();
        let root_id = store.upsert_root("engine_global", root.to_str().unwrap(), Some(id), display, t).unwrap();
        (id, root_id)
    };
    let (claude, claude_root) = engine("claude_code", "Claude Code", &home.join(".claude"));
    let (codex, codex_root) = engine("codex", "Codex", &home.join(".codex"));
    let _ = engine("amp", "Amp", &home.join(".config/amp"));
    let _ = engine("zed", "Zed", &home.join(".config/zed/settings.json"));
    let cursor = store.upsert_engine("cursor", "Cursor", "", t).unwrap();
    let cursor_root = store.upsert_root("engine_global", home.join(".cursor/mcp.json").to_str().unwrap(), Some(cursor), "Cursor", t).unwrap();
    let shared_root = store
        .upsert_root("engine_global", tauri_app_lib::scanner::shared_agents_dir().to_str().unwrap(), None, ".agents", t)
        .unwrap();

    let mut asset = |root: i64, eng: Option<i64>, cat: &str, name: &str, path: String| {
        // Real files, so the stored path is already canonical.
        let on_disk = path.split(':').next().unwrap();
        fs::create_dir_all(std::path::Path::new(on_disk).parent().unwrap()).unwrap();
        fs::write(on_disk, "x").unwrap();
        store.upsert_asset(root, eng, cat, "global", name, &path, None, None, "ok", None, t, t).unwrap();
    };
    let p = |rel: &str| home.join(rel).to_string_lossy().to_string();
    asset(claude_root, Some(claude), "skill", "a", p(".claude/skills/a/SKILL.md"));
    asset(claude_root, Some(claude), "skill", "b", p(".claude/skills/b/SKILL.md"));
    asset(claude_root, Some(claude), "rule", "CLAUDE.md", p(".claude/CLAUDE.md"));
    asset(claude_root, Some(claude), "subagent", "reviewer", p(".claude/agents/reviewer.md"));
    asset(codex_root, Some(codex), "skill", "c", p(".codex/skills/c/SKILL.md"));
    asset(shared_root, None, "skill", "shared", p(".agents/skills/shared/SKILL.md"));
    // The same server name under two engines counts once per engine.
    asset(codex_root, Some(codex), "tool", "tauri", format!("{}:tauri", p(".codex/config.toml")));
    asset(claude_root, Some(claude), "tool", "tauri", format!("{}:tauri", p(".claude.json")));
    asset(cursor_root, Some(cursor), "tool", "tauri", format!("{}:tauri", p(".cursor/mcp.json")));
    asset(cursor_root, Some(cursor), "tool", "other", format!("{}:other", p(".cursor/mcp.json")));
    Fixture { db_path, store }
}

fn of<'a>(all: &'a [EngineKinds], id: &str) -> &'a EngineKinds {
    all.iter().find(|e| e.engine_id == id).unwrap_or_else(|| panic!("no entry for {id}: {all:?}"))
}
fn count(e: &EngineKinds, category: &str) -> Option<i64> {
    e.kinds.iter().find(|k| k.category == category).map(|k| k.count)
}

#[test]
fn counts_follow_reach_not_ownership() {
    let _g = env_lock();
    let f = fixture("hanger_engine_kinds_reach");
    let all = engine_kinds(&f.db_path).unwrap();

    let claude = of(&all, "claude-code");
    assert_eq!(count(claude, "skill"), Some(3), "its two, plus the shared one it reads (reads_agents_dir): {claude:?}");
    assert_eq!(count(claude, "rule"), Some(1));
    assert_eq!(count(claude, "subagent"), Some(1));
    assert_eq!(count(claude, "tool"), Some(1));
    assert_eq!(claude.all, 6);

    let codex = of(&all, "codex");
    assert_eq!(count(codex, "skill"), Some(1), "Codex declares reads_agents_dir: false: {codex:?}");

    // Ownership is exclusive, reach is not: the one shared skill counts for
    // each convention reader, and for no one else.
    assert_eq!(count(of(&all, "zed"), "skill"), Some(1));
    assert_eq!(count(of(&all, "amp"), "skill"), Some(1));
}

#[test]
fn a_host_with_no_directory_has_the_mcp_kind_and_no_file_kind() {
    let _g = env_lock();
    let f = fixture("hanger_engine_kinds_host");
    let all = engine_kinds(&f.db_path).unwrap();
    let cursor = of(&all, "cursor");
    assert_eq!(cursor.kinds.iter().map(|k| k.category).collect::<Vec<_>>(), vec!["tool"]);
    assert_eq!(count(cursor, "tool"), Some(2));
    assert_eq!(cursor.all, 2);
    // Every host is answered, with MCP present even at zero (N9).
    assert_eq!(all.len(), HOSTS.len());
    assert_eq!(count(of(&all, "windsurf"), "tool"), Some(0));
}

#[test]
fn labels_are_the_engines_own_words_only_where_they_differ() {
    let _g = env_lock();
    let f = fixture("hanger_engine_kinds_labels");
    let all = engine_kinds(&f.db_path).unwrap();
    let label = |id: &str, cat: &str| of(&all, id).kinds.iter().find(|k| k.category == cat).and_then(|k| k.label);
    assert_eq!(label("claude-code", "skill"), None);
    assert_eq!(label("zed", "tool"), Some("Context servers"));
    assert_eq!(label("cursor", "tool"), None);
}

#[test]
fn kinds_come_in_tab_order() {
    let _g = env_lock();
    let f = fixture("hanger_engine_kinds_order");
    let all = engine_kinds(&f.db_path).unwrap();
    let order: Vec<_> = of(&all, "claude-code").kinds.iter().map(|k| k.category).collect();
    assert_eq!(order, vec!["skill", "tool", "rule", "subagent"]);
}

#[test]
fn the_figures_equal_count_assets_and_the_annotation_filter() {
    let _g = env_lock();
    let f = fixture("hanger_engine_kinds_agree");
    let all = engine_kinds(&f.db_path).unwrap();

    // Independent computation: the lens's own filter, a reached annotation,
    // joined to the store's categories.
    let cat_by_path: std::collections::HashMap<String, String> = {
        let conn = f.store.connect().unwrap();
        let mut stmt = conn.prepare("SELECT abs_path, category FROM assets WHERE scope = 'global'").unwrap();
        let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect();
        rows.into_iter().collect()
    };
    for host in HOSTS {
        let key = host.id.replace('-', "_");
        for cat in ["skill", "rule", "subagent"] {
            let expected = asset_annotations(&f.db_path)
                .unwrap()
                .iter()
                .filter(|a| cat_by_path.get(&a.asset_path).map(String::as_str) == Some(cat))
                .filter(|a| a.reach.iter().any(|r| r.engine_key == key && r.reached))
                .count() as i64;
            assert_eq!(count(of(&all, host.id), cat).unwrap_or(0), expected, "{} {cat}", host.id);
        }
    }

    // Against count_assets: the figures a single owner's tabs must sum to.
    let totals = count_assets(&f.db_path, None, Grouping::Grouped).unwrap();
    let claude_only = |cat: &str| count(of(&all, "claude-code"), cat).unwrap_or(0);
    // Every Claude Code rule and subagent is the machine's only one.
    assert_eq!(claude_only("rule") as usize, totals.rule.unwrap().global);
    assert_eq!(claude_only("subagent") as usize, totals.subagent.unwrap().global);
    // Skills: Claude Code reaches a, b and the shared one; Codex reaches only
    // its own and does not read the store, so the two reaches partition the
    // machine's four.
    let reached: i64 = ["claude-code", "codex"].iter().map(|id| count(of(&all, id), "skill").unwrap()).sum();
    assert_eq!(reached as usize, totals.skill.unwrap().global);
    // Tools: the machine's distinct servers (2: tauri, other) never exceed
    // the sum of the per-engine distinct counts (1 + 1 + 2).
    let per_engine: i64 = HOSTS.iter().map(|h| count(of(&all, h.id), "tool").unwrap_or(0)).sum();
    assert_eq!(per_engine, 4);
    assert_eq!(totals.tool.unwrap().global, 2);
}
