//! The proposal record: its wire shape, its 0600 file and its 0700 folder.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::json;
use tauri_app_lib::mcp_server::proposals::{
    engine_of_client, load, save, sweep, waiting, Ask, Proposal, Status, FORGET_AFTER_MS,
};

fn id(n: u128) -> String {
    uuid::Uuid::from_u128(n).to_string()
}

fn proposal(n: u128, at_ms: i64) -> Proposal {
    Proposal {
        id: id(n),
        at_ms,
        asked_by: Some("claude-code".into()),
        ask: Ask::Skill { key: "skill:x".into(), enabled: false },
        status: Status::Waiting,
    }
}

fn dir() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("mcp").join("proposals");
    (tmp, dir)
}

#[test]
fn the_ask_wire_shape_is_pinned() {
    let asks = vec![
        (
            Ask::Server { engine_id: "codex".into(), key: "/h/.codex/config.toml:github".into(), enabled: false },
            json!({"verb":"server","engine_id":"codex","key":"/h/.codex/config.toml:github","enabled":false}),
        ),
        (
            Ask::Skill { key: "kept-skill:u".into(), enabled: true },
            json!({"verb":"skill","key":"kept-skill:u","enabled":true}),
        ),
        (Ask::Undo { of: "p1".into() }, json!({"verb":"undo","of":"p1"})),
    ];
    for (ask, wire) in asks {
        assert_eq!(serde_json::to_value(&ask).unwrap(), wire);
        assert_eq!(serde_json::from_value::<Ask>(wire).unwrap(), ask);
    }
    let statuses = vec![
        (Status::Waiting, json!({"state":"waiting"})),
        (
            Status::Applied { receipt_id: Some("file:1".into()), stopped_at: None },
            json!({"state":"applied","receipt_id":"file:1"}),
        ),
        (
            Status::Applied { receipt_id: Some("profile-load:u".into()), stopped_at: Some("write_failed".into()) },
            json!({"state":"applied","receipt_id":"profile-load:u","stopped_at":"write_failed"}),
        ),
        (
            Status::Undone { receipt_id: Some("file:2".into()) },
            json!({"state":"undone","receipt_id":"file:2"}),
        ),
        (Status::Declined, json!({"state":"declined"})),
        (Status::Expired, json!({"state":"expired"})),
        (Status::Failed { code: "boom".into() }, json!({"state":"failed","code":"boom"})),
    ];
    for (status, wire) in statuses {
        assert_eq!(serde_json::to_value(&status).unwrap(), wire);
        assert_eq!(serde_json::from_value::<Status>(wire).unwrap(), status);
    }
}

#[test]
fn a_proposal_carries_no_free_text() {
    let value = serde_json::to_value(proposal(1, 0)).unwrap();
    let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["ask", "asked_by", "at_ms", "id", "status"]);
}

#[test]
fn proposal_files_are_0600_in_a_0700_folder() {
    let (_tmp, dir) = dir();
    let p = proposal(1, 0);
    save(&dir, &p).unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join(format!("{}.json", p.id))), 0o600);
    assert_eq!(load(&dir, &p.id, 0), Some(p));
}

#[test]
fn a_relative_folder_is_refused() {
    let rel = format!("rel-{}", id(9));
    assert!(save(Path::new(&format!("{rel}/p")), &proposal(1, 0)).is_err());
    assert!(!Path::new(&rel).exists());
}

