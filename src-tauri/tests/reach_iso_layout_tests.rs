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
}
