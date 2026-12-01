//! An Update's approval and its Undo take the vendor write lock (S2b `--dev` review, finding 5): the same lock `gh skill update`, an
//! Undo from Recent changes and a Redo hold, so two writers of the store never overlap. The lock is held here through
//! `vendor_cli::hold_writes`; each writer must wait for it, and run once it is let go. The preview cache is process-wide, so these run
//! one at a time.

mod swap_support;

use std::time::Duration;

use swap_support::*;
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Status};
use tauri_app_lib::skill_source::records;
use tauri_app_lib::vendor_cli::hold_writes;

static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

fn file_update(fx: &Fx, old: &str) -> String {
    let v2 = fx.stage_v2();
    let ask = Ask::InstallSkill {
        repo: REPO.into(),
        repo_id: 1234,
        commit: v2.commit.clone(),
        folder: FOLDER.into(),
        tree_sha: v2.tree_sha.clone(),
        staging: v2.staging.clone(),
        name: NAME.into(),
        files: v2.files.clone(),
        found_by: None,
        update_of: Some(old.to_string()),
    };
    proposals::propose_update(&fx.places, ask, now()).expect("filed").result.id
}

const WAIT: Duration = Duration::from_millis(400);

#[tokio::test]
async fn approving_an_update_waits_for_another_vendor_write() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let id = file_update(&fx, &a.record_id);
    let before = tree_of(&fx.store_dir());
    approve::pending(&fx.places, now());
    let held = hold_writes().await;
    let waiting = tokio::time::timeout(WAIT, approve::decide(&fx.places, &no_cli(), &[], &id, true, &now)).await;
    assert!(waiting.is_err(), "the approval ran while another writer held the lock");
    assert_eq!(tree_of(&fx.store_dir()), before, "and wrote nothing while it waited");
    drop(held);
    approve::pending(&fx.places, now());
    let done = tokio::time::timeout(Duration::from_secs(10), approve::decide(&fx.places, &no_cli(), &[], &id, true, &now)).await.expect("it runs once the lock is free").expect("approved");
    assert!(matches!(done.status, Status::Applied { .. }), "{:?}", done.status);
    assert_eq!(records::sources(&fx.records())[0].commit, COMMIT_2);
}

#[tokio::test]
async fn the_apps_undo_of_an_update_waits_for_another_vendor_write() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let id = file_update(&fx, &a.record_id);
    approve::pending(&fx.places, now());
    approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    let updated = tree_of(&fx.store_dir());
    let held = hold_writes().await;
    let waiting = tokio::time::timeout(WAIT, approve::undo_approved(&fx.places, &no_cli(), &[], &id, now())).await;
    assert!(waiting.is_err(), "the Undo ran while another writer held the lock");
    assert_eq!(tree_of(&fx.store_dir()), updated);
    drop(held);
    let undone = tokio::time::timeout(Duration::from_secs(10), approve::undo_approved(&fx.places, &no_cli(), &[], &id, now())).await.expect("it runs once the lock is free").expect("undone");
    assert!(matches!(undone.status, Status::Undone { .. }));
}
