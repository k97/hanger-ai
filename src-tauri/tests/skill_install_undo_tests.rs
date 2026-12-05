//! Undo of an install, and Redo (plan 2026-12-01, S2.5, R6). Undo moves the installed folder aside into Hanger's backups
//! (`<data dir>/backups/skills/<uuid>/<name>`) with the skill switch's own move (`ops::switch_off_with`), so it removes the links to
//! the skill and records their text, never deletes a byte, and is not stopped by a `.DS_Store` or by the person's own edits: it
//! moves the folder as it is and says whether it had changed. Redo (`ops::switch_on`) puts the folder and its links back.
//!
//! The kill tests abort a child process (this binary run again) right after an in-process stop, which leaves the disk a kill at
//! that step leaves; the start-up pass then has to leave the skill either installed with its links or moved aside with its links
//! removed, never half. Every test installs into a throwaway home; the last one reads the real skills folder's mtime.

mod github_stub;

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use github_stub::{folder, world, World};
use serde_json::Value;
use tauri_app_lib::mcp::switch::apply::{command_receipts_dir, load_command, CommandReceipt, ReverseProgram};
use tauri_app_lib::mcp::switch::ops::ClaudeCli;
use tauri_app_lib::mcp_server::approve;
use tauri_app_lib::mcp_server::places::server_places_in;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Status};
use tauri_app_lib::skill_source::install::{install, Installed, Request};
use tauri_app_lib::skill_source::pin::PinnedFile;
use tauri_app_lib::skill_source::recover::at_start;
use tauri_app_lib::skill_source::records;
use tauri_app_lib::skill_source::undo::{backups_places, redo_install, redo_install_with, undo_install, undo_install_with, UndoError};
use tauri_app_lib::skill_switch::keep::{self, Stage};
use tauri_app_lib::skill_switch::ops::{switch_on, Seams, Step};
use tauri_app_lib::skill_switch::tree::fingerprint;
use tauri_app_lib::vendor_cli::{can_undo, redo, undo, Cli, UndoContext, VendorFailure};

static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

struct Filed {
    repo: String,
    repo_id: u64,
    commit: String,
    folder: String,
    tree_sha: String,
    staging: String,
    name: String,
    files: Vec<PinnedFile>,
    found_by: Option<String>,
}

impl Filed {
    fn of(places: &tauri_app_lib::mcp_server::places::ServerPlaces, id: &str) -> Filed {
        match proposals::load(&places.proposals, id, now()).unwrap().ask {
            Ask::InstallSkill { repo, repo_id, commit, folder, tree_sha, staging, name, files, found_by, .. } => {
                Filed { repo, repo_id, commit, folder, tree_sha, staging, name, files, found_by }
            }
            other => panic!("{other:?}"),
        }
    }
    fn request(&self) -> Request<'_> {
        Request {
            repo: &self.repo,
            repo_id: self.repo_id,
            commit: &self.commit,
            folder: &self.folder,
            tree_sha: &self.tree_sha,
            staging: &self.staging,
            name: &self.name,
            files: &self.files,
            found_by: self.found_by.as_deref(),
        }
    }
}

/// A run that filed an install, the proposal's id, and nothing yet in the store.
async fn filed() -> (World, String) {
    let mut w = world(folder()).await;
    let rid = w.search().await;
    let said: Value = serde_json::from_str(&w.install(&rid).await.text).unwrap();
    let id = said["result"]["id"].as_str().unwrap().to_string();
    (w, id)
}

/// An installed skill: the world, the proposal's id and what the installer returned.
async fn installed() -> (World, String, Installed) {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let done = install(&w.places.skills, &w.places.data_dir, &f.request(), now()).expect("installed");
    (w, id, done)
}

fn store_dir(w: &World) -> PathBuf {
    w.home.join(".agents/skills/pdf-tools")
}

fn records_dir(w: &World) -> PathBuf {
    records::records_dir(&w.places.data_dir)
}

fn backups(w: &World) -> PathBuf {
    backups_places(&w.places.skills, &w.places.data_dir).keep
}

/// `<home>/.cursor/skills/pdf-tools -> <store>/pdf-tools`: one of the places an engine links one skill from.
fn link_in(w: &World) -> PathBuf {
    let place = w.home.join(".cursor/skills");
    fs::create_dir_all(&place).unwrap();
    let link = place.join("pdf-tools");
    symlink(store_dir(w), &link).unwrap();
    link
}

fn gone(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err()
}

/// Every file under `dir` with its bytes, relative: so "nothing was deleted" is a comparison.
fn files_under(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().display().to_string(), fs::read(e.path()).unwrap()))
        .collect();
    out.sort();
    out
}

fn the_entry(w: &World) -> keep::SkillReceipt {
    let mut all = keep::list(&backups(w));
    assert_eq!(all.len(), 1, "one entry in the backups: {all:?}");
    all.remove(0)
}

// ---- Undo moves aside and deletes nothing ----------------------------------------------------------------------------------

#[tokio::test]
async fn undo_moves_the_folder_aside_and_deletes_nothing() {
    let (w, _id, done) = installed().await;
    let before = files_under(&store_dir(&w));
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("undone");
    assert!(!undone.already_gone && !undone.changed_since_install);
    assert!(gone(&store_dir(&w)), "the store no longer holds it");
    let entry = the_entry(&w);
    assert_eq!((entry.name.as_str(), entry.stage), ("pdf-tools", Stage::Kept));
    assert_eq!(files_under(&backups(&w).join(&entry.id).join("pdf-tools")), before, "every installed file is in the backups, byte for byte");
    let record = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(record.undone);
    assert_eq!(record.fingerprint, entry.fingerprint.clone().unwrap(), "unchanged, so the two fingerprints agree");
    assert!(records::sources(&records_dir(&w)).is_empty(), "no provenance for a skill that is not there");
}

