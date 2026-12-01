//! What a person's Approve does to an install proposal once the installer exists (plan 2026-12-01, S2.4): the staged,
//! hashed bytes are written into the global store as they were shown, an install record and a receipt follow, and nothing on
//! the way touches the network. Every test files through the real host tool over the stub GitHub, reads the card with
//! `approve::pending` as the band does (an install is approved only as shown), and decides with `approve::decide`.
//!
//! The throwaway home is the only place anything is written: each `World` is its own temp dir, and `no_real_store_is_touched`
//! reads the real skills folder's mtime before and after the run.

mod github_stub;

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use github_stub::{folder, plain, world, world_with, Reply, World, COMMIT, FOLDER, REPO};
use serde_json::Value;
use tauri_app_lib::mcp::switch::apply::{command_receipts, command_receipts_dir, CommandReceipt};
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Status};
use tauri_app_lib::skill_source::records;
use tauri_app_lib::skill_switch::tree::fingerprint;

/// `approve::pending` and `decide` share one process-wide preview cache, and every decision clears it: two of these tests
/// deciding at once would make each other's card read as changed. One at a time.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

/// A run that searched and filed one install: its world and the proposal's id, with the card read once.
async fn filed_in(mut w: World) -> (World, String) {
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert!(!reply.is_error, "{}", reply.text);
    let said: Value = serde_json::from_str(&reply.text).unwrap();
    let proposal = said["result"]["id"].as_str().unwrap().to_string();
    shown(&w);
    (w, proposal)
}

async fn filed() -> (World, String) {
    filed_in(world(folder()).await).await
}

/// The band's poll: builds and caches each waiting card, which is what the person is shown.
fn shown(w: &World) {
    let polled = approve::pending(&w.places, now());
    assert!(!polled.proposals.is_empty(), "nothing was waiting");
}

async fn approve_it(w: &World, id: &str) -> Result<proposals::Proposal, String> {
    approve::decide(&w.places, &no_cli(), &[], id, true, &now).await
}

fn skill_dir(w: &World) -> PathBuf {
    w.home.join(".agents/skills/pdf-tools")
}

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
}

fn receipts(w: &World) -> Vec<CommandReceipt> {
    command_receipts(&command_receipts_dir(&w.places.data_dir))
}

fn staged_dirs(w: &World) -> Vec<String> {
    w.staged()
}

// ---- the install itself --------------------------------------------------------------------------------------------------

#[tokio::test]
async fn approving_an_install_writes_the_staged_files_into_the_store_and_says_so() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert!(!w.home.join(".agents").exists(), "an empty machine has no global store yet");
    let decided = approve_it(&w, &id).await.expect("approved");
    // The store holds exactly what the tree listed, byte for byte.
    assert_eq!(fs::read(skill_dir(&w).join("SKILL.md")).unwrap(), github_stub::SKILL_MD.as_bytes());
    assert_eq!(fs::read(skill_dir(&w).join("scripts/run.sh")).unwrap(), b"#!/bin/sh\necho hi\n");
    let Status::Applied { receipt_id: Some(receipt_id), .. } = &decided.status else { panic!("{:?}", decided.status) };
    assert!(receipt_id.starts_with("cmd:"), "the receipt is a command receipt: {receipt_id}");
    // The record says where it came from and what was written.
    let found = records::list(&records::records_dir(&w.places.data_dir));
    assert_eq!(found.len(), 1);
    let record = &found[0];
    assert_eq!((record.name.as_str(), record.repo.as_str(), record.commit.as_str(), record.folder.as_str()), ("pdf-tools", REPO, COMMIT, FOLDER));
    assert_eq!(record.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["SKILL.md", "scripts/run.sh"]);
    assert_eq!(record.found_by.as_deref(), Some("pdf"), "the query that found it");
    assert_eq!(record.fingerprint, fingerprint(&skill_dir(&w)).unwrap(), "the fingerprint is of the folder as installed");
    assert!(!record.undone);
    // One receipt, a skill install, whose reverse names the record and nothing else.
    let kept = receipts(&w);
    assert_eq!(kept.len(), 1);
    assert_eq!(&kept[0].id, receipt_id);
    assert_eq!(serde_json::to_value(kept[0].program).unwrap(), "skill_install");
    assert_eq!(kept[0].reverse_args, vec![format!("install:{}", record.id)]);
    assert_eq!(kept[0].what, "skill · install · pdf-tools");
    // The decision handed to the webview carries no file list.
    let Ask::InstallSkill { files, .. } = &decided.ask else { panic!() };
    assert!(files.is_empty());
}

