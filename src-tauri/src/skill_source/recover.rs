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
//! records: an undone record whose entry is gone, whose place in the store holds a folder with the record's own fingerprint, and
//! no other install of that name that is live, is installed again. A Redo of a folder the person had edited is not found this
//! way (the record holds the install's fingerprint, not the edit's), so that one stays undone: an Undo and a Redo it cannot see.
//! The arm also cannot tell that Redo from the person removing the backups entry by hand and putting the same bytes back: both leave
//! the entry gone and the folder as installed, so it marks the record installed in both. The folder is byte for byte the install
//! (the fingerprint covers every path, mode and content hash), so the claim is true of the bytes; nothing is deleted or moved.

use std::fs;
use std::path::Path;

use super::install::{receipt_id_of, write_receipt};
use super::records::{self, InstallRecord};
use super::undo::backups_places;
use crate::mcp::switch::apply::{command_receipts_dir, load_command};
use crate::skill_switch::keep::{self, SkillReceipt, Stage};
use crate::skill_switch::ops::{forget, switch_on, SkillPlaces};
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
}

pub fn at_start(places: &SkillPlaces, data_dir: &Path, now_ms: i64) -> Recovered {
    let mut did = Recovered::default();
    installs(places, data_dir, now_ms, &mut did);
    backups(places, data_dir, &mut did);
    redone_unrecorded(places, data_dir, &mut did);
    did.swept = sweep_staging(data_dir, now_ms);
    did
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
                if finish_move(&b, &entry).is_ok() && mark_undone(&dir, &entry) {
                    did.finished += 1;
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
        let folder = places.store.join(&record.name);
        let is_ours = fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) && fingerprint(&folder).ok().as_deref() == Some(record.fingerprint.as_str());
        if entry_gone && !another_live && is_ours {
            record.undone = false;
            record.moved_aside = None;
            if records::write(&dir, &record).is_ok() {
                revived.push(record.name.clone());
                did.finished += 1;
            }
        }
    }
}

/// The skill is in the entry: record its fingerprint, say it is kept, and forget the store's rows for the place it left.
fn finish_move(b: &SkillPlaces, entry: &SkillReceipt) -> Result<(), ()> {
    let kept = b.keep.join(&entry.id).join(&entry.name);
    let fingerprint = fingerprint(&kept).map_err(|_| ())?;
    let done = SkillReceipt { fingerprint: Some(fingerprint), stage: Stage::Kept, ..entry.clone() };
    keep::update(&b.keep, &done).map_err(|_| ())?;
    forget(b, Path::new(&entry.original));
    Ok(())
}

/// Mark the one install record of this entry's skill that is not undone as undone, with this entry. Only when there is exactly one
/// and the entry was made after it: Hanger does not choose between two.
fn mark_undone(dir: &Path, entry: &SkillReceipt) -> bool {
    let mut live = records::current_records(dir).into_iter().filter(|r| r.name == entry.name && entry.at_ms >= r.installed_ms as i64);
    let (Some(mut record), None) = (live.next(), live.next()) else { return false };
    record.undone = true;
    record.moved_aside = Some(entry.id.clone());
    records::write(dir, &record).is_ok()
}

/// A Redo that finished: the record whose backups entry this was is installed again.
fn mark_installed(dir: &Path, entry_id: &str) -> bool {
    let Some(mut record) = records::list(dir).into_iter().find(|r: &InstallRecord| r.moved_aside.as_deref() == Some(entry_id)) else { return false };
    record.undone = false;
    record.moved_aside = None;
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
