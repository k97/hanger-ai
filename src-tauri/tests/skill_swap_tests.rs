//! The swap an approved Update makes, and the Undo that reverses it (plan 2026-12-01, S2b.3, R7, 4.4 "Backup" and "Undo"). The old
//! folder moves into a backup beside a journal (the journal written and synced before the first rename), the new one lands, and the
//! install record and receipt follow. Undo of an Update puts the old folder back exactly and moves the new one aside, deleting
//! nothing. Every folder here is made in a throwaway home by the installer itself, from bytes staged by hand: no network.

mod swap_support;

use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use swap_support::*;
use tauri_app_lib::mcp::switch::apply::{command_receipts_dir, load_command};
use tauri_app_lib::skill_source::install::receipt_id_of;
use tauri_app_lib::skill_source::records;
use tauri_app_lib::skill_source::swap::{self, update, update_with, Seams, Step, SwapError};
use tauri_app_lib::skill_source::undo::{backups_root, undo_install, UndoError};
use tauri_app_lib::skill_switch::tree::fingerprint;

fn updated(fx: &Fx, old: &str) -> (Staged, tauri_app_lib::skill_source::install::Installed) {
    let v2 = fx.stage_v2();
    let done = update(&fx.places.skills, &fx.data, old, &v2.request(), now()).expect("the update lands");
    (v2, done)
}

/// The one swap folder under the backups: where the journal and the folder set aside are.
fn swap_dirs(fx: &Fx) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(backups_root(&fx.data)).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.join("journal.json").exists()).collect()).unwrap_or_default();
    dirs.sort();
    dirs
}

fn journal_of(dir: &Path) -> swap::Journal {
    swap::read_journal(dir).unwrap_or_else(|| panic!("no journal in {}", dir.display()))
}

#[test]
fn the_journal_is_written_and_synced_before_the_first_rename() {
    // What this can see: the journal is whole, 0600 and alone in its folder at the moment before the first rename, and the store is
    // untouched. It cannot see an fsync (nothing in a test can); `skill_swap_seam_tests` pins by text that the journal write calls
    // `sync_all` on the file before it renames and syncs the folder after, and the plan lists durability as unproven.
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let old_fp = fingerprint(&fx.store_dir()).unwrap();
    let seen: Mutex<Option<(swap::Journal, u32, Vec<String>, Vec<(String, Vec<u8>, u32)>)>> = Mutex::new(None);
    let look = |dir: &Path| {
        let names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let mode = fs::metadata(dir.join("journal.json")).unwrap().permissions().mode() & 0o777;
        *seen.lock().unwrap() = Some((journal_of(dir), mode, names, tree_of(&fx.store_dir())));
    };
    let v2 = fx.stage_v2();
    update_with(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now(), &Seams { before_first_rename: &look, ..Seams::default() }).expect("the update lands");

    let (journal, mode, names, store_then) = seen.lock().unwrap().take().expect("the seam ran before the first rename");
    assert_eq!(journal.step, Step::Planned);
    assert_eq!(mode, 0o600, "the journal is Hanger's own");
    assert_eq!(names, ["journal.json"], "whole, with no temp file beside it");
    assert_eq!(store_then, before, "nothing had moved when the journal was whole");
    assert_eq!(journal.old_fp, old_fp, "the old folder's fingerprint as it was on disk");
    assert_eq!(journal.name, NAME);
    assert_eq!(journal.store, fx.store_dir().to_string_lossy());
    assert!(journal.backup.starts_with(&*backups_root(&fx.data).to_string_lossy()), "{}", journal.backup);
}