#[tokio::test]
async fn an_install_into_a_missing_store_creates_it() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert!(!w.home.join(".agents/skills").exists());
    approve_it(&w, &id).await.expect("approved");
    assert!(w.home.join(".agents/skills").is_dir());
    assert_eq!(mode(&w.home.join(".agents/skills")), 0o755, "the store a skill is read from by other accounts and mounts");
}

#[tokio::test]
async fn installed_files_are_0644_and_0755_where_the_tree_said_100755_and_folders_0755() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    approve_it(&w, &id).await.expect("approved");
    let dir = skill_dir(&w);
    assert_eq!(mode(&dir), 0o755);
    assert_eq!(mode(&dir.join("scripts")), 0o755);
    assert_eq!(mode(&dir.join("SKILL.md")), 0o644);
    assert_eq!(mode(&dir.join("scripts/run.sh")), 0o755, "the tree said 100755");
    // The staging area's own modes (0600 files, 0700 folders) did not travel.
    for entry in walkdir::WalkDir::new(&dir).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        assert!(matches!(mode(entry.path()), 0o644 | 0o755), "{}: {:o}", entry.path().display(), mode(entry.path()));
    }
}

/// The mode a file or folder is made with is cut by the umask, so a person whose umask is 077 would get a store nobody else can read
/// unless the installer sets each mode itself. The umask is process-wide: these tests run one at a time, and it is put back.
#[tokio::test]
async fn modes_do_not_depend_on_the_umask() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    struct Umask(libc::mode_t);
    impl Drop for Umask {
        fn drop(&mut self) {
            // SAFETY: `umask` only swaps the process's file-creation mask.
            unsafe { libc::umask(self.0) };
        }
    }
    // SAFETY: as above.
    let _restore = Umask(unsafe { libc::umask(0o077) });
    approve_it(&w, &id).await.expect("approved");
    for path in [w.home.join(".agents"), w.home.join(".agents/skills"), skill_dir(&w), skill_dir(&w).join("scripts")] {
        assert_eq!(mode(&path), 0o755, "{}", path.display());
    }
    assert_eq!(mode(&skill_dir(&w).join("SKILL.md")), 0o644);
    assert_eq!(mode(&skill_dir(&w).join("scripts/run.sh")), 0o755);
}

#[tokio::test]
async fn approval_makes_no_network_request_and_still_installs() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    let before = w.stub.requests();
    assert!(before > 0, "filing fetched the bytes (a positive control for the counter)");
    approve_it(&w, &id).await.expect("approved");
    assert!(skill_dir(&w).join("SKILL.md").is_file(), "it installed");
    assert_eq!(w.stub.requests(), before, "approval touched the network");
}

#[tokio::test]
async fn decide_does_not_hold_the_deciding_lock_across_a_fetch() {
    let _one = ONE_AT_A_TIME.lock().await;
    // A GitHub that answers the filing and then stalls every raw file: an approval that fetched would hang on it.
    let stalled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = stalled.clone();
    let inner = plain(folder());
    let route = move |target: &str| if flag.load(std::sync::atomic::Ordering::SeqCst) { Reply::Stall } else { inner(target) };
    let (w, id) = filed_in(world_with(route, true).await).await;
    stalled.store(true, std::sync::atomic::Ordering::SeqCst);
    let done = tokio::time::timeout(Duration::from_secs(10), approve_it(&w, &id)).await.expect("the decision finished while GitHub stalled");
    done.expect("approved");
    assert!(skill_dir(&w).join("SKILL.md").is_file());
    // And the lock is free: a second decision runs straight after.
    let again = tokio::time::timeout(Duration::from_secs(10), approve_it(&w, &id)).await.expect("the second decision did not wait");
    assert_eq!(again.unwrap_err(), "not_waiting");
}

