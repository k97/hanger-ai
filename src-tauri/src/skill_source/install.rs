//! The installer (plan `docs/plans/2026-12-01-agent-skill-search-and-install.md`, 4.4 "Approval"): it writes the bytes the person
//! was shown, and asks GitHub for nothing. Approval holds nothing to ask GitHub with.
//!
//! In this order, each step undone by the one after it failing:
//!
//! 1. The name: a direct child name of the store that nothing is at and the keep does not hold (`install_slot`).
//! 2. Every staged file is read back through `view::read_staged` (no link followed, one checked component at a time) and hashed
//!    against the blob id the proposal holds. A changed, linked or missing byte is `StagingChanged`, and nothing is written.
//! 3. The store and Hanger's data on one volume, or `CrossVolume`. A rename cannot cross, and Hanger does not copy instead.
//! 4. Those same bytes are written into `<data dir>/staging/<staging>-copy/<name>/`, files 0644 or 0755 as the tree said, folders
//!    0755. The mode is set after the file is made, because the mode a file is made with is cut by the umask.
//! 5. The install record, synced (`records::write`), with `tree::fingerprint` of the copy.
//! 6. `rename_no_replace` of the copy into `<store>/<name>`. A failure removes the record again, so nothing says an install
//!    happened that did not.
//! 7. The receipt: a command receipt whose id is `cmd:<record id>`, so the start-up pass can tell a record with no receipt from one
//!    that has one by looking for one file (`recover`).
//!
//! A kill between 5 and 6 leaves a record with no folder, which `recover` discards; between 6 and 7 a folder and a record with no
//! receipt, which `recover` completes. Nothing here runs a program: a staged or installed name is a path component and never an
//! argument (`skill_install_seams_tests::nothing_under_skill_source_starts_a_program`).

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::pin::PinnedFile;
use super::records::{self, InstallRecord, RecordFile};
use super::view::read_staged;
use crate::mcp::switch::apply::{command_receipts_dir, record_command, CommandReceipt, ReverseProgram};
use crate::skill_switch::ops::{install_slot, nearest_existing, volume_of, SkillPlaces, SkillSwitchFailure};
use crate::skill_switch::tree::{fingerprint, rename_no_replace, MoveError};

/// What an install is, taken from the proposal: ids and hashes Hanger resolved, never text a model wrote.
pub struct Request<'a> {
    pub repo: &'a str,
    pub repo_id: u64,
    pub commit: &'a str,
    pub folder: &'a str,
    pub tree_sha: &'a str,
    /// The folder under `<data dir>/staging` that holds the verified bytes.
    pub staging: &'a str,
    pub name: &'a str,
    pub files: &'a [PinnedFile],
    pub found_by: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub record_id: String,
    /// `cmd:<record id>`; `None` when the receipt could not be written, in which case the start-up pass writes it.
    pub receipt_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    /// The name could not be a direct child of the store.
    NameRefused,
    /// Something is at `<store>/<name>`, or the keep holds a skill of that name.
    AlreadyThere,
    /// The staged folder is gone, a file in it changed, or one is a link.
    StagingChanged,
    CrossVolume,
    WriteFailed,
}

impl InstallError {
    /// The code a failed proposal carries. A code and nothing else: no path crosses.
    pub fn code(self) -> &'static str {
        match self {
            InstallError::NameRefused => "name_refused",
            InstallError::AlreadyThere => "already_there",
            InstallError::StagingChanged => "staging_changed",
            InstallError::CrossVolume => "cross_volume",
            InstallError::WriteFailed => "write_failed",
        }
    }
}

/// Where a test may stop the install with no clean-up, which is the disk a kill there leaves.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    AfterCopy,
    AfterRecord,
    AfterMove,
}

/// Test seams, as `skill_switch::ops::Seams` has.
#[doc(hidden)]
pub struct Seams<'a> {
    pub stop_at: Option<Step>,
    /// Run after the record is written and before the move, with the store path the folder is about to take.
    pub before_move: &'a (dyn Fn(&Path) + Sync),
    /// The volume a path is on. Production reads `st_dev`.
    pub volume: &'a (dyn Fn(&Path) -> io::Result<u64> + Sync),
}

impl Default for Seams<'static> {
    fn default() -> Self {
        Seams { stop_at: None, before_move: &|_| {}, volume: &volume_of }
    }
}

/// Stands in for Hanger stopping: returned with no clean-up at all.
const STOPPED: InstallError = InstallError::WriteFailed;

pub fn install(places: &SkillPlaces, data_dir: &Path, request: &Request<'_>, now_ms: i64) -> Result<Installed, InstallError> {
    install_with(places, data_dir, request, now_ms, &Seams::default())
}