#[test]
fn the_old_folder_is_moved_into_the_backup_before_the_new_one_lands() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let seen: Mutex<Option<(bool, Vec<(String, Vec<u8>, u32)>, swap::Step)>> = Mutex::new(None);
    let look = |store: &Path, _incoming: &Path| {
        let dir = swap_dirs(&fx).pop().expect("a swap folder");
        let journal = journal_of(&dir);
        *seen.lock().unwrap() = Some((store.exists(), tree_of(&dir.join(NAME)), journal.step));
    };
    let v2 = fx.stage_v2();
    update_with(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now(), &Seams { before_second_rename: &look, ..Seams::default() }).expect("lands");
    let (store_there, backup_then, step) = seen.lock().unwrap().take().expect("the seam ran between the two renames");
    assert!(!store_there, "between the renames the store path is empty");
    assert_eq!(backup_then, before, "the old folder is whole in the backup first");
    assert_eq!(step, Step::OldAside, "and the journal says so");
    // And after: the new folder is in the store and the old one is still where it was put.
    assert_eq!(fs::read_to_string(fx.store_dir().join("SKILL.md")).unwrap(), SKILL_V2);
    assert_eq!(tree_of(&swap_dirs(&fx)[0].join(NAME)), before);
    assert_eq!(journal_of(&swap_dirs(&fx)[0]).step, Step::Done);
}

#[test]
fn a_failed_second_rename_puts_the_old_folder_back() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let v2 = fx.stage_v2();
    // The new folder cannot land: its copy is gone between the two renames.
    let remove_incoming = |_store: &Path, incoming: &Path| fs::remove_dir_all(incoming).unwrap();
    let failed = update_with(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now(), &Seams { before_second_rename: &remove_incoming, ..Seams::default() });
    assert_eq!(failed.unwrap_err(), SwapError::WriteFailed);
    assert_eq!(tree_of(&fx.store_dir()), before, "the old skill is back, byte for byte and mode for mode");
    let dirs = swap_dirs(&fx);
    assert_eq!(journal_of(&dirs[0]).step, Step::Done, "rolled back and closed");
    assert!(!dirs[0].join(NAME).exists(), "the backup is empty: the old folder went home");
    assert_eq!(records::sources(&fx.records())[0].commit, COMMIT_1, "no record of an update that did not happen");
    assert!(records::list(&fx.records()).len() == 1);
}

#[test]
fn a_name_taken_during_the_swap_is_never_overwritten_and_the_old_folder_is_kept() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let v2 = fx.stage_v2();
    // Something else takes the store path between the renames.
    let take = |store: &Path, _incoming: &Path| {
        fs::create_dir(store).unwrap();
        fs::write(store.join("theirs.md"), b"not Hanger's").unwrap();
    };
    let failed = update_with(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now(), &Seams { before_second_rename: &take, ..Seams::default() });
    assert_eq!(failed.unwrap_err(), SwapError::AlreadyThere);
    assert_eq!(fs::read(fx.store_dir().join("theirs.md")).unwrap(), b"not Hanger's", "their folder is untouched");
    let dir = &swap_dirs(&fx)[0];
    assert_eq!(tree_of(&dir.join(NAME)), before, "the old folder is safe in the backup");
    assert_eq!(journal_of(dir).step, Step::Failed, "and the journal says Hanger did not finish");
}

#[test]
fn an_empty_folder_that_takes_the_name_between_the_renames_is_not_replaced_either() {
    // A plain rename replaces an empty folder without a word; this one must not.
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let v2 = fx.stage_v2();
    let take = |store: &Path, _incoming: &Path| fs::create_dir(store).unwrap();
    let failed = update_with(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now(), &Seams { before_second_rename: &take, ..Seams::default() });
    assert_eq!(failed.unwrap_err(), SwapError::AlreadyThere);
    assert!(fx.store_dir().is_dir() && tree_of(&fx.store_dir()).is_empty(), "their empty folder is still theirs");
    assert_eq!(tree_of(&swap_dirs(&fx)[0].join(NAME)), before, "the old folder is in the backup");
}

