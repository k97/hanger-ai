//! The swap an approved Update makes, and the Undo that reverses it (plan `docs/plans/2026-12-01-agent-skill-search-and-install.md`,
//! R7 and 4.4 "Backup" and "Undo"). An Update replaces a folder, so it is two renames: the folder in the store moves into a backup,
//! then the staged folder moves into the store. Both are `rename_no_replace` on one volume; nothing is copied over and nothing is
//! deleted.
//!
//! In this order, each step done only after the one before it is on disk:
//!
//! 1. A swap folder `<data dir>/backups/skills/<id>/` (0700), and in it `journal.json` (0600), written at `planned` through a temp
//!    file that is synced, renamed over its name, and the folder synced. The journal holds the two fingerprints (the store folder as it
//!    is now, and the folder that will take its place) and the record the Update will write. It is whole and durable before any rename.
//! 2. The store folder moves to `<swap folder>/<name>`; the journal advances to `old_aside`.
//! 3. The staged folder moves to the store path; the journal advances to `new_in`. If this rename fails, the old folder is put back.
//! 4. The install record, then the receipt; the journal advances to `done`.
//!
//! The swap folder has no `receipt.json`, so the skill switch's own backups entries (`recover::backups`, `keep::list`) never see it:
//! a skill moved aside by an Update is not an Undo's entry and must not be finished as one. The links to the skill point at the store
//! path, so they are never touched: they dangle for the moment between the renames and reach the new folder after.
//!
//! A kill between any two steps is decided at the next start from the disk and never from `step` (`recover::swaps`): the journal is
//! behind the folders, never ahead of them. `crate::kill_seam` is how a test stops Hanger at each point for real; `KILL_POINTS` names them.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::install::{receipt_id_of, write_copy, write_receipt, Installed, Request};
use super::records::{self, InstallRecord, RecordFile};
use super::undo::{backups_root, shown_path, UndoError, Undone};
use crate::kill_seam::kill;
use super::view::read_staged;
use crate::skill_switch::keep;
use crate::skill_switch::ops::{is_store_name, nearest_existing, volume_of, SkillPlaces};
use crate::skill_switch::tree::{fingerprint, rename_no_replace, MoveError};

/// A journal is a few KiB: a record of up to 200 files.
const MAX_JOURNAL_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Planned,
    OldAside,
    NewIn,
    Done,
    /// Hanger could not tell what state the folders were in, or could not put the old folder back, and left them as they were.
    Failed,
}

/// What finishing the swap writes. Held in the journal so the start-up pass can finish a swap the process did not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Then {
    /// The Update's own record, written after both renames.
    Update { record: InstallRecord },
    /// The Update's record, marked undone after both renames; the install it replaced is current again by that alone.
    UndoUpdate { undone: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// A uuid; its folder's name.
    pub id: String,
    pub step: Step,
    /// The store folder's name.
    pub name: String,
    /// Absolute: `<store>/<name>`, the path whose folder moves aside and which the new folder then takes.
    pub store: String,
    /// Absolute: `<swap folder>/<name>`, where the folder at `store` goes.
    pub backup: String,
    /// Absolute: where the folder that takes `store` is when the swap starts.
    pub incoming: String,
    /// `tree::fingerprint` of the folder at `store` when the swap was planned: read from the disk, never from a record.
    pub old_fp: String,
    /// `tree::fingerprint` of the folder at `incoming`.
    pub new_fp: String,
    pub at_ms: i64,
    pub then: Then,
}

/// Why an Update or its Undo did not happen, or did not finish. Nothing in a failure but the last two moved without being put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwapError {
    /// The install it replaces is not the current record of this skill, or is another repository's or folder's.
    NotCurrent,
    NameRefused,
    /// The folder is not in the store (the person switched the skill off, or removed it).
    NotInStore,
    StagingChanged,
    CrossVolume,
    /// The data folder, and so the backups, is not an absolute path. Hanger does not guess where a relative one is.
    RelativeBackups,
    /// Something took the store path between the two renames. It is never overwritten.
    AlreadyThere,
    WriteFailed,
    /// Both folders moved and the install's record could not be saved. The next start completes it from the journal.
    NotRecorded,
}

