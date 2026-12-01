//! What a person's Approve, Decline and Undo do to an Update proposal (plan 2026-12-01, S2b.3 and S2b.5): approving makes the swap
//! (`skill_source::swap`), declining changes nothing, the app's own Undo puts the old folder back. An Update is applied only if the
//! person's own command filed it. Proposals are filed by `proposals::propose_update` over bytes staged by hand; no network.
//! The preview cache is process-wide and every decision clears it, so these run one at a time.

mod swap_support;

use std::fs;

use swap_support::*;
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Proposal, Status, PERSON_ASKER};
use tauri_app_lib::skill_source::records;
use tauri_app_lib::skill_source::undo::backups_root;

static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

/// An install made, and an Update of it filed and waiting: the world, the install's record id and the proposal's id.
fn filed(fx: &Fx) -> (String, String, Staged) {
    let (_, a) = fx.install_v1();
    let v2 = fx.stage_v2();
    let ask = ask_for(&a.record_id, &v2);
    let id = proposals::propose_update(&fx.places, ask, now()).expect("filed").result.id;
    (a.record_id, id, v2)
}

fn ask_for(old: &str, v2: &Staged) -> Ask {
    Ask::InstallSkill {
        repo: REPO.into(),
        repo_id: 1234,
        commit: v2.commit.clone(),
        folder: FOLDER.into(),
        tree_sha: v2.tree_sha.clone(),
        staging: v2.staging.clone(),
        name: NAME.into(),
        files: v2.files.clone(),
        found_by: Some("pdf".into()),
        update_of: Some(old.to_string()),
    }
}

#[tokio::test]
async fn approving_an_update_swaps_the_folder_records_it_and_cannot_be_approved_twice() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (old, id, _) = filed(&fx);
    let before = tree_of(&fx.store_dir());
    assert!(!approve::pending(&fx.places, now()).proposals.is_empty(), "the band showed the card");
    let decided = approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    let Status::Applied { receipt_id: Some(receipt), .. } = decided.status else { panic!("{:?}", decided.status) };
    assert!(receipt.starts_with("cmd:"));
    assert_eq!(fs::read_to_string(fx.store_dir().join("SKILL.md")).unwrap(), SKILL_V2, "the new folder is in the store");
    assert_eq!(records::sources(&fx.records())[0].commit, COMMIT_2);
    let kept = fs::read_dir(backups_root(&fx.data)).unwrap().flatten().map(|e| e.path().join(NAME)).find(|p| p.exists()).expect("the old folder is kept");
    assert_eq!(tree_of(&kept), before);
    assert!(records::load(&fx.records(), &old).is_some_and(|r| !r.undone), "the old install's record stays, replaced and not undone");
    assert_eq!(approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.unwrap_err(), "not_waiting");
    let staged: Vec<_> = fs::read_dir(fx.data.join("staging")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(staged.len(), 1, "the Update's own staging went; the install's remains until the sweep: {staged:?}");
}

#[tokio::test]
async fn the_apps_own_undo_of_an_approved_update_puts_the_old_folder_back() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, id, _) = filed(&fx);
    let before = tree_of(&fx.store_dir());
    approve::pending(&fx.places, now());
    approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    let undone = approve::undo_approved(&fx.places, &no_cli(), &[], &id, now()).await.expect("undone");
    assert!(matches!(undone.status, Status::Undone { .. }), "{:?}", undone.status);
    assert_eq!(tree_of(&fx.store_dir()), before, "the old folder is back exactly");
    assert_eq!(records::sources(&fx.records())[0].commit, COMMIT_1);
}

#[tokio::test]
async fn declining_an_update_changes_nothing_and_discards_its_staging() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, id, v2) = filed(&fx);
    let before = tree_of(&fx.store_dir());
    approve::pending(&fx.places, now());
    let declined = approve::decide(&fx.places, &no_cli(), &[], &id, false, &now).await.expect("declined");
    assert_eq!(declined.status, Status::Declined);
    assert_eq!(tree_of(&fx.store_dir()), before);
    assert!(!fx.data.join("staging").join(&v2.staging).exists(), "its bytes went");
    assert!(!backups_root(&fx.data).exists() || fs::read_dir(backups_root(&fx.data)).unwrap().count() == 0, "no swap was made");
}

#[tokio::test]
async fn an_update_the_person_did_not_file_is_never_applied() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let v2 = fx.stage_v2();
    // A proposal file with `update_of` and the Agent's asker, as nothing Hanger writes could make one.
    let forged = Proposal {
        id: uuid::Uuid::new_v4().to_string(),
        at_ms: now(),
        asked_by: Some(proposals::AGENT_ASKER.to_string()),
        ask: ask_for(&a.record_id, &v2),
        status: Status::Waiting,
    };
    proposals::save(&fx.places.proposals, &forged).unwrap();
    let before = tree_of(&fx.store_dir());
    approve::pending(&fx.places, now());
    assert_eq!(approve::decide(&fx.places, &no_cli(), &[], &forged.id, true, &now).await.unwrap_err(), "not_undoable");
    assert_eq!(tree_of(&fx.store_dir()), before, "nothing moved");
    assert_ne!(forged.asked_by.as_deref(), Some(PERSON_ASKER));
}

#[tokio::test]
async fn an_update_of_an_install_that_was_taken_back_meanwhile_fails_and_writes_nothing() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (old, id, _) = filed(&fx);
    tauri_app_lib::skill_source::undo::undo_install(&fx.places.skills, &fx.data, &[], &old).expect("the install is taken back");
    approve::pending(&fx.places, now());
    let failed = approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.unwrap_err();
    assert!(failed == "not_undoable" || failed == "not_in_store", "{failed}");
    assert!(!fx.store_dir().exists(), "nothing was put in the place the Undo emptied");
}

#[tokio::test]
async fn the_apps_undo_of_an_update_whose_folder_is_gone_says_already_gone_and_marks_it_undone() {
    // Above the swap layer (S2b re-check, findings 1 and 3): the band's Undo goes through `undo_approved` and `take_back`. The record is
    // marked undone, the old folder is not touched, and the code is `already_gone`, which the band words as "was already gone".
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (old, id, _) = filed(&fx);
    approve::pending(&fx.places, now());
    approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    fs::remove_dir_all(fx.store_dir()).unwrap();
    let update_record = records::sources(&fx.records())[0].commit.clone();
    assert_eq!(update_record, COMMIT_2);
    let said = approve::undo_approved(&fx.places, &no_cli(), &[], &id, now()).await.unwrap_err();
    assert_eq!(said, "already_gone");
    let current = records::current_records(&fx.records());
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].id, old, "the Update is undone: the install it replaced is current, and the name is not freed until that is taken back too");
    assert!(!fx.store_dir().exists());
}