#[test]
fn undo_of_an_update_restores_the_old_folder_exactly_and_moves_the_new_one_aside() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let old_tree = tree_of(&fx.store_dir());
    let old_fp = fingerprint(&fx.store_dir()).unwrap();
    let (_, b) = updated(&fx, &a.record_id);
    let new_tree = tree_of(&fx.store_dir());
    assert_ne!(old_tree, new_tree);

    let undone = undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).expect("undo");
    assert!(!undone.already_gone);
    assert!(!undone.changed_since_install, "nobody edited the new folder");
    assert_eq!(tree_of(&fx.store_dir()), old_tree, "the old folder is back exactly");
    assert_eq!(fingerprint(&fx.store_dir()).unwrap(), old_fp);
    // The new folder was moved, not deleted: it is whole somewhere under the backups, and the person is told where.
    let aside = undone.backup.expect("a path the person can find");
    assert!(aside.contains("backups"), "{aside}");
    let holds_new: Vec<_> = swap_dirs(&fx).into_iter().filter(|d| d.join(NAME).exists() && tree_of(&d.join(NAME)) == new_tree).collect();
    assert_eq!(holds_new.len(), 1, "exactly one backup holds the new folder, whole");
    // The records: the Update is undone and the install before it is current again.
    assert_eq!(records::sources(&fx.records())[0].commit, COMMIT_1);
    assert!(records::load(&fx.records(), &b.record_id).unwrap().undone);
    assert!(!records::load(&fx.records(), &a.record_id).unwrap().undone);
    assert!(temp_files_under(&fx.data).is_empty());
}

#[test]
fn an_undone_update_can_be_updated_again_and_its_install_is_current_in_between() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    // While the Update stands, the install before it is replaced: a second Update of it is refused.
    let again = update(&fx.places.skills, &fx.data, &a.record_id, &fx.stage_v2().request(), now());
    assert_eq!(again.unwrap_err(), SwapError::NotCurrent);
    assert!(!tauri_app_lib::skill_source::undo::is_live(&fx.data, &a.record_id), "the replaced install has no Undo of its own");
    undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    assert!(tauri_app_lib::skill_source::undo::is_live(&fx.data, &a.record_id), "taking the Update back makes the install current");
    assert!(update(&fx.places.skills, &fx.data, &a.record_id, &fx.stage_v2().request(), now()).is_ok());
}

#[test]
fn undo_of_an_update_with_the_backup_gone_is_backup_gone_and_keeps_the_new_files() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    let new_tree = tree_of(&fx.store_dir());
    let dir = swap_dirs(&fx).pop().unwrap();
    fs::remove_dir_all(dir.join(NAME)).unwrap();
    let before_records = records::list(&fx.records());

    let refused = undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap_err();
    assert_eq!(refused, UndoError::BackupGone);
    assert_eq!(refused.code(), "backup_gone");
    assert_eq!(tree_of(&fx.store_dir()), new_tree, "the new files stay");
    assert!(!records::load(&fx.records(), &b.record_id).unwrap().undone, "the Update stands");
    let mut after = records::list(&fx.records());
    let mut before = before_records;
    after.sort_by(|x, y| x.id.cmp(&y.id));
    before.sort_by(|x, y| x.id.cmp(&y.id));
    assert_eq!(after, before, "no record was touched");
}

#[test]
fn undo_of_an_update_whose_backup_was_edited_leaves_everything_where_it_is() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    let new_tree = tree_of(&fx.store_dir());
    let dir = swap_dirs(&fx).pop().unwrap();
    fs::write(dir.join(NAME).join("SKILL.md"), b"edited in the backup").unwrap();
    assert_eq!(undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap_err(), UndoError::ChangedSinceKept);
    assert_eq!(tree_of(&fx.store_dir()), new_tree);
    assert_eq!(fs::read(dir.join(NAME).join("SKILL.md")).unwrap(), b"edited in the backup", "the edit is not thrown away");
}

#[test]
fn undo_of_an_update_says_so_when_the_person_edited_the_new_folder_and_keeps_those_edits() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    fs::write(fx.store_dir().join("SKILL.md"), b"my own words").unwrap();
    let edited = tree_of(&fx.store_dir());
    let undone = undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    assert!(undone.changed_since_install, "the notice can say the person had changed it");
    assert!(swap_dirs(&fx).iter().any(|d| d.join(NAME).exists() && tree_of(&d.join(NAME)) == edited), "their version is kept whole");
}