impl SwapError {
    /// The code a failed proposal carries: the install's own where one fits.
    pub fn code(self) -> &'static str {
        match self {
            SwapError::NotCurrent => "not_undoable",
            SwapError::NameRefused => "name_refused",
            SwapError::NotInStore => "not_in_store",
            SwapError::StagingChanged => "staging_changed",
            SwapError::CrossVolume => "cross_volume",
            SwapError::RelativeBackups | SwapError::WriteFailed => "write_failed",
            SwapError::AlreadyThere => "already_there",
            SwapError::NotRecorded => "not_recorded",
        }
    }
}

/// Test seams, as `install::Seams` has.
#[doc(hidden)]
pub struct Seams<'a> {
    /// The volume a path is on. Production reads `st_dev`.
    pub volume: &'a (dyn Fn(&Path) -> io::Result<u64> + Sync),
    /// Run after the journal is whole and before the first rename, with the swap folder.
    pub before_first_rename: &'a (dyn Fn(&Path) + Sync),
    /// Run between the two renames, with the store path and the path of the folder about to take it.
    pub before_second_rename: &'a (dyn Fn(&Path, &Path) + Sync),
}

impl Default for Seams<'static> {
    fn default() -> Self {
        Seams { volume: &volume_of, before_first_rename: &|_| {}, before_second_rename: &|_, _| {} }
    }
}

/// The lock every writer of the store holds (`gh skill update`, an Undo or a Redo from Recent changes): an Update's approval and the app's
/// Undo of an install take it through here, so `mcp_server` names no vendor module (`no_mcp_server_file_reaches_vendor_cli`).
pub async fn hold_store_writes() -> tokio::sync::MutexGuard<'static, ()> {
    crate::vendor_cli::hold_writes().await
}

// ---- the kill seam -------------------------------------------------------------------------------------------------------

/// The points a test can stop Hanger at between two steps of a swap. The points inside every journal write are
/// `<step>.j1` to `<step>.j4` for `step` in `planned`, `old_aside`, `new_in` and `done`: before the temp file is made, after half its
/// bytes, after it is whole and synced, and after it is renamed over `journal.json`; the fifth, after the folder sync, is the
/// between-steps point that follows the write.
pub const KILL_POINTS: &[&str] =
    &["before_journal", "after_planned", "after_rename_1", "after_old_aside", "after_rename_2", "after_new_in", "after_record", "after_receipt"];

/// The four steps whose journal write has the four inner points.
pub const JOURNAL_WRITES: &[&str] = &["planned", "old_aside", "new_in", "done"];

// ---- the journal ---------------------------------------------------------------------------------------------------------

/// `<data dir>/backups/skills/<id>`: a swap's folder, holding its journal and the folder it set aside.
pub fn journal_dir(data_dir: &Path, id: &str) -> PathBuf {
    backups_root(data_dir).join(id)
}

/// The journal in `dir`, if it is a plain file of a sane size that parses. A temp file beside it is never read.
pub fn read_journal(dir: &Path) -> Option<Journal> {
    let path = dir.join("journal.json");
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_JOURNAL_BYTES {
        return None;
    }
    serde_json::from_slice(&fs::read(&path).ok()?).ok()
}

