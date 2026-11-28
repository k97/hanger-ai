//! The webview matches an inventory row to its annotation by path. The row's path is the raw
//! spelling the walk found; the annotation's `asset_path` is the stored, canonicalised one, so
//! any symlink in between made the exact match miss. `asset_key_for` is the one resolver both
//! the inspector and a run's scope go through.

use std::fs;
use std::os::unix::fs as unix_fs;
use std::sync::{Mutex, OnceLock};
use tauri_app_lib::annotations::asset_annotations;
use tauri_app_lib::preferences::{asset_key_for, resolve_asset_keys_at, PreferencesStore};
use tauri_app_lib::scanner::{DirectoryScanner, Scanner};

static ENV: OnceLock<Mutex<()>> = OnceLock::new();

struct Scanned {
    db: std::path::PathBuf,
    inv: tauri_app_lib::domain::Inventory,
    _dirs: Vec<tempfile::TempDir>,
}

/// A throwaway HOME whose Claude Code skill, subagent and rule are symlinks to a folder outside it,
/// next to one plain skill, scanned through the real global walk.
fn scanned() -> Scanned {
    let home = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let o = outside.path();
    fs::create_dir_all(o.join("skills/linked-skill")).unwrap();
    fs::write(o.join("skills/linked-skill/SKILL.md"), "---\nname: linked-skill\ndescription: d\n---\nbody").unwrap();
    fs::create_dir_all(o.join("agents")).unwrap();
    fs::write(o.join("agents/linked-agent.md"), "---\nname: linked-agent\ndescription: d\n---\nbody").unwrap();
    fs::write(o.join("CLAUDE.md"), "# rules").unwrap();
    let c = home.path().join(".claude");
    let x = home.path().join(".codex");
    fs::create_dir_all(x.join("skills/plain-skill")).unwrap();
    fs::write(x.join("skills/plain-skill/SKILL.md"), "---\nname: plain-skill\ndescription: d\n---\nbody").unwrap();
    fs::create_dir_all(c.join("agents")).unwrap();
    // The walk does not follow a linked skill folder, but it does follow a linked `skills` root.
    unix_fs::symlink(o.join("skills"), c.join("skills")).unwrap();
    unix_fs::symlink(o.join("agents/linked-agent.md"), c.join("agents/linked-agent.md")).unwrap();
    unix_fs::symlink(o.join("CLAUDE.md"), c.join("CLAUDE.md")).unwrap();

    std::env::set_var("HANGER_TEST_HOME", home.path());
    let project = tempfile::tempdir().unwrap();
    let db = project.path().join("hanger.db");
    let scanner = DirectoryScanner { db_path: db.clone(), cancellation_token: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)) };
    let inv = scanner.scan(project.path()).unwrap();
    Scanned { db, inv, _dirs: vec![home, outside, project] }
}

fn key_of(s: &Scanned, raw: &str) -> Option<String> {
    let conn = rusqlite::Connection::open_with_flags(&s.db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    asset_key_for(&conn, raw)
}

#[test]
fn a_row_reached_through_a_symlink_resolves_to_its_annotation() {
    let _g = ENV.get_or_init(|| Mutex::new(())).lock().unwrap();
    let s = scanned();
    let annotated: Vec<String> = asset_annotations(&s.db).unwrap().into_iter().map(|a| a.asset_path).collect();

    let skill = s.inv.skills.iter().find(|k| k.name == "linked-skill").unwrap_or_else(|| panic!("{:?} {:?} {:?}", s.inv.skills.iter().map(|k| (&k.name, &k.path)).collect::<Vec<_>>(), s.inv.subagents.iter().map(|k| &k.path).collect::<Vec<_>>(), s.inv.rules.iter().map(|k| &k.path).collect::<Vec<_>>()));
    let agent = s.inv.subagents.iter().find(|k| k.name == "linked-agent").expect("scanned the linked subagent");
    for (kind, raw) in [("skill", skill.path.clone()), ("subagent", agent.path.clone())] {
        let key = key_of(&s, &raw).unwrap_or_else(|| panic!("{kind}: no key for {raw}; annotated: {annotated:?}"));
        assert!(annotated.contains(&key), "{kind}: {key} is not an annotation key in {annotated:?}");
        assert_ne!(key, raw, "{kind}: the fixture must make raw and stored differ, or it proves nothing");
    }
    // Rules: scanned through the same symlink (~/.claude/CLAUDE.md).
    if let Some(rule) = s.inv.rules.iter().find(|r| r.path.ends_with(".claude/CLAUDE.md")) {
        let key = key_of(&s, &rule.path).expect("rule key");
        assert!(annotated.contains(&key));
    } else {
        panic!("the scan did not list the symlinked rule: {:?}", s.inv.rules.iter().map(|r| &r.path).collect::<Vec<_>>());
    }
}

#[test]
fn a_plain_row_keeps_its_own_key() {
    let _g = ENV.get_or_init(|| Mutex::new(())).lock().unwrap();
    let s = scanned();
    let plain = s.inv.skills.iter().find(|k| k.name == "plain-skill").unwrap();
    let key = key_of(&s, &plain.path).unwrap();
    let annotated: Vec<String> = asset_annotations(&s.db).unwrap().into_iter().map(|a| a.asset_path).collect();
    assert!(annotated.contains(&key));
}

#[test]
fn a_path_the_store_does_not_hold_has_no_key() {
    let _g = ENV.get_or_init(|| Mutex::new(())).lock().unwrap();
    let s = scanned();
    assert_eq!(key_of(&s, "/nowhere/at/all"), None);
}

#[test]
fn the_command_logic_maps_only_held_paths() {
    let _g = ENV.get_or_init(|| Mutex::new(())).lock().unwrap();
    let s = scanned();
    let plain = s.inv.skills.iter().find(|k| k.name == "plain-skill").unwrap().path.clone();
    let linked = s.inv.subagents.iter().find(|k| k.name == "linked-agent").unwrap().path.clone();
    let got = resolve_asset_keys_at(&s.db, vec![plain.clone(), linked.clone(), "/nowhere".into()]).unwrap();
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.contains_key(&plain) && got.contains_key(&linked) && !got.contains_key("/nowhere"));
    assert_ne!(got[&linked], linked);
}

#[test]
fn a_folder_named_with_a_colon_is_a_path_not_a_registration_key() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");
    let store = PreferencesStore::new(&db).unwrap();
    let root = store.upsert_root("engine_global", dir.path().to_str().unwrap(), None, "r", 1).unwrap();
    // `a:b` exists; a sibling `a` does not. Read as `path:name` the lookup would resolve a file part that is not there.
    let folder = dir.path().join("skills/a:b");
    fs::create_dir_all(&folder).unwrap();
    // Seeded as stored by a path that was not canonicalised (the file part `.../a` cannot be), then asked for as itself.
    store.upsert_asset(root, None, "skill", "global", "ab", folder.to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    let stored: String = conn.query_row("SELECT abs_path FROM assets", [], |r| r.get(0)).unwrap();
    assert_eq!(asset_key_for(&conn, folder.to_str().unwrap()), Some(stored));
    // And a registration key still resolves.
    let reg = format!("{}/c.json:srv", dir.path().display());
    store.upsert_asset(root, None, "tool", "global", "srv", &reg, None, None, "ok", None, 1, 1).unwrap();
    assert!(asset_key_for(&conn, &reg).is_some());
}
