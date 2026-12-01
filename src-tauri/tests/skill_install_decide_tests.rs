//! What a person's Approve, Decline and Undo do to an install proposal. S2.3 had no installer, so approving was refused with
//! `install_unavailable`; S2.4 built it, and the first test below now asserts the install itself (the plan's own instruction:
//! "replaces the expectation in `approving_an_install_is_install_unavailable_marks_it_failed_and_writes_nothing` with the install
//! itself"). S2.5 built the Undo (`skill_install_undo_tests`); here a receipt that is no install's is still `not_undoable`, and the
//! record that crosses IPC carries no file list. These are the refusals the S2b `--dev` review found unpinned: each arm in `approve.rs` (`switch`, `take_back`,
//! `fit_to_leave`) was planted away and every test stayed green.
//!
//! An install is approved only as the card was shown, and the cache that remembers the card is process-wide and cleared by every
//! decision, so the three tests here run one at a time.

mod github_stub;

use github_stub::{folder, world, World};
use serde_json::Value;
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Proposal, Status};

/// Forced by the installer (S2.4): approving now reads the cached card, which any other decision clears.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

/// A run that searched and filed an install: its world, and the proposal's id.
async fn filed() -> (World, String) {
    let mut w = world(folder()).await;
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert!(!reply.is_error, "{}", reply.text);
    let said: Value = serde_json::from_str(&reply.text).unwrap();
    let proposal = said["result"]["id"].as_str().unwrap().to_string();
    (w, proposal)
}

#[tokio::test]
async fn approving_an_install_installs_it_marks_it_applied_and_cannot_be_approved_twice() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert!(!approve::pending(&w.places, now()).proposals.is_empty(), "the band showed the card");
    let decided = approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    let Status::Applied { receipt_id: Some(receipt), .. } = decided.status else { panic!("{:?}", decided.status) };
    assert!(receipt.starts_with("cmd:"));
    assert_eq!(proposals::load(&w.places.proposals, &id, now()).unwrap().status, Status::Applied { receipt_id: Some(receipt), stopped_at: None });
    assert!(w.home.join(".agents/skills/pdf-tools/SKILL.md").is_file(), "the skill is in the store");
    // And it cannot be approved a second time: it is no longer waiting.
    assert_eq!(approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.unwrap_err(), "not_waiting");
}

#[tokio::test]
async fn taking_back_an_install_is_not_undoable_and_leaves_it_applied() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    let mut applied = proposals::load(&w.places.proposals, &id, now()).unwrap();
    applied.status = Status::Applied { receipt_id: Some("install:abc".into()), stopped_at: None };
    proposals::save(&w.places.proposals, &applied).unwrap();
    // The app's own Undo.
    assert_eq!(approve::undo_approved(&w.places, &no_cli(), &[], &id, now()).await.unwrap_err(), "not_undoable");
    assert_eq!(proposals::load(&w.places.proposals, &id, now()).unwrap().status, applied.status, "a refused Undo leaves it applied");
    // An approved `Undo { of }` takes the same road, through `take_back`.
    let undo = Proposal { id: uuid::Uuid::new_v4().to_string(), at_ms: now(), asked_by: None, ask: Ask::Undo { of: id.clone() }, status: Status::Waiting };
    proposals::save(&w.places.proposals, &undo).unwrap();
    assert_eq!(approve::decide(&w.places, &no_cli(), &[], &undo.id, true, &now).await.unwrap_err(), "not_undoable");
    assert_eq!(proposals::load(&w.places.proposals, &id, now()).unwrap().status, applied.status);
}

#[tokio::test]
async fn the_record_a_decision_hands_back_carries_no_file_list_though_the_file_on_disk_does() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    let on_disk = |w: &World| match proposals::load(&w.places.proposals, &id, now()).unwrap().ask {
        Ask::InstallSkill { files, .. } => files.len(),
        other => panic!("{other:?}"),
    };
    assert_eq!(on_disk(&w), 2, "the proposal holds its files until it is decided");
    let declined = approve::decide(&w.places, &no_cli(), &[], &id, false, &now).await.unwrap();
    assert_eq!(declined.status, Status::Declined);
    let Ask::InstallSkill { files, name, repo, .. } = declined.ask else { panic!() };
    assert!(files.is_empty(), "the webview's copy keeps no file list: {files:?}");
    assert_eq!((name.as_str(), repo.as_str()), ("pdf-tools", github_stub::REPO), "the rest of the record is intact");
    // The file on disk is the proposal's own record and is unchanged by the trim.
    assert_eq!(on_disk(&w), 2);
}