#[test]
fn an_id_that_is_not_a_uuid_touches_no_file() {
    let (tmp, dir) = dir();
    let p = proposal(0xabcdef, 0); // hex letters, so upper-casing changes the spelling
    save(&dir, &p).unwrap();
    std::fs::write(tmp.path().join("mcp").join("secret.json"), r#"{"id":"x"}"#).unwrap();
    assert_eq!(load(&dir, "../secret", 0), None);
    assert_eq!(load(&dir, "x/../y", 0), None);
    assert_eq!(load(&dir, &format!("{{{}}}", p.id), 0), None);
    assert_eq!(load(&dir, &p.id.to_uppercase(), 0), None);
}

#[test]
fn a_waiting_proposal_older_than_ten_minutes_reads_expired() {
    let (_tmp, dir) = dir();
    let p = proposal(1, 0);
    save(&dir, &p).unwrap();
    assert_eq!(load(&dir, &p.id, 600_000).unwrap().status, Status::Waiting);
    assert_eq!(load(&dir, &p.id, 600_001).unwrap().status, Status::Expired);
    assert!(waiting(&dir, 600_001).is_empty());
}

#[test]
fn waiting_is_oldest_first_and_skips_junk() {
    let (_tmp, dir) = dir();
    for (n, at) in [(1, 30), (2, 10), (3, 20)] {
        save(&dir, &proposal(n, at)).unwrap();
    }
    std::fs::write(dir.join("junk.json"), "{}").unwrap();
    std::fs::write(dir.join(format!("{}.json", id(4))), "{").unwrap();
    let ids: Vec<_> = waiting(&dir, 100).into_iter().map(|p| p.id).collect();
    assert_eq!(ids, [id(2), id(3), id(1)]);
}

#[test]
fn sweep_forgets_after_a_day() {
    let (_tmp, dir) = dir();
    save(&dir, &proposal(1, 0)).unwrap();
    save(&dir, &proposal(2, 50_000_000)).unwrap();
    sweep(&dir, FORGET_AFTER_MS + 1);
    assert!(load(&dir, &id(1), 0).is_none());
    assert!(load(&dir, &id(2), 0).is_some());
}

/// Filing a proposal: a model's public ids resolved against the live context,
/// the real key stored, nothing else written. Each call runs in a child of
/// this test binary (`child_propose`) with `env_clear()` and `HOME` set to the
/// canonical fixture home, as `mcp_server_boundary_tests.rs` does.
///
/// Read-only case: Cursor declares servers and has no `SWITCHES` row.
mod filing {

    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    use serde_json::{json, Value};
    use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
    use tauri_app_lib::mcp_server::proposals::{self, Ask, Proposal, Status};
    use tauri_app_lib::mcp_server::tools::public_name;
    use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

    const NOW: i64 = 1_000;
    const UUID_A: &str = "11111111-1111-4111-8111-111111111111";

    struct Fixture {
        _dir: tempfile::TempDir,
        home: PathBuf,
        system: PathBuf,
        db: PathBuf,
    }

    fn bare() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let home = root.join("home");
        let system = root.join("system");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&system).unwrap();
        let db = data_dir_for(&home).join("hanger.db");
        Fixture { _dir: dir, home, system, db }
    }

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn mark_scanned(f: &Fixture) {
        PreferencesStore::new(&f.db).unwrap().set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    }

    /// Codex (one server on, one off), Antigravity, Cursor (read-only), a store
    /// skill `demo`, and a scanned store.
    fn marked() -> Fixture {
        let f = bare();
        write(f.home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n\n[mcp_servers.idle]\ncommand = \"x\"\nenabled = false\n");
        write(f.home.join(".gemini/config/mcp_config.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"x\"}}}");
        write(f.home.join(".cursor/mcp.json"), "{\"mcpServers\":{\"fixed\":{\"command\":\"x\"}}}");
        write(f.home.join(".agents/skills/demo/SKILL.md"), "---\nname: demo\ndescription: d\n---\nbody\n");
        mark_scanned(&f);
        f
    }

    impl Fixture {
        fn run(&self, calls: Value) -> Vec<Value> {
            let out = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "filing::child_propose", "--ignored", "--nocapture", "--test-threads=1"])
                .env_clear()
                .env("HOME", &self.home)
                .env("HANGER_TEST_HOME", &self.home)
                .env("MCP_TEST_SYSTEM", &self.system)
                .env("MCP_TEST_CALLS", calls.to_string())
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success(), "child failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
            let start = stdout.find("<<<").unwrap_or_else(|| panic!("no reply:\n{stdout}")) + 3;
            let end = stdout[start..].find(">>>").unwrap() + start;
            serde_json::from_str(&stdout[start..end]).unwrap()
        }

        fn one(&self, call: Value) -> Value {
            self.run(json!([call])).remove(0)
        }

        fn folder(&self) -> PathBuf {
            server_places_at(&self.home, &self.system).proposals
        }

        fn files(&self) -> Vec<PathBuf> {
            fs::read_dir(self.folder()).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
        }

        fn only_proposal(&self) -> Proposal {
            let files = self.files();
            assert_eq!(files.len(), 1, "{files:?}");
            serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap()
        }
    }

    #[test]
    #[ignore = "child helper: runs MCP_TEST_CALLS against server_places_at(HOME, MCP_TEST_SYSTEM)"]
    fn child_propose() {
        use tauri_app_lib::mcp_server::proposals as pr;
        use tauri_app_lib::skill_switch::ops::{kept_for, set_enabled_for};
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let system = PathBuf::from(std::env::var("MCP_TEST_SYSTEM").unwrap());
        let p = server_places_at(&home, &system);
        let calls: Vec<Vec<Value>> = serde_json::from_str(&std::env::var("MCP_TEST_CALLS").unwrap()).unwrap();
        let s = |v: &Value| v.as_str().unwrap().to_string();
        let replies: Vec<Value> = calls
            .iter()
            .map(|c| match s(&c[0]).as_str() {
                "server" => serde_json::to_value(pr::propose_server(&p, &s(&c[1]), &s(&c[2]), c[3].as_bool().unwrap(), None, NOW)),
                "skill" => serde_json::to_value(pr::propose_skill(&p, &s(&c[1]), c[2].as_bool().unwrap(), None, NOW)),
                "undo" => serde_json::to_value(pr::propose_undo(&p, &s(&c[1]), None, NOW)),
                "get" => serde_json::to_value(pr::get_proposal(&p, &s(&c[1]), NOW)),
                "skill_off" => Ok(json!(set_enabled_for(&p.skills, &[], &s(&c[1]), false).is_ok())),
                "kept" => Ok(json!(kept_for(&p.skills).skills.iter().map(|k| k.key.clone()).collect::<Vec<_>>())),
                other => panic!("no call {other}"),
            }
            .unwrap())
            .collect();
        println!("<<<{}>>>", serde_json::to_string(&replies).unwrap());
    }

    fn err(code: &str) -> Value {
        json!({ "Err": code })
    }

    fn waiting_proposal(id: &str, at_ms: i64) -> Proposal {
        Proposal { id: id.to_string(), at_ms, asked_by: None, ask: Ask::Skill { key: "skill:demo".into(), enabled: false }, status: Status::Waiting }
    }

    #[test]
    fn a_server_key_is_resolved_to_the_real_key_and_stored() {
        let f = marked();
        let r = f.one(json!(["server", "codex", "~/.codex/config.toml:github", false]));
        assert_eq!(r["Ok"]["result"]["expires_at_ms"], NOW + proposals::EXPIRES_AFTER_MS);
        let saved = f.only_proposal();
        assert_eq!(saved.id, r["Ok"]["result"]["id"]);
        assert_eq!(saved.at_ms, NOW);
        assert_eq!(saved.status, Status::Waiting);
        let Ask::Server { engine_id, key, enabled } = saved.ask else { panic!("not a server ask") };
        assert_eq!((engine_id.as_str(), enabled), ("codex", false));
        assert_eq!(key, format!("{}/.codex/config.toml:github", f.home.display()));
        assert!(key.starts_with('/'));
    }

    #[test]
    fn a_key_differing_by_one_byte_is_not_found() {
        let f = marked();
        assert_eq!(f.one(json!(["server", "codex", "~/.codex/config.toml:githuB", false])), err("not_found"));
        assert!(f.files().is_empty());
    }

    #[test]
    fn two_long_names_sharing_127_characters_are_ambiguous() {
        let f = marked();
        let (a, b) = ("a".repeat(127) + "xy", "a".repeat(127) + "yz");
        assert_eq!(public_name(&a), public_name(&b));
        write(f.home.join(".codex/config.toml"), &format!("[mcp_servers.{a}]\ncommand = \"x\"\n\n[mcp_servers.{b}]\ncommand = \"x\"\n"));
        let id = format!("~/.codex/config.toml:{}", public_name(&a));
        assert_eq!(f.one(json!(["server", "codex", id, false])), err("ambiguous"));
        assert!(f.files().is_empty());
    }

    #[test]
    fn another_engines_key_is_not_found() {
        let f = marked();
        assert_eq!(f.one(json!(["server", "antigravity", "~/.codex/config.toml:github", false])), err("not_found"));
        // The same key under its own engine, and Antigravity's own, do resolve.
        assert!(f.one(json!(["server", "antigravity", "~/.gemini/config/mcp_config.json:docs", false]))["Ok"].is_object());
    }

    #[test]
    fn a_server_already_off_is_already_so() {
        let f = marked();
        assert_eq!(f.one(json!(["server", "codex", "~/.codex/config.toml:idle", false])), err("already_so"));
        assert_eq!(f.one(json!(["server", "codex", "~/.codex/config.toml:github", true])), err("already_so"));
        assert!(f.files().is_empty());
        assert!(f.one(json!(["server", "codex", "~/.codex/config.toml:idle", true]))["Ok"].is_object());
    }

    #[test]
    fn a_read_only_item_is_refused() {
        let f = marked();
        assert_eq!(f.one(json!(["server", "cursor", "~/.cursor/mcp.json:fixed", false])), err("read_only"));
        assert!(f.files().is_empty());
    }

    #[test]
    fn a_skill_asset_id_resolves_through_the_store() {
        let f = marked();
        let r = f.one(json!(["skill", "~/.agents/skills/demo", false]));
        assert!(r["Ok"].is_object(), "{r}");
        assert_eq!(f.only_proposal().ask, Ask::Skill { key: "skill:demo".into(), enabled: false });
        assert_eq!(f.one(json!(["skill", "~/.agents/skills/demo", true])), err("already_so"));
        write(f.home.join(".agents/skills/.hidden/SKILL.md"), "x");
        for bad in ["~/.agents/skills/../x", "/etc/x", "~/.agents/skills/nope", "~/.agents/skills/demo/SKILL.md", "~/.agents/skills/.hidden"] {
            assert_eq!(f.one(json!(["skill", bad, false])), err("not_found"), "{bad}");
        }
        assert_eq!(f.files().len(), 1, "only the first, good ask was filed");
    }

    #[test]
    fn a_kept_skill_is_asked_back_on_by_its_store_id() {
        let f = marked();
        assert_eq!(f.run(json!([["skill_off", "skill:demo"]])), vec![json!(true)]);
        let kept = f.one(json!(["kept"]));
        let key = kept[0].as_str().unwrap().to_string();
        assert!(key.starts_with("kept-skill:"));
        let r = f.one(json!(["skill", "~/.agents/skills/demo", true]));
        assert!(r["Ok"].is_object(), "{r}");
        assert_eq!(f.only_proposal().ask, Ask::Skill { key, enabled: true });
        assert_eq!(f.one(json!(["skill", "~/.agents/skills/demo", false])), err("not_found"));
        // A second kept `demo` makes the name ambiguous.
        write(f.home.join(".agents/skills/demo/SKILL.md"), "---\nname: demo\ndescription: d\n---\nbody\n");
        assert_eq!(f.run(json!([["skill_off", "skill:demo"]])), vec![json!(true)]);
        assert_eq!(f.one(json!(["skill", "~/.agents/skills/demo", true])), err("ambiguous"));
    }

    #[test]
    fn an_undo_needs_an_applied_proposal_with_a_receipt() {
        let f = marked();
        let dir = f.folder();
        let ids: Vec<String> = (1..=7).map(|n| format!("{n:08}-1111-4111-8111-111111111111")).collect();
        let cases = [
            (Status::Waiting, Ask::Skill { key: "skill:demo".into(), enabled: false }),
            (Status::Applied { receipt_id: None, stopped_at: None }, Ask::Skill { key: "skill:demo".into(), enabled: false }),
            (Status::Undone { receipt_id: Some("file:2".into()) }, Ask::Skill { key: "skill:demo".into(), enabled: false }),
            (Status::Declined, Ask::Skill { key: "skill:demo".into(), enabled: false }),
            (Status::Applied { receipt_id: Some("file:3".into()), stopped_at: None }, Ask::Undo { of: UUID_A.into() }),
        ];
        // Each case gets its own folder state: Waiting ones would fill the queue.
        for (i, (status, ask)) in cases.into_iter().enumerate() {
            proposals::save(&dir, &Proposal { id: ids[i].clone(), at_ms: NOW, asked_by: None, ask, status }).unwrap();
            assert_eq!(f.one(json!(["undo", ids[i]])), err("not_undoable"), "case {i}");
        }
        let good = &ids[5];
        let applied = Status::Applied { receipt_id: Some("file:1".into()), stopped_at: None };
        proposals::save(&dir, &Proposal { status: applied, ..waiting_proposal(good, NOW) }).unwrap();
        let r = f.one(json!(["undo", good]));
        let new_id = r["Ok"]["result"]["id"].as_str().unwrap().to_string();
        let saved: Proposal = serde_json::from_slice(&fs::read(dir.join(format!("{new_id}.json"))).unwrap()).unwrap();
        assert_eq!(saved.ask, Ask::Undo { of: good.clone() });
        assert_eq!(f.one(json!(["undo", ids[6]])), err("not_found"));
        assert_eq!(f.one(json!(["undo", "../x"])), err("not_found"));
    }

    #[test]
    fn get_proposal_reports_state_and_undoability() {
        let f = marked();
        let dir = f.folder();
        let applied = Proposal { status: Status::Applied { receipt_id: Some("file:1".into()), stopped_at: None }, ..waiting_proposal(UUID_A, NOW) };
        proposals::save(&dir, &applied).unwrap();
        let r = f.one(json!(["get", UUID_A]));
        assert_eq!(r["Ok"]["result"], json!({ "id": UUID_A, "state": "applied", "failure_code": null, "undoable": true }));
        let failed = Proposal { status: Status::Failed { code: "busy".into() }, ..waiting_proposal(UUID_A, NOW) };
        proposals::save(&dir, &failed).unwrap();
        let r = f.one(json!(["get", UUID_A]));
        assert_eq!(r["Ok"]["result"], json!({ "id": UUID_A, "state": "failed", "failure_code": "busy", "undoable": false }));
        let undone = Proposal { status: Status::Undone { receipt_id: Some("file:2".into()) }, ..waiting_proposal(UUID_A, NOW) };
        proposals::save(&dir, &undone).unwrap();
        assert_eq!(f.one(json!(["get", UUID_A]))["Ok"]["result"]["undoable"], false);
        let undo_ask = Proposal { ask: Ask::Undo { of: UUID_A.into() }, status: Status::Applied { receipt_id: Some("file:3".into()), stopped_at: None }, ..waiting_proposal(UUID_A, NOW) };
        proposals::save(&dir, &undo_ask).unwrap();
        assert_eq!(f.one(json!(["get", UUID_A]))["Ok"]["result"]["undoable"], false);
        assert_eq!(f.one(json!(["get", "22222222-2222-4222-8222-222222222222"])), err("not_found"));
    }

    #[test]
    fn a_failed_save_says_so() {
        let f = marked();
        write(f.folder(), "not a folder");
        assert_eq!(f.one(json!(["server", "codex", "~/.codex/config.toml:github", false])), err("not_saved"));
    }

    #[test]
    fn a_sixth_waiting_proposal_is_queue_full() {
        let f = marked();
        for n in 1..=5 {
            proposals::save(&f.folder(), &waiting_proposal(&format!("{n:08}-1111-4111-8111-111111111111"), NOW)).unwrap();
        }
        assert_eq!(f.one(json!(["server", "codex", "~/.codex/config.toml:github", false])), err("queue_full"));
        assert_eq!(f.files().len(), 5);
    }

    #[test]
    fn every_proposal_tool_refuses_before_the_first_scan() {
        let f = bare();
        PreferencesStore::new(&f.db).unwrap();
        let replies = f.run(json!([
            ["server", "codex", "~/.codex/config.toml:github", false],
            ["skill", "~/.agents/skills/demo", false],
            ["undo", UUID_A],
            ["get", UUID_A]
        ]));
        assert_eq!(replies, vec![err("not_scanned_yet"); 4]);
        assert!(!f.folder().exists());
    }
}

#[test]
fn engine_of_client_maps_only_measured_names() {
    assert_eq!(engine_of_client("claude-code"), Some("claude-code"));
    assert_eq!(engine_of_client("Claude Code"), None);
    assert_eq!(engine_of_client(""), None);
}
