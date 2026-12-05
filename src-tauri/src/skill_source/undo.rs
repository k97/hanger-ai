//! Undo and Redo of an install (plan R6, 4.4 "Undo"). Undo moves the installed folder aside and deletes nothing: it is the skill
//! switch's own move (`ops::switch_off_with`) run against a `SkillPlaces` whose keep is Hanger's backups
//! (`<data dir>/backups/skills/<uuid>/<name>`, never swept: reaping stays off). That move finds the links to the skill, records each
//! one's text and removes it, renames the folder with `rename_no_replace` on one volume and records its fingerprint. Redo is
//! `ops::switch_on` on the same entry: the folder and its links come back.
//!
//! Because moving aside loses nothing, Undo does not refuse a folder the person changed or one Finder added a `.DS_Store` to. It
//! moves the folder as it is and says whether its `tree::fingerprint` now differs from the install's (a mode bit counts, a
//! `.DS_Store` does not). Moving it frees the name: `install_slot` consults the real keep only, never the backups.
//!
//! The record is marked undone after the move, with the backups entry it moved into, so Redo can find exactly that entry. A kill
//! between the two is completed at start (`recover`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::records;
use super::swap;
use crate::skill_switch::keep;
use crate::skill_switch::ops::{switch_off_with, switch_on_with, Seams, SkillPlaces, SkillSwitchFailure};
use crate::skill_switch::tree::fingerprint;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoError {
    /// No such record, or it is not an install that can be taken back (already undone, never undone, not a uuid).
    NotUndoable,
    /// Redo: something is at the skill's place again. The backup is kept.
    AlreadyThere,
    /// A link changed while Hanger was working. Nothing was moved.
    ChangedSinceRead,
    /// Redo: the folder in the backups is no longer what was put there. Nothing was moved.
    ChangedSinceKept,
    /// Undo of an Update: the folder the Update set aside is gone from its backup. Nothing was moved, and the new files stay.
    BackupGone,
    OtherVolume,
    WriteFailed,
    /// The move finished and the record could not be marked. Redo: the skill is back at its place; Undo: it is out of the store.
    /// Not "nothing changed". The next start marks the record (`recover::redone_unrecorded` for a Redo, `recover::backups` for an
    /// Undo), the Redo's when the folder matches `moved_fingerprint` (falling back to `fingerprint` when absent).
    NotRecorded,
}

impl UndoError {
    pub fn code(self) -> &'static str {
        match self {
            UndoError::NotUndoable => "not_undoable",
            UndoError::AlreadyThere => "already_there",
            UndoError::ChangedSinceRead => "changed_since_read",
            UndoError::ChangedSinceKept => "changed_since_kept",
            UndoError::BackupGone => "backup_gone",
            UndoError::OtherVolume => "other_volume",
            UndoError::WriteFailed => "write_failed",
            UndoError::NotRecorded => "not_recorded",
        }
    }
}

impl From<SkillSwitchFailure> for UndoError {
    fn from(failure: SkillSwitchFailure) -> Self {
        match failure {
            SkillSwitchFailure::AlreadyThere => UndoError::AlreadyThere,
            SkillSwitchFailure::ChangedSinceRead => UndoError::ChangedSinceRead,
            SkillSwitchFailure::ChangedSinceKept => UndoError::ChangedSinceKept,
            SkillSwitchFailure::OtherVolume => UndoError::OtherVolume,
            SkillSwitchFailure::WriteFailed => UndoError::WriteFailed,
            _ => UndoError::NotUndoable,
        }
    }
}

/// What an Undo found and did: the facts the notice is written from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Undone {
    /// Nothing was at the skill's place: the record is marked undone and nothing moved.
    pub already_gone: bool,
    /// The folder's fingerprint when it was moved differs from the install's: the person changed it.
    pub changed_since_install: bool,
    pub links_removed: usize,
    /// Where the folder went, as the person would find it: under Hanger's data folder, the home written `~`. A path, never a
    /// content. `None` when nothing was moved. This is what lets the notice say where a skill the person had changed is
    /// (review of S2c, finding 2): Undo never refuses, so it moves a replaced or edited folder as it finds it.
    pub backup: Option<String>,
    /// This Undo took back an Update: the old folder is back in the store, and `backup` is where the new one went. An install's Undo
    /// leaves the store without the skill, so Recent changes words the two differently.
    pub update: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Redone {
    pub links_restored: usize,
    /// Links whose folder is gone, so the switch could not put them back.
    pub links_not_restored: usize,
}

/// The places an Undo moves into: the store as it is, and the keep replaced by `<data dir>/backups/skills`.
pub fn backups_places(places: &SkillPlaces, data_dir: &Path) -> SkillPlaces {
    SkillPlaces { keep: backups_root(data_dir), ..places.clone() }
}

pub fn backups_root(data_dir: &Path) -> PathBuf {
    data_dir.join("backups").join("skills")
}

/// The record id in an install receipt's one reverse, `install:<uuid>`; `None` for any other reverse.
pub fn reverse_record_id(args: &[String]) -> Option<&str> {
    match args {
        [key] => key.strip_prefix("install:").filter(|id| keep::is_id(id)),
        _ => None,
    }
}