#[tokio::test]
async fn undo_removes_the_links_and_redo_puts_them_back() {
    let (w, _id, done) = installed().await;
    let link = link_in(&w);
    let text = fs::read_link(&link).unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("undone");
    assert_eq!(undone.links_removed, 1);
    assert!(gone(&link), "nothing dangles: the link to the skill is removed with it");
    let redone = redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).expect("redone");
    assert_eq!(redone.links_restored, 1);
    assert_eq!(fs::read_link(&link).unwrap(), text, "the link is back, with its own text");
    assert!(store_dir(&w).join("SKILL.md").is_file());
    let record = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(!record.undone, "installed again");
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), record.fingerprint, "exactly as it was");
    assert!(keep::list(&backups(&w)).is_empty(), "the backups entry went when the folder came back");
    assert_eq!(records::sources(&records_dir(&w)).len(), 1);
}

#[tokio::test]
async fn undo_succeeds_with_a_ds_store_in_the_folder() {
    let (w, _id, done) = installed().await;
    fs::write(store_dir(&w).join(".DS_Store"), b"finder").unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("a stray .DS_Store does not stop it");
    assert!(!undone.changed_since_install, "and it is not a change: the fingerprint skips it");
    assert!(gone(&store_dir(&w)));
}

#[tokio::test]
async fn undo_succeeds_after_the_person_edited_a_file_and_says_so() {
    let (w, _id, done) = installed().await;
    fs::write(store_dir(&w).join("SKILL.md"), "my own notes\n").unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("an edit does not stop it");
    assert!(undone.changed_since_install, "the notice can say the person had changed it");
    let entry = the_entry(&w);
    assert_eq!(fs::read(backups(&w).join(&entry.id).join("pdf-tools/SKILL.md")).unwrap(), b"my own notes\n", "their version is what was kept");
}

/// Review finding 2 (ruling 2): Undo never refuses (R6), so a skill the person replaced or edited is moved aside too. The reply says so
/// and says where: a path under Hanger's data folder, with the home as `~`, never the folder's content.
#[tokio::test]
async fn undo_of_a_replaced_skill_says_it_changed_and_where_it_went() {
    let (w, _id, done) = installed().await;
    // The person deleted the installed skill and made a different one of the same name.
    fs::remove_dir_all(store_dir(&w)).unwrap();
    fs::create_dir_all(store_dir(&w)).unwrap();
    fs::write(store_dir(&w).join("SKILL.md"), "---\nname: pdf-tools\n---\nmy own, not the installed one\n").unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("it never refuses");
    assert!(undone.changed_since_install && !undone.already_gone);
    let entry = the_entry(&w);
    let backup = undone.backup.clone().expect("it says where the folder went");
    assert_eq!(backup, format!("~/Library/Application Support/com.rkarthik.hanger/backups/skills/{}/pdf-tools", entry.id));
    let real = w.home.join(backup.strip_prefix("~/").unwrap());
    assert_eq!(fs::read(real.join("SKILL.md")).unwrap(), b"---\nname: pdf-tools\n---\nmy own, not the installed one\n", "the path is where their version is");
    assert!(!serde_json::to_string(&undone).unwrap().contains("my own"), "a path, never the content");
}

#[tokio::test]
async fn an_undo_that_found_nothing_to_move_names_no_backup() {
    let (w, _id, done) = installed().await;
    fs::remove_dir_all(store_dir(&w)).unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert!(undone.already_gone && undone.backup.is_none());
}

#[tokio::test]
async fn the_vendor_undo_reply_carries_the_backup_for_the_recent_changes_notice() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    fs::write(store_dir(&w).join("SKILL.md"), "edited\n").unwrap();
    let reply = undo(&receipt, &ctx(&w)).await.unwrap();
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(json["install"]["changed_since_install"], true);
    assert!(json["install"]["backup"].as_str().unwrap().starts_with("~/Library/Application Support/com.rkarthik.hanger/backups/skills/"));
}

#[tokio::test]
async fn undo_after_chmod_plus_x_is_not_mistaken_for_unchanged() {
    let (w, _id, done) = installed().await;
    let skill = store_dir(&w).join("SKILL.md");
    fs::set_permissions(&skill, fs::Permissions::from_mode(0o755)).unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert!(undone.changed_since_install, "a mode bit is a change, though no byte moved");
}

#[tokio::test]
async fn undo_frees_the_name() {
    let (w, id, done) = installed().await;
    assert!(proposals::install_name_free(&w.places, "pdf-tools").is_err(), "taken while installed");
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert!(proposals::install_name_free(&w.places, "pdf-tools").is_ok(), "an undone skill does not block its own name");
    // So the same skill can be installed again, and it is a second, separate record.
    let f = Filed::of(&w.places, &id);
    let again = install(&w.places.skills, &w.places.data_dir, &Filed { staging: f.staging.clone(), ..f }.request(), now());
    // The staged bytes were removed by nothing (this test installs directly), so the second install reads them again.
    assert!(again.is_ok(), "{again:?}");
}

#[tokio::test]
async fn undo_of_a_folder_that_is_gone_is_marked_undone_and_shows_already_gone() {
    let (w, _id, done) = installed().await;
    fs::remove_dir_all(store_dir(&w)).unwrap();
    let undone = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("nothing to move is not a failure");
    assert!(undone.already_gone);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "the record no longer claims a skill that is not there");
    assert!(keep::list(&backups(&w)).is_empty(), "nothing was made in the backups");
    assert_eq!(undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap_err(), UndoError::NotUndoable, "and a second Undo has nothing to take back");
}