#[doc(hidden)]
pub fn install_with(places: &SkillPlaces, data_dir: &Path, request: &Request<'_>, now_ms: i64, seams: &Seams<'_>) -> Result<Installed, InstallError> {
    // 1.
    let slot = install_slot(places, request.name).map_err(|failure| match failure {
        SkillSwitchFailure::AlreadyThere => InstallError::AlreadyThere,
        _ => InstallError::NameRefused,
    })?;

    let area = data_dir.join("staging");

    // 2.
    let mut bytes = Vec::with_capacity(request.files.len());
    for file in request.files {
        // `read_staged` hashes the bytes against the proposal's blob id: the one re-hash, so there is one reader to get wrong.
        bytes.push(read_staged(data_dir, request.staging, file).map_err(|_| InstallError::StagingChanged)?);
    }

    // 3. After the reads, so a staging folder that is gone is `StagingChanged` and not a volume it cannot be read from.
    let same_volume = matches!(((seams.volume)(&nearest_existing(&places.store)), (seams.volume)(&area)), (Ok(a), Ok(b)) if a == b);
    if !same_volume {
        return Err(InstallError::CrossVolume);
    }

    // 4.
    let copy_root = area.join(format!("{}-copy", request.staging));
    let copy = copy_root.join(request.name);
    if let Err(error) = write_copy(&area, &copy_root, &copy, request.files, &bytes) {
        let _ = fs::remove_dir_all(&copy_root);
        return Err(error);
    }
    if seams.stop_at == Some(Step::AfterCopy) {
        return Err(STOPPED);
    }
    let cleaned = |error: InstallError| {
        let _ = fs::remove_dir_all(&copy_root);
        error
    };

    // 5.
    let record = InstallRecord {
        id: uuid::Uuid::new_v4().to_string(),
        name: request.name.to_string(),
        repo: request.repo.to_string(),
        repo_id: request.repo_id,
        folder: request.folder.to_string(),
        commit: request.commit.to_string(),
        tree_sha: request.tree_sha.to_string(),
        installed_ms: now_ms.max(0) as u64,
        found_by: request.found_by.map(str::to_string),
        fingerprint: fingerprint(&copy).map_err(|_| cleaned(InstallError::WriteFailed))?,
        files: request.files.iter().map(|f| RecordFile { path: f.path.clone(), blob_sha: f.blob_sha.clone(), size: f.size, mode: f.mode.clone() }).collect(),
        update_of: None,
        undone: false,
        moved_aside: None,
        moved_fingerprint: None,
    };
    let records_dir = records::records_dir(data_dir);
    records::write(&records_dir, &record).map_err(|_| cleaned(InstallError::WriteFailed))?;
    if seams.stop_at == Some(Step::AfterRecord) {
        return Err(STOPPED);
    }
    (seams.before_move)(&slot);

    // 6.
    let moved = make_store(&places.store).and_then(|()| {
        rename_no_replace(&copy, &slot).map_err(|error| match error {
            MoveError::Exists => InstallError::AlreadyThere,
            MoveError::OtherVolume => InstallError::CrossVolume,
            MoveError::Io(_) => InstallError::WriteFailed,
        })
    });
    if let Err(error) = moved {
        let _ = records::remove(&records_dir, &record.id);
        return Err(cleaned(error));
    }
    if seams.stop_at == Some(Step::AfterMove) {
        return Err(STOPPED);
    }
    let _ = fs::remove_dir(&copy_root);

    // 7.
    let receipt_id = write_receipt(data_dir, &record, now_ms).then(|| receipt_id_of(&record.id));
    Ok(Installed { record_id: record.id, receipt_id })
}

/// The id of an install's command receipt: derived from the record's, so one file's presence says whether it was written.
pub fn receipt_id_of(record_id: &str) -> String {
    format!("cmd:{record_id}")
}

/// The command receipt for `record`. Whether it was written: the install stands either way, and the start-up pass completes it.
pub(crate) fn write_receipt(data_dir: &Path, record: &InstallRecord, now_ms: i64) -> bool {
    // The second segment is the verb Recent changes reads: an Update's row says Updated.
    let verb = if record.update_of.is_some() { "update" } else { "install" };
    let receipt = CommandReceipt {
        id: receipt_id_of(&record.id),
        at_ms: now_ms,
        what: format!("skill · {verb} · {}", record.name),
        program: ReverseProgram::SkillInstall,
        reverse_args: vec![format!("install:{}", record.id)],
        reverse_stdin_stash: None,
    };
    record_command(&command_receipts_dir(data_dir), &receipt).is_ok()
}

/// `<store>`, and any folder above it that is missing, each 0755. The mode a folder is made with is cut by the umask, so it is set.
fn make_store(store: &Path) -> Result<(), InstallError> {
    let mut missing: Vec<&Path> = store.ancestors().take_while(|a| fs::symlink_metadata(a).is_err()).collect();
    missing.reverse();
    for folder in missing {
        DirBuilder::new().mode(0o755).create(folder).map_err(|_| InstallError::WriteFailed)?;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).map_err(|_| InstallError::WriteFailed)?;
    }
    Ok(())
}

/// The mode a tree entry says: `100755` is a script's bit and everything else a plain file.
fn file_mode(tree_mode: &str) -> u32 {
    if tree_mode == "100755" { 0o755 } else { 0o644 }
}

/// `<copy_root>/<name>/...`, the hashed bytes written once each (`create_new`, no link followed).
pub(crate) fn write_copy(area: &Path, copy_root: &Path, copy: &Path, files: &[PinnedFile], bytes: &[Vec<u8>]) -> Result<(), InstallError> {
    let io = |_| InstallError::WriteFailed;
    if fs::symlink_metadata(area).map_err(io)?.file_type().is_symlink() {
        return Err(InstallError::WriteFailed);
    }
    DirBuilder::new().mode(0o700).create(copy_root).map_err(io)?;
    let folder = |at: &Path| -> Result<(), InstallError> {
        DirBuilder::new().mode(0o755).create(at).map_err(io)?;
        fs::set_permissions(at, fs::Permissions::from_mode(0o755)).map_err(io)
    };
    folder(copy)?;
    let mut made: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for (file, body) in files.iter().zip(bytes) {
        let mut at = copy.to_path_buf();
        let parts: Vec<&str> = file.path.split('/').collect();
        let (leaf, folders) = parts.split_last().ok_or(InstallError::WriteFailed)?;
        for part in folders {
            at.push(part);
            if made.insert(at.clone()) {
                folder(&at)?;
            }
        }
        at.push(leaf);
        let mut out = OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&at).map_err(io)?;
        out.write_all(body).map_err(io)?;
        out.set_permissions(fs::Permissions::from_mode(file_mode(&file.mode))).map_err(io)?;
    }
    Ok(())
}