/// `journal.json.tmp`, written, synced, renamed over `journal.json`, and the folder synced (plan R7, rules 1 and 2). The kill seam
/// fires at `<point>.j1` (before the temp file), `.j2` (after half its bytes), `.j3` (whole and synced, before the rename) and `.j4`
/// (renamed, before the folder sync).
fn write_journal(dir: &Path, journal: &Journal, point: &str) -> io::Result<()> {
    kill(&[point, ".j1"].concat());
    let bytes = serde_json::to_vec_pretty(journal).map_err(io::Error::other)?;
    let temp = dir.join("journal.json.tmp");
    let mut file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temp)?;
    let half = bytes.len() / 2;
    let written = file.write_all(&bytes[..half]).and_then(|()| {
        kill(&[point, ".j2"].concat());
        file.write_all(&bytes[half..])
    });
    if let Err(error) = written.and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
    kill(&[point, ".j3"].concat());
    if let Err(error) = fs::rename(&temp, dir.join("journal.json")) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    kill(&[point, ".j4"].concat());
    keep::sync_folder(dir).map_err(|_| io::Error::other("sync"))
}

/// Advance a journal that is already on disk, for the start-up pass: the same write, under a point no test names.
pub(crate) fn close(dir: &Path, journal: &mut Journal, step: Step) -> io::Result<()> {
    journal.step = step;
    write_journal(dir, journal, "recover")
}

/// `rename_no_replace`, then the folders the name left and entered are synced (plan R7, rule 2). A failed sync after a rename that
/// happened is not an error to the caller: the rename stands, and the next step is decided from the disk either way.
pub(crate) fn rename_synced(from: &Path, to: &Path) -> Result<(), MoveError> {
    rename_no_replace(from, to)?;
    for folder in [to.parent(), from.parent().filter(|p| Some(*p) != to.parent())].into_iter().flatten() {
        let _ = keep::sync_folder(folder);
    }
    Ok(())
}

fn swap_error(error: MoveError) -> SwapError {
    match error {
        MoveError::Exists => SwapError::AlreadyThere,
        MoveError::OtherVolume => SwapError::CrossVolume,
        MoveError::Io(_) => SwapError::WriteFailed,
    }
}

// ---- the two renames -----------------------------------------------------------------------------------------------------

/// Runs steps 1 to 3 for `journal` (already built) and then `finish`. `dir` does not exist yet.
fn run(dir: &Path, mut journal: Journal, seams: &Seams<'_>, finish: &dyn Fn(&Journal) -> Result<(), SwapError>) -> Result<(), SwapError> {
    let (store, backup, incoming) = (PathBuf::from(&journal.store), PathBuf::from(&journal.backup), PathBuf::from(&journal.incoming));
    kill("before_journal");
    let root = dir.parent().ok_or(SwapError::WriteFailed)?;
    DirBuilder::new().recursive(true).mode(0o700).create(root).map_err(|_| SwapError::WriteFailed)?;
    DirBuilder::new().mode(0o700).create(dir).map_err(|_| SwapError::WriteFailed)?;
    journal.step = Step::Planned;
    if write_journal(dir, &journal, "planned").is_err() {
        // Nothing has moved: the half-made folder goes, and the temp file with it, if they are all that is in it.
        let _ = fs::remove_file(dir.join("journal.json.tmp"));
        let _ = fs::remove_dir(dir);
        return Err(SwapError::WriteFailed);
    }
    kill("after_planned");
    (seams.before_first_rename)(dir);

    if let Err(error) = rename_synced(&store, &backup) {
        // Nothing moved. The journal says so, and a failure to say it changes nothing: the next start reads the disk.
        let _ = close(dir, &mut journal, Step::Done);
        return Err(swap_error(error));
    }
    kill("after_rename_1");
    journal.step = Step::OldAside;
    if write_journal(dir, &journal, "old_aside").is_err() {
        // The journal is behind the folders: put the old folder back while the disk still agrees with it.
        let back = rename_synced(&backup, &store);
        let _ = close(dir, &mut journal, if back.is_ok() { Step::Done } else { Step::Failed });
        return Err(SwapError::WriteFailed);
    }
    kill("after_old_aside");
    (seams.before_second_rename)(&store, &incoming);

    if let Err(error) = rename_synced(&incoming, &store) {
        // The new folder did not land: the old one goes home, unless the store path is now someone else's (never overwritten).
        let home = rename_synced(&backup, &store);
        let _ = close(dir, &mut journal, if home.is_ok() { Step::Done } else { Step::Failed });
        return Err(swap_error(error));
    }
    kill("after_rename_2");
    journal.step = Step::NewIn;
    // The folders are as the swap meant them whether or not this lands: a journal behind them is read from the disk.
    let _ = write_journal(dir, &journal, "new_in");
    kill("after_new_in");

    finish(&journal)?;
    journal.step = Step::Done;
    let _ = write_journal(dir, &journal, "done");
    Ok(())
}