#[tokio::test]
async fn a_second_undo_and_an_unknown_record_are_not_undoable() {
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert_eq!(undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap_err(), UndoError::NotUndoable);
    for bad in ["", "../x", "not-a-uuid", "00000000-0000-4000-8000-000000000000"] {
        assert_eq!(undo_install(&w.places.skills, &w.places.data_dir, &[], bad).unwrap_err(), UndoError::NotUndoable, "{bad:?}");
    }
}

#[tokio::test]
async fn redo_is_refused_when_the_name_is_taken_and_leaves_the_backup() {
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    fs::create_dir_all(store_dir(&w)).unwrap();
    fs::write(store_dir(&w).join("SKILL.md"), "theirs\n").unwrap();
    assert_eq!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap_err(), UndoError::AlreadyThere);
    assert_eq!(fs::read(store_dir(&w).join("SKILL.md")).unwrap(), b"theirs\n");
    assert_eq!(the_entry(&w).stage, Stage::Kept, "the kept folder is still there to put back");
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone);
}

#[tokio::test]
async fn redo_of_an_install_that_was_never_undone_is_not_undoable() {
    let (w, _id, done) = installed().await;
    assert_eq!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap_err(), UndoError::NotUndoable);
}

// ---- killed in the middle of an Undo or a Redo ----------------------------------------------------------------------------------

/// The child: Undo (or Redo) in this binary again, stopped at the named step with no clean-up, and aborted at once.
#[test]
fn child_undo_then_abort() {
    let Ok(step) = std::env::var("HANGER_CHILD_STEP") else { return };
    let (home, data, record) = (std::env::var("HANGER_CHILD_HOME").unwrap(), std::env::var("HANGER_CHILD_DATA").unwrap(), std::env::var("HANGER_CHILD_RECORD").unwrap());
    let places = server_places_in(Path::new(&home), Path::new("/"), Path::new(&data));
    let seams = |stop_at| Seams { stop_at: Some(stop_at), ..Seams::default() };
    match step.as_str() {
        "after_receipt" => drop(undo_install_with(&places.skills, &places.data_dir, &[], &record, seams(Step::AfterReceipt))),
        "after_links" => drop(undo_install_with(&places.skills, &places.data_dir, &[], &record, seams(Step::AfterLinks))),
        "after_move" => drop(undo_install_with(&places.skills, &places.data_dir, &[], &record, seams(Step::AfterMove))),
        "after_restore_move" => drop(redo_install_with(&places.skills, &places.data_dir, &record, seams(Step::AfterRestoreMove))),
        // `redo_install_with` after `switch_on_with` returned and before `records::write`: the switch is whole (the folder is back, its
        // links are back, the entry is removed) and the record still says undone. Run here as the switch alone, which leaves that disk.
        "after_switch_on" => {
            let entry = records::load(&records::records_dir(&places.data_dir), &record).and_then(|r| r.moved_aside).expect("an undone record names its entry");
            drop(switch_on(&backups_places(&places.skills, &places.data_dir), &entry));
        }
        other => panic!("{other}"),
    }
    std::process::abort();
}

fn killed_at(w: &World, record: &str, step: &str) {
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_undo_then_abort", "--nocapture", "--test-threads=1"])
        .env("HANGER_CHILD_STEP", step)
        .env("HANGER_CHILD_HOME", &w.home)
        .env("HANGER_CHILD_DATA", &w.places.data_dir)
        .env("HANGER_CHILD_RECORD", record)
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(6), "the child was aborted at {step}: {status:?}");
}

#[tokio::test]
async fn a_killed_undo_at_each_switch_off_step_is_recovered() {
    // Before the move (the receipt written; the links removed): the skill is still in the store, so recovery puts it back as it was.
    for step in ["after_receipt", "after_links"] {
        let (w, _id, done) = installed().await;
        let link = link_in(&w);
        let text = fs::read_link(&link).unwrap();
        let fp = fingerprint(&store_dir(&w)).unwrap();
        killed_at(&w, &done.record_id, step);
        assert_eq!(the_entry(&w).stage, Stage::Moving, "{step}: the switch left its receipt");
        let did = at_start(&w.places.skills, &w.places.data_dir, now());
        assert_eq!(did.rolled_back, 1, "{step}");
        assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp, "{step}: installed, as it was");
        assert_eq!(fs::read_link(&link).unwrap(), text, "{step}: with its link");
        assert!(keep::list(&backups(&w)).is_empty(), "{step}: nothing half-made is left in the backups");
        assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone, "{step}: still the install's record");
        assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).rolled_back, 0, "{step}: once only");
    }
    // After the move: the skill is in the backups and its links are already gone, so recovery finishes the Undo.
    let (w, _id, done) = installed().await;
    let link = link_in(&w);
    let fp = fingerprint(&store_dir(&w)).unwrap();
    killed_at(&w, &done.record_id, "after_move");
    assert!(gone(&store_dir(&w)) && gone(&link), "the kill came after the move");
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.finished, 1);
    let entry = the_entry(&w);
    assert_eq!((entry.stage, entry.fingerprint.as_deref()), (Stage::Kept, Some(fp.as_str())), "kept, with its fingerprint recorded");
    assert!(gone(&store_dir(&w)) && gone(&link), "moved aside with its links removed, never half");
    let record = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(record.undone, "the install is undone");
    // And it can be put back.
    redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).expect("redo after a recovered Undo");
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp);
    assert_eq!(fs::read_link(&link).unwrap(), store_dir(&w).as_path().as_os_str(), "the link came back");
}

#[tokio::test]
async fn a_killed_redo_is_completed_at_start() {
    let (w, _id, done) = installed().await;
    let link = link_in(&w);
    let fp = fingerprint(&store_dir(&w)).unwrap();
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    killed_at(&w, &done.record_id, "after_restore_move");
    assert!(store_dir(&w).is_dir() && gone(&link), "the folder is back and the link is not yet");
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.finished, 1);
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp);
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link is back");
    assert!(keep::list(&backups(&w)).is_empty());
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone);
}

