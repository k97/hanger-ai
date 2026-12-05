//! The pass that runs once when Hanger starts, before the first scan (plan R7, 4.4): it finishes what a killed install left and
//! sweeps the staging area. It decides from the disk and never guesses, and it touches only Hanger's own folders: the install
//! records and receipts, the skill an install put in the store, and `<data dir>/staging`.
//!
//! - A record with a receipt is a finished install: untouched.
//! - A record with no receipt and no folder in the store: the kill fell between the record and the move. The record says an install
//!   happened that did not, so it is discarded.
//! - A record with no receipt and a folder in the store whose `tree::fingerprint` is the record's: the kill fell between the move
//!   and the receipt. The receipt is written, and the install can be taken back.
//! - A record with no receipt and a folder that does not match: the person has changed it, or it is another skill that took the
//!   name. Hanger cannot say this folder is what the record wrote, so it leaves both alone (no receipt, no Undo).
//! - A staging folder, or a half-made `-copy`, older than a day is removed. A link in the area is removed as a link.
//!
//! And the swaps an Update made (`swap`, plan R7), read first, from each swap folder's `journal.json`. They are decided from the
//! disk and never from the journal's `step`, because a kill can fall between a rename and the journal write that records it:
//! the journal is behind the folders, never ahead of them. With `S` what is at the store path, `B` what is in the swap folder and
//! `I` where the incoming folder is, each read as a folder and its `tree::fingerprint`:
//!
//! | `S` | `B` | `I` | decision |
//! |---|---|---|---|
//! | the old folder | nothing | any | nothing moved: the journal is marked done |
//! | nothing | the old folder | any | killed between the renames: rolled back, the old folder renamed home |
//! | the new folder | the old folder | nothing | both renames happened: rolled forward, the record and receipt written from the journal |
//! | nothing | nothing | the new folder | never reached by Hanger's own steps; the new folder is put in place, never none |
//! | anything else | | | left exactly as it is, the journal marked `failed`: Hanger does not guess |
//!
//! A journal that does not parse, or names a path Hanger could not have made, is left alone and counted. A stray `journal.json.tmp`
//! is never read and is removed, and a swap folder killed before its journal existed (empty) is removed. A swap folder has no
//! `receipt.json`, so the skill switch's entries below never see it. Nothing here deletes a folder with anything in it.
//!
//! And the backups (`<data dir>/backups/skills`), where an Undo moves a skill aside with the skill switch's own steps, so an entry
//! says how far it got (`keep::Stage`):
//!
//! - `Moving`, the skill still at its place: the kill fell before the move, so `ops::switch_on` rolls it back (it puts back whichever
//!   links are missing and removes the entry). The skill is installed with its links, as it was.
//! - `Moving`, the skill in the entry and nothing at its place: the kill fell after the move, and the links were removed before it.
//!   The move is completed to `Kept` (fingerprint recorded) and the install's record is marked undone.
//! - `Restoring` (a killed Redo), the skill still in the entry: rolled back to `Kept`. The skill already back at its place:
//!   `ops::switch_on` finishes the links and the record is marked installed again.
//! - `Kept`, with a record of that name that is not undone and nothing at its place: the Undo moved it and was killed before the
//!   record was marked. The record is marked undone, with this entry.
//! - Anything else is left as it is. A stray `receipt.json.tmp` in an entry is removed: it is never read.
//!
//! And a Redo killed after its switch finished and before its record write (`undo::redo_install_with`): the folder is back, the
//! entry is removed, and the record still says undone, naming that entry. No entry is left to read, so this one starts from the
//! records: an undone record whose entry is gone, whose place in the store holds a folder matching `moved_fingerprint` (falling
//! back to `fingerprint` on records written before `moved_fingerprint` existed), and no other install of that name that is live,
//! is installed again. This recovers Redo of a folder the person had edited before Undo as well.
//! The arm still cannot tell that Redo from the person removing the backups entry by hand and putting the same bytes back: both leave
//! the entry gone and the folder matching the expected fingerprint, so it marks the record installed in both. The folder is byte for
//! byte what Undo moved aside (the fingerprint covers every path, mode and content hash), so the claim is true of the bytes; nothing is deleted or moved.

use std::fs;
use std::path::{Path, PathBuf};