#[test]
fn a_relative_backups_path_is_refused() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let v2 = fx.stage_v2();
    // The backups root hangs off the data folder, so a relative data folder is a relative backups folder.
    let refused = update(&fx.places.skills, Path::new("data"), &a.record_id, &v2.request(), now());
    assert_eq!(refused.unwrap_err(), SwapError::RelativeBackups);
    assert_eq!(tree_of(&fx.store_dir()), before);
    assert!(swap_dirs(&fx).is_empty(), "nothing was written");
    let (_, b) = updated(&fx, &a.record_id);
    let record = records::load(&fx.records(), &b.record_id).unwrap();
    let new_tree = tree_of(&fx.store_dir());
    assert_eq!(swap::undo_update(&fx.places.skills, Path::new("data"), &record, &Seams::default()).unwrap_err(), UndoError::NotUndoable);
    assert_eq!(tree_of(&fx.store_dir()), new_tree, "the Undo moved nothing");
}

#[test]
fn the_backup_is_a_rename_on_one_volume() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let inode = fs::metadata(fx.store_dir()).unwrap().ino();
    let v2 = fx.stage_v2();
    update(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now()).unwrap();
    let backup = swap_dirs(&fx).pop().unwrap().join(NAME);
    assert_eq!(fs::metadata(&backup).unwrap().ino(), inode, "the same folder moved: it was renamed, not copied");

    // Another volume is refused before anything is written, and says so.
    let fx2 = Fx::new();
    let (_, a2) = fx2.install_v1();
    let before = tree_of(&fx2.store_dir());
    // The store is on one disk and Hanger's data folder on another.
    let elsewhere = |p: &Path| Ok(if p.starts_with(&fx2.home) { 1u64 } else { 2u64 });
    let v2b = fx2.stage_v2();
    let refused = update_with(&fx2.places.skills, &fx2.data, &a2.record_id, &v2b.request(), now(), &Seams { volume: &elsewhere, ..Seams::default() });
    assert_eq!(refused.unwrap_err(), SwapError::CrossVolume);
    assert_eq!(tree_of(&fx2.store_dir()), before);
    assert!(swap_dirs(&fx2).is_empty(), "no journal for a swap that was never started");
}

#[test]
fn links_to_the_skill_survive_an_update_untouched() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    // An engine's skills folder links to the store path.
    let engine = fx.home.join(".claude/skills");
    fs::create_dir_all(&engine).unwrap();
    let link = engine.join(NAME);
    symlink(fx.store_dir(), &link).unwrap();
    let (text, ino, mtime) = (fs::read_link(&link).unwrap(), fs::symlink_metadata(&link).unwrap().ino(), fs::symlink_metadata(&link).unwrap().mtime_nsec());
    let (_, b) = updated(&fx, &a.record_id);
    let same = |what: &str| {
        assert_eq!(fs::read_link(&link).unwrap(), text, "{what}: the link's text");
        let m = fs::symlink_metadata(&link).unwrap();
        assert_eq!((m.ino(), m.mtime_nsec()), (ino, mtime), "{what}: the link itself was not rewritten");
    };
    same("after the update");
    assert_eq!(fs::read_to_string(link.join("SKILL.md")).unwrap(), SKILL_V2, "and it now reaches the new folder");
    undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    same("after the Undo");
    assert_eq!(fs::read_to_string(link.join("SKILL.md")).unwrap(), SKILL_V1);
}

#[test]
fn an_edited_folder_is_kept_whole_in_the_backup_and_the_update_goes_on() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    fs::write(fx.store_dir().join("SKILL.md"), b"edited by the person").unwrap();
    fs::write(fx.store_dir().join("mine.md"), b"mine").unwrap();
    let edited = tree_of(&fx.store_dir());
    let edited_fp = fingerprint(&fx.store_dir()).unwrap();
    updated(&fx, &a.record_id);
    assert_eq!(fs::read_to_string(fx.store_dir().join("SKILL.md")).unwrap(), SKILL_V2);
    assert_eq!(tree_of(&swap_dirs(&fx)[0].join(NAME)), edited, "their copy is in the backup, edits and all");
    // The journal holds the folder as it was on the disk, not as the install record remembers it, or a recovery would call it a stranger.
    assert_eq!(journal_of(&swap_dirs(&fx)[0]).old_fp, edited_fp);
}

