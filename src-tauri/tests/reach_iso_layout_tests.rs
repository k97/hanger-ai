//! In a home where `~/.claude/{skills,agents,CLAUDE.md}` are symlinks into `~/.agents`, the key join
//! must hand each row its own annotation, never a sibling's (the Reach card once looked as if a skill
//! carried the rule's `.claude/CLAUDE.md` line).

use std::fs;
use std::os::unix::fs as unix_fs;
use tauri_app_lib::annotations::asset_annotations;
use tauri_app_lib::preferences::asset_key_for;
use tauri_app_lib::scanner::{DirectoryScanner, Scanner};

#[test]
fn the_key_join_maps_each_row_to_its_own_annotation_in_a_symlinked_layout() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path().canonicalize().unwrap();
    let a = h.join(".agents");
    fs::create_dir_all(a.join("skills/demo-skill")).unwrap();
    fs::write(a.join("skills/demo-skill/SKILL.md"), "---\nname: demo-skill\ndescription: d\n---\nbody").unwrap();
    fs::create_dir_all(a.join("agents")).unwrap();
    fs::write(a.join("agents/demo-agent.md"), "---\nname: demo-agent\ndescription: d\n---\nbody").unwrap();
    fs::write(a.join("CLAUDE.md"), "# rules").unwrap();
    let c = h.join(".claude");
    fs::create_dir_all(&c).unwrap();
    unix_fs::symlink(a.join("skills"), c.join("skills")).unwrap();
    unix_fs::symlink(a.join("agents"), c.join("agents")).unwrap();
    unix_fs::symlink(a.join("CLAUDE.md"), c.join("CLAUDE.md")).unwrap();
    // Codex's config file is itself a root-level link into the store: a link whose target is a file, not a directory.
    fs::create_dir_all(h.join(".codex")).unwrap();
    fs::write(a.join("codex.toml"), "[mcp_servers.demo-server]\ncommand = \"true\"\n").unwrap();
    unix_fs::symlink(a.join("codex.toml"), h.join(".codex/config.toml")).unwrap();

    std::env::set_var("HANGER_TEST_HOME", &h);
    let project = tempfile::tempdir().unwrap();
    let db = project.path().join("hanger.db");
    let scanner = DirectoryScanner { db_path: db.clone(), cancellation_token: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)) };
    let inv = scanner.scan(project.path()).unwrap();

    let conn = rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let anns = asset_annotations(&db).unwrap();
    // name/category of the asset an annotation key belongs to
    let who = |key: &str| -> (String, String) {
        conn.query_row("SELECT name, category FROM assets WHERE abs_path = ?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    for a in &anns {
        let (n, cat) = who(&a.asset_path);
        eprintln!("ANNOTATION {n} [{cat}] asset_path={} mechanism={} beyond={:?}", a.asset_path, a.mechanism, a.beyond.as_ref().map(|b| format!("{b:?}")));
        for r in &a.reach {
            eprintln!("  reach engine={} reached={} via_root={:?} via_store={:?} reason={:?}", r.engine_key, r.reached, r.via_root, r.via_store, r.reason);
        }
    }

    let skill = inv.skills.iter().find(|k| k.name == "demo-skill").expect("skill scanned");
    let agent = inv.subagents.iter().find(|k| k.name == "demo-agent").expect("subagent scanned");
    let rule = inv.rules.iter().find(|r| r.path.ends_with(".claude/CLAUDE.md")).unwrap_or_else(|| panic!("rule not scanned: {:?}", inv.rules.iter().map(|r| &r.path).collect::<Vec<_>>()));
    for (want_name, want_cat, raw) in [("demo-skill", "skill", &skill.path), ("demo-agent", "subagent", &agent.path), (rule.name.as_str(), "rule", &rule.path)] {
        eprintln!("ROW {want_cat} raw={raw}");
        let key = asset_key_for(&conn, raw).unwrap_or_else(|| panic!("{want_cat}: no key for {raw}"));
        eprintln!("  key={key}");
        let (n, cat) = who(&key);
        assert_eq!((n.as_str(), cat.as_str()), (want_name, want_cat), "{want_cat} row {raw} resolved to another asset's key {key}");
        assert!(anns.iter().any(|a| a.asset_path == key), "{want_cat}: {key} is not an annotation key");
    }

    // Each row's via_root is the symlink that carries it: the skills root for a skill, the agents root for a
    // subagent, never the CLAUDE.md link that merely also resolves into the same store.
    let claude_reach = |category: &str, key: &str| {
        let ann = anns.iter().find(|a| a.asset_path == key).unwrap_or_else(|| panic!("{category}: no annotation for {key}"));
        ann.reach.iter().find(|r| r.engine_key == "claude_code").unwrap_or_else(|| panic!("{category}: no claude_code reach")).clone()
    };
    let skill_reach = claude_reach("skill", &asset_key_for(&conn, &skill.path).unwrap());
    assert_eq!(skill_reach.via_root.as_deref(), Some(c.join("skills").to_str().unwrap()), "skill via_root");
    let agent_reach = claude_reach("subagent", &asset_key_for(&conn, &agent.path).unwrap());
    assert_eq!(agent_reach.via_root.as_deref(), Some(c.join("agents").to_str().unwrap()), "subagent via_root");

    // A rule and a tool are filed under their engine's own root, which that engine reads in place: reached,
    // with no root link to name, even though the tool's config file is itself a root-level link into the store
    // (its key is "<config path>:<server>", so a whole-path match against a link target could never fire).
    let rule_reach = claude_reach("rule", &asset_key_for(&conn, &rule.path).unwrap());
    assert!(rule_reach.reached && rule_reach.via_root.is_none(), "rule: {rule_reach:?}");
    let tool_key = format!("{}:demo-server", a.join("codex.toml").to_str().unwrap());
    let tool_ann = anns.iter().find(|x| x.asset_path == tool_key).unwrap_or_else(|| panic!("no tool annotation for {tool_key}"));
    let tool_codex = tool_ann.reach.iter().find(|r| r.engine_key == "codex").expect("codex tool reach");
    assert!(tool_codex.reached && tool_codex.via_root.is_none(), "tool: {tool_codex:?}");
    let tool_claude = tool_ann.reach.iter().find(|r| r.engine_key == "claude_code").expect("claude tool reach");
    assert!(!tool_claude.reached && tool_claude.reason.as_deref() == Some("format"), "tool: {tool_claude:?}");

    // The card's "Not linked" line is the other engines: Codex has a directory and no link into the store.
    let skill_ann = anns.iter().find(|a| a.asset_path == asset_key_for(&conn, &skill.path).unwrap()).unwrap();
    let codex = skill_ann.reach.iter().find(|r| r.engine_key == "codex").expect("codex has a reach verdict");
    assert!(!codex.reached && codex.reason.as_deref() == Some("root_not_linked"), "codex: {codex:?}");
}