use super::install::{receipt_id_of, write_receipt};
use super::records::{self, InstallRecord};
use super::swap::{self, Journal, Step, Then};
use super::undo::{backups_places, backups_root};
use crate::mcp::switch::apply::{command_receipts_dir, load_command};
use crate::skill_switch::keep::{self, SkillReceipt, Stage};
use crate::skill_switch::ops::{forget, is_store_name, switch_on, SkillPlaces};
use crate::skill_switch::tree::fingerprint;

/// How old a staging folder must be before the sweep takes it: a proposal waits ten minutes, so a day is a run long dead.
const RECEIPT_TEMP: &str = "receipt.json.tmp";

const STAGING_MAX_AGE_MS: i64 = 24 * 60 * 60 * 1000;

/// What the pass did, so a test can read it and nothing is logged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Recovered {
    /// Records whose receipt was written.
    pub completed: usize,
    /// Records removed because their folder never reached the store.
    pub discarded: usize,
    /// Staging entries removed.
    pub swept: usize,
    /// Backups entries of an Undo or Redo that was rolled back to where it began.
    pub rolled_back: usize,
    /// Backups entries of an Undo or Redo that was carried through to its end.
    pub finished: usize,
    /// Swaps (an Update, or the Undo of one) that both folders had made, finished from their journal.
    pub swaps_completed: usize,
    /// Swaps put back to where they began: nothing had moved, or the old folder was renamed home.
    pub swaps_rolled_back: usize,
    /// Swaps left as they were and marked failed, and journals that could not be read.
    pub swaps_failed: usize,
}

pub fn at_start(places: &SkillPlaces, data_dir: &Path, now_ms: i64) -> Recovered {
    let mut did = Recovered::default();
    // First: a swap's folder is not a skill-switch entry, and an Update's record is what `installs` would otherwise find without a receipt.
    swaps(places, data_dir, now_ms, &mut did);
    installs(places, data_dir, now_ms, &mut did);
    backups(places, data_dir, &mut did);
    redone_unrecorded(places, data_dir, &mut did);
    did.swept = sweep_staging(data_dir, now_ms);
    did
}

/// What is at a path, as the table reads it.
#[derive(Debug, PartialEq, Eq)]
enum Here {
    Nothing,
    /// A real folder (never a link) and its fingerprint.
    Folder(String),
    /// Anything else: a file, a link, a folder that cannot be read.
    Other,
}

fn here(path: &Path) -> Here {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Here::Nothing,
        Ok(meta) if meta.is_dir() => fingerprint(path).map_or(Here::Other, Here::Folder),
        _ => Here::Other,
    }
}

/// The paths a journal may name, or `None`: Hanger's own journal names only paths Hanger's own steps could have made, so one that
/// names any other is not read as an instruction. The store path is the store's, the backup is in the swap folder, and the incoming
/// folder is a staged copy or an earlier swap's backup.
fn journal_paths(places: &SkillPlaces, data_dir: &Path, dir: &Path, journal: &Journal) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let ours = dir.file_name().and_then(|n| n.to_str()) == Some(journal.id.as_str()) && keep::is_id(&journal.id) && dir.parent() == Some(backups_root(data_dir).as_path());
    if !ours || !is_store_name(&journal.name) || journal.name.starts_with('-') {
        return None;
    }
    let (store, backup, incoming) = (PathBuf::from(&journal.store), PathBuf::from(&journal.backup), PathBuf::from(&journal.incoming));
    if store != places.store.join(&journal.name) || backup != dir.join(&journal.name) || incoming.file_name().and_then(|n| n.to_str()) != Some(journal.name.as_str()) {
        return None;
    }
    let incoming_ok = match &journal.then {
        Then::Update { record } => {
            let copy = incoming.parent();
            record.id == journal.id
                && record.name == journal.name
                && record.update_of.is_some()
                && copy.and_then(|c| c.parent()) == Some(data_dir.join("staging").as_path())
                && copy.and_then(|c| c.file_name()).and_then(|n| n.to_str()).is_some_and(|n| n.ends_with("-copy"))
        }
        Then::UndoUpdate { undone } => keep::is_id(undone) && incoming.parent() == Some(backups_root(data_dir).join(undone).as_path()),
    };
    incoming_ok.then_some((store, backup, incoming))
}

