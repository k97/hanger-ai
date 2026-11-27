//! Key-level writes in `mcp::switch::apply`: one name in a JSON list, and its
//! Undo, which must survive the engine rewriting the rest of the file.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri_app_lib::mcp::switch::apply::{self, ApplyError, Format, KeyEdit, Seams};

const CLAUDE_JSON: &str = r#"{
  "numStartups": 3,
  "projects": {
    "/work/app": {
      "allowedTools": [],
      "disabledMcpServers": []
    }
  }
}
"#;
const WHAT: &str = "claude-code · github · off";
const OTHER: &str = r#"{"someone": "else"}"#;

struct Bench {
    _dir: tempfile::TempDir,
    home: PathBuf,
    backups: PathBuf,
}

fn bench() -> Bench {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(dir.path()).expect("real temp dir");
    let home = root.join("home");
    fs::create_dir(&home).expect("home");
    Bench { _dir: dir, home, backups: root.join("data").join("switch").join("backups") }
}

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn names_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> =
        entries.map(|e| e.expect("dir entry").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn list() -> Vec<String> {
    ["projects", "/work/app", "disabledMcpServers"].map(String::from).to_vec()
}

fn edit(member: &str, present: bool) -> KeyEdit {
    KeyEdit { key_path: list(), member: member.to_string(), present }
}

fn parsed(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).expect("read")).expect("parse")
}

fn listed(v: &Value) -> Value {
    v["projects"]["/work/app"]["disabledMcpServers"].clone()
}

fn without_list(mut v: Value) -> Value {
    v["projects"]["/work/app"].as_object_mut().unwrap().remove("disabledMcpServers");
    v
}

fn file(b: &Bench, text: &str) -> PathBuf {
    let path = b.home.join(".claude.json");
    fs::write(&path, text).expect("fixture");
    path
}

#[test]
fn a_key_write_puts_one_name_in_the_list_and_changes_nothing_else() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    let before = parsed(&path);
    let r = apply::set_member(&path, &edit("github", true), &b.backups, WHAT)
        .expect("write")
        .expect("something to write");
    let after = parsed(&path);
    assert_eq!(listed(&after), serde_json::json!(["github"]));
    assert_eq!(without_list(after), without_list(before));
    assert_eq!(r.key.member, "github");
    assert_eq!(r.receipt.what, WHAT);
    assert_eq!(apply::latest_receipts(&b.backups), vec![r.receipt.clone()]);
}

#[test]
fn a_key_write_that_changes_nothing_writes_nothing() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    assert_eq!(apply::set_member(&path, &edit("github", false), &b.backups, WHAT), Ok(None));
    assert!(names_in(&b.backups).is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), CLAUDE_JSON);
}

#[test]
fn a_missing_list_is_made_and_a_missing_project_is_refused() {
    let b = bench();
    let no_list = CLAUDE_JSON.replace(",\n      \"disabledMcpServers\": []", "");
    assert!(!no_list.contains("disabledMcpServers"));
    let path = file(&b, &no_list);
    apply::set_member(&path, &edit("github", true), &b.backups, WHAT).unwrap().unwrap();
    assert_eq!(listed(&parsed(&path)), serde_json::json!(["github"]));

    let path = file(&b, CLAUDE_JSON);
    let elsewhere = KeyEdit {
        key_path: ["projects", "/work/other", "disabledMcpServers"].map(String::from).to_vec(),
        member: "github".into(),
        present: true,
    };
    let got = apply::set_member(&path, &elsewhere, &b.backups, WHAT);
    assert!(matches!(got, Err(ApplyError::Write(_))), "{got:?}");
    assert_eq!(sha(&fs::read(&path).unwrap()), sha(CLAUDE_JSON.as_bytes()));
}

#[test]
fn a_non_list_at_the_key_is_refused() {
    for held in [r#""github""#, "[1]"] {
        let b = bench();
        let text = CLAUDE_JSON.replace("\"disabledMcpServers\": []", &format!("\"disabledMcpServers\": {held}"));
        let path = file(&b, &text);
        let got = apply::set_member(&path, &edit("github", true), &b.backups, WHAT);
        assert!(matches!(got, Err(ApplyError::Write(_))), "{held}: {got:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn member_text_removes_every_copy_of_the_name() {
    let text = apply::member_text(r#"{"l": ["a", "github", "github"]}"#, &["l".to_string()], "github", false)
        .unwrap()
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), serde_json::json!({"l": ["a"]}));
}

#[test]
fn a_key_undo_survives_the_engine_rewriting_the_file() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    let r = apply::set_member(&path, &edit("github", true), &b.backups, WHAT).unwrap().unwrap();
    fs::write(
        &path,
        r#"{"tipsHistory": {}, "projects": {"/work/app": {"disabledMcpServers": ["other", "github"], "allowedTools": []}}, "numStartups": 4}"#,
    )
    .unwrap();

    let undone = apply::undo(&r.receipt.id, &b.backups).expect("undo");
    let after = parsed(&path);
    assert_eq!(listed(&after), serde_json::json!(["other"]));
    assert_eq!(after["numStartups"], 4);
    assert!(after.get("tipsHistory").is_some());

    let redo = apply::undo_key(&undone.id, &b.backups).expect("undo of the undo");
    assert_eq!(listed(&parsed(&path)), serde_json::json!(["other", "github"]));
    assert_eq!(redo.receipt.what, "undo · undo · claude-code · github · off");
}