#[test]
fn the_update_writes_a_record_that_names_the_one_it_replaces_and_a_receipt() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (v2, b) = updated(&fx, &a.record_id);
    let record = records::load(&fx.records(), &b.record_id).expect("the Update's record");
    assert_eq!(record.update_of.as_deref(), Some(a.record_id.as_str()));
    assert_eq!((record.commit.as_str(), record.tree_sha.as_str()), (COMMIT_2, v2.tree_sha.as_str()));
    assert_eq!(record.fingerprint, fingerprint(&fx.store_dir()).unwrap(), "the record holds the bytes now in the store");
    assert_eq!(b.receipt_id.as_deref(), Some(receipt_id_of(&b.record_id).as_str()));
    assert!(load_command(&command_receipts_dir(&fx.data), &receipt_id_of(&b.record_id)).is_some(), "an Undo can find it");
    let current = records::current_records(&fx.records());
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].id, b.record_id, "the install it replaced is no longer current");
}

#[test]
fn a_changed_staged_byte_is_staging_changed_and_nothing_moves() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let v2 = fx.stage_v2();
    fs::write(fx.data.join("staging").join(&v2.staging).join("SKILL.md"), b"swapped after the card").unwrap();
    assert_eq!(update(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now()).unwrap_err(), SwapError::StagingChanged);
    assert_eq!(tree_of(&fx.store_dir()), before);
    assert!(swap_dirs(&fx).is_empty());
}

#[test]
fn an_update_refuses_what_it_is_not_an_update_of() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let v2 = fx.stage_v2();
    // Another record id, an id that names nothing, and a request for another repository's folder.
    assert_eq!(update(&fx.places.skills, &fx.data, "00000000-0000-4000-8000-000000000001", &v2.request(), now()).unwrap_err(), SwapError::NotCurrent);
    let mut other = v2.request();
    other.repo_id = 9999;
    assert_eq!(update(&fx.places.skills, &fx.data, &a.record_id, &other, now()).unwrap_err(), SwapError::NotCurrent);
    // A staged folder whose name is not the install's: the record, not the request, says which store folder this replaces.
    let mut other = v2.request();
    other.name = "other-name";
    assert_eq!(update(&fx.places.skills, &fx.data, &a.record_id, &other, now()).unwrap_err(), SwapError::NotCurrent, "name");
    let mut other = v2.request();
    other.folder = "skills/other";
    assert_eq!(update(&fx.places.skills, &fx.data, &a.record_id, &other, now()).unwrap_err(), SwapError::NotCurrent);
    assert_eq!(tree_of(&fx.store_dir()), before);
    assert!(swap_dirs(&fx).is_empty());
}

#[test]
fn a_skill_that_is_not_in_the_store_is_not_updated() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    tauri_app_lib::skill_switch::ops::switch_off(&fx.places.skills, &[], NAME).unwrap();
    let v2 = fx.stage_v2();
    assert_eq!(update(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now()).unwrap_err(), SwapError::NotInStore);
    assert!(!fx.store_dir().exists(), "and nothing was put in its place");
}

#[test]
fn the_real_skills_folder_is_not_touched() {
    let real = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".agents/skills"));
    let before = real.as_ref().and_then(|p| fs::metadata(p).ok()).and_then(|m| m.modified().ok());
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    assert_eq!(before, real.as_ref().and_then(|p| fs::metadata(p).ok()).and_then(|m| m.modified().ok()));
}