// ---- what stops it ------------------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_taken_name_is_already_there_before_any_write() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    // The person made a skill of that name after the card was read.
    fs::create_dir_all(skill_dir(&w)).unwrap();
    fs::write(skill_dir(&w).join("SKILL.md"), "mine\n").unwrap();
    let refused = approve_it(&w, &id).await.unwrap_err();
    assert_eq!(refused, "already_there");
    assert_eq!(fs::read(skill_dir(&w).join("SKILL.md")).unwrap(), b"mine\n", "the person's folder is untouched");
    assert!(!skill_dir(&w).join("scripts").exists());
    assert!(records::list(&records::records_dir(&w.places.data_dir)).is_empty(), "no record for a write that did not happen");
    assert!(receipts(&w).is_empty());
    assert_eq!(proposals::load(&w.places.proposals, &id, now()).unwrap().status, Status::Failed { code: "already_there".into() });
}

/// Review finding 1d: a skill the person switched off lives in Hanger's keep, not in the store, so the store path is free but
/// switching it back on would collide with an install of the same name. The keep is checked when the install is filed and again
/// when it is approved; only the second is the installer's, and nothing approved a name that was in the keep.
#[tokio::test]
async fn a_name_in_the_keep_is_already_there_at_approval_and_nothing_is_written() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    // After filing: the person's own skill of that name is switched off into the keep.
    fs::create_dir_all(skill_dir(&w)).unwrap();
    fs::write(skill_dir(&w).join("SKILL.md"), "mine\n").unwrap();
    tauri_app_lib::skill_switch::ops::set_enabled_for(&w.places.skills, &[], "skill:pdf-tools", false).expect("switched off, into the keep");
    assert!(!skill_dir(&w).exists(), "the store path is free: only the keep holds the name");
    shown(&w);
    assert_eq!(approve_it(&w, &id).await.unwrap_err(), "already_there");
    assert!(!skill_dir(&w).exists(), "nothing was installed over the switched-off skill's place");
    assert!(records::list(&records::records_dir(&w.places.data_dir)).is_empty() && receipts(&w).is_empty());
    assert_eq!(proposals::load(&w.places.proposals, &id, now()).unwrap().status, Status::Failed { code: "already_there".into() });
    assert_eq!(tauri_app_lib::skill_switch::ops::kept_for(&w.places.skills).count, 1, "and the keep still holds it");
}

#[tokio::test]
async fn a_changed_byte_in_the_staged_folder_is_staging_changed_and_writes_nothing() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    let staged = w.places.data_dir.join("staging").join(&staged_dirs(&w)[0]);
    let mut bytes = fs::read(staged.join("scripts/run.sh")).unwrap();
    bytes[0] ^= 1;
    fs::write(staged.join("scripts/run.sh"), bytes).unwrap();
    let refused = approve_it(&w, &id).await.unwrap_err();
    assert_eq!(refused, "staging_changed");
    assert!(!skill_dir(&w).exists() && records::list(&records::records_dir(&w.places.data_dir)).is_empty() && receipts(&w).is_empty());
}

#[tokio::test]
async fn a_symlink_planted_in_the_staging_folder_is_never_followed() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    let staged = w.places.data_dir.join("staging").join(&staged_dirs(&w)[0]);
    // A file with the right bytes, outside the staging folder, linked in where a staged file was.
    let outside = w.home.join("outside.sh");
    fs::write(&outside, b"#!/bin/sh\necho hi\n").unwrap();
    fs::remove_file(staged.join("scripts/run.sh")).unwrap();
    symlink(&outside, staged.join("scripts/run.sh")).unwrap();
    assert_eq!(approve_it(&w, &id).await.unwrap_err(), "staging_changed", "a linked file is refused though its bytes are right");
    assert!(!skill_dir(&w).exists(), "nothing was installed");
    assert_eq!(fs::read(&outside).unwrap(), b"#!/bin/sh\necho hi\n", "and the link's target was not written through");
}

