//! The card of an Update (plan 2026-12-01, S2b.5, 4.4 "Update"): every file marked new, changed, removed or unchanged against the
//! install record, a flag that this replaces the person's copy, and a warning when the folder in the store is no longer what the
//! record installed. Built from the staged folder and the disk, with no network; and approved only as it was shown.
//! The preview cache is process-wide and every decision clears it, so these run one at a time.

mod swap_support;

use std::fs;

use swap_support::*;
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve::{self, ChangeStatus, Change, FileChange, InstallFlag, Preview, PreviewTarget};
use tauri_app_lib::mcp_server::proposals::{self, Ask};
use tauri_app_lib::skill_source::records;

static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

/// An Update of the first install, filed for `staged`: its proposal id.
fn file(fx: &Fx, old: &str, staged: &Staged) -> String {
    let ask = Ask::InstallSkill {
        repo: REPO.into(),
        repo_id: 1234,
        commit: staged.commit.clone(),
        folder: FOLDER.into(),
        tree_sha: staged.tree_sha.clone(),
        staging: staged.staging.clone(),
        name: NAME.into(),
        files: staged.files.clone(),
        found_by: Some("pdf".into()),
        update_of: Some(old.to_string()),
    };
    proposals::propose_update(&fx.places, ask, now()).expect("filed").result.id
}

fn card(fx: &Fx) -> Preview {
    approve::invalidate_previews();
    approve::pending(&fx.places, now()).proposals.into_iter().find(|p| matches!(p.target, PreviewTarget::SkillInstall { .. })).expect("a card")
}

fn update_flag(card: &Preview) -> (Vec<FileChange>, bool) {
    let Change::InstallSkill { flags, .. } = &card.change else { panic!("{:?}", card.change) };
    let found: Vec<_> = flags.iter().filter_map(|f| if let InstallFlag::Update { changes, local_changes } = f { Some((changes.clone(), *local_changes)) } else { None }).collect();
    assert_eq!(found.len(), 1, "one Update flag: {flags:?}");
    found.into_iter().next().unwrap()
}

fn status_of(changes: &[FileChange], path: &str) -> ChangeStatus {
    changes.iter().find(|c| c.path == path).unwrap_or_else(|| panic!("{path} is not on the card: {changes:?}")).status
}

#[tokio::test]
async fn each_file_is_marked_new_changed_removed_or_unchanged_against_the_record() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    // The install: four files. The Update: `SKILL.md` changed, `scripts/run.sh` kept with another mode, `same.md` as it was,
    // `notes.md` new, and `old.md` (in the install only) gone.
    let staged_old = fx.stage(COMMIT_1, &[("SKILL.md", SKILL_V1.as_bytes(), "100644"), ("scripts/run.sh", SCRIPT, "100755"), ("old.md", b"old\n", "100644"), ("same.md", b"same\n", "100644")]);
    let a2 = tauri_app_lib::skill_source::install::install(&fx.places.skills, &fx.data, &staged_old.request(), now()).unwrap();
    let next = fx.stage(
        COMMIT_2,
        &[("SKILL.md", SKILL_V2.as_bytes(), "100644"), ("scripts/run.sh", SCRIPT, "100644"), ("same.md", b"same\n", "100644"), ("notes.md", b"new\n", "100644")],
    );
    file(&fx, &a2.record_id, &next);
    let (changes, _) = update_flag(&card(&fx));
    assert_eq!(status_of(&changes, "SKILL.md"), ChangeStatus::Changed);
    assert_eq!(status_of(&changes, "scripts/run.sh"), ChangeStatus::Changed, "a mode bit is a change");
    assert_eq!(status_of(&changes, "same.md"), ChangeStatus::Unchanged);
    assert_eq!(status_of(&changes, "notes.md"), ChangeStatus::New);
    assert_eq!(status_of(&changes, "old.md"), ChangeStatus::Removed, "a file the record has and the new folder lacks");
    assert_eq!(changes.len(), 5, "every file of both, once: {changes:?}");
}

#[tokio::test]
async fn local_changes_are_flagged() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    file(&fx, &a.record_id, &fx.stage_v2());
    assert!(!update_flag(&card(&fx)).1, "as installed: nothing to warn about");
    fs::write(fx.store_dir().join(".DS_Store"), b"finder").unwrap();
    assert!(!update_flag(&card(&fx)).1, "a .DS_Store is not a change");
    fs::write(fx.store_dir().join("SKILL.md"), b"my own words\n").unwrap();
    assert!(update_flag(&card(&fx)).1, "the person's edit is flagged");
}