#[test]
fn an_undo_says_whether_it_took_back_an_update_or_an_install() {
    // The notice under Recent changes cannot say "took X out of the global store" of an Update's Undo: the old folder is back in it.
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    let of_update = undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    assert!(of_update.update, "an Update's Undo says so");
    let of_install = undo_install(&fx.places.skills, &fx.data, &[], &a.record_id).unwrap();
    assert!(!of_install.update, "an install's does not");
    assert!(serde_json::to_value(&of_update).unwrap()["update"] == true && serde_json::to_value(&of_install).unwrap()["update"] == false);
}

#[test]
fn undo_of_an_update_whose_store_folder_is_gone_is_marked_undone_and_moves_nothing() {
    // The person removed the folder by hand. As for an install (S2c, S2d): the record is marked undone so the name is not held, nothing
    // is moved or deleted, and the answer says the folder was already gone, which is not the same as the update taken back. The old folder
    // stays in its swap folder, and the answer says where (S2b re-check, finding 1: refusing outright left no exit).
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    fs::remove_dir_all(fx.store_dir()).unwrap();
    let swap = swap_dirs(&fx).pop().unwrap();
    let kept = tree_of(&swap.join(NAME));
    let undone = undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).expect("nothing to move is not a failure");
    assert!(undone.already_gone && undone.update, "{undone:?}");
    assert!(!undone.changed_since_install);
    assert!(undone.backup.as_deref().is_some_and(|p| p.contains("backups") && p.ends_with(NAME)), "it says where the old version is: {:?}", undone.backup);
    assert!(!fx.store_dir().exists(), "nothing was put where the folder was");
    assert_eq!(tree_of(&swap.join(NAME)), kept, "the old folder is still whole in its swap folder");
    assert_eq!(swap_dirs(&fx).len(), 1, "no second swap was started");
    assert!(records::load(&fx.records(), &b.record_id).unwrap().undone, "the Update no longer claims a folder that is not there");
    assert!(!records::load(&fx.records(), &a.record_id).unwrap().undone, "the install it replaced is current again");
}

#[test]
fn a_gone_folder_after_an_update_is_a_way_out_in_two_undos_and_frees_the_name() {
    // S2b re-check, finding 1, exactly: Update applied, the folder deleted by hand, Undo twice. The second no longer refuses, and the
    // name is free for the Agent's install again (it was `already_there` while any live record named it).
    use tauri_app_lib::mcp_server::proposals::install_name_free;
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    fs::remove_dir_all(fx.store_dir()).unwrap();
    assert!(install_name_free(&fx.places, NAME).is_err(), "while a record names it, the name is held");
    assert!(undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap().already_gone);
    assert!(install_name_free(&fx.places, NAME).is_err(), "the install it replaced is current again and still holds the name");
    let second = undo_install(&fx.places.skills, &fx.data, &[], &a.record_id).expect("the second Undo no longer refuses");
    assert!(second.already_gone && !second.update, "{second:?}");
    assert!(install_name_free(&fx.places, NAME).is_ok(), "the name is free");
    assert!(!fx.store_dir().exists());
}

#[test]
fn a_store_folder_that_is_there_is_still_moved_aside_with_the_backup_checks_first() {
    // The exit above is only for a folder that is gone: one that is there is moved aside as before, and the backup refusals still
    // come first.
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let (_, b) = updated(&fx, &a.record_id);
    let new_tree = tree_of(&fx.store_dir());
    let undone = undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    assert!(!undone.already_gone && undone.update);
    assert!(swap_dirs(&fx).iter().any(|d| d.join(NAME).exists() && tree_of(&d.join(NAME)) == new_tree), "the new folder was moved aside whole");
    let (_, b2) = updated(&fx, &a.record_id);
    fs::remove_dir_all(swap_dirs(&fx).into_iter().find(|d| read_first_id(d, &b2.record_id)).unwrap().join(NAME)).unwrap();
    assert_eq!(undo_install(&fx.places.skills, &fx.data, &[], &b2.record_id).unwrap_err(), UndoError::BackupGone, "the folder is there, so the backup check still decides");
}

fn read_first_id(dir: &Path, record: &str) -> bool {
    dir.file_name().is_some_and(|n| n == record)
}
