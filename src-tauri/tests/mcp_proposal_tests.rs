//! The proposal record: its wire shape, its 0600 file and its 0700 folder.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::json;
use tauri_app_lib::mcp_server::proposals::{
    load, save, sweep, waiting, Ask, Proposal, Status, FORGET_AFTER_MS,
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