/// What the Update writes once both folders have moved: the record (the install it replaces stops being current by that), then its
/// receipt. A missing receipt is completed at the next start (`recover::installs`). Idempotent, for the start-up pass.
pub(crate) fn finish_update(data_dir: &Path, record: &InstallRecord, now_ms: i64) -> Result<bool, SwapError> {
    let dir = records::records_dir(data_dir);
    if records::load(&dir, &record.id).is_none() {
        records::write(&dir, record).map_err(|_| SwapError::NotRecorded)?;
    }
    kill("after_record");
    let receipts = crate::mcp::switch::apply::command_receipts_dir(data_dir);
    let wrote = crate::mcp::switch::apply::load_command(&receipts, &receipt_id_of(&record.id)).is_some() || write_receipt(data_dir, record, now_ms);
    kill("after_receipt");
    Ok(wrote)
}

/// What the Undo of an Update writes once both folders have moved: the Update's record, marked undone. Idempotent.
pub(crate) fn finish_undo(data_dir: &Path, update_id: &str) -> Result<(), SwapError> {
    let dir = records::records_dir(data_dir);
    let mut record = records::load(&dir, update_id).ok_or(SwapError::NotRecorded)?;
    if !record.undone {
        record.undone = true;
        records::write(&dir, &record).map_err(|_| SwapError::NotRecorded)?;
    }
    kill("after_record");
    Ok(())
}

// ---- an Update -----------------------------------------------------------------------------------------------------------

/// Replaces the store folder of the install `old_id` with the staged folder `request` names. The caller has shown the person the
/// card and holds the approval; this checks the disk again and writes.
pub fn update(places: &SkillPlaces, data_dir: &Path, old_id: &str, request: &Request<'_>, now_ms: i64) -> Result<Installed, SwapError> {
    update_with(places, data_dir, old_id, request, now_ms, &Seams::default())
}