#[test]
fn a_key_undo_refuses_when_the_name_is_already_out() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    let r = apply::set_member(&path, &edit("github", true), &b.backups, WHAT).unwrap().unwrap();
    let text = r#"{"projects": {"/work/app": {"disabledMcpServers": []}}}"#;
    fs::write(&path, text).unwrap();
    let got = apply::undo_key(&r.receipt.id, &b.backups);
    assert!(matches!(got, Err(ApplyError::NotUndoable(_))), "{got:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_key_write_refuses_a_file_that_changed_after_it_was_read() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    let got = apply::set_member_with(&path, &edit("github", true), &b.backups, WHAT, &|| {
        fs::write(&path, OTHER).unwrap()
    });
    assert_eq!(got, Err(ApplyError::ChangedSinceRead));
    assert_eq!(fs::read_to_string(&path).unwrap(), OTHER);
    assert!(apply::latest_receipts(&b.backups).is_empty());
}

#[test]
fn a_key_write_is_a_text_edit_not_a_reserialisation() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    apply::set_member(&path, &edit("github", true), &b.backups, WHAT).unwrap().unwrap();
    let want = CLAUDE_JSON.replace("\"disabledMcpServers\": []", "\"disabledMcpServers\": [\"github\"]");
    assert_eq!(fs::read_to_string(&path).unwrap(), want);
}

#[test]
fn removing_the_only_name_leaves_an_empty_list() {
    let b = bench();
    let text = CLAUDE_JSON.replace("\"disabledMcpServers\": []", "\"disabledMcpServers\": [\"github\"]");
    let path = file(&b, &text);
    apply::set_member(&path, &edit("github", false), &b.backups, WHAT).unwrap().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), CLAUDE_JSON);
}

#[test]
fn a_relative_path_is_refused_even_when_the_edit_would_change_nothing() {
    let b = bench();
    let real = file(&b, CLAUDE_JSON);
    // The same file, named relative to the working directory.
    let up = "../".repeat(std::env::current_dir().unwrap().components().count());
    let relative = PathBuf::from(format!("{up}{}", real.strip_prefix("/").unwrap().display()));
    assert!(relative.is_relative() && relative.exists());
    let got = apply::set_member(&relative, &edit("github", false), &b.backups, WHAT);
    assert!(matches!(got, Err(ApplyError::Write(_))), "{got:?}");
}

fn with_a_comment(text: String) -> String {
    format!("// note\n{text}")
}

#[test]
fn a_strict_json_file_is_written_and_read_back_as_strict() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    let got = apply::set_member_rewritten(&path, &edit("github", true), &b.backups, WHAT, &|| {}, &with_a_comment);
    assert!(matches!(got, Err(ApplyError::Verify(_))), "{got:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), CLAUDE_JSON);
    assert!(apply::latest_receipts(&b.backups).is_empty());
}

#[test]
fn a_file_that_only_parses_as_jsonc_is_checked_as_jsonc() {
    let b = bench();
    let path = file(&b, &with_a_comment(CLAUDE_JSON.to_string()));
    let got = apply::set_member_rewritten(&path, &edit("github", true), &b.backups, WHAT, &|| {}, &with_a_comment);
    assert!(matches!(got, Ok(Some(_))), "{got:?}");
}

#[test]
fn a_key_undo_refuses_a_file_that_changed_after_it_was_read() {
    let b = bench();
    let path = file(&b, CLAUDE_JSON);
    let r = apply::set_member(&path, &edit("github", true), &b.backups, WHAT).unwrap().unwrap();
    let receipts = apply::latest_receipts(&b.backups);
    let got = apply::undo_key_with(&r.receipt.id, &b.backups, &|| fs::write(&path, OTHER).unwrap());
    assert_eq!(got, Err(ApplyError::ChangedSinceRead));
    assert_eq!(fs::read_to_string(&path).unwrap(), OTHER);
    assert_eq!(apply::latest_receipts(&b.backups), receipts);
}

fn numbered(n: usize) -> String {
    format!("{{\"n\": {n}}}")
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

#[test]
fn twenty_five_writes_this_month_keep_twenty_five_copies() {
    let b = bench();
    let path = b.home.join("settings.json");
    fs::write(&path, numbered(0)).unwrap();
    for n in 1..=25 {
        apply::safe_replace(&path, Some(&numbered(n - 1)), &numbered(n), Format::StrictJson, &b.backups, WHAT).expect("write");
    }
    let backups = names_in(&b.backups).into_iter().filter(|n| !n.ends_with(".receipt.json")).count();
    assert_eq!(backups, 25);
    assert_eq!(apply::latest_receipts(&b.backups).len(), 25);
}

#[test]
fn copies_past_twenty_go_only_once_they_are_thirty_days_old() {
    let b = bench();
    let path = b.home.join("settings.json");
    fs::write(&path, numbered(0)).unwrap();
    let (day, now) = (86_400_000_i64, now_ms());
    let accept = |_: &str| true;
    let mut ids = Vec::new();
    for n in 1..=24_i64 {
        let at_ms = if n <= 3 { now - 31 * day + n } else { now - day + n };
        let r = apply::safe_replace_with(
            &path, Some(&numbered(n as usize - 1)), &numbered(n as usize), Format::StrictJson, &b.backups, WHAT,
            Seams { at_ms, verify: &accept },
        )
        .expect("write");
        ids.push(r.id);
    }
    // 4 is the 21st newest and kept because it is young; 1 to 3 are old and past twenty.
    let expected: Vec<String> = ids[3..].iter().rev().cloned().collect();
    let listed: Vec<String> = apply::latest_receipts(&b.backups).into_iter().map(|r| r.id).collect();
    assert_eq!(listed.len(), 21);
    assert_eq!(listed, expected);
}
