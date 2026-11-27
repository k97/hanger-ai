//! The command receipt in `mcp::switch::apply`: one type for every write made
//! through a vendor's own CLI, holding the argv that takes it back.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::json;
use tauri_app_lib::mcp::switch::apply::{
    command_receipts, command_receipts_dir, load_command, record_command, ApplyError,
    CommandReceipt, ReverseProgram,
};

fn receipt(at_ms: i64) -> CommandReceipt {
    CommandReceipt {
        id: format!("cmd:{}", uuid::Uuid::new_v4()),
        at_ms,
        what: "claude-code · remove · github".to_string(),
        program: ReverseProgram::Claude,
        reverse_args: vec!["mcp".into(), "add-json".into(), "github".into()],
        reverse_stdin_stash: Some("stash-1".into()),
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_command_receipt_round_trips_and_is_0600_in_a_0700_folder() {
    let root = tempfile::tempdir().unwrap();
    let dir = command_receipts_dir(root.path());
    assert_eq!(dir, root.path().join("commands"));
    let r = receipt(10);
    record_command(&dir, &r).unwrap();
    assert_eq!(load_command(&dir, &r.id), Some(r.clone()));
    assert_eq!(mode(&dir), 0o700);
    let uuid = r.id.strip_prefix("cmd:").unwrap();
    assert_eq!(mode(&dir.join(format!("{uuid}.json"))), 0o600);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "no temp file is left behind");
}

#[test]
fn the_wire_shape_is_pinned() {
    let r = CommandReceipt {
        id: "cmd:x".into(),
        at_ms: 5,
        what: "gh skill · install · pdf".into(),
        program: ReverseProgram::SkillSwitch,
        reverse_args: vec!["skill:pdf".into()],
        reverse_stdin_stash: None,
    };
    assert_eq!(
        serde_json::to_value(&r).unwrap(),
        json!({
            "id": "cmd:x",
            "at_ms": 5,
            "what": "gh skill · install · pdf",
            "program": "skill_switch",
            "reverse_args": ["skill:pdf"],
            "reverse_stdin_stash": null,
        })
    );
}

#[test]
fn an_id_that_is_not_one_touches_no_file() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("commands");
    fs::create_dir(&dir).unwrap();
    let uuid = uuid::Uuid::new_v4();
    // Valid receipts sitting where each bad id would reach if it were not
    // checked, each carrying the very id asked for: only the id gate says None.
    let plant = |path: std::path::PathBuf, id: &str| {
        let r = CommandReceipt { id: id.into(), ..receipt(1) };
        fs::write(path, serde_json::to_vec(&r).unwrap()).unwrap();
    };
    plant(root.path().join("secret.json"), "cmd:../secret");
    plant(dir.join(format!("file:{uuid}.json")), &format!("file:{uuid}"));
    plant(dir.join("x.json"), "x");
    assert_eq!(load_command(&dir, "cmd:../secret"), None);
    assert_eq!(load_command(&dir, &format!("file:{uuid}")), None);
    assert_eq!(load_command(&dir, "x"), None);
}

#[test]
fn a_parseable_id_that_is_not_canonical_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("commands");
    let u = uuid::Uuid::new_v4();
    let forms = [
        format!("cmd:{}", u.hyphenated().to_string().to_uppercase()),
        format!("cmd:{{{u}}}"),
        format!("cmd:urn:uuid:{u}"),
        format!("cmd:{}", u.simple()),
    ];
    for id in forms {
        let r = CommandReceipt { id: id.clone(), ..receipt(1) };
        assert!(matches!(record_command(&dir, &r), Err(ApplyError::Write(_))), "{id}");
        assert_eq!(load_command(&dir, &id), None, "{id}");
    }
    assert!(!dir.exists());
}

#[test]
fn a_folder_that_is_not_there_lists_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(command_receipts(&root.path().join("nope")), vec![]);
}

#[test]
fn a_file_holding_another_receipts_id_is_neither_loaded_nor_listed() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("commands");
    let (a, b) = (receipt(1), receipt(2));
    record_command(&dir, &a).unwrap();
    // b's contents under a's name.
    let a_name = format!("{}.json", a.id.strip_prefix("cmd:").unwrap());
    fs::write(dir.join(&a_name), serde_json::to_vec(&b).unwrap()).unwrap();
    assert_eq!(load_command(&dir, &a.id), None);
    assert_eq!(command_receipts(&dir), vec![]);
}

#[test]
fn receipts_list_newest_first_and_skip_junk() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("commands");
    let rs = [receipt(30), receipt(10), receipt(20)];
    for r in &rs {
        record_command(&dir, r).unwrap();
    }
    fs::write(dir.join("junk.json"), "not json").unwrap();
    let ids: Vec<_> = command_receipts(&dir).into_iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![rs[0].id.clone(), rs[2].id.clone(), rs[1].id.clone()]);
}

#[test]
fn equal_times_list_in_id_order() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("commands");
    // Written in reverse so a missing tie-break cannot pass on write order,
    // and read_dir order is not id order either.
    let ids = [
        "cmd:00000000-0000-4000-8000-00000000000c",
        "cmd:00000000-0000-4000-8000-00000000000b",
        "cmd:00000000-0000-4000-8000-00000000000a",
    ];
    for id in ids {
        record_command(&dir, &CommandReceipt { id: id.into(), ..receipt(7) }).unwrap();
    }
    let listed: Vec<_> = command_receipts(&dir).into_iter().map(|r| r.id).collect();
    assert_eq!(listed, vec![ids[2], ids[1], ids[0]]);
}

#[test]
fn a_relative_folder_is_refused_and_so_is_an_id_that_is_not_one() {
    let r = receipt(1);
    let relative = Path::new("relative-commands-folder");
    assert!(matches!(record_command(relative, &r), Err(ApplyError::Write(_))));
    assert!(!relative.exists());

    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("commands");
    for id in ["cmd:../secret", "file:00000000-0000-4000-8000-000000000000", "x"] {
        let bad = CommandReceipt { id: id.into(), ..r.clone() };
        assert!(matches!(record_command(&dir, &bad), Err(ApplyError::Write(_))), "{id}");
    }
    assert!(!dir.exists());
}