fn swaps(places: &SkillPlaces, data_dir: &Path, now_ms: i64, did: &mut Recovered) {
    let Ok(entries) = fs::read_dir(backups_root(data_dir)) else { return };
    for entry in entries.flatten() {
        let dir = entry.path();
        // A link is never entered, and a file is no swap folder.
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        // A temp journal is never read: it is a write the kill stopped.
        let temp = dir.join("journal.json.tmp");
        if fs::symlink_metadata(&temp).is_ok_and(|m| m.is_file()) {
            let _ = fs::remove_file(&temp);
        }
        if fs::symlink_metadata(dir.join("journal.json")).is_err() {
            // Killed before the journal reached the disk: nothing moved, and the folder holds nothing. `remove_dir` refuses any other.
            let _ = fs::remove_dir(&dir);
            continue;
        }
        let Some(mut journal) = swap::read_journal(&dir) else {
            did.swaps_failed += 1;
            continue;
        };
        if matches!(journal.step, Step::Done | Step::Failed) {
            continue;
        }
        let Some((store, backup, incoming)) = journal_paths(places, data_dir, &dir, &journal) else {
            did.swaps_failed += 1;
            continue;
        };
        let fail = |journal: &mut Journal, did: &mut Recovered| {
            let _ = swap::close(&dir, journal, Step::Failed);
            did.swaps_failed += 1;
        };
        let finish = |journal: &Journal| match &journal.then {
            Then::Update { record } => swap::finish_update(data_dir, record, now_ms).is_ok(),
            Then::UndoUpdate { undone } => swap::finish_undo(data_dir, undone).is_ok(),
        };
        let (old, new) = (journal.old_fp.clone(), journal.new_fp.clone());
        match (here(&store), here(&backup), here(&incoming)) {
            (Here::Folder(s), Here::Nothing, _) if s == old => {
                let _ = swap::close(&dir, &mut journal, Step::Done);
                did.swaps_rolled_back += 1;
            }
            (Here::Nothing, Here::Folder(b), _) if b == old => {
                if swap::rename_synced(&backup, &store).is_ok() {
                    let _ = swap::close(&dir, &mut journal, Step::Done);
                    did.swaps_rolled_back += 1;
                } else {
                    fail(&mut journal, did);
                }
            }
            (Here::Folder(s), Here::Folder(b), Here::Nothing) if s == new && b == old => {
                if finish(&journal) {
                    let _ = swap::close(&dir, &mut journal, Step::Done);
                    did.swaps_completed += 1;
                }
            }
            (Here::Nothing, Here::Nothing, Here::Folder(i)) if i == new => {
                if swap::rename_synced(&incoming, &store).is_ok() && finish(&journal) {
                    let _ = swap::close(&dir, &mut journal, Step::Done);
                    did.swaps_completed += 1;
                } else {
                    fail(&mut journal, did);
                }
            }
            _ => fail(&mut journal, did),
        }
    }
}

fn installs(places: &SkillPlaces, data_dir: &Path, now_ms: i64, did: &mut Recovered) {
    let (dir, receipts) = (records::records_dir(data_dir), command_receipts_dir(data_dir));
    for record in records::list(&dir).into_iter().filter(|r| !r.undone) {
        if load_command(&receipts, &receipt_id_of(&record.id)).is_some() {
            continue;
        }
        let folder = places.store.join(&record.name);
        match fs::symlink_metadata(&folder) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if records::remove(&dir, &record.id).is_ok() {
                    did.discarded += 1;
                }
            }
            Ok(meta) if meta.is_dir() && fingerprint(&folder).ok().as_deref() == Some(record.fingerprint.as_str()) => {
                if write_receipt(data_dir, &record, now_ms) {
                    did.completed += 1;
                }
            }
            _ => {}
        }
    }
}

fn backups(places: &SkillPlaces, data_dir: &Path, did: &mut Recovered) {
    let b = backups_places(places, data_dir);
    // A receipt temp file is never read; one left by a kill inside `keep::update` goes.
    if let Ok(entries) = fs::read_dir(&b.keep) {
        for entry in entries.flatten() {
            let temp = entry.path().join(RECEIPT_TEMP);
            if fs::symlink_metadata(&temp).is_ok_and(|m| m.is_file()) {
                let _ = fs::remove_file(&temp);
            }
        }
    }
    let dir = records::records_dir(data_dir);
    for entry in keep::list(&b.keep) {
        let in_entry = fs::symlink_metadata(b.keep.join(&entry.id).join(&entry.name)).is_ok();
        let at_place = fs::symlink_metadata(&entry.original).is_ok();
        match (entry.stage, in_entry, at_place) {
            (Stage::Moving, false, true) => {
                if switch_on(&b, &entry.id).is_ok() {
                    did.rolled_back += 1;
                }
            }
            (Stage::Moving, true, false) => {
                if let Ok(done) = finish_move(&b, &entry) {
                    if mark_undone(&dir, &done) {
                        did.finished += 1;
                    }
                }
            }
            (Stage::Restoring, true, false) => {
                let kept = SkillReceipt { stage: Stage::Kept, ..entry };
                if keep::update(&b.keep, &kept).is_ok() {
                    did.rolled_back += 1;
                }
            }
            (Stage::Restoring, false, true) => {
                if switch_on(&b, &entry.id).is_ok() && mark_installed(&dir, &entry.id) {
                    did.finished += 1;
                }
            }
            (Stage::Kept, true, false) => {
                if mark_undone(&dir, &entry) {
                    did.finished += 1;
                }
            }
            _ => {}
        }
    }
}