#[tokio::test]
async fn a_symlinked_folder_planted_in_the_staging_folder_is_never_followed() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    let staged = w.places.data_dir.join("staging").join(&staged_dirs(&w)[0]);
    let elsewhere = w.home.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("run.sh"), b"#!/bin/sh\necho hi\n").unwrap();
    fs::remove_dir_all(staged.join("scripts")).unwrap();
    symlink(&elsewhere, staged.join("scripts")).unwrap();
    assert_eq!(approve_it(&w, &id).await.unwrap_err(), "staging_changed");
    assert!(!skill_dir(&w).exists());
}

// ---- the proposal's own staging folder --------------------------------------------------------------------------------

#[tokio::test]
async fn an_applied_install_removes_its_staging_folder() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert_eq!(staged_dirs(&w).len(), 1);
    approve_it(&w, &id).await.expect("approved");
    assert!(staged_dirs(&w).is_empty(), "left behind: {:?}", staged_dirs(&w));
}

#[tokio::test]
async fn declining_removes_that_proposals_staging_folder_and_no_other() {
    let _one = ONE_AT_A_TIME.lock().await;
    let mut w = world(folder()).await;
    let rid = w.search().await;
    let mut ids = Vec::new();
    for _ in 0..2 {
        let said: Value = serde_json::from_str(&w.install(&rid).await.text).unwrap();
        ids.push(said["result"]["id"].as_str().unwrap().to_string());
    }
    shown(&w);
    assert_eq!(staged_dirs(&w).len(), 2);
    approve::decide(&w.places, &no_cli(), &[], &ids[0], false, &now).await.expect("declined");
    assert_eq!(staged_dirs(&w).len(), 1, "one proposal's folder went");
    // The other still reads: its card is built from its own staged bytes.
    shown(&w);
    assert!(approve_it(&w, &ids[1]).await.is_ok(), "the second proposal's bytes survived the first one's decline");
    assert!(staged_dirs(&w).is_empty());
}

#[tokio::test]
async fn a_failed_approval_removes_its_staging_folder_too() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    fs::create_dir_all(skill_dir(&w)).unwrap();
    assert_eq!(approve_it(&w, &id).await.unwrap_err(), "already_there");
    assert!(staged_dirs(&w).is_empty());
}

// ---- an approval is of the card that was shown ----------------------------------------------------------------------------

#[tokio::test]
async fn an_install_that_was_never_shown_is_changed_since_read_and_writes_nothing() {
    let _one = ONE_AT_A_TIME.lock().await;
    let mut w = world(folder()).await;
    let rid = w.search().await;
    let said: Value = serde_json::from_str(&w.install(&rid).await.text).unwrap();
    let id = said["result"]["id"].as_str().unwrap().to_string();
    // No poll has built the card, so nothing the person saw can be vouched for.
    approve::invalidate_previews();
    assert_eq!(approve_it(&w, &id).await.unwrap_err(), "changed_since_read");
    assert!(!skill_dir(&w).exists());
}

// ---- the real machine is not touched ----------------------------------------------------------------------------------------

#[tokio::test]
async fn no_real_store_is_touched() {
    let _one = ONE_AT_A_TIME.lock().await;
    let real = std::env::var_os("HOME").map(PathBuf::from).unwrap().join(".agents/skills");
    let before = fs::metadata(&real).and_then(|m| m.modified()).ok();
    let (w, id) = filed().await;
    approve_it(&w, &id).await.expect("approved");
    assert!(w.home.starts_with(std::env::temp_dir().canonicalize().unwrap()) || w.home.starts_with("/private/var") || w.home.starts_with("/var"), "the home is a temp dir: {}", w.home.display());
    assert_ne!(w.home, std::env::var_os("HOME").map(PathBuf::from).unwrap());
    assert_eq!(fs::metadata(&real).and_then(|m| m.modified()).ok(), before, "the real ~/.agents/skills moved");
}