/// Review of S2c, finding 4: a Redo killed after the switch finished and before its record write leaves the folder back, the backups
/// entry removed and the record `undone` naming that entry. With nothing to repair it, Hanger forgets where the skill came from and the
/// gh Update exclusion lapses for it (R9). Recovery makes the record live again.
#[tokio::test]
async fn a_redo_killed_before_its_record_write_is_made_live_again_at_start() {
    let (w, _id, done) = installed().await;
    let link = link_in(&w);
    let fp = fingerprint(&store_dir(&w)).unwrap();
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    killed_at(&w, &done.record_id, "after_switch_on");
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp, "the folder is back");
    assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "and its link");
    assert!(keep::list(&backups(&w)).is_empty(), "the entry went with the move");
    let stuck = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(stuck.undone && stuck.moved_aside.is_some(), "the record still says undone, naming an entry that is gone");
    assert!(records::sources(&records_dir(&w)).is_empty() && !tauri_app_lib::skill_source::undo::is_live(&w.places.data_dir, &done.record_id));

    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.finished, 1);
    let record = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(!record.undone && record.moved_aside.is_none(), "installed again, as Redo itself would have left it");
    assert_eq!(records::sources(&records_dir(&w)).len(), 1, "provenance is back");
    assert!(tauri_app_lib::skill_source::undo::is_live(&w.places.data_dir, &done.record_id));
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0, "once only");
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).expect("and it can be taken back again");
}

/// S2d review F3: `keep::remove_entry` removes the receipt and then the entry's folder. A kill between the two leaves an empty entry
/// folder with no receipt, which is not an entry: the arm must read the Redo as finished.
#[tokio::test]
async fn a_redo_killed_inside_the_entry_removal_leaves_an_empty_folder_the_arm_reads_as_gone() {
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry_id = records::load(&records_dir(&w), &done.record_id).unwrap().moved_aside.unwrap();
    killed_at(&w, &done.record_id, "after_switch_on");
    fs::create_dir_all(backups(&w).join(&entry_id)).unwrap(); // what a kill between the receipt's removal and the folder's leaves
    assert!(keep::load(&backups(&w), &entry_id).is_none(), "no receipt: not an entry");
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 1, "the record is made live again");
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone);
}

/// The arm decides from the disk and never guesses: it needs the entry gone, a folder at the store path with the record's own
/// fingerprint, and no other install of the name that is live.
#[tokio::test]
async fn an_undone_record_is_made_live_only_when_the_folder_at_its_place_is_the_one_it_installed() {
    // (a) The normal state after an Undo: the entry is there. Nothing to repair.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "an Undo with its entry in the backups stays undone");

    // (b) The entry is gone but another skill, or the person's edit, is at the place: it is not this install's, so it is not claimed.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    fs::remove_dir_all(backups(&w).join(&entry.id)).unwrap();
    fs::create_dir_all(store_dir(&w)).unwrap();
    fs::write(store_dir(&w).join("SKILL.md"), "someone else's pdf-tools\n").unwrap();
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "a different folder at the place is left unclaimed");

    // (c) Nothing at the place: there is nothing to make live.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    fs::remove_dir_all(backups(&w).join(&entry.id)).unwrap();
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone);

    // (e) The entry is still in the backups and the person copied the same folder back by hand: the entry is the Undo's own record
    // of where it went, and while it stands the install stays undone. Only an entry that is gone says the folder was moved back.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    let copied = Command::new("cp").arg("-a").arg(backups(&w).join(&entry.id).join("pdf-tools")).arg(store_dir(&w)).status().unwrap();
    assert!(copied.success());
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "a standing entry keeps the install undone");

    // (d) The same skill was installed again since: that record is the live one, and this one is not revived beside it.
    let (w, id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    fs::remove_dir_all(backups(&w).join(&entry.id)).unwrap();
    let f = Filed::of(&w.places, &id);
    let again = install(&w.places.skills, &w.places.data_dir, &f.request(), now() + 1).expect("installed again");
    assert_ne!(again.record_id, done.record_id);
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "two live records of one name are never made");
    assert!(!records::load(&records_dir(&w), &again.record_id).unwrap().undone);
}

#[tokio::test]
async fn an_entry_the_switch_finished_but_the_record_never_heard_of_is_completed() {
    // The kill fell after the keep said "kept" and before the record was marked: the entry is Kept, the record is not undone.
    let (w, _id, done) = installed().await;
    tauri_app_lib::skill_switch::ops::switch_off(&backups_places(&w.places.skills, &w.places.data_dir), &[], "pdf-tools").unwrap();
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone);
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.finished, 1);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "the record now says what the disk says");
    assert!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).is_ok(), "and the entry is the one Redo uses");
}

#[tokio::test]
async fn a_kept_entry_older_than_the_record_is_not_attributed_to_it() {
    // An entry made before this install was recorded cannot be this install's Undo: Hanger does not guess.
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let done = install(&w.places.skills, &w.places.data_dir, &f.request(), now() + 60_000).unwrap();
    tauri_app_lib::skill_switch::ops::switch_off(&backups_places(&w.places.skills, &w.places.data_dir), &[], "pdf-tools").unwrap();
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.finished, 0);
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone);
}