#[doc(hidden)]
pub fn update_with(places: &SkillPlaces, data_dir: &Path, old_id: &str, request: &Request<'_>, now_ms: i64, seams: &Seams<'_>) -> Result<Installed, SwapError> {
    // A relative data folder would put the backups wherever the process happens to be (`known-debt.md`): refused, not guessed.
    if !data_dir.is_absolute() || !places.store.is_absolute() {
        return Err(SwapError::RelativeBackups);
    }
    let records_dir = records::records_dir(data_dir);
    let old = records::current_records(&records_dir).into_iter().find(|r| r.id == old_id).ok_or(SwapError::NotCurrent)?;
    if old.name != request.name || !old.repo.eq_ignore_ascii_case(request.repo) || old.repo_id != request.repo_id || old.folder != request.folder {
        return Err(SwapError::NotCurrent);
    }
    if !is_store_name(&old.name) || old.name.starts_with('-') {
        return Err(SwapError::NameRefused);
    }
    let slot = places.store.join(&old.name);
    if !fs::symlink_metadata(&slot).is_ok_and(|m| m.is_dir()) {
        return Err(SwapError::NotInStore);
    }
    let area = data_dir.join("staging");
    let mut bytes = Vec::with_capacity(request.files.len());
    for file in request.files {
        bytes.push(read_staged(data_dir, request.staging, file).map_err(|_| SwapError::StagingChanged)?);
    }
    let root = backups_root(data_dir);
    let same_volume = matches!(
        ((seams.volume)(&nearest_existing(&places.store)), (seams.volume)(&area), (seams.volume)(&nearest_existing(&root))),
        (Ok(a), Ok(b), Ok(c)) if a == b && b == c
    );
    if !same_volume {
        return Err(SwapError::CrossVolume);
    }

    let copy_root = area.join(format!("{}-copy", request.staging));
    let copy = copy_root.join(&old.name);
    let cleaned = |error: SwapError| {
        let _ = fs::remove_dir_all(&copy_root);
        error
    };
    write_copy(&area, &copy_root, &copy, request.files, &bytes).map_err(|_| cleaned(SwapError::WriteFailed))?;
    let (new_fp, old_fp) = match (fingerprint(&copy), fingerprint(&slot)) {
        (Ok(new), Ok(old)) => (new, old),
        _ => return Err(cleaned(SwapError::WriteFailed)),
    };

    let record = InstallRecord {
        id: uuid::Uuid::new_v4().to_string(),
        name: old.name.clone(),
        repo: request.repo.to_string(),
        repo_id: request.repo_id,
        folder: request.folder.to_string(),
        commit: request.commit.to_string(),
        tree_sha: request.tree_sha.to_string(),
        installed_ms: now_ms.max(0) as u64,
        found_by: request.found_by.map(str::to_string),
        fingerprint: new_fp.clone(),
        files: request.files.iter().map(|f| RecordFile { path: f.path.clone(), blob_sha: f.blob_sha.clone(), size: f.size, mode: f.mode.clone() }).collect(),
        update_of: Some(old.id.clone()),
        undone: false,
        moved_aside: None,
        moved_fingerprint: None,
    };
    let dir = journal_dir(data_dir, &record.id);
    let journal = Journal {
        id: record.id.clone(),
        step: Step::Planned,
        name: old.name.clone(),
        store: path_text(&slot)?,
        backup: path_text(&dir.join(&old.name))?,
        incoming: path_text(&copy)?,
        old_fp,
        new_fp,
        at_ms: now_ms,
        then: Then::Update { record: record.clone() },
    };
    // `run` takes an `Fn`: whether the receipt was written is read back through a cell.
    let wrote = std::cell::Cell::new(false);
    let finish_fn = |j: &Journal| -> Result<(), SwapError> {
        wrote.set(finish_update(data_dir, &record, j.at_ms)?);
        Ok(())
    };
    match run(&dir, journal, seams, &finish_fn) {
        Ok(()) => {
            let _ = fs::remove_dir(&copy_root);
            Ok(Installed { record_id: record.id.clone(), receipt_id: wrote.get().then(|| receipt_id_of(&record.id)) })
        }
        // The swap folder was never made: the copy is of no use. Once it was, the copy is left for the start-up sweep.
        Err(error) if !dir.exists() => Err(cleaned(error)),
        Err(error) => Err(error),
    }
}

fn path_text(path: &Path) -> Result<String, SwapError> {
    keep::utf8(path).map_err(|_| SwapError::WriteFailed)
}

// ---- Undo of an Update ---------------------------------------------------------------------------------------------------

