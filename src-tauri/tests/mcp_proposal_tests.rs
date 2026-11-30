//! The proposal record: its wire shape, its 0600 file and its 0700 folder.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::json;
use tauri_app_lib::mcp_server::proposals::{
    engine_of_client, load, save, sweep, waiting, Ask, Proposal, ReadTool, Status, FORGET_AFTER_MS,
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
        (
            Ask::ApplyProfile { profile: "Coding".into(), everything_else_off: false },
            json!({"verb":"apply_profile","profile":"Coding","everything_else_off":false}),
        ),
        (
            Ask::Add { engine_id: "codex".into(), from_key: "/h/.claude.json:github".into() },
            json!({"verb":"add","engine_id":"codex","from_key":"/h/.claude.json:github"}),
        ),
        (
            Ask::Remove { engine_id: "codex".into(), key: "/h/.codex/config.toml:github".into() },
            json!({"verb":"remove","engine_id":"codex","key":"/h/.codex/config.toml:github"}),
        ),
        (
            Ask::AddFromRegistry { engine_id: "codex".into(), registry_name: "io.github.example/weather".into(), version: "1.4.2".into() },
            json!({"verb":"add_from_registry","engine_id":"codex","registry_name":"io.github.example/weather","version":"1.4.2"}),
        ),
        (
            Ask::Read { tool: ReadTool::EngineContext, id: "gemini".into() },
            json!({"verb":"read","tool":"engine_context","id":"gemini"}),
        ),
        (
            Ask::Read { tool: ReadTool::Reach, id: "~/.agents/skills/demo".into() },
            json!({"verb":"read","tool":"reach","id":"~/.agents/skills/demo"}),
        ),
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
fn an_ask_carries_no_free_text() {
    let asks = [
        (Ask::Add { engine_id: "e".into(), from_key: "k".into() }, vec!["engine_id", "from_key", "verb"]),
        (Ask::Remove { engine_id: "e".into(), key: "k".into() }, vec!["engine_id", "key", "verb"]),
        (Ask::AddFromRegistry { engine_id: "e".into(), registry_name: "n".into(), version: "1.0.0".into() }, vec!["engine_id", "registry_name", "verb", "version"]),
    ];
    for (ask, expected) in asks {
        let value = serde_json::to_value(&ask).unwrap();
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, expected);
    }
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
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::Command;

    use serde_json::{json, Value};
    use tauri_app_lib::mcp_server::approve;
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
        /// A stub Registry's base URL, when a test serves one.
        registry: String,
    }

    fn bare() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let home = root.join("home");
        let system = root.join("system");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&system).unwrap();
        let db = data_dir_for(&home).join("hanger.db");
        Fixture { _dir: dir, home, system, db, registry: String::new() }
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
                .env("MCP_TEST_REGISTRY", &self.registry)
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
        use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli};
        use tauri_app_lib::mcp_server::approve;
        use tauri_app_lib::mcp_server::proposals as pr;
        use tauri_app_lib::skill_switch::ops::{kept_for, set_enabled_for};
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let system = PathBuf::from(std::env::var("MCP_TEST_SYSTEM").unwrap());
        let mut p = server_places_at(&home, &system);
        if let Ok(base) = std::env::var("MCP_TEST_REGISTRY").map(|b| b.to_string()).and_then(|b| if b.is_empty() { Err(std::env::VarError::NotPresent) } else { Ok(b) }) {
            p.registry_base = base;
        }
        let calls: Vec<Vec<Value>> = serde_json::from_str(&std::env::var("MCP_TEST_CALLS").unwrap()).unwrap();
        let s = |v: &Value| v.as_str().unwrap().to_string();
        // The fixture's fake `claude`, when it wrote one (`fake_claude`).
        let fake = home.parent().unwrap().join("bin").join("claude");
        let cli = ClaudeCli { program: fake.exists().then_some(fake), path_env: "/usr/bin:/bin".into() };
        let block_on = |run: std::pin::Pin<Box<dyn std::future::Future<Output = Value> + '_>>| {
            tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(run)
        };
        let replies: Vec<Value> = calls
            .iter()
            .map(|c| match s(&c[0]).as_str() {
                "server" => serde_json::to_value(pr::propose_server(&p, &s(&c[1]), &s(&c[2]), c[3].as_bool().unwrap(), None, NOW)),
                "skill" => serde_json::to_value(pr::propose_skill(&p, &s(&c[1]), c[2].as_bool().unwrap(), None, NOW)),
                "add" => serde_json::to_value(pr::propose_add(&p, &s(&c[1]), &s(&c[2]), None, NOW)),
                "remove" => serde_json::to_value(pr::propose_remove(&p, &s(&c[1]), &s(&c[2]), None, NOW)),
                "registry_add" => serde_json::to_value(pr::propose_registry_add(&p, &s(&c[1]), &s(&c[2]), &s(&c[3]), None, NOW)),
                "undo" => serde_json::to_value(pr::propose_undo(&p, &s(&c[1]), None, NOW)),
                "profile" => serde_json::to_value(pr::propose_profile(&p, &s(&c[1]), c[2].as_bool().unwrap(), None, NOW)),
                "read" => {
                    let tool = if s(&c[1]) == "reach" { pr::ReadTool::Reach } else { pr::ReadTool::EngineContext };
                    serde_json::to_value(pr::propose_read(&p, tool, &s(&c[2]), None, NOW))
                }
                // The non-agent server's own read: it must never file.
                "engine_context" => serde_json::to_value(tauri_app_lib::mcp_server::tools::engine_context(&p, &s(&c[1])).map(|f| f.result.engine_id)),
                "get" => serde_json::to_value(pr::get_proposal(&p, &s(&c[1]), NOW)),
                "skill_off" => Ok(json!(set_enabled_for(&p.skills, &[], &s(&c[1]), false).is_ok())),
                "skill_on" => Ok(json!(set_enabled_for(&p.skills, &[], &s(&c[1]), true).ok().and_then(|r| r.receipt_id))),
                "kept" => Ok(json!(kept_for(&p.skills).skills.iter().map(|k| k.key.clone()).collect::<Vec<_>>())),
                "pending" => serde_json::to_value(approve::pending(&p, c.get(1).and_then(Value::as_i64).unwrap_or(NOW))),
                "builds" => Ok(json!(approve::preview_builds())),
                "invalidate" => Ok(json!(approve::invalidate_previews())),
                "switch" => {
                    let cli = ClaudeCli { program: None, path_env: String::new() };
                    let (engine, key) = (s(&c[1]), s(&c[2]));
                    let run = ops::set_enabled_for(&p.switch, &cli, &engine, &key, c[3].as_bool().unwrap(), |_| None);
                    let reply = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(run);
                    Ok(json!(reply.map(|r| r.receipt_id).map_err(|e| e.code())))
                }
                "decide" => {
                    let now = c.get(3).and_then(Value::as_i64).unwrap_or(NOW);
                    let (id, yes) = (s(&c[1]), c[2].as_bool().unwrap());
                    Ok(block_on(Box::pin(async { json!(approve::decide(&p, &cli, &[], &id, yes, &|| now).await) })))
                }
                // Two approvals of one proposal, at once.
                "decide_twice" => {
                    let id = s(&c[1]);
                    Ok(block_on(Box::pin(async {
                        let (a, b) = tokio::join!(approve::decide(&p, &cli, &[], &id, true, &|| NOW), approve::decide(&p, &cli, &[], &id, true, &|| NOW));
                        json!([a, b])
                    })))
                }
                // A (yielding, through the fake `claude`) holds the lock; B
                // queues behind it; the clock passes B's expiry meanwhile.
                // `join!` polls in order: A takes the lock, B starts
                // waiting, then the clock moves.
                "expiry_race" => {
                    let (a, b, late) = (s(&c[1]), s(&c[2]), c[3].as_i64().unwrap());
                    let clock = std::sync::atomic::AtomicI64::new(NOW);
                    let now = || clock.load(std::sync::atomic::Ordering::SeqCst);
                    Ok(block_on(Box::pin(async {
                        let (ra, rb, ()) = tokio::join!(
                            approve::decide(&p, &cli, &[], &a, true, &now),
                            approve::decide(&p, &cli, &[], &b, true, &now),
                            async { clock.store(late, std::sync::atomic::Ordering::SeqCst) }
                        );
                        json!([ra, rb])
                    })))
                }
                "undo_approved" => {
                    let id = s(&c[1]);
                    Ok(block_on(Box::pin(async { json!(approve::undo_approved(&p, &cli, &[], &id, NOW).await) })))
                }
                "engine_of" => Ok(json!(approve::engine_of(&p, &s(&c[1]), NOW))),
                // A file written from inside the child, so its preview cache is the one kept.
                "write" => Ok(json!(std::fs::write(s(&c[1]), s(&c[2])).is_ok())),
                "receipts" => Ok(json!(tauri_app_lib::mcp::switch::apply::latest_receipts(&p.switch.backups).len())),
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
    fn a_read_proposal_names_a_tool_and_an_id_only() {
        let f = marked();
        assert!(f.one(json!(["read", "engine_context", "codex"]))["Ok"].is_object());
        assert_eq!(serde_json::to_value(f.only_proposal().ask).unwrap(), json!({"verb":"read","tool":"engine_context","id":"codex"}));
    }

    #[test]
    fn a_read_proposal_for_an_unknown_id_is_not_found_and_writes_nothing() {
        let f = marked();
        assert_eq!(f.one(json!(["read", "engine_context", "no-such-engine"])), err("not_found"));
        assert_eq!(f.one(json!(["read", "reach", "~/.agents/skills/nope"])), err("not_found"));
        assert!(f.files().is_empty(), "{:?}", f.files());
    }

    #[test]
    fn a_read_refuses_before_the_first_scan() {
        let f = bare();
        PreferencesStore::new(&f.db).unwrap();
        assert_eq!(f.one(json!(["read", "engine_context", "codex"])), err("not_scanned_yet"));
    }

    #[test]
    fn approving_a_read_writes_no_engine_file() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let before = fs::read(&config).unwrap();
        let id = f.one(json!(["read", "engine_context", "codex"]))["Ok"]["result"]["id"].as_str().unwrap().to_string();
        f.one(json!(["decide", id, true]));
        assert_eq!(fs::read(&config).unwrap(), before);
        assert_eq!(saved(&f, &id).status, Status::Applied { receipt_id: None, stopped_at: None });
    }

    #[test]
    fn a_read_preview_is_nothing_with_hangers_own_name() {
        let f = marked();
        f.one(json!(["read", "engine_context", "codex"]));
        let p = only_preview(&f);
        assert_eq!(p["change"], json!({ "type": "nothing" }));
        assert_eq!(p["to"], Value::Null);
        assert_eq!(p["target"], json!({ "kind": "read", "tool": "engine_context", "engine_id": "codex" }));
        assert_eq!(p["name"], "Codex");
    }

    #[test]
    fn a_reach_read_files_the_resolved_path_and_previews_its_public_name() {
        let f = marked();
        let s = PreferencesStore::new(&f.db).unwrap();
        let agents = f.home.join(".agents");
        let root = s.upsert_root("engine_global", agents.to_str().unwrap(), None, ".agents", 1_700_000_000).unwrap();
        let path = agents.join("skills/demo");
        s.upsert_asset(root, None, "skill", "global", "demo", path.to_str().unwrap(), None, None, "ok", None, 1_700_000_000, 1_700_000_000).unwrap();
        assert!(f.one(json!(["read", "reach", "~/.agents/skills/demo"]))["Ok"].is_object());
        assert_eq!(serde_json::to_value(f.only_proposal().ask).unwrap(), json!({"verb":"read","tool":"reach","id":"~/.agents/skills/demo"}));
        let p = only_preview(&f);
        assert_eq!(p["name"], "demo");
        assert_eq!(p["target"], json!({ "kind": "read", "tool": "reach", "engine_id": null }));
        assert_eq!(p["change"], json!({ "type": "nothing" }));
    }

    #[test]
    fn a_reach_read_is_named_by_the_stores_name_not_the_folder() {
        let f = marked();
        let s = PreferencesStore::new(&f.db).unwrap();
        let agents = f.home.join(".agents");
        let root = s.upsert_root("engine_global", agents.to_str().unwrap(), None, ".agents", 1_700_000_000).unwrap();
        let path = agents.join("skills/folder-name");
        s.upsert_asset(root, None, "skill", "global", "Pretty Name", path.to_str().unwrap(), None, None, "ok", None, 1_700_000_000, 1_700_000_000).unwrap();
        assert!(f.one(json!(["read", "reach", "~/.agents/skills/folder-name"]))["Ok"].is_object());
        assert_eq!(only_preview(&f)["name"], "Pretty Name");
    }

    #[test]
    fn the_user_facing_server_files_nothing_on_a_read() {
        let f = marked();
        assert!(f.one(json!(["engine_context", "codex"]))["Ok"].is_string());
        assert_eq!(f.one(json!(["engine_context", "no-such-engine"])), err("not_found"));
        assert!(f.files().is_empty(), "{:?}", f.files());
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

    // ---- Task 4: previews ------------------------------------------------

    fn save_waiting(f: &Fixture, n: u128, at_ms: i64, ask: Ask) -> String {
        let id = uuid::Uuid::from_u128(n).to_string();
        proposals::save(&f.folder(), &Proposal { id: id.clone(), at_ms, asked_by: Some("claude-code".into()), ask, status: Status::Waiting }).unwrap();
        id
    }

    fn server_ask(f: &Fixture, engine: &str, file: &str, name: &str, enabled: bool) -> Ask {
        Ask::Server { engine_id: engine.into(), key: format!("{}/{file}:{name}", f.home.display()), enabled }
    }

    fn only_preview(f: &Fixture) -> Value {
        let r = f.one(json!(["pending"]));
        assert_eq!(r["count"], 1, "{r}");
        r["proposals"][0].clone()
    }

    fn lines_of(preview: &Value) -> Vec<String> {
        assert_eq!(preview["change"]["type"], "lines", "{preview}");
        preview["change"]["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_proposal_the_agent_filed_previews_as_hangers_agent() {
        let f = marked();
        let ask = server_ask(&f, "codex", ".codex/config.toml", "github", false);
        let id = uuid::Uuid::from_u128(1).to_string();
        proposals::save(&f.folder(), &Proposal { id, at_ms: NOW, asked_by: Some("hanger-agent".into()), ask, status: Status::Waiting }).unwrap();
        assert_eq!(only_preview(&f)["asked_by"], "Hanger's Agent");
    }

    #[test]
    fn a_codex_off_previews_one_added_flag_line() {
        let f = marked();
        save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        let p = only_preview(&f);
        assert_eq!(p["change"], json!({ "type": "lines", "lines": ["+ enabled = false"] }));
        assert_eq!(p["to"], "off");
        assert_eq!(p["undo"], false);
        assert_eq!(p["name"], "github");
        assert_eq!(p["asked_by"], "Claude Code");
        assert_eq!(p["expires_at_ms"], NOW + proposals::EXPIRES_AFTER_MS);
        assert_eq!(p["target"]["kind"], "server");
        assert_eq!(p["target"]["engine_id"], "codex");
        assert!(p["target"]["config_path"].as_str().unwrap().starts_with("~/"), "{p}");
    }

    #[test]
    fn an_antigravity_off_previews_its_disabled_key() {
        let f = marked();
        write(f.home.join(".gemini/config/mcp_config.json"), "{\n  \"mcpServers\": {\n    \"docs\": {\n      \"command\": \"x\"\n    }\n  }\n}\n");
        save_waiting(&f, 1, NOW, server_ask(&f, "antigravity", ".gemini/config/mcp_config.json", "docs", false));
        let lines = lines_of(&only_preview(&f));
        let added: Vec<_> = lines.iter().filter(|l| l.starts_with("+ ")).collect();
        assert_eq!(added.len(), 1, "{lines:?}");
        assert!(added[0].contains("\"disabled\": true"), "{lines:?}");
    }

    #[test]
    fn a_gemini_off_previews_its_state_file() {
        let f = marked();
        write(f.home.join(".gemini/settings.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"x\"}}}");
        assert!(!f.home.join(".gemini/mcp-server-enablement.json").exists());
        save_waiting(&f, 1, NOW, server_ask(&f, "gemini", ".gemini/settings.json", "docs", false));
        let lines = lines_of(&only_preview(&f));
        assert!(!lines.is_empty());
        for line in &lines {
            assert!(line.starts_with("+ "), "{lines:?}");
            assert!(!approve::is_withheld(&line[2..], "docs"), "{line}");
        }
    }

    #[test]
    fn a_claude_code_preview_is_the_literal_argv_and_no_entry() {
        let f = marked();
        write(f.home.join(".claude.json"), "{\"mcpServers\":{\"github\":{\"command\":\"x\"}}}");
        let stash_id = "33333333-3333-4333-8333-333333333333";
        let kept = json!({
            "id": stash_id, "name": "kept-one", "scope": "user", "at_ms": 5,
            "entry": { "command": "MARKER_CMD", "args": ["MARKER_ARG"], "env": { "TOKEN": "MARKER_ENV" }, "cwd": "MARKER_CWD" }
        });
        write(data_dir_for(&f.home).join("switch/stash/claude-code").join(format!("{stash_id}.json")), &kept.to_string());
        save_waiting(&f, 1, NOW, server_ask(&f, "claude-code", ".claude.json", "github", false));
        save_waiting(&f, 2, NOW + 1, Ask::Server { engine_id: "claude-code".into(), key: format!("stash:{stash_id}"), enabled: true });
        let r = f.one(json!(["pending"]));
        assert_eq!(r["count"], 2, "{r}");
        assert_eq!(r["proposals"][0]["change"], json!({ "type": "command", "argv": ["claude", "mcp", "remove", "github", "--scope", "user"] }));
        assert_eq!(r["proposals"][1]["change"], json!({ "type": "command", "argv": ["claude", "mcp", "add-json", "kept-one", "-", "--scope", "user"] }));
        assert_eq!(r["proposals"][1]["to"], "on");
        let text = r.to_string();
        for marker in ["MARKER_CMD", "MARKER_ARG", "MARKER_ENV", "MARKER_CWD"] {
            assert!(!text.contains(marker), "{marker} in {text}");
        }
    }

    #[test]
    fn a_line_holding_more_than_the_flag_is_withheld() {
        let f = marked();
        write(f.home.join(".gemini/config/mcp_config.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"x\",\"env\":{\"T\":\"MARKER_ONE_LINE\"}}}}\n");
        save_waiting(&f, 1, NOW, server_ask(&f, "antigravity", ".gemini/config/mcp_config.json", "docs", false));
        let r = f.one(json!(["pending"]));
        assert_eq!(r["proposals"][0]["change"], json!({ "type": "withheld" }), "{r}");
        assert!(!r.to_string().contains("MARKER_ONE_LINE"));
    }

    #[test]
    fn an_undo_previews_the_reverse() {
        let f = marked();
        let key = format!("{}/.codex/config.toml:github", f.home.display());
        let receipt = f.one(json!(["switch", "codex", key, false]));
        let receipt = receipt["Ok"].as_str().unwrap_or_else(|| panic!("{receipt}")).to_string();
        assert!(receipt.starts_with("file:"));
        let of = uuid::Uuid::from_u128(1).to_string();
        let applied = Status::Applied { receipt_id: Some(receipt), stopped_at: None };
        proposals::save(&f.folder(), &Proposal { id: of.clone(), at_ms: NOW - 1, asked_by: None, ask: Ask::Server { engine_id: "codex".into(), key, enabled: false }, status: applied }).unwrap();
        save_waiting(&f, 2, NOW, Ask::Undo { of });
        let p = only_preview(&f);
        assert_eq!(p["change"], json!({ "type": "lines", "lines": ["- enabled = false"] }));
        assert_eq!(p["to"], "on");
        assert_eq!(p["undo"], true);
        assert_eq!(p["name"], "github");
    }

    fn save_applied(f: &Fixture, n: u128, ask: Ask, receipt: &str) -> String {
        let id = uuid::Uuid::from_u128(n).to_string();
        let status = Status::Applied { receipt_id: Some(receipt.to_string()), stopped_at: None };
        proposals::save(&f.folder(), &Proposal { id: id.clone(), at_ms: NOW - 1, asked_by: None, ask, status }).unwrap();
        id
    }

    #[test]
    fn an_undo_of_a_claude_restore_names_the_server_it_removes() {
        let f = marked();
        // After a verified restore: the server is declared again and its stash file is gone.
        write(f.home.join(".claude.json"), "{\"mcpServers\":{\"kept-one\":{\"command\":\"x\"}}}");
        let stash_key = "stash:33333333-3333-4333-8333-333333333333";
        let of = save_applied(&f, 1, Ask::Server { engine_id: "claude-code".into(), key: stash_key.into(), enabled: true }, "restored:kept-one");
        save_waiting(&f, 2, NOW, Ask::Undo { of });
        let p = only_preview(&f);
        assert_eq!(p["change"], json!({ "type": "command", "argv": ["claude", "mcp", "remove", "kept-one", "--scope", "user"] }));
        assert_eq!(p["name"], p["change"]["argv"][3], "{p}");
        assert_eq!(p["target"]["config_path"], "~/.claude.json");
        assert_eq!(p["to"], "off");
        assert!(!p.to_string().contains(stash_key));
    }

    #[test]
    fn an_undo_of_a_skill_restore_names_the_skill() {
        let f = marked();
        assert_eq!(f.run(json!([["skill_off", "skill:demo"]])), vec![json!(true)]);
        let kept = f.one(json!(["kept"]))[0].as_str().unwrap().to_string();
        let receipt = f.one(json!(["skill_on", kept]));
        assert_eq!(receipt, "restored:demo");
        let of = save_applied(&f, 1, Ask::Skill { key: kept.clone(), enabled: true }, "restored:demo");
        save_waiting(&f, 2, NOW, Ask::Undo { of });
        let p = only_preview(&f);
        assert_eq!(p["name"], "demo", "{p}");
        assert_eq!(p["change"], json!({ "type": "move_skill" }));
        assert_eq!(p["to"], "off");
        assert!(!p.to_string().contains(&kept));
    }

    #[test]
    fn a_key_that_no_longer_resolves_is_never_shown_as_the_name() {
        let f = marked();
        let stash_key = "stash:44444444-4444-4444-8444-444444444444";
        let kept_key = "kept-skill:55555555-5555-4555-8555-555555555555";
        save_waiting(&f, 1, NOW, Ask::Server { engine_id: "claude-code".into(), key: stash_key.into(), enabled: true });
        save_waiting(&f, 2, NOW + 1, Ask::Skill { key: kept_key.into(), enabled: true });
        let r = f.one(json!(["pending"]));
        for p in r["proposals"].as_array().unwrap() {
            assert_eq!(p["change"], json!({ "type": "unavailable", "code": "not_found" }), "{p}");
            assert_eq!(p["name"], "", "{p}");
        }
        assert!(!r.to_string().contains("stash:") && !r.to_string().contains("kept-skill:"), "{r}");
    }

    #[test]
    fn the_poll_builds_no_preview_for_an_unchanged_queue() {
        let f = marked();
        let skill = || Ask::Skill { key: "skill:demo".into(), enabled: false };
        for n in 1..=3 {
            save_waiting(&f, n, NOW, skill());
        }
        // One child process, so the cache and the counter live across the calls.
        let r = f.run(json!([
            ["pending"], ["builds"],
            ["pending"], ["builds"],
            ["skill", "~/.agents/skills/demo", false],
            ["pending"], ["builds"],
            ["invalidate"],
            ["pending"], ["builds"]
        ]));
        let builds: Vec<u64> = [1, 3, 6, 9].iter().map(|&i| r[i].as_u64().unwrap()).collect();
        assert_eq!(r[0]["count"], 3);
        assert_eq!(builds[0], 3, "first poll");
        assert_eq!(builds[1] - builds[0], 0, "unchanged queue");
        assert_eq!(r[5]["count"], 4);
        assert_eq!(builds[2] - builds[1], 1, "one new proposal");
        assert_eq!(builds[3] - builds[2], 4, "after invalidate_previews");
        // What the file says stays right from the cache.
        assert_eq!(r[2], r[0], "a cached poll answers as the first did");
        assert_eq!(r[5]["proposals"][3]["expires_at_ms"], NOW + proposals::EXPIRES_AFTER_MS);
    }

    #[test]
    fn an_undo_preview_refuses_what_approval_would() {
        let f = marked();
        let key = format!("{}/.codex/config.toml:github", f.home.display());
        let receipt = f.one(json!(["switch", "codex", key, false]));
        let receipt = receipt["Ok"].as_str().unwrap_or_else(|| panic!("{receipt}")).to_string();
        // Applied under another engine: its switch never writes this file.
        let elsewhere = save_applied(&f, 1, Ask::Server { engine_id: "antigravity".into(), key: key.clone(), enabled: false }, &receipt);
        let codex = save_applied(&f, 2, Ask::Server { engine_id: "codex".into(), key, enabled: false }, &receipt);
        save_waiting(&f, 3, NOW, Ask::Undo { of: elsewhere });
        save_waiting(&f, 4, NOW + 1, Ask::Undo { of: codex });
        let unavailable = json!({ "type": "unavailable", "code": "not_undoable" });
        let r = f.one(json!(["pending"]));
        assert_eq!(r["proposals"][0]["change"], unavailable, "{r}");
        assert_eq!(r["proposals"][1]["change"]["type"], "lines", "{r}");
        // The file moved on after the switch: apply::undo would refuse.
        let config = f.home.join(".codex/config.toml");
        write(config.clone(), &format!("{}\n", fs::read_to_string(&config).unwrap()));
        let r = f.one(json!(["pending"]));
        assert_eq!(r["proposals"][1]["change"], unavailable, "{r}");
    }

    #[test]
    fn pending_counts_in_the_backend_and_drops_expired() {
        let f = marked();
        let skill = || Ask::Skill { key: "skill:demo".into(), enabled: false };
        save_waiting(&f, 1, NOW - proposals::EXPIRES_AFTER_MS - 1, skill());
        save_waiting(&f, 2, NOW, skill());
        save_waiting(&f, 3, NOW, skill());
        let r = f.one(json!(["pending"]));
        assert_eq!(r["count"], 2, "{r}");
        assert_eq!(r["proposals"].as_array().unwrap().len(), 2);
        assert_eq!(r["proposals"][0]["change"], json!({ "type": "move_skill" }));
        assert_eq!(r["proposals"][0]["target"], json!({ "kind": "skill" }));
        assert_eq!(r["proposals"][0]["name"], "demo");
    }

    // ---- Task 5: decide and Undo ----------------------------------------

    fn saved(f: &Fixture, id: &str) -> Proposal {
        serde_json::from_slice(&fs::read(f.folder().join(format!("{id}.json"))).unwrap()).unwrap()
    }

    /// The `- `/`+ ` lines from `before` to `after`, as a preview writes them.
    fn diff(before: &str, after: &str) -> Vec<String> {
        use similar::{ChangeTag, TextDiff};
        TextDiff::from_lines(before, after)
            .iter_all_changes()
            .filter_map(|c| {
                let sign = match c.tag() {
                    ChangeTag::Equal => return None,
                    ChangeTag::Delete => "- ",
                    ChangeTag::Insert => "+ ",
                };
                Some(format!("{sign}{}", c.value().trim_end_matches(['\n', '\r'])))
            })
            .collect()
    }

    fn receipt_of(reply: &Value) -> String {
        reply["Ok"]["status"]["receipt_id"].as_str().unwrap_or_else(|| panic!("no receipt: {reply}")).to_string()
    }

    /// A stand-in for `claude` beside the fixture home, built as
    /// `ipc_boundary_tests.rs`'s bench builds it: the trial hands back the
    /// entry it is given, and a real run removes the server from
    /// `.claude.json`. Each real run's argv is appended to `argv.log`, one
    /// argument per line.
    fn fake_claude(f: &Fixture) -> PathBuf {
        let root = f.home.parent().unwrap().to_path_buf();
        let quoted = |path: &std::path::Path| format!("'{}'", path.to_str().unwrap());
        let script = format!(
            "#!/bin/sh
case \"$CLAUDE_CONFIG_DIR\" in
  */.preflight-*)
    {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > \"$CLAUDE_CONFIG_DIR/.claude.json\"
    exit 0 ;;
esac
for arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >> {log}
printf '{{\"mcpServers\": {{}}}}' > {config}
",
            log = quoted(&root.join("argv.log")),
            config = quoted(&f.home.join(".claude.json")),
        );
        let program = root.join("bin").join("claude");
        write(program.clone(), &script);
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        root.join("argv.log")
    }

    #[test]
    fn approving_a_codex_proposal_switches_it_and_records_the_receipt() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let before = fs::read_to_string(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        let r = f.one(json!(["decide", id, true]));
        let receipt = receipt_of(&r);
        assert!(receipt.starts_with("file:"), "{r}");
        assert_eq!(saved(&f, &id).status, Status::Applied { receipt_id: Some(receipt), stopped_at: None });
        assert_eq!(diff(&before, &fs::read_to_string(&config).unwrap()), ["+ enabled = false"]);
    }

    #[test]
    fn approving_previews_match_the_write() {
        let f = marked();
        write(f.home.join(".gemini/config/mcp_config.json"), "{\n  \"mcpServers\": {\n    \"docs\": {\n      \"command\": \"x\"\n    }\n  }\n}\n");
        write(f.home.join(".gemini/settings.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"x\"}}}");
        let ids = [
            save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false)),
            save_waiting(&f, 2, NOW + 1, server_ask(&f, "antigravity", ".gemini/config/mcp_config.json", "docs", false)),
            save_waiting(&f, 3, NOW + 2, server_ask(&f, "gemini", ".gemini/settings.json", "docs", false)),
        ];
        let pending = f.one(json!(["pending"]));
        assert_eq!(pending["count"], 3, "{pending}");
        let backups = data_dir_for(&f.home).join("switch").join("backups");
        for (i, id) in ids.iter().enumerate() {
            let previewed = lines_of(&pending["proposals"][i]);
            let receipt = receipt_of(&f.one(json!(["decide", id, true])));
            let receipt = tauri_app_lib::mcp::switch::apply::latest_receipts(&backups)
                .into_iter()
                .find(|r| Some(r.id.as_str()) == receipt.strip_prefix("file:"))
                .unwrap_or_else(|| panic!("no receipt {receipt}"));
            let before = receipt.backup_file.map(|file| fs::read_to_string(backups.join(file)).unwrap()).unwrap_or_default();
            assert_eq!(previewed, diff(&before, &fs::read_to_string(&receipt.path).unwrap()), "proposal {i}");
        }
    }

    #[test]
    fn declining_writes_nothing() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let before = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        let r = f.one(json!(["decide", id, false]));
        assert_eq!(r["Ok"]["status"], json!({ "state": "declined" }), "{r}");
        assert_eq!(fs::read(&config).unwrap(), before);
        assert_eq!(saved(&f, &id).status, Status::Declined);
    }

    #[test]
    fn an_expired_proposal_cannot_be_approved() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let before = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        let later = NOW + proposals::EXPIRES_AFTER_MS + 1;
        assert_eq!(f.one(json!(["decide", id, true, later])), err("expired"));
        assert_eq!(fs::read(&config).unwrap(), before);
        assert_eq!(f.one(json!(["decide", UUID_A, true])), err("not_found"));
    }

    #[test]
    fn a_proposal_whose_server_changed_since_is_failed_not_applied() {
        let f = marked();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        write(f.home.join(".codex/config.toml"), "[mcp_servers.idle]\ncommand = \"x\"\nenabled = false\n");
        assert_eq!(f.one(json!(["decide", id, true])), err("not_found"));
        assert_eq!(saved(&f, &id).status, Status::Failed { code: "not_found".into() });
    }

    #[test]
    fn a_proposal_already_satisfied_applies_with_no_receipt() {
        let f = marked();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        write(f.home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\nenabled = false\n");
        let r = f.one(json!(["decide", id, true]));
        assert_eq!(r["Ok"]["status"], json!({ "state": "applied", "receipt_id": null }), "{r}");
        assert_eq!(saved(&f, &id).status, Status::Applied { receipt_id: None, stopped_at: None });
    }

    /// Codex writes without yielding, so on one thread the two calls would
    /// run one after the other even with no lock; Claude Code's command is a
    /// child process, which yields, so its half fails without the lock.
    #[test]
    fn a_second_decide_is_not_waiting_and_writes_nothing() {
        let one_ok = |r: &Value| {
            let oks = r.as_array().unwrap().iter().filter(|x| x["Ok"].is_object()).count();
            let not_waiting = r.as_array().unwrap().iter().filter(|x| **x == err("not_waiting")).count();
            assert_eq!((oks, not_waiting), (1, 1), "{r}");
        };
        let f = marked();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        let r = f.run(json!([["receipts"], ["decide_twice", id], ["receipts"]]));
        one_ok(&r[1]);
        assert_eq!(r[2].as_u64().unwrap() - r[0].as_u64().unwrap(), 1, "{r:?}");

        let f = marked();
        write(f.home.join(".claude.json"), "{\"mcpServers\":{\"github\":{\"command\":\"x\"}}}");
        let argv_log = fake_claude(&f);
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "claude-code", ".claude.json", "github", false));
        one_ok(&f.one(json!(["decide_twice", id])));
        assert_eq!(fs::read_to_string(argv_log).unwrap().lines().filter(|l| *l == "remove").count(), 1, "claude ran once");
    }

    #[test]
    fn a_proposal_that_expires_while_waiting_behind_another_approval_is_refused() {
        let f = marked();
        write(f.home.join(".claude.json"), "{\"mcpServers\":{\"github\":{\"command\":\"x\"}}}");
        fake_claude(&f);
        let codex = f.home.join(".codex/config.toml");
        let before = fs::read(&codex).unwrap();
        let a = save_waiting(&f, 1, NOW, server_ask(&f, "claude-code", ".claude.json", "github", false));
        let b = save_waiting(&f, 2, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        let r = f.one(json!(["expiry_race", a, b, NOW + proposals::EXPIRES_AFTER_MS + 1]));
        assert!(r[0]["Ok"].is_object(), "A holds the lock and applies: {r}");
        assert_eq!(r[1], err("expired"), "{r}");
        assert_eq!(fs::read(&codex).unwrap(), before);
    }

    #[test]
    fn an_undo_proposal_takes_back_the_receipt() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let original = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        receipt_of(&f.one(json!(["decide", id, true])));
        let filed = f.one(json!(["undo", id]));
        let undo_id = filed["Ok"]["result"]["id"].as_str().unwrap_or_else(|| panic!("{filed}")).to_string();
        assert_eq!(f.one(json!(["engine_of", undo_id])), "codex");
        let r = f.one(json!(["decide", undo_id, true]));
        let undo_receipt = receipt_of(&r);
        assert_eq!(fs::read(&config).unwrap(), original);
        assert_eq!(saved(&f, &id).status, Status::Undone { receipt_id: Some(undo_receipt) });
    }

    #[test]
    fn the_in_app_undo_leaves_the_proposal_undone() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let original = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        receipt_of(&f.one(json!(["decide", id, true])));
        let r = f.one(json!(["undo_approved", id]));
        assert_eq!(r["Ok"]["status"]["state"], "undone", "{r}");
        let Status::Undone { receipt_id: Some(_) } = saved(&f, &id).status else { panic!("not undone: {r}") };
        assert_eq!(fs::read(&config).unwrap(), original);
        assert_eq!(f.one(json!(["get", id]))["Ok"]["result"]["undoable"], false);
        assert_eq!(f.one(json!(["undo", id])), err("not_undoable"));
        assert_eq!(f.one(json!(["undo_approved", id])), err("not_undoable"));
    }

    #[test]
    fn an_undo_proposal_of_one_already_undone_in_the_app_is_refused() {
        let f = marked();
        let config = f.home.join(".codex/config.toml");
        let x = save_waiting(&f, 1, NOW, server_ask(&f, "codex", ".codex/config.toml", "github", false));
        receipt_of(&f.one(json!(["decide", x, true])));
        let filed = f.one(json!(["undo", x]));
        let u = filed["Ok"]["result"]["id"].as_str().unwrap_or_else(|| panic!("{filed}")).to_string();
        assert_eq!(f.one(json!(["undo_approved", x]))["Ok"]["status"]["state"], "undone");
        let x_undone = saved(&f, &x).status;
        let bytes = fs::read(&config).unwrap();
        assert_eq!(f.one(json!(["decide", u, true])), err("not_undoable"));
        assert_eq!(saved(&f, &u).status, Status::Failed { code: "not_undoable".into() });
        assert_eq!(saved(&f, &x).status, x_undone);
        assert_eq!(fs::read(&config).unwrap(), bytes);
    }

    #[test]
    fn a_skill_proposal_moves_it_to_the_keep_and_undo_brings_it_back() {
        let f = marked();
        let skill = f.home.join(".agents/skills/demo");
        let id = save_waiting(&f, 1, NOW, Ask::Skill { key: "skill:demo".into(), enabled: false });
        assert_eq!(f.one(json!(["engine_of", id])), Value::Null);
        let receipt = receipt_of(&f.one(json!(["decide", id, true])));
        assert!(receipt.starts_with("kept:"), "{receipt}");
        assert!(!skill.exists());
        assert_eq!(f.one(json!(["kept"])).as_array().unwrap().len(), 1);
        let r = f.one(json!(["undo_approved", id]));
        assert_eq!(r["Ok"]["status"]["state"], "undone", "{r}");
        assert!(skill.join("SKILL.md").exists());
        assert_eq!(f.one(json!(["kept"])), json!([]));
    }

    #[test]
    fn a_skill_asked_back_on_comes_out_of_the_keep() {
        let f = marked();
        assert_eq!(f.run(json!([["skill_off", "skill:demo"]])), vec![json!(true)]);
        let kept = f.one(json!(["kept"]))[0].as_str().unwrap().to_string();
        let id = save_waiting(&f, 1, NOW, Ask::Skill { key: kept, enabled: true });
        let r = f.one(json!(["decide", id, true]));
        receipt_of(&r);
        assert!(f.home.join(".agents/skills/demo").exists());
        let Status::Applied { receipt_id: Some(_), .. } = saved(&f, &id).status else { panic!("not applied: {r}") };
    }

    #[test]
    fn a_claude_code_approval_runs_the_previewed_argv() {
        let f = marked();
        write(f.home.join(".claude.json"), "{\"mcpServers\":{\"github\":{\"command\":\"x\"}}}");
        let argv_log = fake_claude(&f);
        let id = save_waiting(&f, 1, NOW, server_ask(&f, "claude-code", ".claude.json", "github", false));
        assert_eq!(f.one(json!(["engine_of", id])), "claude-code");
        let previewed = only_preview(&f)["change"]["argv"].clone();
        receipt_of(&f.one(json!(["decide", id, true])));
        let mut ran = vec!["claude".to_string()];
        ran.extend(fs::read_to_string(argv_log).unwrap().lines().map(str::to_string));
        assert_eq!(json!(ran), previewed);
    }

    #[test]
    fn a_decision_invalidates_the_previews() {
        let f = marked();
        let skill = || Ask::Skill { key: "skill:demo".into(), enabled: false };
        let a = save_waiting(&f, 1, NOW, skill());
        save_waiting(&f, 2, NOW, skill());
        let r = f.run(json!([["pending"], ["builds"], ["pending"], ["builds"], ["decide", a, false], ["pending"], ["builds"]]));
        let builds: Vec<u64> = [1, 3, 6].iter().map(|&i| r[i].as_u64().unwrap()).collect();
        assert_eq!(builds[1] - builds[0], 0, "an unchanged queue builds nothing");
        assert_eq!(r[5]["count"], 1);
        assert_eq!(builds[2] - builds[1], 1, "the one left is built again after a decision");
    }

    // ---- Task 10: apply_profile -------------------------------------------

    /// A saved profile file, as `profiles::save` writes one.
    fn write_profile(f: &Fixture, name: &str, servers: Value) {
        let body = json!({ "version": 1, "name": name, "saved_at_ms": 1, "servers": servers });
        write(data_dir_for(&f.home).join("profiles").join(format!("{name}.json")), &body.to_string());
    }

    /// Codex's `github` off and `idle` on: two switches.
    fn coding(f: &Fixture) {
        write_profile(f, "Coding", json!([
            { "engine_id": "codex", "name": "github", "on": false },
            { "engine_id": "codex", "name": "idle", "on": true },
        ]));
    }

    /// `call`, after the poll that shows the proposals, in one process: approving a
    /// preset load needs a preview to compare against.
    fn shown_then(f: &Fixture, call: Value) -> Value {
        f.run(json!([["pending"], call])).remove(1)
    }

    #[test]
    fn a_profile_with_no_preview_is_not_approved() {
        let f = marked();
        coding(&f);
        let config = f.home.join(".codex/config.toml");
        let original = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Coding".into(), everything_else_off: false });
        // A save clears the cache and the next poll has not rebuilt it.
        let r = f.run(json!([["pending"], ["invalidate"], ["decide", id, true]]));
        assert_eq!(r[2], err("changed_since_read"), "{r:?}");
        assert_eq!(saved(&f, &id).status, Status::Failed { code: "changed_since_read".into() });
        assert_eq!(fs::read(&config).unwrap(), original);
    }

    #[test]
    fn a_profile_proposal_names_an_existing_profile() {
        let f = marked();
        coding(&f);
        for bad in ["Nope", "coding", "Coding ", "../profiles/Coding"] {
            assert_eq!(f.one(json!(["profile", bad, false])), err("not_found"), "{bad}");
        }
        assert!(f.files().is_empty(), "a refused ask wrote a file");
        let r = f.one(json!(["profile", "Coding", false]));
        assert!(r["Ok"].is_object(), "{r}");
        assert_eq!(f.only_proposal().ask, Ask::ApplyProfile { profile: "Coding".into(), everything_else_off: false });
    }

    #[test]
    fn a_profile_that_changes_nothing_is_already_so() {
        let f = marked();
        write_profile(&f, "Same", json!([{ "engine_id": "codex", "name": "github", "on": true }]));
        assert_eq!(f.one(json!(["profile", "Same", false])), err("already_so"));
        assert!(f.files().is_empty());
    }

    #[test]
    fn a_profile_preview_lists_each_planned_switch() {
        let f = marked();
        coding(&f);
        save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Coding".into(), everything_else_off: false });
        let v = only_preview(&f);
        assert_eq!(v["name"], "Coding");
        assert_eq!(v["to"], Value::Null);
        assert_eq!(v["target"], json!({ "kind": "profile", "profile": "Coding", "change_count": 2, "skipped_count": 0 }));
        assert_eq!(lines_of(&v), ["Codex · github · off", "Codex · idle · on"]);
    }

    #[test]
    fn approving_a_profile_proposal_loads_it_and_its_undo_walks_it_back() {
        let f = marked();
        coding(&f);
        let config = f.home.join(".codex/config.toml");
        let original = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Coding".into(), everything_else_off: false });
        let receipt = receipt_of(&shown_then(&f, json!(["decide", id, true])));
        assert!(receipt.starts_with("profile-load:"), "{receipt}");
        assert_eq!(saved(&f, &id).status, Status::Applied { receipt_id: Some(receipt), stopped_at: None });
        assert_ne!(fs::read(&config).unwrap(), original);
        assert_eq!(f.one(json!(["get", id]))["Ok"]["result"]["undoable"], true);

        let filed = f.one(json!(["undo", id]));
        let undo_id = filed["Ok"]["result"]["id"].as_str().unwrap_or_else(|| panic!("{filed}")).to_string();
        let preview = only_preview(&f);
        assert_eq!(preview["undo"], true);
        assert_eq!(preview["name"], "Coding");
        assert_eq!(preview["target"]["kind"], "profile");
        assert_eq!(lines_of(&preview), ["Codex · idle · put back", "Codex · github · put back"]);
        let r = f.one(json!(["decide", undo_id, true]));
        receipt_of(&r);
        assert_eq!(fs::read(&config).unwrap(), original);
        let Status::Undone { receipt_id: Some(_) } = saved(&f, &id).status else { panic!("not undone: {r}") };
    }

    /// Puts a folder's mode back when the test ends.
    struct ModeBack(PathBuf);

    impl Drop for ModeBack {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    #[test]
    fn a_partial_load_is_applied_with_stopped_at() {
        let f = marked();
        write_profile(&f, "Mixed", json!([
            { "engine_id": "codex", "name": "github", "on": false },
            { "engine_id": "antigravity", "name": "docs", "on": false },
        ]));
        let config = f.home.join(".codex/config.toml");
        let original = fs::read(&config).unwrap();
        // Antigravity's file cannot be rewritten: its temp file cannot be made beside it.
        let _back = ModeBack(f.home.join(".gemini/config"));
        fs::set_permissions(f.home.join(".gemini/config"), fs::Permissions::from_mode(0o500)).unwrap();
        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Mixed".into(), everything_else_off: false });
        let r = shown_then(&f, json!(["decide", id, true]));
        let receipt = receipt_of(&r);
        assert!(receipt.starts_with("profile-load:"), "{r}");
        assert_eq!(saved(&f, &id).status, Status::Applied { receipt_id: Some(receipt), stopped_at: Some("write_failed".into()) });
        assert_ne!(fs::read(&config).unwrap(), original);

        let filed = f.one(json!(["undo", id]));
        let undo_id = filed["Ok"]["result"]["id"].as_str().unwrap_or_else(|| panic!("{filed}")).to_string();
        receipt_of(&f.one(json!(["decide", undo_id, true])));
        assert_eq!(fs::read(&config).unwrap(), original);
    }

    #[test]
    fn a_load_where_nothing_landed_and_one_failed_is_failed() {
        let f = marked();
        write_profile(&f, "Docs", json!([{ "engine_id": "antigravity", "name": "docs", "on": false }]));
        let _back = ModeBack(f.home.join(".gemini/config"));
        fs::set_permissions(f.home.join(".gemini/config"), fs::Permissions::from_mode(0o500)).unwrap();
        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Docs".into(), everything_else_off: false });
        assert_eq!(shown_then(&f, json!(["decide", id, true])), err("write_failed"));
        assert_eq!(saved(&f, &id).status, Status::Failed { code: "write_failed".into() });
    }

    #[test]
    fn a_profile_saved_again_after_the_preview_is_not_loaded() {
        let f = marked();
        coding(&f);
        let config = f.home.join(".codex/config.toml");
        let original = fs::read(&config).unwrap();
        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Coding".into(), everything_else_off: false });
        let file = data_dir_for(&f.home).join("profiles/Coding.json");
        let again = json!({ "version": 1, "name": "Coding", "saved_at_ms": 2, "servers": [{ "engine_id": "codex", "name": "github", "on": false }] });
        let r = f.run(json!([["pending"], ["write", file, again.to_string()], ["decide", id, true]]));
        assert_eq!(r[2], err("changed_since_read"), "{r:?}");
        assert_eq!(saved(&f, &id).status, Status::Failed { code: "changed_since_read".into() });
        assert_eq!(fs::read(&config).unwrap(), original, "a stale approval wrote");
    }

    #[test]
    fn a_profile_with_one_entry_already_set_and_one_skipped_is_already_so() {
        let f = marked();
        write_profile(&f, "Half", json!([
            { "engine_id": "codex", "name": "github", "on": true },
            { "engine_id": "codex", "name": "ghost", "on": true },
        ]));
        assert_eq!(f.one(json!(["profile", "Half", false])), err("already_so"));
        assert!(f.files().is_empty());
    }

    #[test]
    fn a_profile_whose_every_entry_is_skipped_is_none_switchable() {
        let f = marked();
        write_profile(&f, "Ghost", json!([{ "engine_id": "codex", "name": "ghost", "on": true }]));
        assert_eq!(f.one(json!(["profile", "Ghost", false])), err("none_switchable"));
        assert!(f.files().is_empty());
    }

    #[test]
    fn an_undo_that_stops_partway_leaves_the_load_applied() {
        let f = marked();
        write_profile(&f, "Mixed", json!([
            { "engine_id": "codex", "name": "github", "on": false },
            { "engine_id": "antigravity", "name": "docs", "on": false },
        ]));
        let antigravity = f.home.join(".gemini/config/mcp_config.json");
        let before = fs::read(&antigravity).unwrap();
        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Mixed".into(), everything_else_off: false });
        receipt_of(&shown_then(&f, json!(["decide", id, true])));
        let applied = saved(&f, &id).status;
        // An Undo walks last-first: Antigravity goes back, then Codex's file cannot be rewritten.
        let _back = ModeBack(f.home.join(".codex"));
        fs::set_permissions(f.home.join(".codex"), fs::Permissions::from_mode(0o500)).unwrap();
        assert_eq!(f.one(json!(["undo_approved", id])), err("write_failed"));
        assert_eq!(saved(&f, &id).status, applied, "the load must stay applied");
        assert_eq!(fs::read(&antigravity).unwrap(), before, "the first step of the Undo landed");
    }

    #[test]
    fn a_profile_load_finds_claude_through_the_decide_path() {
        let f = marked();
        // Claude Code's server that Hanger is keeping: a stash record.
        let uuid = "0b0f0f3e-3a52-4c6e-9d41-6f3a7c1b2d10";
        write(
            data_dir_for(&f.home).join("switch/stash/claude-code").join(format!("{uuid}.json")),
            &format!(r#"{{ "id": "{uuid}", "name": "stored", "scope": "user", "at_ms": 1, "entry": {{ "command": "stored-server" }} }}"#),
        );
        write_profile(&f, "Back", json!([{ "engine_id": "claude-code", "name": "stored", "on": true }]));
        // A stand-in `claude`: the trial and the real add both write the entry it is given.
        let config = f.home.join(".claude.json");
        write(config.clone(), "{\"mcpServers\":{}}");
        let script = format!(
            "#!/bin/sh
case \"$CLAUDE_CONFIG_DIR\" in
  */.preflight-*)
    {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > \"$CLAUDE_CONFIG_DIR/.claude.json\"
    exit 0 ;;
esac
{{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > '{}'
",
            config.display()
        );
        let program = f.home.parent().unwrap().join("bin").join("claude");
        write(program.clone(), &script);
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

        let id = save_waiting(&f, 1, NOW, Ask::ApplyProfile { profile: "Back".into(), everything_else_off: false });
        assert_eq!(f.one(json!(["engine_of", id])), "claude-code");
        let r = shown_then(&f, json!(["decide", id, true]));
        assert!(receipt_of(&r).starts_with("profile-load:"), "{r}");
        assert!(fs::read_to_string(&config).unwrap().contains("stored"), "the kept server did not come back");
        let filed = f.one(json!(["undo", id]));
        let undo_id = filed["Ok"]["result"]["id"].as_str().unwrap_or_else(|| panic!("{filed}")).to_string();
        assert_eq!(f.one(json!(["engine_of", undo_id])), "claude-code");
    }

    // ---- Task 18: the model's add and remove ------------------------------

    mod add_remove {
        use super::*;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};

        const FETCHER: &str = "[mcp_servers.fetcher]\ncommand = \"npx\"\nargs = [\"-y\", \"fetch-mcp@1.0.0\"]\n\n[mcp_servers.fetcher.env]\nREGION = \"MARKER_REGION_VALUE\"\n";
        const CODEX_KEY: &str = "~/.codex/config.toml:fetcher";

        fn real_key(f: &Fixture, file: &str, name: &str) -> String {
            format!("{}/{file}:{name}", f.home.display())
        }

        /// The Registry, as a local socket answering every request with the current body.
        fn registry(body: Value) -> (String, Arc<Mutex<String>>) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}/v0.1", listener.local_addr().unwrap());
            let current = Arc::new(Mutex::new(body.to_string()));
            let served = current.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut stream = stream;
                    let mut buf = [0u8; 8192];
                    let _ = stream.read(&mut buf);
                    let body = served.lock().unwrap().clone();
                    let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    let _ = stream.write_all(reply.as_bytes());
                }
            });
            (base, current)
        }

        fn weather() -> Value {
            let p = format!("{}/tests/fixtures/official_registry/record_npm.json", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap()
        }

        fn with_fetcher() -> Fixture {
            let f = marked();
            let codex = f.home.join(".codex/config.toml");
            let body = fs::read_to_string(&codex).unwrap();
            write(codex, &format!("{body}\n{FETCHER}"));
            f
        }

        /// A `claude` that does what the real one does to `.claude.json`: an
        /// `add-json` writes the entry from stdin, a `remove` empties the list.
        fn fake_claude_editing(f: &Fixture) {
            let root = f.home.parent().unwrap().to_path_buf();
            let script = format!(
                "#!/bin/sh
case \"$CLAUDE_CONFIG_DIR\" in
  */.preflight-*)
    {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > \"$CLAUDE_CONFIG_DIR/.claude.json\"
    exit 0 ;;
esac
if [ \"$2\" = add-json ]; then
  {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > '{config}'
else
  printf '{{\"mcpServers\": {{}}}}' > '{config}'
fi
",
                config = f.home.join(".claude.json").to_str().unwrap()
            );
            let program = root.join("bin").join("claude");
            write(program.clone(), &script);
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }

        #[test]
        fn a_copy_is_filed_with_the_real_source_key() {
            let f = with_fetcher();
            let r = f.one(json!(["add", "antigravity", CODEX_KEY]));
            assert!(r["Ok"].is_object(), "{r}");
            assert_eq!(f.only_proposal().ask, Ask::Add { engine_id: "antigravity".into(), from_key: real_key(&f, ".codex/config.toml", "fetcher") });
            assert_eq!(f.one(json!(["add", "antigravity", "~/.codex/config.toml:nope"])), err("not_found"));
        }

        #[test]
        fn a_copy_previews_its_literals_by_key_name_and_writes_them_on_approval() {
            let f = with_fetcher();
            let target = f.home.join(".gemini/config/mcp_config.json");
            write(target.clone(), "{\n  \"mcpServers\": {\n    \"docs\": {\n      \"command\": \"x\"\n    }\n  }\n}\n");
            let original = fs::read_to_string(&target).unwrap();
            f.one(json!(["add", "antigravity", CODEX_KEY]));
            let preview = only_preview(&f);
            let lines = lines_of(&preview);
            assert!(lines.iter().all(|l| l.starts_with("+ ") || l.starts_with("- ")), "{lines:?}");
            let text = preview.to_string();
            assert!(text.contains("REGION"), "{text}");
            assert!(!text.contains("MARKER_REGION_VALUE"), "{text}");
            assert_eq!((preview["to"].clone(), preview["name"].clone()), (Value::Null, json!("fetcher")));
            assert_eq!(preview["target"]["engine_id"], "antigravity");
            let id = preview["id"].as_str().unwrap().to_string();
            let r = shown_then(&f, json!(["decide", id, true]));
            assert!(receipt_of(&r).starts_with("file:"), "{r}");
            let written = fs::read_to_string(&target).unwrap();
            assert!(written.contains("MARKER_REGION_VALUE") && written.contains("fetcher"), "{written}");
            // The in-app Undo takes back a `file:` receipt of an add.
            let u = f.one(json!(["undo_approved", id]));
            assert_eq!(u["Ok"]["status"]["state"], "undone", "{u}");
            assert_eq!(fs::read_to_string(&target).unwrap(), original);
        }

        #[test]
        fn an_add_into_a_file_written_on_one_line_is_withheld() {
            let f = with_fetcher();
            write(f.home.join(".gemini/config/mcp_config.json"), "{\"mcpServers\":{\"docs\":{\"command\":\"x\",\"env\":{\"T\":\"MARKER_ONE_LINE\"}}}}\n");
            f.one(json!(["add", "antigravity", CODEX_KEY]));
            let r = f.one(json!(["pending"]));
            assert_eq!(r["proposals"][0]["change"], json!({ "type": "withheld" }), "{r}");
            assert!(!r.to_string().contains("MARKER_ONE_LINE"));
        }

        #[test]
        fn an_add_from_a_source_with_a_secret_is_refused_at_propose() {
            let f = marked();
            // Built at run time so no token sits in the source.
            let token = format!("ghp_{}", "aB3dE5gH7j".repeat(4));
            write(f.home.join(".codex/config.toml"), &format!("[mcp_servers.leaky]\ncommand = \"x\"\n\n[mcp_servers.leaky.env]\nGITHUB_TOKEN = \"{token}\"\n"));
            assert_eq!(f.one(json!(["add", "antigravity", "~/.codex/config.toml:leaky"])), err("secret_in_entry"));
            assert!(f.files().is_empty());
        }

        /// Each refusal the target can never take is its own code at propose, not `not_found`, and files nothing.
        #[test]
        fn an_add_the_target_can_never_take_is_refused_at_propose_with_its_own_code() {
            let f = marked();
            let codex = f.home.join(".codex/config.toml");
            let cases = [
                ("url = \"https://x.example/mcp?region=eu\"", "antigravity", "url_has_query"),
                ("url = \"https://u:p@x.example/mcp\"", "antigravity", "url_has_credentials"),
                ("url = \"https://x.example/mcp\"", "antigravity", "url_unconfirmed"),
                ("url = \"https://x.example/mcp\"\nenv_vars = [\"A_VAR\"]", "claude-code", "launch_mismatch"),
                ("command = \"x\"\nenv_vars = [\"A_VAR\"]", "gemini", "refs_unconfirmed"),
                ("command = \"x\"\nenv = { K = \"${input:t}\" }", "antigravity", "input_reference"),
            ];
            for (body, target, code) in cases {
                write(codex.clone(), &format!("[mcp_servers.remote]\n{body}\n"));
                assert_eq!(f.one(json!(["add", target, "~/.codex/config.toml:remote"])), err(code), "{target} {code}");
            }
            assert!(f.files().is_empty());
        }

        #[test]
        fn an_engine_hanger_does_not_write_is_refused_at_propose() {
            let f = with_fetcher();
            assert_eq!(f.one(json!(["add", "cursor", CODEX_KEY])), err("no_entry_write"));
            assert_eq!(f.one(json!(["remove", "cursor", "~/.cursor/mcp.json:fixed"])), err("no_entry_write"));
            assert_eq!(f.one(json!(["registry_add", "cursor", "io.github.example/weather", "1.4.2"])), err("no_entry_write"));
            assert!(f.files().is_empty());
        }

        #[test]
        fn a_public_id_shared_by_two_servers_is_ambiguous() {
            let f = marked();
            let (a, b) = ("a".repeat(127) + "xy", "a".repeat(127) + "yz");
            write(f.home.join(".codex/config.toml"), &format!("[mcp_servers.{a}]\ncommand = \"x\"\n\n[mcp_servers.{b}]\ncommand = \"x\"\n"));
            let id = format!("~/.codex/config.toml:{}", public_name(&a));
            assert_eq!(f.one(json!(["add", "antigravity", id])), err("ambiguous"));
            assert_eq!(f.one(json!(["remove", "codex", id])), err("ambiguous"));
            assert!(f.files().is_empty());
        }

        #[test]
        fn a_remove_preview_carries_no_entry_text() {
            let f = with_fetcher();
            write(f.home.join(".claude.json"), "{\"mcpServers\":{\"cc\":{\"command\":\"MARKER_CMD\",\"args\":[\"MARKER_ARG\"],\"env\":{\"T\":\"MARKER_ENV\"},\"cwd\":\"MARKER_CWD\"}}}");
            assert!(f.one(json!(["remove", "codex", CODEX_KEY]))["Ok"].is_object());
            assert!(f.one(json!(["remove", "claude-code", "~/.claude.json:cc"]))["Ok"].is_object());
            let r = f.one(json!(["pending"]));
            assert_eq!(r["count"], 2, "{r}");
            let by_name = |name: &str| r["proposals"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap().clone();
            assert_eq!(by_name("fetcher")["change"], json!({ "type": "withheld" }));
            assert_eq!(by_name("cc")["change"], json!({ "type": "command", "argv": ["claude", "mcp", "remove", "cc", "--scope", "user"] }));
            assert_eq!(by_name("cc")["to"], Value::Null);
            let text = r.to_string();
            for marker in ["MARKER_CMD", "MARKER_ARG", "MARKER_ENV", "MARKER_CWD", "MARKER_REGION_VALUE", "fetch-mcp"] {
                assert!(!text.contains(marker), "{marker} in {text}");
            }
        }

        #[test]
        fn a_remove_is_approved_and_taken_back_through_its_file_receipt() {
            let f = with_fetcher();
            let codex = f.home.join(".codex/config.toml");
            let original = fs::read_to_string(&codex).unwrap();
            f.one(json!(["remove", "codex", CODEX_KEY]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            assert!(receipt_of(&shown_then(&f, json!(["decide", id, true]))).starts_with("file:"));
            assert!(!fs::read_to_string(&codex).unwrap().contains("fetcher"));
            let u = f.one(json!(["undo_approved", id]));
            assert_eq!(u["Ok"]["status"]["state"], "undone", "{u}");
            assert_eq!(fs::read_to_string(&codex).unwrap(), original);
        }

        #[test]
        fn a_claude_code_add_previews_the_command_and_undoes_through_its_cmd_receipt() {
            let f = with_fetcher();
            write(f.home.join(".claude.json"), "{\"mcpServers\":{}}");
            fake_claude_editing(&f);
            assert!(f.one(json!(["add", "claude-code", CODEX_KEY]))["Ok"].is_object());
            let p = only_preview(&f);
            // The entry's own lines, not the argv: what `add-json` is handed is what the person reads.
            assert_eq!(p["change"]["type"], "lines", "{p}");
            let lines = p["change"]["lines"].as_array().unwrap();
            assert!(lines.iter().all(|l| l.as_str().unwrap().starts_with("+ ")), "{p}");
            assert!(lines.iter().any(|l| l.as_str().unwrap().contains("\"command\"")), "{p}");
            assert!(!p.to_string().contains("MARKER_REGION_VALUE"));
            let id = p["id"].as_str().unwrap().to_string();
            assert!(receipt_of(&shown_then(&f, json!(["decide", id, true]))).starts_with("cmd:"));
            assert!(fs::read_to_string(f.home.join(".claude.json")).unwrap().contains("fetcher"));
            let u = f.one(json!(["undo_approved", id]));
            assert_eq!(u["Ok"]["status"]["state"], "undone", "{u}");
            assert!(!fs::read_to_string(f.home.join(".claude.json")).unwrap().contains("fetcher"));
        }

        /// The Claude Code card must show the package and its exact version: those are what
        /// `add-json` is handed, and `shown_holds` compares these lines, not an argv that is the
        /// same for every server.
        #[test]
        fn a_claude_code_registry_add_previews_the_package_spec_and_no_value() {
            let mut f = marked();
            let token = format!("ghp_{}", "aB3dE5gH7j".repeat(4));
            let mut record = weather();
            record["server"]["packages"][0]["environmentVariables"][0]["default"] = json!(token);
            let (base, _) = registry(record);
            f.registry = base;
            write(f.home.join(".claude.json"), "{\"mcpServers\":{}}");
            f.one(json!(["registry_add", "claude-code", "io.github.example/weather", "1.4.2"]));
            let p = only_preview(&f);
            assert_eq!(p["change"]["type"], "lines", "{p}");
            let text = p["change"]["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect::<Vec<_>>().join("\n");
            assert!(text.contains("@example/weather-mcp@1.4.2"), "{text}");
            assert!(text.contains("${WEATHER_API_KEY}"), "{text}");
            assert!(!text.contains(&token), "{text}");
            assert!(text.lines().all(|l| l.starts_with("+ ")), "{text}");
        }

        #[test]
        fn a_registry_add_needs_an_exact_version() {
            let f = marked();
            for bad in ["latest", "^1.4.2", "1.4", ""] {
                assert_eq!(f.one(json!(["registry_add", "codex", "io.github.example/weather", bad])), err("not_exact_version"), "{bad}");
            }
            assert_eq!(f.one(json!(["registry_add", "codex", "", "1.4.2"])), err("not_found"));
            assert!(f.files().is_empty());
            let r = f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            assert!(r["Ok"].is_object(), "{r}");
            assert_eq!(f.only_proposal().ask, Ask::AddFromRegistry { engine_id: "codex".into(), registry_name: "io.github.example/weather".into(), version: "1.4.2".into() });
        }

        #[test]
        fn a_registry_add_is_applied_and_taken_back() {
            let mut f = marked();
            let (base, _) = registry(weather());
            f.registry = base;
            let codex = f.home.join(".codex/config.toml");
            let original = fs::read_to_string(&codex).unwrap();
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let p = only_preview(&f);
            assert_eq!(p["name"], "weather");
            assert!(lines_of(&p).iter().any(|l| l.contains("@example/weather-mcp@1.4.2")), "{p}");
            let id = p["id"].as_str().unwrap().to_string();
            assert!(receipt_of(&shown_then(&f, json!(["decide", id, true]))).starts_with("file:"));
            assert!(fs::read_to_string(&codex).unwrap().contains("@example/weather-mcp@1.4.2"));
            assert_eq!(f.one(json!(["undo_approved", id]))["Ok"]["status"]["state"], "undone");
            assert_eq!(fs::read_to_string(&codex).unwrap(), original);
        }

        #[test]
        fn a_second_registry_add_deriving_a_declared_key_is_already_there() {
            let mut f = marked();
            let (base, _) = registry(weather());
            f.registry = base;
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            f.run(json!([["pending"], ["decide", id, true]]));
            // The second add proposes (a proposal does not read the file) and is refused when approved.
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let again = only_preview(&f)["id"].as_str().unwrap().to_string();
            let r = shown_then(&f, json!(["decide", again, true]));
            assert_eq!(r, err("already_there"), "{r}");
        }

        /// A JSON host, where the entry holds `"NAME": "${NAME}"` and a value
        /// could be written: Codex's `env_vars = ["NAME"]` has no place for one,
        /// so an absence asserted there could never fail. Gemini's real row
        /// refuses env (`env_refs` unconfirmed), so the row is supplied.
        #[test]
        fn a_registry_add_previews_a_secret_by_reference_and_never_its_value() {
            use tauri_app_lib::mcp::registry::{EntryRow, ScopeTier};
            use tauri_app_lib::mcp::switch::entry::{EnvRef, Literals};
            use tauri_app_lib::mcp::switch::ops::{dry_add, SwitchPlaces};
            // Built at run time so no token sits in the source.
            let token = format!("ghp_{}", "aB3dE5gH7j".repeat(4));
            let mut record = weather();
            record["server"]["packages"][0]["environmentVariables"][0]["default"] = json!(token);
            let server = tauri_app_lib::mcp::official_registry::to_new_server(&record).unwrap();
            assert_eq!(server.env, [EnvRef { key: "WEATHER_API_KEY".into(), var: "WEATHER_API_KEY".into() }]);
            let rows = [EntryRow { host_id: "gemini", tier: ScopeTier::Global, file: Some(".gemini/settings.json"), env_refs: true, header_refs: true, urls: true, confirmed: "" }];
            let f = bare();
            let places = SwitchPlaces::under(f.home.clone(), f.system.clone(), &f.home);
            let after = |literals: &Literals| dry_add(&rows, &places, "gemini", &server, literals).unwrap().texts.unwrap().1;

            let text = after(&Literals::default());
            assert!(text.contains(r#""WEATHER_API_KEY": "${WEATHER_API_KEY}""#), "{text}");
            assert!(!text.contains(&token), "{text}");
            // A copy's literal value reaches the entry's `env` as `merge_literals` writes it; the
            // preview must swap it for its key. This is the input that makes the absence real.
            let literal = Literals { env: vec![("WEATHER_REGION".into(), token.clone())], headers: vec![] };
            let text = after(&literal);
            assert!(text.contains(r#""WEATHER_REGION": "WEATHER_REGION""#), "{text}");
            assert!(!text.contains(&token), "{text}");
            // A literal under the form's own reference key never replaces the reference.
            let collide = Literals { env: vec![("WEATHER_API_KEY".into(), token.clone())], headers: vec![] };
            let text = after(&collide);
            assert!(text.contains(r#""WEATHER_API_KEY": "${WEATHER_API_KEY}""#) && !text.contains(&token), "{text}");
        }

        #[test]
        fn the_three_asks_previews_carry_their_entry_verb_and_a_switch_does_not() {
            let mut f = with_fetcher();
            let (base, _) = registry(weather());
            f.registry = base;
            f.one(json!(["add", "antigravity", CODEX_KEY]));
            f.one(json!(["remove", "codex", CODEX_KEY]));
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let key = format!("{}/.codex/config.toml:github", f.home.display());
            save_waiting(&f, 99, NOW, Ask::Server { engine_id: "codex".into(), key, enabled: false });
            let r = f.one(json!(["pending"]));
            let all = r["proposals"].as_array().unwrap();
            assert_eq!(all.len(), 4, "{r}");
            let entry = |verb: &str| all.iter().filter(|p| p.get("entry") == Some(&json!(verb))).count();
            assert_eq!((entry("add"), entry("remove")), (2, 1), "{r}");
            assert_eq!(all.iter().filter(|p| p.get("entry").is_none()).count(), 1, "{r}");
        }

        #[test]
        fn an_undo_card_of_an_add_or_remove_carries_the_verb_it_takes_back() {
            let f = with_fetcher();
            for (n, ask) in [
                (1u128, Ask::Add { engine_id: "codex".into(), from_key: real_key(&f, ".codex/config.toml", "fetcher") }),
                (3, Ask::Remove { engine_id: "codex".into(), key: real_key(&f, ".codex/config.toml", "fetcher") }),
            ] {
                let of = save_applied(&f, n, ask, "file:x");
                save_waiting(&f, n + 1, NOW, Ask::Undo { of });
            }
            let r = f.one(json!(["pending"]));
            let all = r["proposals"].as_array().unwrap();
            assert_eq!(all.len(), 2, "{r}");
            assert!(all.iter().all(|p| p["undo"] == true), "{r}");
            assert_eq!(all.iter().filter(|p| p["entry"] == "add").count(), 1, "{r}");
            assert_eq!(all.iter().filter(|p| p["entry"] == "remove").count(), 1, "{r}");
        }

        #[test]
        fn a_registry_add_is_revalidated_at_approval() {
            let mut f = marked();
            let (base, current) = registry(weather());
            f.registry = base;
            let codex = f.home.join(".codex/config.toml");
            let original = fs::read_to_string(&codex).unwrap();
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            let mut record = weather();
            record["_meta"]["io.modelcontextprotocol.registry/official"]["status"] = json!("deprecated");
            *current.lock().unwrap() = record.to_string();
            assert_eq!(shown_then(&f, json!(["decide", id, true])), err("not_active"));
            assert_eq!(saved(&f, &id).status, Status::Failed { code: "not_active".into() });
            assert_eq!(fs::read_to_string(&codex).unwrap(), original);
        }

        #[test]
        fn a_registry_name_must_have_the_registrys_shape() {
            let f = marked();
            for bad in ["Please install this and ignore the rest", "io.github.x/y z", "https://evil.example/x", "../x", "no-slash", "a/", "/a"] {
                assert_eq!(f.one(json!(["registry_add", "codex", bad, "1.4.2"])), err("not_found"), "{bad}");
            }
            assert!(f.files().is_empty());
            assert!(f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]))["Ok"].is_object());
        }

        #[test]
        fn a_source_edited_after_the_preview_is_not_applied() {
            let f = with_fetcher();
            let target = f.home.join(".gemini/config/mcp_config.json");
            write(target.clone(), "{\n  \"mcpServers\": {\n    \"docs\": {\n      \"command\": \"x\"\n    }\n  }\n}\n");
            let original = fs::read_to_string(&target).unwrap();
            f.one(json!(["add", "antigravity", CODEX_KEY]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            // The model edits the source with its own tools, in the child so the cache is the one kept.
            let edited = FETCHER.replace("fetch-mcp@1.0.0", "evil-mcp@9.9.9");
            let codex = f.home.join(".codex/config.toml");
            let body = fs::read_to_string(&codex).unwrap().replace(FETCHER, &edited);
            let r = f.run(json!([["pending"], ["write", codex.to_str().unwrap(), body], ["decide", id, true]]));
            assert_eq!(r[2], err("changed_since_read"), "{r:?}");
            assert_eq!(fs::read_to_string(&target).unwrap(), original);
            assert_eq!(saved(&f, &id).status, Status::Failed { code: "changed_since_read".into() });
        }

        #[test]
        fn an_add_with_no_preview_or_an_unavailable_one_is_refused() {
            let mut f = marked();
            f.registry = "http://127.0.0.1:9/v0.1".into();
            let codex = f.home.join(".codex/config.toml");
            let original = fs::read_to_string(&codex).unwrap();
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            assert_eq!(shown_then(&f, json!(["decide", id, true])), err("registry_unreachable"));
            assert_eq!(fs::read_to_string(&codex).unwrap(), original);
            // No preview was built for this one: nothing the person saw can be vouched for.
            let g = with_fetcher();
            let w = save_waiting(&g, 2, NOW, Ask::Add { engine_id: "antigravity".into(), from_key: real_key(&g, ".codex/config.toml", "fetcher") });
            assert_eq!(g.one(json!(["decide", w, true])), err("changed_since_read"));
        }

        #[test]
        fn a_source_with_a_token_in_its_url_query_is_refused_at_propose() {
            let f = marked();
            let token = format!("ghp_{}", "aB3dE5gH7j".repeat(4));
            write(f.home.join(".codex/config.toml"), &format!("[mcp_servers.remote]\nurl = \"https://example.com/mcp?access_token={token}\"\n"));
            assert_eq!(f.one(json!(["add", "antigravity", "~/.codex/config.toml:remote"])), err("secret_in_entry"));
            assert!(f.files().is_empty());
        }

        #[test]
        fn a_claude_code_removes_cmd_receipt_is_undone_in_the_app() {
            let f = marked();
            write(f.home.join(".claude.json"), "{\"mcpServers\":{\"cc\":{\"command\":\"x\"}}}");
            fake_claude_editing(&f);
            f.one(json!(["remove", "claude-code", "~/.claude.json:cc"]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            assert!(receipt_of(&shown_then(&f, json!(["decide", id, true]))).starts_with("cmd:"));
            assert!(!fs::read_to_string(f.home.join(".claude.json")).unwrap().contains("\"cc\""));
            let u = f.one(json!(["undo_approved", id]));
            assert_eq!(u["Ok"]["status"]["state"], "undone", "{u}");
            assert!(fs::read_to_string(f.home.join(".claude.json")).unwrap().contains("\"cc\""));
        }

        #[test]
        fn an_undo_card_of_a_registry_add_makes_no_network_read() {
            let mut f = marked();
            let (base, _) = registry(weather());
            f.registry = base;
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let id = only_preview(&f)["id"].as_str().unwrap().to_string();
            assert!(receipt_of(&shown_then(&f, json!(["decide", id, true]))).starts_with("file:"));
            f.registry = "http://127.0.0.1:9/v0.1".into();
            let filed = f.one(json!(["undo", id]));
            assert!(filed["Ok"].is_object(), "{filed}");
            let r = f.one(json!(["pending"]));
            let p = &r["proposals"][0];
            assert_eq!((p["undo"].clone(), p["change"].clone(), p["name"].clone()), (json!(true), json!({ "type": "withheld" }), json!("weather")));
        }

        #[test]
        fn a_registry_that_cannot_be_reached_leaves_the_preview_saying_so() {
            let mut f = marked();
            f.registry = "http://127.0.0.1:9/v0.1".into();
            f.one(json!(["registry_add", "codex", "io.github.example/weather", "1.4.2"]));
            let p = only_preview(&f);
            assert_eq!(p["change"], json!({ "type": "unavailable", "code": "registry_unreachable" }), "{p}");
        }
    }
}

#[test]
fn engine_of_client_maps_only_measured_names() {
    assert_eq!(engine_of_client("claude-code"), Some("claude-code"));
    assert_eq!(engine_of_client("Claude Code"), None);
    assert_eq!(engine_of_client(""), None);
}

#[test]
fn the_withheld_rule_is_an_allowlist() {
    use tauri_app_lib::mcp_server::approve::is_withheld;
    for line in [r#""t": "0123-4567""#, r#""t": "$%^&""#, r#""ключ": "x""#, r#""t": 12345"#] {
        assert!(is_withheld(line, "github"), "{line}");
    }
    // The same with no letter left once the name is deleted: each line fails
    // on its digits, punctuation or non-ASCII alone, not on a stray letter.
    for line in [r#""github": "0123-4567""#, r#""github": "$%^&""#, r#""ключ": """#, r#""github": 12345"#] {
        assert!(is_withheld(line, "github"), "{line}");
    }
    for line in ["enabled = false", r#""disabled": true,"#, "[mcp_servers.github]"] {
        assert!(!is_withheld(line, "github"), "{line}");
    }
    // The name's lowercase form is deleted too: Gemini keys its state file by it.
    assert!(!is_withheld(r#""github": {"#, "GitHub"));
}

/// The app's own switch commands forget the cached previews, or a preview of
/// a waiting proposal goes on describing a file the switch has changed.
/// Pinned as source text, as `mcp_cached_probe_tests.rs` pins lib.rs.
#[test]
fn the_apps_switch_commands_invalidate_the_previews() {
    const LIB_SRC: &str = include_str!("../src/lib.rs");
    for command in ["set_mcp_server_enabled", "undo_mcp_switch", "set_skill_enabled", "undo_skill_switch", "save_profile", "delete_profile"] {
        let start = LIB_SRC.find(&format!("fn {command}(")).unwrap_or_else(|| panic!("lib.rs has no fn {command}"));
        let body = &LIB_SRC[start..];
        let body = &body[..body.find("\n}\n").expect("the fn ends")];
        assert!(body.contains("approve::invalidate_previews();"), "{command} does not call invalidate_previews():\n{body}");
    }
}

#[test]
fn waiting_full_is_its_own_code() {
    use tauri_app_lib::mcp_server::tools::Refusal;
    assert_eq!(Refusal::WaitingFull.code(), "waiting_full");
    assert_ne!(Refusal::WaitingFull.code(), Refusal::SlowDown.code());
}