#[tokio::test]
async fn two_live_records_of_one_name_are_not_chosen_between() {
    let (w, _id, done) = installed().await;
    // A second record of the same skill that is not undone: which one an entry belongs to cannot be told, so neither is marked.
    let mut other = records::load(&records_dir(&w), &done.record_id).unwrap();
    other.id = uuid::Uuid::new_v4().to_string();
    records::write(&records_dir(&w), &other).unwrap();
    // With its own receipt, so the pass for finished installs leaves it alone: it is a live install as far as Hanger can tell.
    let receipt = CommandReceipt { id: format!("cmd:{}", other.id), reverse_args: vec![format!("install:{}", other.id)], ..receipt_of(&w, &done) };
    tauri_app_lib::mcp::switch::apply::record_command(&command_receipts_dir(&w.places.data_dir), &receipt).unwrap();
    tauri_app_lib::skill_switch::ops::switch_off(&backups_places(&w.places.skills, &w.places.data_dir), &[], "pdf-tools").unwrap();
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 0);
    assert!(records::list(&records_dir(&w)).iter().all(|r| !r.undone));
}

#[tokio::test]
async fn a_redo_killed_before_the_folder_moved_is_rolled_back_to_kept() {
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    // `Restoring` is written before the move back: a kill there leaves the folder in the entry.
    let entry = the_entry(&w);
    keep::update(&backups(&w), &keep::SkillReceipt { stage: Stage::Restoring, ..entry.clone() }).unwrap();
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.rolled_back, 1);
    assert_eq!(the_entry(&w), entry, "Kept again, as it was");
    assert!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).is_ok());
}

#[tokio::test]
async fn recovery_removes_a_stray_receipt_temp_file_and_leaves_a_kept_entry_alone() {
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    let tmp = backups(&w).join(&entry.id).join("receipt.json.tmp");
    fs::write(&tmp, b"{ half").unwrap();
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert!(!tmp.exists(), "a half-written receipt is never read and is removed");
    assert_eq!((did.rolled_back, did.finished), (0, 0));
    assert_eq!(the_entry(&w), entry, "the entry itself is as it was");
}

// ---- the receipt program, the app's Undo and Recent changes --------------------------------------------------------------------

fn ctx(w: &World) -> UndoContext {
    UndoContext {
        gh: Cli { program: None, path_env: String::new() },
        claude: Cli { program: None, path_env: String::new() },
        places: w.places.skills.clone(),
        projects: vec![],
        receipts: command_receipts_dir(&w.places.data_dir),
    }
}

fn receipt_of(w: &World, done: &Installed) -> CommandReceipt {
    load_command(&command_receipts_dir(&w.places.data_dir), done.receipt_id.as_deref().unwrap()).expect("the install wrote a receipt")
}

#[tokio::test]
async fn the_install_receipt_is_undone_by_the_vendor_undo_and_reports_what_it_found() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    assert!(can_undo(&receipt));
    fs::write(store_dir(&w).join("SKILL.md"), "edited\n").unwrap();
    let reply = undo(&receipt, &ctx(&w)).await.expect("undone");
    assert!(gone(&store_dir(&w)));
    let found = reply.install.expect("an install's reply says what the Undo found");
    assert!(found.changed_since_install && !found.already_gone);
    assert_eq!(undo(&receipt, &ctx(&w)).await.unwrap_err(), VendorFailure::NotUndoable, "once");
}

#[tokio::test]
async fn an_install_receipt_with_a_reverse_that_is_not_one_install_key_is_refused() {
    let (w, _id, done) = installed().await;
    let good = receipt_of(&w, &done);
    for args in [vec![], vec!["install:../x".to_string()], vec!["install:not-a-uuid".to_string()], vec![good.reverse_args[0].clone(), "extra".into()], vec!["skill:pdf-tools".into()]] {
        let receipt = CommandReceipt { reverse_args: args.clone(), ..good.clone() };
        assert!(!can_undo(&receipt), "{args:?}");
        let refused = undo(&receipt, &ctx(&w)).await.unwrap_err();
        assert!(matches!(refused, VendorFailure::RefusedValue | VendorFailure::NotUndoable), "{args:?}: {refused:?}");
    }
    assert!(store_dir(&w).is_dir(), "nothing was moved");
    assert_eq!(good.program, ReverseProgram::SkillInstall);
}

#[tokio::test]
async fn undo_of_an_old_gh_install_receipt_still_switches_off_into_the_keep() {
    // An install made by `gh skill install` before the Agent could install: its receipt is a SkillSwitch with `skill:<name>`.
    let tmp = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let data = tmp.path().join("data");
    let places = server_places_in(&home, Path::new("/"), &data);
    fs::create_dir_all(home.join(".agents/skills/pdf")).unwrap();
    fs::write(home.join(".agents/skills/pdf/SKILL.md"), "x\n").unwrap();
    let receipt = CommandReceipt {
        id: format!("cmd:{}", uuid::Uuid::new_v4()),
        at_ms: now(),
        what: "gh skill · install · pdf".into(),
        program: ReverseProgram::SkillSwitch,
        reverse_args: vec!["skill:pdf".into()],
        reverse_stdin_stash: None,
    };
    let ctx = UndoContext {
        gh: Cli { program: None, path_env: String::new() },
        claude: Cli { program: None, path_env: String::new() },
        places: places.skills.clone(),
        projects: vec![],
        receipts: command_receipts_dir(&data),
    };
    assert!(can_undo(&receipt));
    let reply = undo(&receipt, &ctx).await.unwrap();
    assert!(reply.receipt_id.unwrap().starts_with("kept:"), "it went into the real keep, not the backups");
    assert!(!home.join(".agents/skills/pdf").exists());
    assert_eq!(tauri_app_lib::skill_switch::keep::list(&places.skills.keep).len(), 1);
    assert!(reply.install.is_none());
}