#[tokio::test]
async fn an_edit_between_the_card_and_the_approval_is_changed_since_read() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let id = file(&fx, &a.record_id, &fx.stage_v2());
    card(&fx);
    fs::write(fx.store_dir().join("SKILL.md"), b"edited after the card was shown\n").unwrap();
    let edited = tree_of(&fx.store_dir());
    assert_eq!(approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.unwrap_err(), "changed_since_read");
    assert_eq!(tree_of(&fx.store_dir()), edited, "nothing was replaced on a card that no longer told the truth");
}

#[tokio::test]
async fn an_update_card_does_not_say_the_name_is_taken_by_the_skill_it_updates() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    // The skill is in the inventory, as a scan of the store would have put it there: that is what "taken" asks.
    let store = tauri_app_lib::preferences::PreferencesStore::new(&fx.places.db_path).unwrap();
    let root = store.upsert_root("engine_global", fx.home.join(".agents").to_str().unwrap(), None, ".agents", 1).unwrap();
    store.upsert_asset(root, None, "skill", "global", NAME, fx.store_dir().to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
    file(&fx, &a.record_id, &fx.stage_v2());
    let Change::InstallSkill { flags, .. } = card(&fx).change else { panic!() };
    assert!(!flags.iter().any(|f| matches!(f, InstallFlag::NameTaken { .. } | InstallFlag::NameDiffers { .. })), "{flags:?}");
}

#[tokio::test]
async fn a_path_the_record_holds_is_cleaned_before_it_is_shown() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    // A record is Hanger's own file, but what it names came from a repository: a right-to-left override must not reach the screen.
    let mut record = records::load(&fx.records(), &a.record_id).unwrap();
    record.files.push(records::RecordFile { path: "evil\u{202e}gnp.md".into(), blob_sha: "0".repeat(40), size: 1, mode: "100644".into() });
    records::write(&fx.records(), &record).unwrap();
    file(&fx, &a.record_id, &fx.stage_v2());
    let (changes, _) = update_flag(&card(&fx));
    assert!(changes.iter().all(|c| !c.path.contains('\u{202e}')), "{changes:?}");
    assert!(changes.iter().any(|c| c.path == "evilgnp.md" && c.status == ChangeStatus::Removed), "{changes:?}");
}

#[tokio::test]
async fn an_update_of_an_install_that_is_no_longer_current_has_no_card_to_approve() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    file(&fx, &a.record_id, &fx.stage_v2());
    tauri_app_lib::skill_source::undo::undo_install(&fx.places.skills, &fx.data, &[], &a.record_id).unwrap();
    let shown = card(&fx);
    assert!(matches!(&shown.change, Change::Unavailable { code } if code == "not_undoable"), "{:?}", shown.change);
}

#[tokio::test]
async fn an_install_card_has_no_update_flag() {
    let _one = ONE_AT_A_TIME.lock().await;
    // The Agent's install of a new name keeps the card it had.
    let fx = Fx::new();
    let staged = fx.stage_v1();
    let ask = Ask::InstallSkill {
        repo: REPO.into(),
        repo_id: 1234,
        commit: staged.commit.clone(),
        folder: FOLDER.into(),
        tree_sha: staged.tree_sha.clone(),
        staging: staged.staging.clone(),
        name: NAME.into(),
        files: staged.files.clone(),
        found_by: None,
        update_of: None,
    };
    proposals::propose_install(&fx.places, ask, Some(proposals::AGENT_ASKER), now()).unwrap();
    let Change::InstallSkill { flags, .. } = card(&fx).change else { panic!() };
    assert!(!flags.iter().any(|f| matches!(f, InstallFlag::Update { .. })), "{flags:?}");
}

#[tokio::test]
async fn a_skill_switched_off_since_the_update_was_filed_has_no_update_to_approve() {
    let _one = ONE_AT_A_TIME.lock().await;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let id = file(&fx, &a.record_id, &fx.stage_v2());
    tauri_app_lib::skill_switch::ops::switch_off(&fx.places.skills, &[], NAME).unwrap();
    let shown = card(&fx);
    assert!(matches!(&shown.change, Change::Unavailable { code } if code == "not_in_store"), "{:?}", shown.change);
    assert_eq!(approve::decide(&fx.places, &no_cli(), &[], &id, true, &now).await.unwrap_err(), "not_in_store");
    assert!(!fx.store_dir().exists(), "nothing was put where the skill was switched off");
}