/// Whether an Undo of this record could do anything: it is there, not undone, and not replaced by an Update (`records::current_records`).
pub fn is_live(data_dir: &Path, record_id: &str) -> bool {
    records::current_records(&records::records_dir(data_dir)).iter().any(|record| record.id == record_id)
}

/// Whether a Redo of this record could do anything: it is undone, and the backups entry it names is still there, kept, with its
/// folder as it was put there. The Recent changes row offers Redo on this, so a button is never drawn for a Redo that is refused for
/// good: a folder that is gone, or one changed in the backups (`changed_since_kept`). A refusal the person can clear
/// (`already_there`, a link's place taken) leaves the button. Costs one fingerprint of the kept folder per row.
pub fn is_redoable(data_dir: &Path, record_id: &str) -> bool {
    let Some(record) = records::load(&records::records_dir(data_dir), record_id).filter(|r| r.undone) else { return false };
    let Some(entry_id) = record.moved_aside.filter(|id| keep::is_id(id)) else { return false };
    let root = backups_root(data_dir);
    let Some(entry) = keep::load(&root, &entry_id).filter(|entry| entry.stage == keep::Stage::Kept) else { return false };
    let kept = root.join(&entry_id).join(&entry.name);
    entry.fingerprint.as_ref().map_or(fs::symlink_metadata(&kept).is_ok(), |expected| fingerprint(&kept).ok().as_ref() == Some(expected))
}

pub fn undo_install(places: &SkillPlaces, data_dir: &Path, projects: &[PathBuf], record_id: &str) -> Result<Undone, UndoError> {
    undo_install_with(places, data_dir, projects, record_id, Seams::default())
}

#[doc(hidden)]
pub fn undo_install_with(places: &SkillPlaces, data_dir: &Path, projects: &[PathBuf], record_id: &str, seams: Seams<'_>) -> Result<Undone, UndoError> {
    let dir = records::records_dir(data_dir);
    let mut record = records::current_records(&dir).into_iter().find(|r| r.id == record_id).ok_or(UndoError::NotUndoable)?;
    // An Update's Undo is the swap the other way, with its own journal (`swap`): the install it replaced comes back whole.
    if record.update_of.is_some() {
        return swap::undo_update(places, data_dir, &record, &swap::Seams::default());
    }
    let marked = |record: &records::InstallRecord| records::write(&dir, record).map_err(|_| UndoError::WriteFailed);

    match fs::symlink_metadata(places.store.join(&record.name)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            record.undone = true;
            marked(&record)?;
            return Ok(Undone { already_gone: true, changed_since_install: false, links_removed: 0, backup: None, update: false });
        }
        Err(_) => return Err(UndoError::WriteFailed),
        Ok(_) => {}
    }
    let backups = backups_places(places, data_dir);
    let switched = switch_off_with(&backups, projects, &record.name, seams)?;
    let moved = keep::load(&backups.keep, &switched.id).and_then(|entry| entry.fingerprint);
    let changed_since_install = moved.as_deref() != Some(record.fingerprint.as_str());
    let backup = shown_path(&places.home, &backups.keep.join(&switched.id).join(&record.name));
    record.undone = true;
    record.moved_aside = Some(switched.id);
    record.moved_fingerprint = moved;
    // A failure here leaves the skill aside and the record saying installed; the start-up pass completes it.
    records::write(&dir, &record).map_err(|_| UndoError::NotRecorded)?;
    Ok(Undone { already_gone: false, changed_since_install, links_removed: switched.links, backup: Some(backup), update: false })
}

/// A path as the person reads it: the home as `~`. Spelled from the places' own home, not the environment, so it is the same
/// wherever Hanger runs; a path outside the home is shown whole.
pub(crate) fn shown_path(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

pub fn redo_install(places: &SkillPlaces, data_dir: &Path, record_id: &str) -> Result<Redone, UndoError> {
    redo_install_with(places, data_dir, record_id, Seams::default())
}

#[doc(hidden)]
pub fn redo_install_with(places: &SkillPlaces, data_dir: &Path, record_id: &str, seams: Seams<'_>) -> Result<Redone, UndoError> {
    let dir = records::records_dir(data_dir);
    let mut record = records::load(&dir, record_id).filter(|r| r.undone).ok_or(UndoError::NotUndoable)?;
    let entry = record.moved_aside.clone().ok_or(UndoError::NotUndoable)?;
    let switched = switch_on_with(&backups_places(places, data_dir), &entry, seams)?;
    record.undone = false;
    record.moved_aside = None;
    record.moved_fingerprint = None;
    // A failure here leaves the skill back and the record saying undone: the error says so (`NotRecorded`), and the start-up pass
    // marks the record when the folder matches `moved_fingerprint` (or `fingerprint` on older records).
    records::write(&dir, &record).map_err(|_| UndoError::NotRecorded)?;
    let not_restored = switched.links_not_restored.len();
    Ok(Redone { links_restored: switched.links.saturating_sub(not_restored), links_not_restored: not_restored })
}