#[tokio::test]
async fn the_apps_own_undo_of_an_approved_install_moves_it_aside() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert!(!approve::pending(&w.places, now()).proposals.is_empty());
    let applied = approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    assert!(matches!(applied.status, Status::Applied { receipt_id: Some(_), .. }));
    let undone = approve::undo_approved(&w.places, &no_cli(), &[], &id, now()).await.expect("undone");
    assert!(matches!(undone.status, Status::Undone { .. }), "{:?}", undone.status);
    assert!(gone(&store_dir(&w)));
    assert_eq!(the_entry(&w).name, "pdf-tools");
    assert_eq!(approve::undo_approved(&w.places, &no_cli(), &[], &id, now()).await.unwrap_err(), "not_undoable", "it reads Undone now");
}

#[tokio::test]
async fn an_approved_propose_undo_takes_an_install_back_the_same_way() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert!(!approve::pending(&w.places, now()).proposals.is_empty());
    approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    let asked = proposals::propose_undo(&w.places, &id, None, now()).expect("an applied install can be asked back");
    assert!(!approve::pending(&w.places, now()).proposals.is_empty());
    approve::decide(&w.places, &no_cli(), &[], &asked.result.id, true, &now).await.expect("the Undo approved");
    assert!(gone(&store_dir(&w)));
    assert!(matches!(proposals::load(&w.places.proposals, &id, now()).unwrap().status, Status::Undone { .. }));
}

#[tokio::test]
async fn an_install_proposal_cannot_be_taken_back_through_a_record_of_another_skill() {
    let _one = ONE_AT_A_TIME.lock().await;
    let (w, id) = filed().await;
    assert!(!approve::pending(&w.places, now()).proposals.is_empty());
    approve::decide(&w.places, &no_cli(), &[], &id, true, &now).await.expect("approved");
    // A saved proposal that names another skill but carries this install's receipt: the Undo must not move a skill that is not
    // this proposal's. (A receipt with no record at all is refused earlier, and proves nothing about the name.)
    let mut saved = proposals::load(&w.places.proposals, &id, now()).unwrap();
    let Ask::InstallSkill { name, .. } = &mut saved.ask else { panic!() };
    *name = "some-other-skill".into();
    proposals::save(&w.places.proposals, &saved).unwrap();
    assert_eq!(approve::undo_approved(&w.places, &no_cli(), &[], &id, now()).await.unwrap_err(), "not_undoable");
    assert!(store_dir(&w).is_dir());
}

#[tokio::test]
async fn a_recent_changes_row_for_the_install_is_undoable_until_it_is_undone() {
    let (w, _id, done) = installed().await;
    let row = |w: &World| {
        let all = tauri_app_lib::recent::list(&w.places.switch, &w.places.skills);
        let mut rows: Vec<_> = all.changes.into_iter().filter(|c| c.verb.as_deref() == Some("install")).collect();
        assert_eq!(rows.len(), 1, "one row for the install");
        rows.remove(0)
    };
    let before = row(&w);
    assert_eq!(before.name.as_deref(), Some("pdf-tools"));
    assert_eq!(before.id, done.receipt_id.clone().unwrap());
    assert!(before.undoable, "the row offers Undo");
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert!(!row(&w).undoable, "and no longer once it is undone: a retry could not succeed");
}

// ---- Redo from a Recent changes row (S2d) -----------------------------------------------------------------------------------

#[tokio::test]
async fn the_install_receipt_is_redone_by_the_vendor_redo_and_the_link_comes_back() {
    let (w, _id, done) = installed().await;
    let link = link_in(&w);
    let receipt = receipt_of(&w, &done);
    undo(&receipt, &ctx(&w)).await.expect("undone");
    assert!(gone(&link) && gone(&store_dir(&w)));
    let redone = redo(&receipt, &w.places.skills, &w.places.data_dir).await.expect("redone");
    assert_eq!((redone.links_restored, redone.links_not_restored), (1, 0));
    assert!(store_dir(&w).join("SKILL.md").is_file() && fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone, "installed again");
    assert_eq!(redo(&receipt, &w.places.skills, &w.places.data_dir).await.unwrap_err(), UndoError::NotUndoable, "once: there is nothing set aside now");
    undo(&receipt, &ctx(&w)).await.expect("and it can be taken back again");
}

#[tokio::test]
async fn redo_takes_only_an_install_receipt_with_one_install_key() {
    let (w, _id, done) = installed().await;
    let good = receipt_of(&w, &done);
    undo(&good, &ctx(&w)).await.unwrap();
    for bad in [
        CommandReceipt { reverse_args: vec![], ..good.clone() },
        CommandReceipt { reverse_args: vec!["install:../x".into()], ..good.clone() },
        CommandReceipt { reverse_args: vec![good.reverse_args[0].clone(), "extra".into()], ..good.clone() },
        CommandReceipt { program: ReverseProgram::SkillSwitch, reverse_args: vec!["skill:pdf-tools".into()], ..good.clone() },
        // The right key under another program: the program decides what a receipt is, not the shape of its key.
        CommandReceipt { program: ReverseProgram::SkillSwitch, ..good.clone() },
    ] {
        assert_eq!(redo(&bad, &w.places.skills, &w.places.data_dir).await.unwrap_err(), UndoError::NotUndoable, "{bad:?}");
    }
    assert!(gone(&store_dir(&w)), "none of them moved anything");
}

#[tokio::test]
async fn a_redo_whose_record_write_fails_says_not_recorded_and_the_skill_is_back() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    undo(&receipt, &ctx(&w)).await.unwrap();
    // The switch needs the backups and the store; the record write needs the records folder, so only it fails.
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o500)).unwrap();
    let failed = redo(&receipt, &w.places.skills, &w.places.data_dir).await;
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(failed.unwrap_err(), UndoError::NotRecorded);
    assert_eq!(UndoError::NotRecorded.code(), "not_recorded");
    assert!(store_dir(&w).join("SKILL.md").is_file(), "the skill is back: the line must not say nothing changed");
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone, "and the record still says undone");
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 1, "which the next start repairs");
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone);
}

