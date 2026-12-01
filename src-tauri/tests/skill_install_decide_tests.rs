//! What a person's Approve, Decline and Undo do to an install proposal at S2.3 (plan 2026-12-01 S2.2 to S2.4): nothing installs
//! until the installer exists (S2.4), so approving is refused with `install_unavailable` and writes nothing, taking an install back
//! is refused with `not_undoable`, and the record that crosses IPC carries no file list. These are the refusals the S2b `--dev`
//! review found unpinned: each arm in `approve.rs` (`switch`, `take_back`, `fit_to_leave`) was planted away and every test stayed green.
//! S2.4 replaces the first test's expectation with the install itself, in the same commit that builds the installer.

mod github_stub;

use std::path::Path;

use github_stub::{folder, world, World};
use serde_json::Value;
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Proposal, Status};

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

/// Everything under `dir`, relative, so "nothing was written" is a list that can be read.
fn tree(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = walkdir::WalkDir::new(dir).into_iter().flatten().map(|e| e.path().strip_prefix(dir).unwrap().display().to_string()).collect();
    out.sort();
    out
}

#[tokio::test]
async fn approving_an_install_is_install_unavailable_marks_it_failed_and_writes_nothing() {
    let (w, id) = filed().await;
    let before = tree(&w.home);
    let refused = approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.unwrap_err();
    assert_eq!(refused, "install_unavailable");
    let after = proposals::load(&w.places.proposals, &id, now()).unwrap();
    assert_eq!(after.status, Status::Failed { code: "install_unavailable".into() });
    // Nothing reached the store, the keep, the install records or the receipts: the home holds what it held, but for the proposal's own status.
    assert_eq!(tree(&w.home), before);
    assert!(!w.home.join(".agents/skills/pdf-tools").exists());
    assert!(!w.places.data_dir.join("skill-installs").exists() && !w.places.data_dir.join("commands").exists());
    // And it cannot be approved a second time: it is no longer waiting.
    assert_eq!(approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.unwrap_err(), "not_waiting");
}

#[tokio::test]
async fn taking_back_an_install_is_not_undoable_and_leaves_it_applied() {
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