fn redone_unrecorded(places: &SkillPlaces, data_dir: &Path, did: &mut Recovered) {
    let (dir, keep_root) = (records::records_dir(data_dir), backups_places(places, data_dir).keep);
    let all = records::list(&dir);
    let current = records::current_records(&dir);
    let mut revived: Vec<String> = Vec::new();
    for mut record in all.iter().filter(|r| r.undone).cloned() {
        let Some(entry) = record.moved_aside.clone().filter(|id| keep::is_id(id)) else { continue };
        // An entry with no receipt is not an entry: a kill inside `keep::remove_entry` leaves its folder empty.
        let entry_gone = keep::load(&keep_root, &entry).is_none();
        let another_live = revived.contains(&record.name) || current.iter().any(|r| r.name == record.name);
        if !entry_gone || another_live {
            continue;
        }
        let folder = places.store.join(&record.name);
        let expected = record.moved_fingerprint.as_deref().unwrap_or(record.fingerprint.as_str());
        let is_ours = fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) && fingerprint(&folder).ok().as_deref() == Some(expected);
        if is_ours {
            record.undone = false;
            record.moved_aside = None;
            record.moved_fingerprint = None;
            if records::write(&dir, &record).is_ok() {
                revived.push(record.name.clone());
                did.finished += 1;
            }
        }
    }
}

/// The skill is in the entry: record its fingerprint, say it is kept, and forget the store's rows for the place it left.
fn finish_move(b: &SkillPlaces, entry: &SkillReceipt) -> Result<SkillReceipt, ()> {
    let kept = b.keep.join(&entry.id).join(&entry.name);
    let fingerprint = fingerprint(&kept).map_err(|_| ())?;
    let done = SkillReceipt { fingerprint: Some(fingerprint), stage: Stage::Kept, ..entry.clone() };
    keep::update(&b.keep, &done).map_err(|_| ())?;
    forget(b, Path::new(&entry.original));
    Ok(done)
}

/// Mark the one install record of this entry's skill that is not undone as undone, with this entry. Only when there is exactly one
/// and the entry was made after it: Hanger does not choose between two.
fn mark_undone(dir: &Path, entry: &SkillReceipt) -> bool {
    let mut live = records::current_records(dir).into_iter().filter(|r| r.name == entry.name && entry.at_ms >= r.installed_ms as i64);
    let (Some(mut record), None) = (live.next(), live.next()) else { return false };
    record.undone = true;
    record.moved_aside = Some(entry.id.clone());
    record.moved_fingerprint = entry.fingerprint.clone();
    records::write(dir, &record).is_ok()
}

/// A Redo that finished: the record whose backups entry this was is installed again.
fn mark_installed(dir: &Path, entry_id: &str) -> bool {
    let Some(mut record) = records::list(dir).into_iter().find(|r: &InstallRecord| r.moved_aside.as_deref() == Some(entry_id)) else { return false };
    record.undone = false;
    record.moved_aside = None;
    record.moved_fingerprint = None;
    records::write(dir, &record).is_ok()
}

/// Remove each entry of `<data dir>/staging` last changed more than a day before `now_ms`. Returns how many went.
fn sweep_staging(data_dir: &Path, now_ms: i64) -> usize {
    let Ok(entries) = fs::read_dir(data_dir.join("staging")) else { return 0 };
    let mut swept = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        // `symlink_metadata`: a link is described and removed as a link, and what it points at is never entered.
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        let modified_ms = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        if now_ms - modified_ms <= STAGING_MAX_AGE_MS {
            continue;
        }
        let gone = if meta.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        if gone.is_ok() {
            swept += 1;
        }
    }
    swept
}