#[tokio::test]
async fn a_redo_of_an_edited_skill_whose_record_write_fails_still_recovers_at_start() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    fs::write(store_dir(&w).join("SKILL.md"), "---\nname: pdf-tools\n---\nuser edit before undo\n").unwrap();
    undo(&receipt, &ctx(&w)).await.unwrap();
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o500)).unwrap();
    let failed = redo(&receipt, &w.places.skills, &w.places.data_dir).await;
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(failed.unwrap_err(), UndoError::NotRecorded);
    assert!(records::load(&records_dir(&w), &done.record_id).unwrap().undone);
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 1);
    let after = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(!after.undone);
    assert_eq!(after.moved_aside, None);
    assert_eq!(after.moved_fingerprint, None);
}

#[tokio::test]
async fn an_edited_skill_undo_killed_after_move_records_moved_fingerprint_and_recovers_later_redo() {
    let (w, _id, done) = installed().await;
    fs::write(store_dir(&w).join("SKILL.md"), "---\nname: pdf-tools\n---\nedited before killed undo\n").unwrap();
    let edited_fp = fingerprint(&store_dir(&w)).unwrap();
    killed_at(&w, &done.record_id, "after_move");
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 1);
    let undone = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert_eq!(undone.moved_fingerprint.as_deref(), Some(edited_fp.as_str()));

    let receipt = receipt_of(&w, &done);
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o500)).unwrap();
    let failed = redo(&receipt, &w.places.skills, &w.places.data_dir).await;
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(failed.unwrap_err(), UndoError::NotRecorded);
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 1);
    let after = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(!after.undone);
    assert_eq!(after.moved_aside, None);
    assert_eq!(after.moved_fingerprint, None);
}

#[tokio::test]
async fn a_recent_changes_row_is_redoable_exactly_between_an_undo_and_its_redo() {
    let (w, _id, done) = installed().await;
    let row = |w: &World| {
        let all = tauri_app_lib::recent::list(&w.places.switch, &w.places.skills);
        all.changes.into_iter().find(|c| c.verb.as_deref() == Some("install")).expect("the install's row")
    };
    let before = row(&w);
    assert!(before.undoable && !before.redoable, "installed: Undo, no Redo");
    assert!(serde_json::to_value(&before).unwrap().get("redoable").is_none(), "an absent flag, not a false one");
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let aside = row(&w);
    assert!(!aside.undoable && aside.redoable, "moved aside: Redo, no Undo");
    assert_eq!(serde_json::to_value(&aside).unwrap()["redoable"], true);
    // A Redo that was killed part-way leaves its entry Restoring: the start-up pass finishes it, so the row offers nothing yet.
    let entry = the_entry(&w);
    keep::update(&backups(&w), &keep::SkillReceipt { stage: Stage::Restoring, ..entry.clone() }).unwrap();
    assert!(!row(&w).redoable, "only a kept entry is there to put back");
    keep::update(&backups(&w), &entry).unwrap();
    redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap();
    let back = row(&w);
    assert!(back.undoable && !back.redoable, "put back: Undo again, no Redo");
}

#[tokio::test]
async fn a_row_is_not_redoable_when_there_is_nothing_set_aside_to_put_back() {
    // An Undo that found nothing to move set nothing aside.
    let (w, _id, done) = installed().await;
    fs::remove_dir_all(store_dir(&w)).unwrap();
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let row = |w: &World| tauri_app_lib::recent::list(&w.places.switch, &w.places.skills).changes.into_iter().find(|c| c.verb.as_deref() == Some("install")).unwrap();
    assert!(!row(&w).redoable, "already gone: no entry");
    // And one whose set-aside folder the person has since removed.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    fs::remove_dir_all(backups(&w).join(&entry.id)).unwrap();
    assert!(!row(&w).redoable, "the backup is gone: the button would only fail");
}

/// S2d review F1: an Undo whose record write fails after the folder moved. The folder IS out of the store, so the row must not say
/// "Nothing was changed": the code is `not_recorded`, as Redo's is for the same shape. The next start completes the record.
#[tokio::test]
async fn an_undo_whose_record_write_fails_after_the_move_says_not_recorded_and_the_skill_is_out() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o500)).unwrap();
    let failed = undo(&receipt, &ctx(&w)).await;
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(failed.unwrap_err().code(), "not_recorded", "not not_undoable, whose row line says nothing changed");
    assert!(gone(&store_dir(&w)), "the folder was moved aside");
    assert_eq!(the_entry(&w).stage, Stage::Kept);
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone, "and the record still says installed");
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).finished, 1, "which the next start completes");
    assert!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).is_ok(), "so it can be put back");
}

#[tokio::test]
async fn an_undo_that_found_nothing_to_move_and_could_not_write_the_record_is_still_write_failed() {
    // Nothing moved here, so "not recorded" would be a claim about a move that did not happen.
    let (w, _id, done) = installed().await;
    fs::remove_dir_all(store_dir(&w)).unwrap();
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o500)).unwrap();
    let failed = undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id);
    fs::set_permissions(records_dir(&w), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(failed.unwrap_err(), UndoError::WriteFailed);
}