/// Puts the folder an Update set aside back at the store path, and moves the Update's own folder aside in its place: the same swap
/// in the other direction. `record` is the Update's. Deletes nothing: the new folder is whole in a second swap folder, and the
/// person's edits to it are kept with it.
pub fn undo_update(places: &SkillPlaces, data_dir: &Path, record: &InstallRecord, seams: &Seams<'_>) -> Result<Undone, UndoError> {
    if !data_dir.is_absolute() || !places.store.is_absolute() {
        return Err(UndoError::NotUndoable);
    }
    let records_dir = records::records_dir(data_dir);
    let Some(replaced) = record.update_of.as_deref() else { return Err(UndoError::NotUndoable) };
    if records::load(&records_dir, replaced).is_none() {
        return Err(UndoError::NotUndoable);
    }
    // The Update's own journal says what was set aside and what it looked like.
    let first = journal_dir(data_dir, &record.id);
    let Some(done) = read_journal(&first).filter(|j| j.name == record.name && matches!(&j.then, Then::Update { record: r } if r.id == record.id)) else {
        return Err(UndoError::NotUndoable);
    };
    let incoming = first.join(&record.name);
    if PathBuf::from(&done.backup) != incoming {
        return Err(UndoError::NotUndoable);
    }
    // The person removed the store folder by hand: nothing to move aside, and nothing to take back. As for an install (S2c, S2d) the record
    // is marked undone so the name is not held, nothing is moved or deleted, and the answer says the folder was already gone, with where
    // the old version still is. It is not "taken back": the old folder stays in its swap folder (S2b re-check, finding 1).
    let slot = places.store.join(&record.name);
    if matches!(fs::symlink_metadata(&slot), Err(error) if error.kind() == io::ErrorKind::NotFound) {
        finish_undo(data_dir, &record.id).map_err(|_| UndoError::WriteFailed)?;
        let kept = fs::symlink_metadata(&incoming).is_ok_and(|m| m.is_dir()).then(|| shown_path(&places.home, &incoming));
        return Ok(Undone { already_gone: true, changed_since_install: false, links_removed: 0, backup: kept, update: true });
    }
    match fs::symlink_metadata(&incoming) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(UndoError::BackupGone),
        Err(_) => return Err(UndoError::WriteFailed),
        Ok(meta) if !meta.is_dir() => return Err(UndoError::ChangedSinceKept),
        Ok(_) => {}
    }
    // Put back exactly what was set aside, or nothing: a folder edited in the backups is the person's and stays where it is.
    if fingerprint(&incoming).ok().as_deref() != Some(done.old_fp.as_str()) {
        return Err(UndoError::ChangedSinceKept);
    }
    match fs::symlink_metadata(&slot) {
        Err(_) => return Err(UndoError::WriteFailed),
        Ok(meta) if !meta.is_dir() => return Err(UndoError::NotUndoable),
        Ok(_) => {}
    }
    let root = backups_root(data_dir);
    let same_volume = matches!(((seams.volume)(&nearest_existing(&places.store)), (seams.volume)(&nearest_existing(&root))), (Ok(a), Ok(b)) if a == b);
    if !same_volume {
        return Err(UndoError::OtherVolume);
    }
    let old_fp = fingerprint(&slot).map_err(|_| UndoError::WriteFailed)?;
    let id = uuid::Uuid::new_v4().to_string();
    let dir = journal_dir(data_dir, &id);
    let backup = dir.join(&record.name);
    let text = |p: &Path| path_text(p).map_err(|_| UndoError::WriteFailed);
    let journal = Journal {
        id,
        step: Step::Planned,
        name: record.name.clone(),
        store: text(&slot)?,
        backup: text(&backup)?,
        incoming: text(&incoming)?,
        old_fp: old_fp.clone(),
        new_fp: done.old_fp.clone(),
        at_ms: done.at_ms,
        then: Then::UndoUpdate { undone: record.id.clone() },
    };
    run(&dir, journal, seams, &|_| finish_undo(data_dir, &record.id)).map_err(|error| match error {
        SwapError::AlreadyThere => UndoError::AlreadyThere,
        SwapError::CrossVolume => UndoError::OtherVolume,
        SwapError::NotRecorded => UndoError::NotRecorded,
        _ => UndoError::WriteFailed,
    })?;
    Ok(Undone { already_gone: false, changed_since_install: old_fp != record.fingerprint, links_removed: 0, backup: Some(shown_path(&places.home, &backup)), update: true })
}