/// S2d review F5. Two Redos, or two Undos, of one install started together: exactly one wins, the other finds nothing to do, and the
/// backup is never lost. (The move itself is also serialised by the skill switch's own lock; the vendor write lock is pinned by
/// `redo_waits_for_the_vendor_write_lock` in `vendor_cli`.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_redos_of_one_install_at_once_have_one_winner_and_lose_nothing() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    let fp = fingerprint(&store_dir(&w)).unwrap();
    undo(&receipt, &ctx(&w)).await.unwrap();
    let (a, b) = tokio::join!(
        tokio::spawn({ let (r, p, d) = (receipt.clone(), w.places.skills.clone(), w.places.data_dir.clone()); async move { redo(&r, &p, &d).await } }),
        tokio::spawn({ let (r, p, d) = (receipt.clone(), w.places.skills.clone(), w.places.data_dir.clone()); async move { redo(&r, &p, &d).await } }),
    );
    let results = [a.unwrap(), b.unwrap()];
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1, "exactly one Redo wins: {results:?}");
    assert!(results.iter().any(|r| *r == Err(UndoError::NotUndoable)), "the other finds nothing set aside: {results:?}");
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp, "the skill is back, whole");
    assert!(keep::list(&backups(&w)).is_empty());
    assert!(!records::load(&records_dir(&w), &done.record_id).unwrap().undone);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_undos_of_one_install_at_once_have_one_winner_and_the_backup_keeps_its_bytes() {
    let (w, _id, done) = installed().await;
    let receipt = receipt_of(&w, &done);
    let before = files_under(&store_dir(&w));
    let (a, b) = tokio::join!(
        tokio::spawn({ let (r, c) = (receipt.clone(), ctx(&w)); async move { undo(&r, &c).await } }),
        tokio::spawn({ let (r, c) = (receipt.clone(), ctx(&w)); async move { undo(&r, &c).await } }),
    );
    let results = [a.unwrap(), b.unwrap()];
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1, "exactly one Undo wins: {results:?}");
    let entry = the_entry(&w);
    assert_eq!(entry.stage, Stage::Kept);
    assert_eq!(files_under(&backups(&w).join(&entry.id).join("pdf-tools")), before, "the backup holds every file, byte for byte");
    assert_eq!(records::load(&records_dir(&w), &done.record_id).unwrap().moved_aside.as_deref(), Some(entry.id.as_str()), "and the record names it");
}

/// S2d review M3 (stayed green): `redo_install_with` and `is_redoable` each filter on `undone`, but a live record has no
/// `moved_aside`, so nothing pinned the filters. A live record that names a kept entry is a state two records or a hand edit can
/// make; Redo must not treat it as set aside, and its row must not offer Redo.
#[tokio::test]
async fn a_live_record_that_names_a_kept_entry_is_neither_redone_nor_redoable() {
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let mut record = records::load(&records_dir(&w), &done.record_id).unwrap();
    assert!(record.undone && record.moved_aside.is_some());
    record.undone = false;
    records::write(&records_dir(&w), &record).unwrap();
    assert_eq!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap_err(), UndoError::NotUndoable);
    assert!(gone(&store_dir(&w)), "nothing was moved back");
    assert_eq!(the_entry(&w).stage, Stage::Kept, "and the entry is as it was");
    assert!(!tauri_app_lib::skill_source::undo::is_redoable(&w.places.data_dir, &done.record_id));
}

/// S2d review F7: a Redo that can never work stops being offered. A kept folder the person edited is refused (`changed_since_kept`)
/// and a kept folder that is gone is `not_undoable`; the row read again after the refusal must not draw the button that just failed.
/// `already_there` is not on this list: the person can clear the place and try again, so the button stays.
#[tokio::test]
async fn a_row_is_not_redoable_when_its_kept_folder_was_edited_or_is_gone() {
    let row = |w: &World| tauri_app_lib::recent::list(&w.places.switch, &w.places.skills).changes.into_iter().find(|c| c.verb.as_deref() == Some("install")).unwrap();
    // Edited in the backups: Redo refuses it, so the row stops offering it.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    assert!(row(&w).redoable, "offered while the kept folder is as it was");
    let entry = the_entry(&w);
    fs::write(backups(&w).join(&entry.id).join("pdf-tools/SKILL.md"), "edited in the backups\n").unwrap();
    assert_eq!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap_err(), UndoError::ChangedSinceKept);
    assert!(!row(&w).redoable, "a Redo that is refused for good is not offered");
    // The kept folder deleted by hand with its receipt left behind.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    fs::remove_dir_all(backups(&w).join(&entry.id).join("pdf-tools")).unwrap();
    assert_eq!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap_err(), UndoError::NotUndoable);
    assert!(!row(&w).redoable);
    // A receipt with no fingerprint recorded cannot be compared, so only the folder's presence is read (as `switch_on` reads it).
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    let entry = the_entry(&w);
    keep::update(&backups(&w), &keep::SkillReceipt { fingerprint: None, ..entry.clone() }).unwrap();
    assert!(row(&w).redoable, "present, nothing to compare");
    fs::remove_dir_all(backups(&w).join(&entry.id).join("pdf-tools")).unwrap();
    assert!(!row(&w).redoable, "gone");
    // And a refusal that can be cleared keeps the button: something is at the place.
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    fs::create_dir_all(store_dir(&w)).unwrap();
    assert_eq!(redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap_err(), UndoError::AlreadyThere);
    assert!(row(&w).redoable, "the person can clear the place and try again");
}

// ---- the real machine is not touched -----------------------------------------------------------------------------------------

#[tokio::test]
async fn nothing_here_touches_the_real_skills_folder() {
    let real = std::env::var_os("HOME").map(PathBuf::from).unwrap().join(".agents/skills");
    let before = fs::metadata(&real).and_then(|m| m.modified()).ok();
    let (w, _id, done) = installed().await;
    undo_install(&w.places.skills, &w.places.data_dir, &[], &done.record_id).unwrap();
    redo_install(&w.places.skills, &w.places.data_dir, &done.record_id).unwrap();
    assert_ne!(w.home, std::env::var_os("HOME").map(PathBuf::from).unwrap());
    assert!(!backups(&w).starts_with(std::env::var_os("HOME").map(PathBuf::from).unwrap().join("Library")), "the backups are the throwaway data dir's");
    assert_eq!(fs::metadata(&real).and_then(|m| m.modified()).ok(), before, "the real ~/.agents/skills moved");
}
